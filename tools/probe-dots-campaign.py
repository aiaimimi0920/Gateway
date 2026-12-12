"""Explicit multi-round Dots campaign; serial scenarios, bounded concurrency, no retries."""
import argparse
import datetime
import importlib.util
import json
import os
import pathlib
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('existing', ROOT / 'tools/probe-dots-existing.py')
existing = importlib.util.module_from_spec(spec)
spec.loader.exec_module(existing)


key_lifecycle = existing.load('probe-dots-campaign-keys')


def plan(rounds):
    return [(round_id, model, scenario) for round_id in range(1, rounds + 1)
            for model in ('gpt-6-astra', 'gpt-6.2-sol')
            for scenario in ('baseline', 'tools', 'race')]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--control', type=pathlib.Path, required=True)
    parser.add_argument('--evidence-dir', type=pathlib.Path, required=True)
    parser.add_argument('--rounds', type=int, choices=range(1, 6), default=3)
    parser.add_argument('--max-seconds', type=int, default=2400)
    parser.add_argument('--suite', choices=['core', 'extended'], default='core')
    parser.add_argument('--only', choices=[
        'history', 'identity', 'batch', 'delegation', 'schema', 'usage', 'cancel', 'media',
        'lifecycle', 'unbound-media'])
    args = parser.parse_args()
    if args.only and args.suite != 'extended':
        parser.error('--only requires --suite extended')
    if not 120 <= args.max_seconds <= 2400:
        parser.error('--max-seconds must be between 120 and 2400')
    control = json.loads(args.control.read_text(encoding='utf-8'))
    existing.validate(control)
    existing.runtime_identity(control)
    directory = args.evidence_dir.resolve()
    if not directory.is_relative_to(ROOT / 'target/provider-evidence'):
        parser.error('Evidence must stay within the repository evidence directory')
    directory.mkdir(exist_ok=False)
    summary = {'startedAt': datetime.datetime.now(datetime.timezone.utc).isoformat(),
               'suite': args.suite, 'rounds': args.rounds, 'passed': False, 'cases': [],
               'automaticRetries': 0, 'maxConcurrency': 2, 'runtimeRetained': True,
               'wallBudgetSeconds': args.max_seconds, 'cleanupReserveSeconds': 60}
    labels, started = [], time.monotonic()
    budget_name = 'DOTS_PROBE_DEADLINE_MONOTONIC'
    saved_budget = os.environ.get(budget_name)
    deadline = started + args.max_seconds - 60
    os.environ[budget_name] = str(deadline)
    try:
        labels.append(key_lifecycle.new_label())
        selected = key_lifecycle.create(existing.probe, control, labels[-1])
        control = {**control, 'key': selected['token']}
        if args.suite == 'extended':
            labels.append(key_lifecycle.new_label())
            other = key_lifecycle.create(existing.probe, control, labels[-1])
            extended = existing.load('probe-dots-scenarios')
            jobs = extended.plan(control, other['token'], args.rounds)
            if args.only:
                jobs = [job for job in jobs if job[2] == args.only]
        else:
            jobs = [(f'round-{i}-{model}-{scenario}', model, scenario, {})
                    for i, model, scenario in plan(args.rounds)]
        for name, model, scenario, options in jobs:
            if time.monotonic() >= deadline:
                raise TimeoutError('Campaign wall-clock budget')
            result = existing.run(control, scenario, model, **options)
            with (directory / (name + '.json')).open('x', encoding='utf-8') as output:
                json.dump(result, output, ensure_ascii=False, indent=2)
            receipt = {'case': name, 'passed': result['passed'], 'calls': len(result['calls']),
                       'auditPassed': result['auditPassed']}
            summary['cases'].append(receipt)
            print(json.dumps(receipt), flush=True)
            # A complete five-request media contrast may be repeated as a separately
            # labelled round; transport/identity/audit failures still stop immediately.
            media_mismatch = (
                scenario == 'media' and result['auditPassed'] and result['dailyRoutesUnchanged']
                and len(result['calls']) == 5 and 'failureClass' not in result
                and all(call.get('wirePassed', call['passed']) for call in result['calls']))
            if not result['passed'] and not media_mismatch:
                break
        summary['passed'] = len(summary['cases']) == len(jobs) and all(
            case['passed'] for case in summary['cases'])
    except Exception as error:
        summary['failureClass'] = type(error).__name__
    finally:
        # Stop model calls at the budget, but reserve bounded management calls for revocation.
        os.environ.pop(budget_name, None)
        try:
            existing.runtime_identity(control)
            summary['temporaryKeysRevoked'] = key_lifecycle.revoke(existing.probe, control, labels)
        except Exception as error:
            summary['temporaryKeysRevoked'] = False
            summary['cleanupFailureClass'] = type(error).__name__
        finally:
            if saved_budget is not None:
                os.environ[budget_name] = saved_budget
        summary['seconds'] = round(time.monotonic() - started, 3)
        summary['passed'] &= summary['temporaryKeysRevoked']
        (directory / 'summary.json').write_text(json.dumps(summary, indent=2), encoding='utf-8')
        print(json.dumps({'passed': summary['passed'], 'cases': len(summary['cases']),
                          'calls': sum(case['calls'] for case in summary['cases']),
                          'evidence': str(directory), 'keysRevoked': summary['temporaryKeysRevoked']}))
    if not summary['passed']:
        raise SystemExit('Campaign stopped; inspect sanitized evidence before further calls')


if __name__ == '__main__':
    main()
