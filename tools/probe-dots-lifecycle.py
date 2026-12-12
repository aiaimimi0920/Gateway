"""Opt-in terminal-close and empty failed-tool probes; no retries or raw-body evidence."""
import copy
import importlib.util
import json
import pathlib
import re
import secrets
import socket
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('chain', ROOT / 'tools/probe-dots-tool-chain.py')
chain = importlib.util.module_from_spec(spec)
spec.loader.exec_module(chain)
replay, probe = chain.replay, chain.replay.probe
EMPTY_OUTPUTS = [('missing', None), ('string', ''), ('array', []),
                 ('text', [{'type': 'input_text', 'text': ''}])]
STAGES = [f'done_{include}' for include in (True, False, None)] + [
    f'empty_{kind}_{step}' for kind, _ in EMPTY_OUTPUTS for step in ('first', 'retry', 'success')]


def read_terminal(response):
    """Stop at a committed DONE, never poll EOF; retain bounded bytes in memory only."""
    raw = bytearray()
    while len(raw) < 2 * 1024 * 1024:
        chunk = response.read1(min(4096, 2 * 1024 * 1024 - len(raw)))
        if not chunk:
            raise ValueError('EOF before terminal frame')
        raw.extend(chunk)
        if re.search(rb'(?:^|\n)data: ?\[DONE\]\r?\n\r?\n', raw):
            return bytes(raw).decode('utf-8')
    raise ValueError('Terminal frame exceeded response bounds')


def close_after_done(base, token, body):
    timeout = probe.wire_checks.bounded_timeout(90)
    started = time.monotonic()
    connection = probe.wire_checks.connect(base, '/v1/chat/completions', token, body, timeout)
    sock, response = connection.sock, None
    expired = threading.Event()

    def interrupt():
        expired.set()
        try:
            sock.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass

    timer = threading.Timer(max(0.001, timeout - (time.monotonic() - started)), interrupt)
    timer.daemon = True
    timer.start()
    try:
        response = connection.getresponse()
        if response.status != 200:
            raise ValueError('Expected successful Chat stream')
        raw = read_terminal(response)
        if expired.is_set() or time.monotonic() - started >= timeout:
            raise TimeoutError('Terminal frame missed deadline')
        return raw
    finally:
        timer.cancel()
        interrupt()
        if response:
            response.close()
        connection.close()


def terminal_checks(base, token, calls, model):
    for include in (True, False, None):
        marker = 'DOTS_TERMINAL_' + secrets.token_hex(8)
        body = {'model': model, 'stream': True, 'messages': [
            {'role': 'user', 'content': 'Reply with only this exact marker: ' + marker}]}
        if include is not None:
            body['stream_options'] = {'include_usage': include}
        record = {'stage': f'done_{include}', 'model': model, 'stream': True,
                  'endpointKind': 'chat_completions', 'passed': False, 'httpStatus': None,
                  'clientClosedAfterTerminal': False, 'eofPolled': False}
        calls.append(record)
        raw = close_after_done(base, token, body)
        record.update(httpStatus=200, clientClosedAfterTerminal=True)
        probe.wire_checks.validate_chat(raw, model, include is True)
        frames = [json.loads(value) for value in probe.wire_checks.frames(raw)[:-1]]
        text = ''.join(choice.get('delta', {}).get('content') or ''
                       for frame in frames for choice in frame['choices'])
        usage = next((frame['usage'] for frame in frames if frame.get('usage')), None)
        record['usage'] = None if usage is None else {
            key: usage.get(key) for key in ('prompt_tokens', 'completion_tokens', 'total_tokens')
            if type(usage.get(key)) is int}
        record['terminal'] = True
        record['passed'] = record['markerMatched'] = text.strip() == marker
        if not record['passed']:
            return


def empty_checks(base, token, calls, model):
    for index, (kind, output) in enumerate(EMPTY_OUTPUTS):
        body = chain.initial_body(model, False)
        body['stream'] = index % 2 == 0
        instructions = copy.deepcopy(body['input'][:-1])
        first, record = replay.request(base, token, body, calls, f'empty_{kind}_first')
        call = chain.tool_call(first, False, False, record)
        if call is None:
            return
        original_id = call['call_id']
        result = {'type': 'function_call_output', 'call_id': original_id, 'is_error': True}
        if kind != 'missing':
            result['output'] = copy.deepcopy(output)
        body['previous_response_id'] = first['id']
        body['input'] = instructions + [result]
        body['stream'] = not body['stream']
        second, record = replay.request(base, token, body, calls, f'empty_{kind}_retry')
        call = chain.tool_call(second, False, True, record)
        if call is None:
            return
        record['passed'] &= call['call_id'] != original_id
        if not record['passed']:
            return
        marker = 'DOTS_EMPTY_' + secrets.token_hex(8)
        body['previous_response_id'] = second['id']
        body['input'] = instructions + [
            {'type': 'function_call_output', 'call_id': call['call_id'], 'output': marker}]
        body['stream'] = not body['stream']
        final, record = replay.request(base, token, body, calls, f'empty_{kind}_success')
        record['markerMatched'] = replay.text(final).strip() == marker
        record['noExtraTools'] = not any(item.get('type') in ('function_call', 'custom_tool_call')
                                         for item in final.get('output', []))
        record['passed'] &= record['markerMatched'] and record['noExtraTools']
        if not record['passed']:
            return


def checks(base, token, calls, model):
    terminal_checks(base, token, calls, model)
    if len(calls) == 3 and all(call['passed'] for call in calls):
        empty_checks(base, token, calls, model)


def audit_check(row, call, credential):
    if not probe.audit_matches(row, call, credential):
        return False
    usage = call.get('usage')
    # Missing upstream usage remains unknown; known public counters must match exactly.
    return usage is None or all(type(usage.get(wire)) is int and row[key] == usage[wire]
                               for key, wire in [('promptTokens', 'prompt_tokens'),
                                                 ('completionTokens', 'completion_tokens'),
                                                 ('totalTokens', 'total_tokens')])
