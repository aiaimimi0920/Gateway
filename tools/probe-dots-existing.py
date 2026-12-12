"""Opt-in bounded scenarios on an already isolated Dots runtime; keep it running."""
import argparse
import datetime
import hashlib
import importlib.util
import json
import pathlib
import subprocess
import time

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[1]


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools' / (name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


race = load('probe-dots-session-race')
replay, probe = race.replay, race.replay.probe


def invalid_checks(base, token, calls, model):
    cases = [
        [{'type': 'reasoning', 'id': 'rs_resp_dots_fixture_0',
          'status': 'incomplete', 'summary': []}],
        [{'type': 'reasoning', 'id': 'rs_resp_dots_fixture_0',
          'summary': [{'type': 'output_text', 'text': 'invalid summary'}]}],
        [{'type': 'reasoning', 'id': 'rs_resp_dots_fixture_0', 'status': 'incomplete', 'summary': []},
         {'type': 'reasoning', 'id': 'rs_resp_dots_valid_0', 'summary': []}],
    ]
    for index, receipts in enumerate(cases):
        for stream in (False, True):
            body = {'model': model, 'stream': stream,
                    'input': receipts + [{'role': 'user', 'content': 'Do not send this upstream.'}]}
            status, raw, complete, _ = probe.http(base, '/v1/responses', token, body)
            code = json.loads(raw).get('error', {}).get('code')
            calls.append({
                'stage': f'invalid_{index}_{stream}', 'model': model, 'stream': stream,
                'endpointKind': 'responses', 'httpStatus': status, 'transportComplete': complete,
                'expectedError': 'dots_unsupported_request',
                'errorCode': code if code in replay.ERROR_CODES else None,
                'passed': status == 400 and complete and code == 'dots_unsupported_request',
            })
            if not calls[-1]['passed']:
                return


def usage_check(row, call, credential):
    usage = call.get('usage') or {}
    return probe.audit_matches(row, call, credential) and all(
        isinstance(usage.get(wire), int) and row[key] == usage[wire]
        for key, wire in [('promptTokens', 'prompt_tokens'),
                          ('completionTokens', 'completion_tokens'), ('totalTokens', 'total_tokens')])


def validate(control):
    data = pathlib.Path(control['data']).resolve(strict=True)
    if data.parent != ROOT / '.tmp' or data.name != 'dots-independent-20261211-01':
        raise RuntimeError('Only the explicitly isolated review data directory is allowed')
    if type(control['port']) is not int or control['port'] != 49953 or control['base'] != 'http://127.0.0.1:49953':
        raise RuntimeError('Daily runtime and non-loopback origins are forbidden')
    routes = yaml.safe_load((data / 'local/routes.yaml').read_text(encoding='utf-8-sig'))
    providers = routes['providers']
    if len(providers) != 1 or providers[0]['id'] != 'dots':
        raise RuntimeError('Isolation requires exactly one Dots provider')
    enabled = [c['id'] for c in providers[0]['credentials'] if c.get('enabled', True)]
    if enabled != [control['credentialId']]:
        raise RuntimeError('Only the explicitly selected credential copy may be enabled')
    ready = probe.json_request(control['base'], '/readyz', control['admin'])
    if ready.get('storage_backend') != 'sqlite':
        raise RuntimeError('Expected isolated SQLite runtime')
    source = pathlib.Path(control['source'])
    before = hashlib.sha256(source.read_bytes()).hexdigest()
    if before != control['sourceSha256']:
        raise RuntimeError('Daily routes changed since isolation; inspect before continuing')
    return data, source, before


def runtime_identity(control):
    """Verify the fixed listener belongs to the independently launched executable."""
    pid = control.get('pid')
    if type(pid) is not int or pid <= 0 or pid in (4692, 24092):
        raise RuntimeError('Invalid isolated process identity')
    command = (
        "$ErrorActionPreference='Stop'; "
        "$c=@(Get-NetTCPConnection -LocalPort 49953 -State Listen); "
        "if($c.Count -ne 1 -or $c[0].LocalAddress -ne '127.0.0.1'){throw 'Listener mismatch'}; "
        "$p=Get-Process -Id $c[0].OwningProcess; "
        "@{pid=$p.Id;binary=$p.Path}|ConvertTo-Json -Compress")
    # A cold Windows TCP provider can take over 10s. Leave room in the 60s
    # cleanup reserve for two 15s key revocations; never bypass identity on timeout.
    result = subprocess.run(
        ['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', command],
        capture_output=True, timeout=25, check=True, creationflags=subprocess.CREATE_NO_WINDOW)
    observed = json.loads(result.stdout)
    if observed['pid'] != pid or pathlib.Path(observed['binary']).resolve() != pathlib.Path(control['binary']).resolve():
        raise RuntimeError('Isolated listener process or binary changed')


def run(control, scenario, model, *, run_checks=None, result_check=None, audit_check=None):
    data, source, before = validate(control)
    old_ids = {row['id'] for row in probe.audit(data)}
    calls = []
    result = {
        'startedAt': datetime.datetime.now(datetime.timezone.utc).isoformat(),
        'scenario': scenario, 'model': model, 'baseUrl': control['base'],
        'binary': control['binary'],
        'binarySha256': hashlib.sha256(pathlib.Path(control['binary']).read_bytes()).hexdigest(),
        'calls': calls, 'auditMatchBasis': 'strict_one_to_one_multiset',
    }
    checker = audit_check or replay.audit_check
    expected = lambda: False
    try:
        if run_checks is not None:
            run_checks(control['base'], control['key'], calls, model)
            expected = lambda: result_check(calls)
        elif scenario == 'baseline':
            for stream in (False, True):
                calls.append(probe.infer(control['base'], control['key'], stream, model=model))
                calls[-1].pop('text', None)
                if not calls[-1]['passed']:
                    break
            checker, expected = usage_check, lambda: len(calls) == 2
        elif scenario == 'race':
            race.checks(control['base'], control['key'], calls, model)
            checker, expected = race.audit_check, lambda: race.complete(calls)
        elif scenario == 'tools':
            chain = load('probe-dots-tool-chain')
            chain.checks(control['base'], control['key'], calls, model)
            expected = lambda: chain.complete(calls)
        else:
            invalid_checks(control['base'], control['key'], calls, model)
            expected = lambda: len(calls) == 6
    except Exception as error:
        # Preserve partial evidence without serializing upstream bodies or private configuration.
        result['failureClass'] = type(error).__name__
    finally:
        deadline = time.monotonic() + 10
        while True:
            rows = [row for row in probe.audit(data) if row['id'] not in old_ids]
            if (len(rows) >= len(calls) and all(row['status'] in ('completed', 'failed', 'cancelled') for row in rows)
                    or time.monotonic() >= deadline):
                break
            time.sleep(0.1)
        result['audits'] = rows
        result['auditPassed'] = probe.correlate_audits(calls, rows, control['credentialId'], checker)
        result['dailyRoutesUnchanged'] = before == hashlib.sha256(source.read_bytes()).hexdigest()
        result['passed'] = ('failureClass' not in result and expected() and all(call['passed'] for call in calls)
                            and result['auditPassed'] and result['dailyRoutesUnchanged'])
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--control', type=pathlib.Path, required=True,
                        help='Private isolated control file; never print or publish its contents')
    parser.add_argument('--scenario', choices=['baseline', 'race', 'tools', 'invalid'], required=True)
    parser.add_argument('--model', choices=['gpt-6.2-sol', 'gpt-6-astra'], default='gpt-6-astra')
    parser.add_argument('--evidence', type=pathlib.Path, required=True)
    args = parser.parse_args()
    control = json.loads(args.control.read_text(encoding='utf-8'))
    with args.evidence.open('x', encoding='utf-8') as output:
        result = run(control, args.scenario, args.model)
        json.dump(result, output, ensure_ascii=False, indent=2)
    print(json.dumps({'passed': result['passed'], 'calls': len(result['calls']),
                      'auditPassed': result['auditPassed'], 'evidence': str(args.evidence)}))
    if not result['passed']:
        raise SystemExit('Live scenario failed; see sanitized evidence')


if __name__ == '__main__':
    main()
