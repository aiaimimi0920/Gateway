"""Live long-history, caller/model isolation and atomic client-tool-batch scenarios."""
import copy
import importlib.util
import json
import pathlib
import secrets
import uuid

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('race', ROOT / 'tools/probe-dots-session-race.py')
race = importlib.util.module_from_spec(spec)
spec.loader.exec_module(race)
replay = race.replay


def exact(value, record, expected, seen=None):
    record['markerMatched'] = replay.text(value).strip() == expected
    record['noExtraTools'] = not any(item.get('type') in ('function_call', 'custom_tool_call')
                                    for item in value.get('output', []))
    response_id = value.get('id')
    record['uniqueResponseId'] = (isinstance(response_id, str) and bool(response_id.strip())
                                  and (seen is None or response_id not in seen))
    record['passed'] &= record['markerMatched'] and record['noExtraTools'] and record['uniqueResponseId']
    if seen is not None and record['uniqueResponseId']:
        seen.add(response_id)
    return record['passed']


def depth(base, token, calls, model):
    marker = 'DOTS_DEPTH_' + secrets.token_hex(8)
    body = race.remember(model, marker, False)
    first, record = replay.request(base, token, body, calls, 'history_0')
    seen = set()
    if not exact(first, record, marker, seen):
        return
    head, history = first, copy.deepcopy(body['input'] + first['output'])
    for index in range(1, 10):
        body = race.followup(model, head, bool(index % 2))
        delta = copy.deepcopy(body['input'])
        if index == 5:
            body['input'] = history + delta
            bad = copy.deepcopy(body)
            bad['input'][0]['content'] += ' altered historical input'
            _, rejected = replay.request(base, token, bad, calls, 'history_tampered',
                                          'dots_history_mismatch', expected_status=400)
            rejected['adapterRejection'] = True
            if not rejected['passed']:
                return
        value, record = replay.request(base, token, body, calls, f'history_{index}')
        record['fullHistoryWithHead'] = index == 5
        if not exact(value, record, marker, seen):
            return
        history += delta + copy.deepcopy(value['output'])
        head = value
    _, record = replay.request(base, token, race.followup(model, first, False), calls,
                               'history_stale', 'dots_continuation_missing')
    if record['passed']:
        value, record = replay.request(base, token, race.followup(model, head, True),
                                       calls, 'history_recovery')
        exact(value, record, marker, seen)


def identities(base, token, calls, model, other_key):
    marker = 'DOTS_SCOPE_' + secrets.token_hex(8)
    other_marker = 'DOTS_OTHER_' + secrets.token_hex(8)
    # Establish that the second key has genuine access; authorization failure is not isolation proof.
    other, record = replay.request(base, other_key, race.remember(model, other_marker, False),
                                    calls, 'other_key_access')
    seen = set()
    if not exact(other, record, other_marker, seen):
        return
    head, record = replay.request(base, token, race.remember(model, marker, True),
                                  calls, 'primary_key_head')
    if not exact(head, record, marker, seen):
        return
    _, record = replay.request(base, other_key, race.followup(model, head, True),
                               calls, 'foreign_key', 'dots_continuation_missing')
    if not record['passed']:
        return
    other_model = 'gpt-6.2-sol' if model == 'gpt-6-astra' else 'gpt-6-astra'
    _, record = replay.request(base, token, race.followup(other_model, head, False),
                               calls, 'foreign_model', 'dots_continuation_route_unavailable')
    if not record['passed']:
        return
    value, record = replay.request(base, token, race.followup(model, head, False),
                                   calls, 'primary_key_recovery')
    exact(value, record, marker, seen)


def function(name):
    return {'type': 'function', 'name': name, 'description': 'Read one independent hidden marker.',
            'parameters': {'type': 'object', 'properties': {}, 'required': [],
                           'additionalProperties': False}}


def delegation(base, token, calls, model):
    """Synthetic desktop context only; never contact a real Codex thread."""
    seen = set()
    for stream in (False, True):
        declaration = {'type': 'additional_tools', 'role': 'developer', 'tools': [
            {'type': 'namespace', 'name': 'probe', 'tools': [function('unused')]}]}
        marker = 'DOTS_NOTE_' + secrets.token_hex(5)
        note = {'type': 'function_call_output', 'id': 'fco_' + str(uuid.uuid4()),
                'namespace': 'codex_app', 'name': 'send_message_to_thread',
                'output': ('<codex_delegation>\n  <source_thread_id>' + str(uuid.uuid4()) +
                           '</source_thread_id>\n  <input>Reply with exactly ' + marker +
                           ' and nothing else. Do not use tools.</input>\n</codex_delegation>')}
        body = {'model': model, 'stream': stream, 'input': [declaration, note]}
        bad = copy.deepcopy(body)
        bad['input'][-1]['output'] = 'not a delegation'
        _, rejected = replay.request(base, token, bad, calls, f'delegation_invalid_{stream}',
                                     'dots_unsupported_request', expected_status=400)
        if not rejected['passed']:
            return
        head, record = replay.request(base, token, body, calls, f'delegation_{stream}')
        if not exact(head, record, marker, seen):
            return
        body.update(previous_response_id=head['id'], stream=not stream,
                    input=body['input'] + head['output'] + [
                        {'role': 'user', 'content': 'Repeat the same marker only. Do not call tools.'}])
        result, record = replay.request(base, token, body, calls, f'delegation_history_{stream}')
        if not exact(result, record, marker, seen):
            return


def batch(base, token, calls, model):
    body = {'model': model, 'stream': True, 'parallel_tool_calls': True,
            'tools': [function('read_left'), function('read_right')],
            'input': [{'role': 'user', 'content': (
                'Call read_left and read_right together in this turn, exactly once each, '
                'with empty object arguments. Do not guess the results. After both results, '
                'reply only with left result then a slash then right result. No other tools.')}]}
    head, record = replay.request(base, token, body, calls, 'batch_two_calls')
    functions = [item for item in head.get('output', []) if item.get('type') == 'function_call']
    try:
        valid = (len(functions) == 2 and {f['name'] for f in functions} == {'read_left', 'read_right'}
                 and len({f['call_id'] for f in functions}) == 2
                 and all(json.loads(f['arguments']) == {} for f in functions))
    except (ValueError, KeyError, TypeError):
        valid = False
    record['parallelBatchObserved'] = valid
    record['passed'] &= valid
    if not record['passed']:
        return
    markers = {name: secrets.token_hex(8) for name in ('read_left', 'read_right')}
    results = {f['name']: {'type': 'function_call_output', 'call_id': f['call_id'],
                            'output': markers[f['name']]} for f in functions}
    body['previous_response_id'] = head['id']
    body['input'], body['stream'] = [results['read_right']], False
    _, record = replay.request(base, token, body, calls, 'batch_partial', 'dots_tool_results_mismatch')
    record['adapterRejection'] = True
    if not record['passed']:
        return
    body['input'], body['stream'] = [results['read_right']] * 2, True
    _, record = replay.request(base, token, body, calls, 'batch_duplicate',
                               'dots_unsupported_request', expected_status=400)
    record['adapterRejection'] = True
    if not record['passed']:
        return
    body['input'], body['stream'] = [results['read_right'], results['read_left']], False
    value, record = replay.request(base, token, body, calls, 'batch_reversed_recovery')
    exact(value, record, markers['read_left'] + '/' + markers['read_right'])


def audit_check(row, call, credential):
    if not call.get('adapterRejection'):
        return replay.audit_check(row, call, credential)
    # Preparation/claim rejection counts a local adapter attempt, not an ASB request.
    return (row['status'] == 'failed' and row['routeAttemptCount'] == 1
            and row['attemptedProviderIds'] == ['dots'] and row['providerAccountId'] == 'dots'
            and row['realCredentialRef'] == credential and row['upstreamStatus'] == call['httpStatus']
            and row['requestedModel'] == row['resolvedModel'] == call['model']
            and row['endpointKind'] == call['endpointKind'] and row['stream'] is call['stream']
            and row['errorCode'] == call['expectedError'])


def stages(calls, expected):
    return [call['stage'] for call in calls] == expected


DEPTH = ([f'history_{i}' for i in range(5)] + ['history_tampered']
         + [f'history_{i}' for i in range(5, 10)] + ['history_stale', 'history_recovery'])
IDENTITIES = ['other_key_access', 'primary_key_head', 'foreign_key', 'foreign_model', 'primary_key_recovery']
BATCH = ['batch_two_calls', 'batch_partial', 'batch_duplicate', 'batch_reversed_recovery']
DELEGATION = [f'delegation{stage}_{stream}' for stream in (False, True)
              for stage in ('_invalid', '', '_history')]
