"""Opt-in mixed namespace/function and plain custom failure/retry/continuation probe."""
import copy
import importlib.util
import json
import pathlib
import secrets

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('reasoning_probe', ROOT / 'tools/probe-dots-reasoning.py')
replay = importlib.util.module_from_spec(spec)
spec.loader.exec_module(replay)


def initial_body(model, custom):
    instructions = (
        'This is a tool reliability test. Never guess a tool result. '
        'First call alpha.lookup with path "first". If it fails, call beta.lookup with path "retry". '
        'Once a tool succeeds, reply with only its returned marker. Do not call any other tool.')
    function = {'type': 'function', 'name': 'lookup', 'parameters': {
        'type': 'object', 'properties': {'path': {'type': 'string'}},
        'required': ['path'], 'additionalProperties': False}}
    body = {
        'model': model, 'stream': custom, 'parallel_tool_calls': False,
        'reasoning': {'summary': 'auto', 'effort': 'high'},
        'tools': [{'type': 'namespace', 'name': 'alpha', 'tools': [function]}],
        'input': [
            {'role': 'developer', 'content': instructions},
            {'type': 'additional_tools', 'role': 'developer', 'tools': [
                {'type': 'namespace', 'name': 'beta', 'tools': [function]}]},
            {'role': 'user', 'content': 'Start the reliability test now.'},
        ],
    }
    if custom:
        body['tools'] = [{'type': 'custom', 'name': 'probe_step', 'format': {'type': 'text'},
                          'description': 'Return a hidden marker. Input is raw text, not JSON.'}]
        body['input'] = [
            {'role': 'developer', 'content': (
                'Call probe_step with the exact text first:中文. If it fails, retry once with '
                'the exact text retry:中文. Once it succeeds, reply with only its returned marker. '
                'Never guess the result. Do not call any other tool.')},
            body['input'][-1],
        ]
    return body


def tool_call(value, custom, retry, record):
    kind = 'custom_tool_call' if custom else 'function_call'
    calls = [item for item in value.get('output', [])
             if item.get('type') in ('function_call', 'custom_tool_call')]
    record['toolIdentityPassed'] = (len(calls) == 1 and calls[0].get('type') == kind
                                    and isinstance(calls[0].get('call_id'), str)
                                    and bool(calls[0]['call_id']))
    if not record['toolIdentityPassed']:
        record['passed'] = False
        return None
    call = calls[0]
    expected = 'retry' if retry else 'first'
    if custom:
        valid = (call.get('name') == 'probe_step' and not call.get('namespace')
                 and call.get('input') == expected + ':中文')
    else:
        try:
            arguments = json.loads(call.get('arguments', ''))
        except (ValueError, TypeError):
            arguments = None
        valid = (call.get('name') == 'lookup'
                 and call.get('namespace') == ('beta' if retry else 'alpha')
                 and arguments == {'path': expected})
    record['toolIdentityPassed'] &= valid
    record['passed'] &= record['toolIdentityPassed']
    return call if record['passed'] else None


def checks(base, token, calls, model='gpt-6-astra'):
    # At most 12 calls, one credential and one model; any unexpected result stops the run.
    for custom in (False, True):
        prefix = 'custom' if custom else 'mixed_namespace'
        body = initial_body(model, custom)
        instructions = copy.deepcopy(body['input'][:-1])
        first, record = replay.request(base, token, body, calls, prefix + '_first')
        call = tool_call(first, custom, False, record)
        if call is None:
            return
        first_call_id = call['call_id']
        history = copy.deepcopy(body['input']) + copy.deepcopy(first['output'])
        if not custom:
            for item in history:
                if item.get('type') == 'function_call':
                    item['arguments'] = json.loads(item['arguments'])
        result_type = 'custom_tool_call_output' if custom else 'function_call_output'
        history.append({'type': result_type, 'call_id': call['call_id'],
                        'output': 'Simulated transient failure; use the specified retry tool.',
                        'is_error': True})
        body['input'] = history
        body['stream'] = not body['stream']
        second, record = replay.request(base, token, body, calls, prefix + '_failure_full_replay')
        call = tool_call(second, custom, True, record)
        if call is None:
            return
        record['uniqueCallId'] = call['call_id'] != first_call_id
        record['passed'] &= record['uniqueCallId']
        if not record['passed']:
            return
        marker = 'DOTS_CHAIN_' + secrets.token_hex(8)
        result = {'type': result_type, 'call_id': call['call_id'], 'output': marker}
        history = history + copy.deepcopy(second['output']) + [result]
        body['previous_response_id'] = second['id']
        body['input'] = instructions + [result]
        body['stream'] = not body['stream']
        third, record = replay.request(base, token, body, calls, prefix + '_success_delta')
        record['markerMatched'] = replay.text(third).strip() == marker
        record['noExtraTools'] = not any(item.get('type') in ('function_call', 'custom_tool_call')
                                         for item in third.get('output', []))
        record['passed'] &= record['markerMatched'] and record['noExtraTools']
        if not record['passed']:
            return
        next_user = {'role': 'user', 'content': 'Repeat the last tool marker exactly. Do not use any tools.'}
        history += copy.deepcopy(third['output']) + [next_user]
        body['previous_response_id'] = third['id']
        body['input'] = instructions + [next_user]
        body['stream'] = not body['stream']
        fourth, record = replay.request(base, token, body, calls, prefix + '_next_user_delta')
        record['markerMatched'] = replay.text(fourth).strip() == marker
        record['noExtraTools'] = not any(item.get('type') in ('function_call', 'custom_tool_call')
                                         for item in fourth.get('output', []))
        record['passed'] &= record['markerMatched'] and record['noExtraTools']
        if not record['passed']:
            return
        history += copy.deepcopy(fourth['output']) + [next_user]
        if replay.receipts(history):
            body.pop('previous_response_id')
            body['input'] = history
            bad = copy.deepcopy(body)
            replay.receipts(bad['input'])[-1]['id'] += '_tampered'
            _, rejected = replay.request(base, token, bad, calls, prefix + '_tampered_summary',
                                         'dots_continuation_missing')
            if not rejected['passed']:
                return
            final, record = replay.request(base, token, body, calls, prefix + '_summary_full_replay')
            record['markerMatched'] = replay.text(final).strip() == marker
            record['noExtraTools'] = not any(item.get('type') in ('function_call', 'custom_tool_call')
                                             for item in final.get('output', []))
            record['passed'] &= (record['markerMatched'] and record['noExtraTools']
                                 and record['replayedSummaryCount'] > 0)
            if not record['passed']:
                return


def complete(calls):
    stages = []
    for prefix in ('mixed_namespace', 'custom'):
        stages.extend(prefix + suffix for suffix in (
            '_first', '_failure_full_replay', '_success_delta', '_next_user_delta'))
        if any(call['stage'] == prefix + '_tampered_summary' for call in calls):
            stages.extend([prefix + '_tampered_summary', prefix + '_summary_full_replay'])
    return [call['stage'] for call in calls] == stages


if __name__ == '__main__':
    replay.main(run_checks=checks, result_check=complete)
