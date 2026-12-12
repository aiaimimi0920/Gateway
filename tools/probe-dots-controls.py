"""Strict structured-output, tool-choice and public usage-frame live probes."""
import importlib.util
import json
import pathlib
import secrets
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('depth', ROOT / 'tools/probe-dots-session-depth.py')
depth = importlib.util.module_from_spec(spec)
spec.loader.exec_module(depth)
replay, probe = depth.replay, depth.replay.probe


def schema():
    return {'type': 'object', 'properties': {
        'marker': {'type': 'string'},
        'rows': {'type': 'array', 'items': {'type': 'object', 'properties': {
            'label': {'type': 'string'}, 'count': {'type': 'integer'},
            'note': {'type': ['string', 'null']}},
            'required': ['label', 'count', 'note'], 'additionalProperties': False}}},
        'required': ['marker', 'rows'], 'additionalProperties': False}


def unique_object(pairs):
    value = {}
    for key, item in pairs:
        if key in value:
            raise ValueError('Duplicate JSON key')
        value[key] = item
    return value


def chat(base, token, body, calls, stage, expected=None, expected_error=None):
    started = time.monotonic()
    status, raw, complete, retry = probe.http(base, '/v1/chat/completions', token, body)
    text, usage, error, terminal = '', None, None, False
    try:
        if status == 200 and body['stream']:
            include = body.get('stream_options', {}).get('include_usage', False)
            probe.wire_checks.validate_chat(raw, body['model'], include)
            for value in probe.wire_checks.frames(raw)[:-1]:
                frame = json.loads(value)
                usage = frame.get('usage') or usage
                text += ''.join(c.get('delta', {}).get('content') or '' for c in frame['choices'])
            terminal = True
        else:
            frame = json.loads(raw)
            error, usage = frame.get('error'), frame.get('usage')
            choices = frame.get('choices') or []
            if choices:
                terminal = (len(choices) == 1 and choices[0]['finish_reason'] == 'stop'
                            and not choices[0]['message'].get('tool_calls')
                            and frame.get('model') == body['model'] and bool(frame.get('id')))
                text = choices[0]['message'].get('content') or ''
    except (ValueError, KeyError, TypeError):
        error = {'code': 'invalid_response'}
    code = error.get('code') if isinstance(error, dict) else None
    record = {'stage': stage, 'model': body['model'], 'stream': body['stream'],
              'endpointKind': 'chat_completions', 'httpStatus': status, 'transportComplete': complete,
              'terminal': terminal, 'seconds': round(time.monotonic() - started, 3), 'usage': usage,
              'errorCode': code if code in replay.ERROR_CODES else None,
              'retryAfterSeconds': retry, 'errorCategory': probe.diagnostic(error),
              'passed': status == 200 and complete and terminal and not error}
    if expected is not None:
        record['markerMatched'] = text.strip() == expected
        record['passed'] &= record['markerMatched']
    if expected_error is not None:
        record.update(expectedError=expected_error, adapterRejection=True,
                      passed=status == 400 and complete and code == expected_error)
    calls.append(record)
    return text, record


def structured(base, token, calls, model):
    expected = {'marker': secrets.token_hex(8), 'rows': [
        {'label': '甲', 'count': 7, 'note': None}, {'label': '乙', 'count': 0, 'note': '中文'}]}
    prompt = 'Return this exact JSON value using the requested schema: ' + json.dumps(expected, ensure_ascii=False)
    config = {'name': 'nested_probe', 'strict': True, 'schema': schema()}
    for responses in (False, True):
        if responses:
            value, record = replay.request(base, token, {
                'model': model, 'stream': True, 'input': [{'role': 'user', 'content': prompt}],
                'text': {'format': {'type': 'json_schema', **config}}}, calls, 'schema_responses')
            text = replay.text(value)
        else:
            text, record = chat(base, token, {
                'model': model, 'stream': False, 'messages': [{'role': 'user', 'content': prompt}],
                'response_format': {'type': 'json_schema', 'json_schema': config}}, calls, 'schema_chat')
        try:
            value = json.loads(text, object_pairs_hook=unique_object)
            record['schemaMatched'] = value == expected and all(type(r['count']) is int for r in value['rows'])
        except (ValueError, KeyError, TypeError):
            record['schemaMatched'] = False
        record['passed'] &= record['schemaMatched']
        if not record['passed']:
            return


def usage(base, token, calls, model):
    marker = 'DOTS_USAGE_' + secrets.token_hex(8)
    tool = depth.function('unused')
    tool.pop('type')
    body = {'model': model, 'stream': True,
            'tools': [{'type': 'function', 'function': tool}], 'tool_choice': 'none',
            'messages': [{'role': 'user', 'content': 'Do not call tools. Reply only: ' + marker}]}
    for include in (True, False, None):
        body.pop('stream_options', None)
        if include is not None:
            body['stream_options'] = {'include_usage': include}
        _, record = chat(base, token, body, calls, f'usage_{include}', expected=marker)
        record['requireAuditUsage'] = True
        if not record['passed']:
            return
    body['stream'] = False
    body['stream_options'] = {'include_usage': True}
    chat(base, token, body, calls, 'usage_nonstream_rejected', expected_error='dots_unsupported_request')


def audit_check(row, call, credential):
    if call.get('adapterRejection'):
        return depth.audit_check(row, call, credential)
    if not probe.audit_matches(row, call, credential):
        return False
    if call.get('requireAuditUsage') and not all(type(row.get(key)) is int
                                                for key in ('promptTokens', 'completionTokens', 'totalTokens')):
        return False
    usage = call.get('usage')
    return usage is None or all(type(usage.get(wire)) is int and row[key] == usage[wire]
                               for key, wire in [('promptTokens', 'prompt_tokens'),
                                                 ('completionTokens', 'completion_tokens'),
                                                 ('totalTokens', 'total_tokens')])
