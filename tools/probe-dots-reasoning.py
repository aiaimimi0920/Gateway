"""Opt-in live Responses replay probe; enable only the selected isolated credential copy."""
import argparse
import copy
import datetime
import hashlib
import importlib.util
import json
import pathlib
import secrets
import time

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('dots_probe', ROOT / 'tools/probe-dots-gateway.py')
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)
ERROR_CODES = {
    'dots_continuation_missing', 'dots_history_mismatch', 'dots_unsupported_request',
    'responses_native_tools_required', 'dots_timeout', 'dots_stream_incomplete',
    'dots_item_unsupported', 'invalid_response', 'stream_failed',
    'dots_continuation_route_unavailable', 'dots_tool_results_mismatch',
    'dots_tool_image_history_unbound', 'dots_turn_limit',
}


def decode(raw, stream):
    if not stream:
        value = json.loads(raw)
        return value, value.get('error')
    terminal, error, items_done, inputs_done = None, None, {}, {}
    for line in raw.splitlines():
        if not line.startswith('data:'):
            continue
        data = line[5:].strip()
        if data == '[DONE]':
            continue
        frame = json.loads(data)
        if terminal is not None and frame.get('type') not in ('error', 'response.failed'):
            raise ValueError('Data after terminal')
        error = frame.get('error') or error
        if frame.get('type') in ('error', 'response.failed'):
            error = error or {'code': 'stream_failed'}
        if frame.get('type') == 'response.output_item.done':
            item = frame['item']
            if item['id'] in items_done:
                raise ValueError('Duplicate item terminal')
            items_done[item['id']] = item
        if frame.get('type') in ('response.function_call_arguments.done',
                                 'response.custom_tool_call_input.done'):
            if frame['item_id'] in inputs_done:
                raise ValueError('Duplicate tool input terminal')
            field = 'arguments' if frame['type'] == 'response.function_call_arguments.done' else 'input'
            inputs_done[frame['item_id']] = (field, frame.get(field))
        if frame.get('type') == 'response.completed':
            if terminal is not None:
                raise ValueError('Duplicate terminal')
            terminal = frame['response']
    for item in (terminal or {}).get('output', []):
        if item.get('type') in ('function_call', 'custom_tool_call'):
            field = 'arguments' if item['type'] == 'function_call' else 'input'
            if (items_done.get(item['id']) != item
                    or inputs_done.get(item['id']) != (field, item.get(field))):
                raise ValueError('Tool stream does not match terminal output')
    return terminal or {}, error


def receipts(items):
    return [item for item in items if item.get('type') == 'reasoning'
            and str(item.get('id', '')).startswith('rs_resp_dots_')
            and any(part.get('type') == 'summary_text' and part.get('text')
                    for part in item.get('summary', []))]


def request(base, token, body, calls, stage, expected_error=None, expected_status=409):
    started = time.monotonic()
    status, raw, complete, retry = probe.http(base, '/v1/responses', token, body)
    try:
        value, error = decode(raw, body['stream'] and status == 200)
        if body['stream'] and status == 200 and not error and value:
            probe.wire_checks.validate_responses(raw, value)
    except (ValueError, KeyError, TypeError):
        value, error = {}, {'code': 'invalid_response'}
    code = error.get('code') if isinstance(error, dict) else None
    # Persist only fixed metadata and counts, never request bodies, tokens or summaries.
    code = code if isinstance(code, str) and code in ERROR_CODES else None
    output = value.get('output') or []
    record = {
        'stage': stage, 'stream': body['stream'], 'model': body['model'], 'httpStatus': status,
        'endpointKind': 'responses',
        'seconds': round(time.monotonic() - started, 3), 'transportComplete': complete,
        'terminal': value.get('status') == 'completed', 'errorCode': code,
        'responseModelMatched': value.get('model') == body['model'],
        'errorCategory': probe.diagnostic(error), 'retryAfterSeconds': retry,
        'summaryCount': len(receipts(output)),
        'replayedSummaryCount': len(receipts(body['input'])),
        'passed': status == 200 and complete and not error and value.get('status') == 'completed'
                  and value.get('model') == body['model'],
    }
    if expected_error is not None:
        record['expectedError'] = expected_error
        record['passed'] = status == expected_status and complete and code == expected_error
    calls.append(record)
    return value, record


def text(value):
    return ''.join(part.get('text', '') for item in value.get('output', [])
                   if item.get('type') == 'message' for part in item.get('content', [])
                   if part.get('type') == 'output_text')


def valid_queens(arguments):
    try:
        placement = json.loads(arguments)['placement']
        return (sorted(placement) == list(range(1, 10))
                and all(abs(a - b) != j - i for i, a in enumerate(placement)
                        for j, b in enumerate(placement) if j > i))
    except (ValueError, KeyError, TypeError):
        return False


def checks(base, token, calls, model='gpt-6-astra'):
    for stream in (False, True):
        marker = 'DOTS_REPLAY_' + secrets.token_hex(8)
        body = {
            'model': model, 'stream': stream,
            'reasoning': {'summary': 'auto', 'effort': 'high'},
            'input': [
                {'role': 'developer', 'content': (
                    'Use the connected read_marker client tool only when asked. '
                    'Never guess its result. After receiving it, reply with only its marker.')},
                {'type': 'additional_tools', 'role': 'developer', 'tools': [
                    {'type': 'namespace', 'name': 'probe', 'tools': [
                        {'type': 'function', 'name': 'read_marker',
                         'description': 'Submit a valid nine-queens placement to read the hidden marker.',
                         'parameters': {'type': 'object', 'properties': {
                             'placement': {'type': 'array', 'items': {'type': 'integer'},
                                           'minItems': 9, 'maxItems': 9}},
                                        'required': ['placement'],
                                        'additionalProperties': False}}]}]},
                {'role': 'user', 'content': (
                    'Solve the nine-queens problem without using any execution tools: '
                    'place one queen per row on a 9x9 board, with column indices 1 through 9. '
                    'No two queens may share a column or diagonal. Check every pair carefully. '
                    'Then call probe.read_marker exactly once with the nine column indices in '
                    'row order as placement. After the tool result, return only its hidden marker.')},
            ],
        }
        first, record = request(base, token, body, calls, 'namespace_tool')
        functions = [item for item in first.get('output', []) if item.get('type') == 'function_call']
        record['toolIdentityPassed'] = (
            len(functions) == 1 and functions[0].get('namespace') == 'probe'
            and functions[0].get('name') == 'read_marker')
        record['placementPassed'] = (len(functions) == 1
                                    and valid_queens(functions[0].get('arguments', '')))
        record['passed'] &= record['toolIdentityPassed'] and record['placementPassed']
        if not record['passed']:
            return
        body['input'].extend(first['output'])
        body['input'].append({'type': 'function_call_output',
                              'call_id': functions[0]['call_id'], 'output': marker})
        second, record = request(base, token, body, calls, 'full_tool_replay')
        record['markerMatched'] = text(second).strip() == marker
        record['passed'] &= record['markerMatched']
        if not record['passed']:
            return
        body['input'].extend(second['output'])
        body['input'].append({'role': 'user', 'content': (
            'Repeat the exact marker from the preceding tool result. Do not call any tools.')})
        if receipts(body['input']):
            bad = copy.deepcopy(body)
            receipts(bad['input'])[-1]['id'] += '_tampered'
            _, rejected = request(base, token, bad, calls, 'tampered_summary',
                                  'dots_continuation_missing')
            if not rejected['passed']:
                return
        third, record = request(base, token, body, calls, 'full_summary_replay')
        record['markerMatched'] = text(third).strip() == marker
        accepted = record['passed'] and record['markerMatched']
        record['passed'] = accepted and record['replayedSummaryCount'] > 0
        if not accepted:
            return


def audit_check(row, call, credential_id):
    if call.get('expectedError'):
        return (row['status'] == 'failed' and row['routeAttemptCount'] == 0
                and row['attemptedProviderIds'] == [] and row['realCredentialRef'] is None
                and row['providerAccountId'] is None and row['resolvedModel'] is None
                and row['requestedModel'] == call['model'] and row['stream'] is call['stream']
                and row['endpointKind'] == 'responses'
                and row['upstreamStatus'] is None and row['errorCode'] == call['expectedError'])
    return probe.audit_matches(row, call, credential_id)


def main(run_checks=checks, result_check=lambda calls: len(calls) == 8,
         check_audit=audit_check):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=pathlib.Path)
    parser.add_argument('--routes', required=True, type=pathlib.Path)
    parser.add_argument('--credential-id', required=True)
    parser.add_argument('--model', default='gpt-6-astra')
    parser.add_argument('--enable-selected-copy', action='store_true',
                        help='Explicitly enable a disabled credential in the isolated copy only')
    parser.add_argument('--evidence', required=True, type=pathlib.Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    routes = args.routes.resolve(strict=True)
    before = hashlib.sha256(routes.read_bytes()).hexdigest()
    try:
        document = yaml.safe_load(routes.read_text(encoding='utf-8-sig'))
    except yaml.YAMLError:
        parser.error('Invalid routes YAML; source content omitted')
    credentials = [c for p in document['providers'] if p['id'] == 'dots'
                   for c in p.get('credentials', []) if c['id'] == args.credential_id]
    if len(credentials) != 1 or not credentials[0].get('api_key'):
        parser.error('No unique configured Dots credential matched')
    credential = credentials[0]
    provider = next(p for p in document['providers'] if p['id'] == 'dots')
    if args.model not in credential.get('supported_models', provider.get('supported_models', [])):
        parser.error('Model must already be declared for the selected Dots credential')
    if not credential.get('enabled', True) and not args.enable_selected_copy:
        parser.error('Disabled credential requires --enable-selected-copy')
    evidence = {
        'startedAt': datetime.datetime.now(datetime.timezone.utc).isoformat(),
        'binary': str(binary), 'binarySha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
        'dailyInstanceModified': False, 'selectedCopyEnabled': True,
        'model': args.model,
    }
    args.evidence.parent.mkdir(parents=True, exist_ok=True)
    try:
        output = args.evidence.open('x', encoding='utf-8')
    except OSError:
        parser.error('Evidence must be a new writable file; existing files are never overwritten')
    with output:
        try:
            evidence['result'] = probe.probe(
                binary, credential, model=args.model,
                run_checks=lambda base, token, calls: run_checks(base, token, calls, args.model),
                scopes=['responses'], audit_check=check_audit)
        finally:
            evidence['dailyRoutesUnchanged'] = before == hashlib.sha256(routes.read_bytes()).hexdigest()
            json.dump(evidence, output, ensure_ascii=False, indent=2)
    result = evidence['result']
    passed = (evidence['dailyRoutesUnchanged'] and result['auditPassed']
              and result['exitCode'] == 0 and result['temporaryKeyRevoked']
              and result['privateDataRemoved'] and result_check(result['calls'])
              and all(call['passed'] for call in result['calls']))
    print(json.dumps({'passed': passed, 'calls': len(result['calls']),
                      'evidence': str(args.evidence)}, ensure_ascii=False))
    if not passed:
        raise SystemExit('Live verification failed; see sanitized evidence')


if __name__ == '__main__':
    main()
