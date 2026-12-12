"""Explicit live Dots probe against an isolated backend; never switch the daily instance."""
import argparse
from contextlib import closing
import datetime
import hashlib
import importlib.util
import json
import os
import pathlib
import re
import secrets
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import time
import urllib.error
import urllib.request

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[1]
_wire_spec = importlib.util.spec_from_file_location('dots_wire', ROOT / 'tools/probe-dots-wire.py')
wire_checks = importlib.util.module_from_spec(_wire_spec)
_wire_spec.loader.exec_module(wire_checks)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def http(base, path, token, body=None, timeout=90):
    return wire_checks.http(base, path, token, body, timeout)


def json_request(base, path, token, body=None, expected=200):
    code, raw, complete, _ = http(base, path, token, body, timeout=15)
    if code != expected or not complete:
        raise RuntimeError(f'Probe management call {path} failed: HTTP {code}')
    return json.loads(raw) if raw else {}


def diagnostic(value):
    if isinstance(value, dict):
        value = ' '.join(str(value.get(key) or '') for key in ('code', 'type', 'message'))
    value = re.sub(r'[^a-z0-9]', '', str(value or '').lower())
    for name, words in (
        ('usage_limit', ('usagelimit', 'quotaexhausted', 'insufficientquota', 'creditsexhausted')),
        ('rate_limit', ('ratelimit', 'toomanyrequests', 'resourceexhausted')),
        ('dots_timeout', ('dotstimeout',)),
        ('dots_stream_incomplete', ('dotsstreamincomplete',)),
        ('dots_item_unsupported', ('dotsitemunsupported',)),
    ):
        if any(word in value for word in words):
            return name
    return None


def infer(base, token, stream, question=None, expected=None, model='gpt-6-astra'):
    started = time.monotonic()
    content = question if question is not None else (
        f'Reply with exactly DOTS_OK and nothing else. Test nonce: {secrets.token_hex(8)}')
    code, raw, complete, retry_after = http(base, '/v1/chat/completions', token, {
        'model': model, 'stream': stream,
        'messages': [{'role': 'user', 'content': content}],
        **({'stream_options': {'include_usage': True}} if stream else {}),
    })
    text, terminal, usage, error = '', False, None, None
    if code == 200 and stream:
        stopped = done = False
        for line in raw.splitlines():
            if not line.startswith('data:'):
                continue
            data = line[5:].strip()
            if data == '[DONE]':
                done = True
                continue
            try:
                frame = json.loads(data)
            except json.JSONDecodeError:
                if not complete:
                    break
                raise
            error = frame.get('error', error)
            usage = frame.get('usage') or usage
            for choice in frame.get('choices', []):
                text += choice.get('delta', {}).get('content') or ''
                stopped |= choice.get('finish_reason') == 'stop'
        terminal = stopped and done
        if complete and not error:
            try:
                wire_checks.validate_chat(raw, model)
            except (ValueError, KeyError, TypeError):
                error = {'code': 'invalid_response'}
    else:
        try:
            frame = json.loads(raw)
        except json.JSONDecodeError:
            frame = {'error': 'Non-JSON inference response'}
        error = frame.get('error')
        usage = frame.get('usage')
        choices = frame.get('choices', [])
        if choices:
            text = choices[0].get('message', {}).get('content') or ''
            terminal = choices[0].get('finish_reason') == 'stop'
    matches = expected in text if expected is not None else text.strip() == 'DOTS_OK'
    return {'stream': stream, 'model': model, **({'question': question} if question is not None else {}),
            'httpStatus': code, 'seconds': round(time.monotonic() - started, 3),
            'text': text[:256], 'terminal': terminal, 'transportComplete': complete,
            'usage': usage, 'errorCode': error.get('code') if isinstance(error, dict) else None,
            'retryAfterSeconds': retry_after, 'errorCategory': diagnostic(error),
            'passed': code == 200 and complete and terminal and not error and matches}


def audit(data):
    uri = (data / 'local/state/runtime.sqlite3').as_uri() + '?mode=ro'
    # A connection context manages transactions, but does not release Windows file handles.
    with closing(sqlite3.connect(uri, uri=True)) as db:
        rows = db.execute('SELECT payload FROM request_audits ORDER BY created').fetchall()
    result = []
    for (payload,) in rows:
        row = json.loads(payload)
        trace = row.get('routeTrace') or {}
        result.append({**{key: row.get(key) for key in (
            'id', 'endpointKind', 'providerAccountId', 'requestedModel', 'resolvedModel', 'stream', 'status',
            'upstreamStatus', 'promptTokens', 'completionTokens', 'totalTokens')},
            **{key: trace.get(key) for key in ('realCredentialRef', 'routeAttemptCount',
                                             'attemptedProviderIds', 'upstreamModelResolution')},
             'errorCode': (trace.get('errorCode') if trace.get('errorCode') in {
                 'dots_continuation_missing', 'dots_unsupported_request',
                 'dots_continuation_route_unavailable', 'dots_tool_results_mismatch',
                 'dots_tool_image_history_unbound', 'dots_turn_limit',
                 'dots_history_mismatch'} else None),
             'terminationReason': (trace.get('terminationReason') if trace.get('terminationReason') in {
                 'stream_consumer_closed', 'client_disconnected', 'upstream_error'} else None),
             'errorCategory': diagnostic(row.get('errorSummary'))})
    return result


def audit_matches(row, call, credential_id):
    return (
        row['status'] == 'completed' and row['upstreamStatus'] == 200
        and row['endpointKind'] == call.get('endpointKind', 'chat_completions')
        and row['stream'] is call['stream'] and row['realCredentialRef'] == credential_id
        and row['requestedModel'] == row['resolvedModel'] == call.get('model', 'gpt-6-astra')
        and row['providerAccountId'] == 'dots' and row['routeAttemptCount'] == 1
        and row['attemptedProviderIds'] == ['dots']
    )


def correlate_audits(calls, rows, credential_id, audit_check=None):
    """Strict one-to-one multiset proof, not chronology or request-ID correlation.

    HTTP request IDs and pipeline audit IDs are independent. Concurrent completion
    order is therefore not a safe join key. No audit may be reused or left unmatched.
    """
    check = audit_check or audit_matches
    edges = [[index for index, row in enumerate(rows) if check(row, call, credential_id)]
             for call in calls]
    matches = {}

    def assign(call_index, visited):
        for row_index in edges[call_index]:
            if row_index in visited:
                continue
            visited.add(row_index)
            if row_index not in matches or assign(matches[row_index], visited):
                matches[row_index] = call_index
                return True
        return False

    passed = (bool(calls) and len(calls) == len(rows)
              and all(assign(index, set()) for index in range(len(calls))))
    for call in calls:
        call['auditPassed'] = passed
    return passed


def probe(binary, credential, checks=2, question=None, expected=None, *,
          run_checks=None, scopes=None, audit_check=None, model='gpt-6-astra'):
    scratch = ROOT / '.tmp'
    scratch.mkdir(exist_ok=True)
    if scratch.is_symlink() or scratch.is_junction() or scratch.resolve().parent != ROOT.resolve():
        raise RuntimeError('Probe scratch must be a real directory inside this checkout')
    data = pathlib.Path(tempfile.mkdtemp(prefix='dots-live-private-', dir=scratch))
    process = None
    result = {'credentialId': credential['id'], 'model': model, 'calls': []}
    try:
        (data / 'local').mkdir()
        routes = {'providers': [{'id': 'dots', 'preset': 'dots', 'protocol_profile': 'dots',
            'base_url': 'https://codex-cloud-backend.chatgpt.com', 'auth_mode': 'dots_access_token',
            'explicit_credentials_only': True, 'supported_models': [model],
            'credentials': [{**{k: credential[k] for k in ('id', 'api_key', 'headers') if k in credential},
                             'enabled': True, 'supported_models': [model]}]}], 'model_routes': []}
        (data / 'local/routes.yaml').write_text(yaml.safe_dump(routes), encoding='utf-8')
        with socket.socket() as listener:
            listener.bind(('127.0.0.1', 0))
            port = listener.getsockname()[1]
        base = f'http://127.0.0.1:{port}'
        admin = secrets.token_urlsafe(32)
        env = {k: v for k, v in os.environ.items() if not k.upper().startswith(('GATEWAY_', 'AI_GATEWAY_'))
               and k.upper() not in ('DATABASE_URL', 'REDIS_URL', 'API_KEY_SECRET')}
        env.update(PORT=str(port), GATEWAY_DATA_DIR=str(data), GATEWAY_STORAGE_MODE='local',
                   GATEWAY_RUNTIME_ROLE='standalone', GATEWAY_BIND_HOST='127.0.0.1',
                   GATEWAY_MANAGEMENT_TOKEN=admin, RUST_LOG='error')
        with (data / 'process.log').open('wb') as log:
            process = subprocess.Popen([str(binary)], cwd=data, env=env, stdout=log, stderr=log,
                                       creationflags=subprocess.CREATE_NO_WINDOW)
            deadline = time.monotonic() + 30
            while True:
                if process.poll() is not None:
                    raise RuntimeError('Isolated backend exited before readiness')
                try:
                    ready = json_request(base, '/readyz', admin)
                    if ready.get('storage_backend') != 'sqlite':
                        raise RuntimeError('Unexpected storage backend')
                    break
                except (urllib.error.URLError, TimeoutError, ConnectionError):
                    if time.monotonic() >= deadline:
                        raise RuntimeError('Isolated readiness deadline exceeded') from None
                    time.sleep(0.2)
            key = json_request(base, '/v1/internal/gateway/access/keys', admin, {
                'ownerType': 'user', 'ownerId': 'local', 'resolvedProjectId': 'local',
                'resolvedTenantId': 'local', 'keyKind': 'normal', 'publicKeyPrefix': 'ng',
                'displayName': 'Isolated Dots live verification',
                'metadata': {'providerIds': ['dots'], 'models': [model],
                             'scopes': scopes or ['chat.completions']}})
            try:
                if run_checks is not None:
                    run_checks(base, key['token'], result['calls'])
                else:
                    for index in range(checks):
                        call = infer(base, key['token'], bool(index % 2), model=model)
                        result['calls'].append(call)
                        if call['httpStatus'] == 429 or call['errorCategory'] in {'rate_limit', 'usage_limit'}:
                            break
                    else:
                        if question is not None and any(call['passed'] for call in result['calls']):
                            result['calls'].append(infer(base, key['token'], False, question, expected, model))
            finally:
                json_request(base, f"/v1/internal/gateway/access/keys/{key['id']}/revoke", admin,
                             {'reason': 'Isolated verification finished'})
                result['temporaryKeyRevoked'] = True
            json_request(base, '/v1/internal/gateway/runtime/drain', admin,
                         {'reason': 'dots_live_probe'}, expected=202)
            process.wait(timeout=20)
            result['exitCode'] = process.returncode
        result['audits'] = audit(data)
        result['auditMatchBasis'] = 'strict_one_to_one_multiset'
        result['auditPassed'] = correlate_audits(
            result['calls'], result['audits'], credential['id'], audit_check)
    finally:
        if process and process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=10)
        # Only this newly created private directory may be removed, and only inside this checkout.
        if (data.resolve().parent != scratch.resolve()
                or not data.name.startswith('dots-live-private-')
                or any(p.is_symlink() or p.is_junction() for p in [data, *data.rglob('*')])):
            raise RuntimeError('Unsafe private probe cleanup target; retained for inspection')
        shutil.rmtree(data)
        result['privateDataRemoved'] = True
    return result


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument('--binary', required=True, type=pathlib.Path)
    args.add_argument('--routes', required=True, type=pathlib.Path)
    args.add_argument('--evidence', required=True, type=pathlib.Path)
    args.add_argument('--credential-id', help='Only probe this configured credential ID')
    args.add_argument('--checks', type=int, choices=(2, 3, 4), default=2)
    args.add_argument('--question', help='Optional real question after successful connectivity checks')
    args.add_argument('--expect-text', help='Required substring of the answer to --question')
    args = args.parse_args()
    if bool(args.question) != bool(args.expect_text):
        args.error('--question and --expect-text must be supplied together and nonempty')
    binary = args.binary.resolve(strict=True)
    document = yaml.safe_load(args.routes.read_text(encoding='utf-8-sig'))
    credentials = [
        c for c in next(p for p in document['providers'] if p['id'] == 'dots')['credentials']
        if c.get('enabled', True) and (args.credential_id is None or c['id'] == args.credential_id)
    ]
    if not credentials or (args.credential_id is not None and len(credentials) != 1):
        args.error('No unique enabled Dots credential matched the probe selection')
    evidence = {'startedAt': datetime.datetime.now(datetime.timezone.utc).isoformat(),
                'binary': str(binary), 'binarySha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
                'results': [], 'dailyInstanceModified': False}
    args.evidence.parent.mkdir(parents=True, exist_ok=True)
    try:
        for credential in credentials:
            result = probe(binary, credential, args.checks, args.question, args.expect_text)
            evidence['results'].append(result)
            print(json.dumps(result, ensure_ascii=False), flush=True)
    finally:
        args.evidence.write_text(json.dumps(evidence, ensure_ascii=False, indent=2), encoding='utf-8')
    if not evidence['results'] or not all(
        r['auditPassed'] and r['exitCode'] == 0 and r['temporaryKeyRevoked'] and r['privateDataRemoved']
        and len(r['calls']) == args.checks + bool(args.question) and all(c['passed'] for c in r['calls'])
        for r in evidence['results']
    ):
        raise SystemExit('Live verification failed; see sanitized evidence')


if __name__ == '__main__':
    main()
