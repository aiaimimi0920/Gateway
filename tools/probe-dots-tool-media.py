"""Opt-in isolated tool-image contrast: independent text/image values, no plaintext fallback."""
import argparse
import datetime
from functools import partial
import importlib.util
import json
import os
import pathlib
import secrets
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('existing', ROOT / 'tools/probe-dots-existing.py')
existing = importlib.util.module_from_spec(spec)
spec.loader.exec_module(existing)
media = existing.load('probe-dots-media')
keys = existing.load('probe-dots-campaign-keys')
replay, controls = media.replay, media.controls
ARMS = ('no_image', 'tool_image_only', 'tool_mixed', 'user_image', 'user_image_only')
STAGES = [f'{arm}_{step}' for arm in ARMS for step in ('call', 'result')]
PROMPT = (
    'Call read_observation exactly once with empty object arguments. After its result, '
    'return only a JSON object with two string fields: text_code and image_code. '
    'Copy text_code from the TEXT_CODE value in the tool text, or use MISSING if absent. '
    'Read image_code as the four digits visibly drawn in the image (in the user message '
    'or tool result), or use MISSING if no image is visible. The two codes are independent: '
    'never infer image_code from text_code. Do not guess missing values or call more tools.'
)


def judge(value, record, text_code, image_code, previous):
    record['wirePassed'] = record['passed']
    record['newResponseId'] = bool(value.get('id')) and value['id'] != previous
    record['noExtraTools'] = not any(item.get('type') in ('function_call', 'custom_tool_call')
                                    for item in value.get('output', []))
    try:
        answer = json.loads(replay.text(value), object_pairs_hook=controls.unique_object)
        record['schemaMatched'] = (isinstance(answer, dict)
                                   and set(answer) == {'text_code', 'image_code'}
                                   and all(isinstance(part, str) for part in answer.values()))
    except (ValueError, TypeError):
        answer, record['schemaMatched'] = {}, False
    if not record['schemaMatched']:
        answer = {}
    record['textMatched'] = answer.get('text_code') == text_code
    record['imageMatched'] = answer.get('image_code') == image_code
    record['imageMissing'] = answer.get('image_code') == 'MISSING'
    record['passed'] &= all(record[key] for key in (
        'newResponseId', 'noExtraTools', 'schemaMatched', 'textMatched', 'imageMatched'))


def checks(base, token, calls, model, *, format='JPEG', stream=False):
    mixed_image, single_image = media.image(format), media.image(format)
    # Do not let an earlier successful image arm reveal a later experiment's answer.
    for _ in range(3):
        if single_image[0] != mixed_image[0]:
            break
        single_image = media.image(format)
    if single_image[0] == mixed_image[0]:
        raise RuntimeError('Probe image nonce collision')
    for arm in ARMS:
        image_code, url = single_image if arm.endswith('image_only') else mixed_image
        text_code = 'TEXT_' + secrets.token_hex(8)
        content = [{'type': 'input_text', 'text': PROMPT}]
        if arm.startswith('user_image'):
            content.append({'type': 'input_image', 'image_url': url})
        body = {'model': model, 'stream': not stream,
                'tools': [media.depth.function('read_observation')],
                'input': [{'role': 'user', 'content': content}]}
        head, record = replay.request(base, token, body, calls, f'{arm}_call')
        record['wirePassed'] = record['passed']
        functions = [item for item in head.get('output', [])
                     if item.get('type') in ('function_call', 'custom_tool_call')]
        try:
            record['toolIdentityPassed'] = (
                len(functions) == 1 and functions[0].get('type') == 'function_call'
                and functions[0].get('name') == 'read_observation'
                and bool(functions[0].get('call_id')) and bool(head.get('id'))
                and json.loads(functions[0]['arguments']) == {})
        except (ValueError, KeyError, TypeError):
            record['toolIdentityPassed'] = False
        record['passed'] &= record['toolIdentityPassed']
        if not record['passed']:
            return
        output = []
        if arm != 'tool_image_only':
            output.append({'type': 'input_text', 'text': 'TEXT_CODE=' + text_code})
        if arm in ('tool_mixed', 'tool_image_only'):
            output.append({'type': 'input_image', 'image_url': url})
        body.update(previous_response_id=head['id'], stream=stream, input=[{
            'type': 'function_call_output', 'call_id': functions[0]['call_id'], 'output': output}])
        value, record = replay.request(base, token, body, calls, f'{arm}_result')
        judge(value, record, 'MISSING' if arm == 'tool_image_only' else text_code,
              'MISSING' if arm == 'no_image' else image_code, head['id'])
        record['imageFormat'] = format
        # A semantic mismatch is evidence; finish controls, but never retry a broken exchange.
        if not record['wirePassed'] or not record['newResponseId'] or not record['noExtraTools']:
            return


def stop_reason(result, stages):
    """Only independent semantic misses may continue; unsafe exchanges stop the campaign."""
    if 'failureClass' in result:
        return 'request_exception'
    if not result['auditPassed'] or not result['dailyRoutesUnchanged']:
        return 'audit_or_isolation_failed'
    calls = result['calls']
    if not calls or [c['stage'] for c in calls] != stages[:len(calls)]:
        return 'unexpected_stage_sequence'
    if not all(c.get('wirePassed', c['passed']) for c in calls):
        return 'wire_failed'
    if len(calls) != len(stages) and all(c['passed'] for c in calls):
        return 'unexpected_early_return'
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--control', type=pathlib.Path, required=True)
    parser.add_argument('--evidence-dir', type=pathlib.Path, required=True)
    parser.add_argument('--rounds', type=int, choices=range(1, 4), default=1)
    parser.add_argument('--models', nargs='+', choices=['gpt-6.2-sol', 'gpt-6-astra'],
                        default=None)
    parser.add_argument('--formats', nargs='+', choices=['JPEG', 'PNG'], default=None)
    bridge_modes = parser.add_mutually_exclusive_group()
    bridge_modes.add_argument('--bridge-matrix', action='store_true',
                              help='Explicit image-bridge matrix, not the native five-arm contrast')
    bridge_modes.add_argument('--bridge-diagnostics', action='store_true',
                              help='Matched text-only/mixed/history controls, with fixed answer classifications')
    bridge_modes.add_argument('--bridge-expanded', action='store_true',
                              help='Namespace/custom, four images, batches, retries and anchored full history')
    bridge_modes.add_argument('--bridge-history-diagnostics', action='store_true',
                              help='Staged history prompt versus explicit user-image control; original matrix unchanged')
    parser.add_argument('--expanded-shapes', nargs='+',
                        help='Select named expanded scenarios without retrying any existing session')
    parser.add_argument('--max-seconds', type=int, default=600)
    args = parser.parse_args()
    bridge = (existing.load('probe-dots-image-history') if args.bridge_history_diagnostics else
              existing.load('probe-dots-image-expanded') if args.bridge_expanded else
              existing.load('probe-dots-image-bridge') if args.bridge_matrix or args.bridge_diagnostics else None)
    if args.expanded_shapes and (not args.bridge_expanded
                                or any(shape not in bridge.SHAPES for shape in args.expanded_shapes)):
        parser.error('Scenario selection requires --bridge-expanded and known shape names')
    models = args.models or (['gpt-6.2-sol', 'gpt-6-astra'] if bridge else ['gpt-6.2-sol'])
    formats = args.formats or (['JPEG', 'PNG'] if args.bridge_matrix or args.bridge_expanded
                              or args.bridge_history_diagnostics else ['JPEG'])
    if not 120 <= args.max_seconds <= 2400:
        parser.error('Time budget must be between 120 and 2400 seconds')
    directory = args.evidence_dir.resolve()
    if not directory.is_relative_to(ROOT / 'target/provider-evidence'):
        parser.error('Evidence must stay within the repository evidence directory')
    control = json.loads(args.control.read_text(encoding='utf-8'))
    existing.validate(control)
    existing.runtime_identity(control)
    if bridge and control.get('toolImageSteerBridge') is not True:
        parser.error('Bridge probes require the explicitly enabled isolated runtime')
    directory.mkdir(exist_ok=False)
    summary = {'startedAt': datetime.datetime.now(datetime.timezone.utc).isoformat(),
               'passed': False, 'cases': [], 'automaticRetries': 0, 'maxConcurrency': 1,
               'bridgeMatrix': args.bridge_matrix, 'bridgeDiagnostics': args.bridge_diagnostics,
               'bridgeExpanded': args.bridge_expanded,
               'bridgeHistoryDiagnostics': args.bridge_history_diagnostics}
    labels, started = [], time.monotonic()
    budget = 'DOTS_PROBE_DEADLINE_MONOTONIC'
    saved = os.environ.get(budget)
    os.environ[budget] = str(started + args.max_seconds - 60)
    planner = bridge.diagnostic_plan if args.bridge_diagnostics else bridge.plan if bridge else None
    options = {'shapes': args.expanded_shapes} if args.bridge_expanded else {}
    jobs = planner(args.rounds, models, formats, **options) if bridge else [
        (r, m, f, r % 2 == 0, 'contrast') for r in range(1, args.rounds + 1)
        for m in dict.fromkeys(models) for f in dict.fromkeys(formats)]
    summary['plannedCases'] = len(jobs)
    try:
        labels.append(keys.new_label())
        key = keys.create(existing.probe, control, labels[-1])
        control = {**control, 'key': key['token']}
        samples = {}
        for round_id, model, format, stream, shape in jobs:
            sample_key = (round_id, model, format)
            if (args.bridge_diagnostics or args.bridge_history_diagnostics) and sample_key not in samples:
                # Independent threads share only this synthetic picture, never a text answer.
                samples[sample_key] = [media.image(format)]
            name = f'round-{round_id}-{model}-{format}-{"sse" if stream else "json"}-{shape}'
            stages = bridge.stages(shape) if bridge else STAGES
            result = existing.run(
                control, 'tool-image-history-diagnostic' if args.bridge_history_diagnostics else
                'tool-image-expanded' if args.bridge_expanded else
                'tool-image-bridge' if bridge else 'tool-media-contrast', model,
                run_checks=(partial(bridge.checks, control=control, format=format,
                                    stream=stream, shape=shape,
                                    image_samples=samples.get(sample_key)) if bridge else
                            partial(checks, format=format, stream=stream)),
                result_check=partial(media.depth.stages, expected=stages),
                audit_check=bridge.audit_check if bridge else controls.audit_check)
            if bridge:
                result['auditMatchBasis'] = 'serial_single_new_audit_id_per_request'
            (directory / (name + '.json')).write_text(json.dumps(result, indent=2), encoding='utf-8')
            receipt = {'case': name, 'passed': result['passed'], 'auditPassed': result['auditPassed'],
                       'calls': len(result['calls']), 'plannedCalls': len(stages),
                       'stagesComplete': [c['stage'] for c in result['calls']] == stages}
            summary['cases'].append(receipt)
            print(json.dumps(receipt), flush=True)
            reason = stop_reason(result, stages)
            if reason:
                summary['stoppedReason'] = reason
                break
        summary['passed'] = len(summary['cases']) == len(jobs) and all(c['passed'] for c in summary['cases'])
    except Exception as error:
        summary['failureClass'] = type(error).__name__
    finally:
        os.environ.pop(budget, None)
        try:
            existing.runtime_identity(control)
            summary['temporaryKeysRevoked'] = keys.revoke(existing.probe, control, labels)
        except Exception as error:
            summary.update(temporaryKeysRevoked=False, cleanupFailureClass=type(error).__name__)
        if saved is not None:
            os.environ[budget] = saved
        summary['seconds'] = round(time.monotonic() - started, 3)
        summary['passed'] &= summary['temporaryKeysRevoked']
        (directory / 'summary.json').write_text(json.dumps(summary, indent=2), encoding='utf-8')
        print(json.dumps(summary), flush=True)
    if not summary['passed']:
        raise SystemExit('Tool-image acceptance incomplete; inspect sanitized evidence')


if __name__ == '__main__':
    main()
