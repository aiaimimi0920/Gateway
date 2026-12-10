"""Explicit live Dots probe against an isolated backend; never switch the daily instance."""
import argparse
from contextlib import closing
import datetime
import hashlib
from http.client import IncompleteRead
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


def http(base, path, token, body=None, timeout=90):
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(base + path, data=data, headers={
        'Authorization': 'Bearer ' + token, 'Content-Type': 'application/json'})
    try:
        response = urllib.request.urlopen(request, timeout=timeout)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        retry_after = response.headers.get('Retry-After') or ''
        retry_after = int(retry_after) if re.fullmatch(r'[0-9]{1,9}', retry_after) else None
        try:
            wire = response.read(2 * 1024 * 1024 + 1)
            if len(wire) > 2 * 1024 * 1024:
                raise RuntimeError('Response exceeded probe limit')
            return response.status, wire.decode(), True, retry_after
        except IncompleteRead as error:
            return response.status, error.partial.decode(errors='replace'), False, retry_after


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


def infer(base, token, stream, question=None, expected=None):
    started = time.monotonic()
    content = question if question is not None else (
        f'Reply with exactly DOTS_OK and nothing else. Test nonce: {secrets.token_hex(8)}')
    code, raw, complete, retry_after = http(base, '/v1/chat/completions', token, {
        'model': 'gpt-6-astra', 'stream': stream,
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
    return {'stream': stream, **({'question': question} if question is not None else {}),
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
            'id', 'providerAccountId', 'requestedModel', 'resolvedModel', 'stream', 'status',
            'upstreamStatus', 'promptTokens', 'completionTokens', 'totalTokens')},
            **{key: trace.get(key) for key in ('realCredentialRef', 'routeAttemptCount',
                                             'attemptedProviderIds', 'upstreamModelResolution')},
             'errorCategory': diagnostic(row.get('errorSummary'))})
    return result


def audit_matches(row, call, credential_id):
    return (
        row['status'] == 'completed' and row['upstreamStatus'] == 200
        and row['stream'] is call['stream'] and row['realCredentialRef'] == credential_id
        and row['requestedModel'] == row['resolvedModel'] == 'gpt-6-astra'
        and row['providerAccountId'] == 'dots' and row['routeAttemptCount'] == 1
        and row['attemptedProviderIds'] == ['dots']
    )


def probe(binary, credential, checks=2, question=None, expected=None):
    scratch = ROOT / '.tmp'
    scratch.mkdir(exist_ok=True)
    data = pathlib.Path(tempfile.mkdtemp(prefix='dots-live-private-', dir=scratch))
    process = None
    result = {'credentialId': credential['id'], 'calls': []}
    try:
        (data / 'local').mkdir()
        routes = {'providers': [{'id': 'dots', 'preset': 'dots', 'protocol_profile': 'dots',
            'base_url': 'https://codex-cloud-backend.chatgpt.com', 'auth_mode': 'dots_access_token',
            'explicit_credentials_only': True, 'supported_models': ['gpt-6-astra'],
            'credentials': [{**{k: credential[k] for k in ('id', 'api_key', 'headers') if k in credential},
                             'enabled': True, 'supported_models': ['gpt-6-astra']}]}], 'model_routes': []}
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
                except (urllib.error.URLError, TimeoutError):
                    if time.monotonic() >= deadline:
                        raise RuntimeError('Isolated readiness deadline exceeded') from None
                    time.sleep(0.2)
            key = json_request(base, '/v1/internal/gateway/access/keys', admin, {
                'ownerType': 'user', 'ownerId': 'local', 'resolvedProjectId': 'local',
                'resolvedTenantId': 'local', 'keyKind': 'normal', 'publicKeyPrefix': 'ng',
                'displayName': 'Isolated Dots live verification',
                'metadata': {'providerIds': ['dots'], 'models': ['gpt-6-astra'], 'scopes': ['chat.completions']}})
            try:
                for index in range(checks):
                    call = infer(base, key['token'], bool(index % 2))
                    result['calls'].append(call)
                    if call['httpStatus'] == 429 or call['errorCategory'] in {'rate_limit', 'usage_limit'}:
                        break
                else:
                    if question is not None and any(call['passed'] for call in result['calls']):
                        result['calls'].append(infer(base, key['token'], False, question, expected))
            finally:
                json_request(base, f"/v1/internal/gateway/access/keys/{key['id']}/revoke", admin,
                             {'reason': 'Isolated verification finished'})
                result['temporaryKeyRevoked'] = True
            json_request(base, '/v1/internal/gateway/runtime/drain', admin,
                         {'reason': 'dots_live_probe'}, expected=202)
            process.wait(timeout=20)
            result['exitCode'] = process.returncode
        result['audits'] = audit(data)
        same_count = len(result['audits']) == len(result['calls'])
        for index, call in enumerate(result['calls']):
            call['auditPassed'] = same_count and audit_matches(
                result['audits'][index], call, credential['id'])
        result['auditPassed'] = all(call['auditPassed'] for call in result['calls'])
    finally:
        if process and process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=10)
        # Only this newly created private directory may be removed, and only inside this checkout.
        assert data.resolve().is_relative_to(ROOT.resolve()) and data.resolve() != ROOT.resolve()
        assert not any(p.is_symlink() or p.is_junction() for p in [data, *data.rglob('*')])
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
