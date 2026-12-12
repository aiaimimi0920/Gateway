"""Abort a real SSE connection at response.created, then prove local cleanup and recovery."""
import importlib.util
import json
import pathlib
import secrets
import socket
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('depth', ROOT / 'tools/probe-dots-session-depth.py')
depth = importlib.util.module_from_spec(spec)
spec.loader.exec_module(depth)
replay, probe = depth.replay, depth.replay.probe


def abort(base, token, model):
    timeout = probe.wire_checks.bounded_timeout(30)
    started = time.monotonic()
    connection = probe.wire_checks.connect(base, '/v1/responses', token, {
        'model': model, 'stream': True, 'input': [{'role': 'user', 'content': (
            'List the integers from 1 to 200 in ascending order, one per line. '
            'This is a cancellation test; nonce ' + secrets.token_hex(8))}]}, timeout)
    sock, response = connection.sock, None
    expired = threading.Event()

    def close_socket():
        expired.set()
        try:
            sock.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass

    timer = threading.Timer(max(0.001, timeout - (time.monotonic() - started)), close_socket)
    timer.daemon = True
    timer.start()
    try:
        response = connection.getresponse()
        if response.status != 200:
            raise RuntimeError('Cancellation request did not open an SSE stream')
        raw = b''
        while len(raw) < 65536 and not expired.is_set():
            chunk = response.read1(min(4096, 65536 - len(raw)))
            if not chunk:
                break
            raw += chunk
            normalized = raw.replace(b'\r\n', b'\n')
            if b'\n\n' not in normalized:
                continue
            block = normalized.split(b'\n\n', 1)[0].decode('utf-8')
            frames = probe.wire_checks.frames(block + '\n\n')
            if not frames:
                raw = normalized.split(b'\n\n', 1)[1]
                continue
            event = json.loads(frames[0])
            value = event.get('response') or {}
            if (event.get('type') != 'response.created' or event.get('sequence_number') != 0
                    or value.get('model') != model or not str(value.get('id', '')).startswith('resp_dots_')):
                raise ValueError('Unexpected cancellation lifecycle')
            if expired.is_set() or time.monotonic() - started >= timeout:
                raise TimeoutError('Cancellation first frame missed deadline')
            return value['id']
        raise TimeoutError('No complete response.created within cancellation bounds')
    finally:
        timer.cancel()
        close_socket()
        if response:
            response.close()
        connection.close()


def checks(base, token, calls, model, data):
    before = {row['id'] for row in probe.audit(data)}
    started = time.monotonic()
    response_id = abort(base, token, model)
    record = {'stage': 'cancel_created', 'model': model, 'stream': True, 'endpointKind': 'responses',
              'httpStatus': 200, 'passed': False, 'expectedCancellation': True,
              'seconds': round(time.monotonic() - started, 3)}
    calls.append(record)
    deadline = time.monotonic() + 10
    while True:
        rows = [row for row in probe.audit(data) if row['id'] not in before]
        if len(rows) == 1 and rows[0]['status'] in ('completed', 'failed', 'cancelled'):
            break
        if time.monotonic() >= deadline:
            return
        time.sleep(0.1)
    record['passed'] = (rows[0]['status'] == 'cancelled' and rows[0]['terminationReason']
                        in ('stream_consumer_closed', 'client_disconnected'))
    if not record['passed']:
        return
    _, record = replay.request(base, token, depth.race.followup(model, {'id': response_id}, False),
                               calls, 'cancelled_head_rejected', 'dots_continuation_missing')
    if record['passed']:
        marker = 'DOTS_RECOVERY_' + secrets.token_hex(8)
        value, record = replay.request(base, token, depth.race.remember(model, marker, True),
                                       calls, 'cancel_fresh_recovery')
        depth.exact(value, record, marker, {response_id})


def audit_check(row, call, credential):
    if not call.get('expectedCancellation'):
        return replay.audit_check(row, call, credential)
    return (row['status'] == 'cancelled' and row['terminationReason']
            in ('stream_consumer_closed', 'client_disconnected')
            and row['routeAttemptCount'] == 1 and row['attemptedProviderIds'] == ['dots']
            and row['providerAccountId'] == 'dots' and row['realCredentialRef'] == credential
            and row['requestedModel'] == row['resolvedModel'] == call['model']
            and row['stream'] is True and row['endpointKind'] == 'responses')
