"""Finite opt-in bridge matrix; original tool images only, with serial audit boundaries."""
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
replay, controls, probe = media.replay, media.controls, existing.probe


def plan(rounds, models, formats):
    shapes = {
        ('gpt-6.2-sol', 'JPEG', False): 'double',
        ('gpt-6.2-sol', 'JPEG', True): 'relook',
        ('gpt-6.2-sol', 'PNG', False): 'image_only',
        ('gpt-6.2-sol', 'PNG', True): 'mixed',
        ('gpt-6-astra', 'JPEG', False): 'mixed',
        ('gpt-6-astra', 'JPEG', True): 'image_only',
        ('gpt-6-astra', 'PNG', False): 'relook',
        ('gpt-6-astra', 'PNG', True): 'double',
    }
    jobs = [(r, m, f, s, shapes[m, f, s]) for r in range(1, rounds + 1)
            for m in dict.fromkeys(models) for f in dict.fromkeys(formats) for s in (False, True)]
    if 'gpt-6.2-sol' in models and 'JPEG' in formats:
        jobs.extend((r, 'gpt-6.2-sol', 'JPEG', False, 'failed') for r in range(1, rounds + 1))
    return jobs


def stages(shape):
    return ['call', 'result'] + (['relook'] if shape == 'relook' else [])


def diagnostic_plan(rounds, models, formats):
    """Matched no-image controls and same-JPEG immediate/history observations; no retries."""
    return [(r, m, f, stream, shape) for r in range(1, rounds + 1)
            for m in dict.fromkeys(models) for f in dict.fromkeys(formats)
            for stream, shape in ((False, 'text_only'), (False, 'mixed'),
                                  (True, 'mixed'), (True, 'relook'))]


def audit_check(row, call, credential):
    return (call.get('serialAuditPassed') is True and row['id'] == call.get('auditId')
            and expected_audit(row, call, credential))


def expected_audit(row, call, credential):
    if call.get('expectedError') and not call.get('adapterRejection'):
        return replay.audit_check(row, call, credential)
    return controls.audit_check(row, call, credential)


def audited_request(control, base, token, body, calls, stage, *, expected_error=None,
                    expected_status=409, adapter_rejection=False):
    data = pathlib.Path(control['data'])
    old = {row['id'] for row in probe.audit(data)}
    try:
        options = ({'expected_error': expected_error, 'expected_status': expected_status}
                   if expected_error is not None else {})
        value, record = replay.request(base, token, body, calls, stage, **options)
        if adapter_rejection:
            record['adapterRejection'] = True
        record['wirePassed'] = record['passed']
    except Exception as error:
        calls.append({'stage': stage, 'stream': body['stream'], 'model': body['model'],
                      'endpointKind': 'responses', 'passed': False, 'wirePassed': False,
                      'serialAuditPassed': False, 'failureClass': type(error).__name__})
        raise
    deadline = min(time.monotonic() + 10,
                   float(os.environ.get('DOTS_PROBE_DEADLINE_MONOTONIC', 'inf')))
    while True:
        rows = [row for row in probe.audit(data) if row['id'] not in old]
        if (len(rows) > 1 or (rows and rows[0]['status'] in ('completed', 'failed', 'cancelled'))
                or time.monotonic() >= deadline):
            break
        time.sleep(0.1)
    record['serialAuditPassed'] = (len(rows) == 1
                                  and expected_audit(rows[0], record, control['credentialId']))
    if len(rows) == 1:
        record['auditId'] = rows[0]['id']
    record['passed'] &= record['serialAuditPassed']
    return value, record


def response_checks(value, record, previous):
    record.setdefault('wirePassed', record['passed'])
    current = value.get('id')
    record['newResponseId'] = isinstance(current, str) and bool(current.strip()) and current != previous
    record['noExtraTools'] = not any(item.get('type') in ('function_call', 'custom_tool_call')
                                    for item in value.get('output', []))
    record['passed'] &= record['newResponseId'] and record['noExtraTools']


def visible_text(value):
    return '\n'.join(part.get('text', '') for item in value.get('output', [])
                     for part in item.get('content', []) + item.get('summary', [])
                     if part.get('type') in ('output_text', 'summary_text'))


def answer_classes(answer, text_code, image_codes):
    """Fixed diagnostic labels only; do not persist synthetic answers, nonces or image data."""
    text = answer.get('text_code')
    images = answer.get('image_codes')
    text_class = ('exact' if text == text_code else 'missing' if text == 'MISSING'
                  else 'copied_assignment' if text == 'TEXT_CODE=' + text_code
                  else 'expected_with_extra' if isinstance(text, str) and text_code in text
                  else 'empty' if text == '' else 'other')
    image_class = ('exact' if images == image_codes else 'missing' if images == ['MISSING']
                   else 'empty' if images == [] else 'wrong_count' if len(images) != len(image_codes)
                   else 'wrong_order' if sorted(images) == sorted(image_codes) else 'wrong_value')
    return text_class, image_class


def judge(value, record, text_code, image_codes, previous):
    response_checks(value, record, previous)
    try:
        answer = json.loads(replay.text(value), object_pairs_hook=controls.unique_object)
        record['schemaMatched'] = (isinstance(answer, dict)
                                   and set(answer) == {'text_code', 'image_codes'}
                                   and isinstance(answer['text_code'], str)
                                   and isinstance(answer['image_codes'], list)
                                   and all(isinstance(code, str) for code in answer['image_codes']))
    except (ValueError, TypeError):
        answer, record['schemaMatched'] = {}, False
    if not record['schemaMatched']:
        answer = {}
    record['textMatched'] = answer.get('text_code') == text_code
    record['imagesMatchedInOrder'] = answer.get('image_codes') == image_codes
    observed = answer.get('image_codes')
    record['imageAnswerCount'] = len(observed) if observed is not None else None
    # Bounded positional diagnostics, never the synthetic codes or returned plaintext.
    record['imageAnswerSources'] = [
        'missing' if code == 'MISSING' else
        f'expected_image_{image_codes.index(code)}' if code in image_codes else 'other'
        for code in (observed or [])[:4]]
    classes = (answer_classes(answer, text_code, image_codes) if record['schemaMatched']
               else ('invalid_schema', 'invalid_schema'))
    record['textAnswerClass'], record['imageAnswerClass'] = classes
    record['passed'] &= all(record[k] for k in ('schemaMatched', 'textMatched', 'imagesMatchedInOrder'))


def checks(base, token, calls, model, *, control, format, stream, shape, image_samples=None):
    images = ([] if shape == 'text_only' else image_samples if image_samples is not None
              else [media.image(format) for _ in range(2 if shape == 'double' else 1)])
    if len({code for code, _ in images}) != len(images):
        raise RuntimeError('Distinct image nonces required')
    text_code = 'TEXT_' + secrets.token_hex(8)
    instructions = (
        'Call read_observation exactly once with empty object arguments. After its result, '
        'return only a JSON object with text_code and image_codes. Copy text_code from '
        'TEXT_CODE in the tool text, or MISSING if absent. Read the four digits drawn in '
        'each visible image into image_codes in attachment order, or ["MISSING"] if no image '
        'is visible. The text and image codes are independent. Never infer or guess codes. '
        'Do not call more tools, even if the tool fails.'
    )
    if shape == 'relook':
        instructions += (' For this first reply only, reply RECEIVED instead of the JSON. '
                         'Do not state any codes in text or summaries until I ask later.')
    body = {'model': model, 'stream': True, 'tools': [media.depth.function('read_observation')],
            'input': [{'role': 'user', 'content': instructions}]}
    send = lambda body, stage: audited_request(control, base, token, body, calls, stage)
    head, record = send(body, 'call')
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
    parts = [] if shape == 'image_only' else [{'type': 'input_text', 'text': 'TEXT_CODE=' + text_code}]
    parts.extend({'type': 'input_image', 'image_url': url} for _, url in images)
    body.update(previous_response_id=head['id'], stream=stream, input=[{
        'type': 'function_call_output', 'call_id': functions[0]['call_id'],
        'is_error': shape == 'failed', 'output': parts}])
    value, record = send(body, 'result')
    record.update(imageFormat=format, imageCount=len(images), bridgeScenario=shape)
    if shape == 'relook':
        response_checks(value, record, head['id'])
        record['ackOnly'] = replay.text(value).strip() == 'RECEIVED'
        public = visible_text(value)
        record['codesNotDisclosed'] = all(code not in public
                                          for code in [text_code] + [code for code, _ in images])
        record['passed'] &= record['ackOnly'] and record['codesNotDisclosed']
        if not record['passed']:
            return
        previous = value['id']
        # Preserve configuration/signature. Do not retransmit images or the previous answer.
        body.update(previous_response_id=previous, input=[{'role': 'user', 'content': (
            'Now return only the JSON object with text_code and image_codes from that '
            'tool observation, reading all images in order. Do not call any tools.')}])
        value, record = send(body, 'relook')
        record['noImageRetransmission'] = True
        judge(value, record, text_code, [code for code, _ in images], previous)
    else:
        judge(value, record, 'MISSING' if shape == 'image_only' else text_code,
              ['MISSING'] if shape in ('failed', 'text_only') else [code for code, _ in images], head['id'])
        if shape == 'failed':
            # Only the deterministic Rust outbound fixture proves no Steer for failures.
            record['failureImageEvidence'] = 'model_observation_only_not_outbound_proof'
