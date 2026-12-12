"""Opt-in image tool identity, atomic batches and anchored history; no production changes."""
import copy
import importlib.util
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('bridge', ROOT / 'tools/probe-dots-image-bridge.py')
bridge = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bridge)
chain = bridge.existing.load('probe-dots-tool-chain')
audit_check = bridge.audit_check
SHAPES = ('namespace_four', 'custom_history', 'batch_reversed',
          'batch_mixed_failure', 'failure_retry', 'thread_history')
OUTPUT = ('Return only a JSON object with text_code equal to MISSING and image_codes '
          'containing the four digits actually visible in each requested image. Never guess '
          'a code. For an unavailable or failed observation use MISSING in its position. ')
STAGES = {
    'namespace_four': ['call', 'result'],
    'custom_history': ['call', 'wrong_output_type', 'result'],
    'batch_reversed': ['call', 'partial', 'duplicate', 'result'],
    'batch_mixed_failure': ['call', 'result'],
    'failure_retry': ['call', 'retry_call', 'result'],
    'thread_history': ['call', 'ack', 'history', 'new_call', 'stale', 'result'],
}


def plan(rounds, models, formats, shapes=None):
    formats = list(dict.fromkeys(formats))
    selected = SHAPES if shapes is None else shapes
    if not selected or any(shape not in SHAPES for shape in selected):
        raise ValueError('Unknown or empty expanded scenario selection')
    return [(r, model, formats[(r + index - 1) % len(formats)], bool((r + index) % 2), shape)
            for r in range(1, rounds + 1) for model in dict.fromkeys(models)
            for index, shape in enumerate(SHAPES) if shape in selected]


def stages(shape):
    return STAGES[shape]


def body_for(model, prompt, custom=False, parallel=False):
    body = chain.initial_body(model, custom)
    body['input'][0]['content'] = prompt
    body['parallel_tool_calls'] = parallel
    return body


def follow(body, context, head, inputs, stream):
    return {**body, 'previous_response_id': head['id'], 'stream': stream,
            'input': copy.deepcopy(context + inputs)}


def tool_call(head, custom, retry, record, previous=None):
    record['validResponseId'] = (isinstance(head.get('id'), str) and bool(head['id'].strip())
                                 and head['id'] != previous)
    record['passed'] &= record['validResponseId']
    call = chain.tool_call(head, custom, retry, record)
    if call is not None and not call['call_id'].strip():
        record['toolIdentityPassed'] = record['passed'] = False
        return None
    return call


def result(call, images, *, failed=False):
    return {'type': 'custom_tool_call_output' if call['type'] == 'custom_tool_call'
            else 'function_call_output', 'call_id': call['call_id'], 'is_error': failed,
            'output': [{'type': 'input_image', 'image_url': url} for _, url in images]}


def score(value, record, codes, previous, observation='immediate'):
    bridge.judge(value, record, 'MISSING', codes, previous)
    record['imageObservation'] = observation
    record['expectedSuccessfulImages'] = sum(code != 'MISSING' for code in codes)


def fresh_images(format, count):
    # Alternate formats within a multi-image batch, retaining distinct visual-only values.
    formats = [format if i % 2 == 0 else 'PNG' if format == 'JPEG' else 'JPEG' for i in range(count)]
    images = [bridge.media.image(kind) for kind in formats]
    if len({code for code, _ in images}) != count:
        raise RuntimeError('Distinct image nonces required')
    return images, formats


def single(send, model, stream, shape, images):
    custom = shape == 'custom_history'
    prompt = (('Call probe_step exactly once with the exact raw input first:中文. ' if custom else
               'Call alpha.lookup exactly once with path first. ') + OUTPUT +
              'Read all attachments in their original order. Do not call more tools.')
    body = body_for(model, prompt, custom)
    body['stream'] = not stream
    context = copy.deepcopy(body['input'][:-1])
    head, record = send(body, 'call')
    call = tool_call(head, custom, False, record)
    if call is None:
        return
    output = result(call, images)
    if custom:
        wrong = {**output, 'type': 'function_call_output'}
        _, rejected = send(follow(body, context, head, [wrong], stream), 'wrong_output_type',
                           expected_error='dots_tool_results_mismatch', adapter_rejection=True)
        if not rejected['passed']:
            return
        # Send an exact full history with an explicit latest head, not an implicit cold start.
        history = copy.deepcopy(body['input'] + head['output'])
        request = follow(body, history, head, [output], stream)
    else:
        request = follow(body, context, head, [output], stream)
    value, record = send(request, 'result')
    record['fullHistoryWithExplicitHead'] = custom
    score(value, record, [code for code, _ in images], head['id'])


def batch_calls(head, record):
    calls = [item for item in head.get('output', [])
             if item.get('type') in ('function_call', 'custom_tool_call')]
    try:
        valid = (isinstance(head.get('id'), str) and bool(head['id'].strip())
                 and len(calls) == 2 and {c.get('namespace') for c in calls} == {'alpha', 'beta'}
                 and all(isinstance(c.get('call_id'), str) and c['call_id'].strip() for c in calls)
                 and len({c['call_id'] for c in calls}) == 2
                 and all(c['type'] == 'function_call' and c['name'] == 'lookup'
                         and json.loads(c['arguments']) == {
                             'path': 'first' if c['namespace'] == 'alpha' else 'retry'} for c in calls))
    except (ValueError, KeyError, TypeError):
        valid = False
    record['parallelBatchObserved'] = valid
    record['passed'] &= valid
    return calls if record['passed'] else None


def batch(send, model, stream, shape, images):
    prompt = ('Call alpha.lookup with path first and beta.lookup with path retry together, '
              'exactly once each, before answering. ' + OUTPUT +
              'The image_codes array must contain alpha first, beta second, regardless of '
              'the order results arrive. Do not retry failed tools or call any other tool.')
    body = body_for(model, prompt, parallel=True)
    body['stream'] = not stream
    context = copy.deepcopy(body['input'][:-1])
    head, record = send(body, 'call')
    calls = batch_calls(head, record)
    if calls is None:
        return
    mixed = shape == 'batch_mixed_failure'
    outputs = [result(call, [images[0 if call['namespace'] == 'alpha' else 1]],
                      failed=mixed and call['namespace'] == 'beta') for call in reversed(calls)]
    if not mixed:
        for stage, selected, status, code in [
            ('partial', outputs[:1], 409, 'dots_tool_results_mismatch'),
            ('duplicate', outputs[:1] * 2, 400, 'dots_unsupported_request'),
        ]:
            _, rejected = send(follow(body, context, head, selected, stream), stage,
                               expected_error=code, expected_status=status,
                               adapter_rejection=stage == 'partial')
            if not rejected['passed']:
                return
    value, record = send(follow(body, context, head, outputs, stream), 'result')
    record['resultsReverseObservedCallOrder'] = True
    score(value, record, [images[0][0], 'MISSING' if mixed else images[1][0]], head['id'])
    if mixed:
        record['failedImageAbsentFromPublicAnswer'] = images[1][0] not in bridge.visible_text(value)
        record['failureImageEvidence'] = 'model_observation_only_not_outbound_proof'
        record['passed'] &= record['failedImageAbsentFromPublicAnswer']


def retry(send, model, stream, images):
    prompt = ('Call alpha.lookup with path first. If it fails, call beta.lookup with path retry '
              'exactly once. Use only the successful second observation. ' + OUTPUT +
              'Do not return the failed observation or call any other tools.')
    body = body_for(model, prompt)
    body['stream'] = not stream
    context = copy.deepcopy(body['input'][:-1])
    first, record = send(body, 'call')
    call = tool_call(first, False, False, record)
    if call is None:
        return
    first_id = call['call_id']
    failed = result(call, images[:1], failed=True)
    second, record = send(follow(body, context, first, [failed], stream), 'retry_call')
    call = tool_call(second, False, True, record, first['id'])
    if call is None:
        return
    record['uniqueCallId'] = call['call_id'] != first_id
    record['passed'] &= record['uniqueCallId']
    if not record['passed']:
        return
    value, record = send(follow(body, context, second, [result(call, images[1:])], not stream), 'result')
    score(value, record, [images[1][0]], second['id'])
    record['failedImageAbsentFromPublicAnswer'] = images[0][0] not in bridge.visible_text(value)
    record['failureImageEvidence'] = 'model_observation_only_not_outbound_proof'
    record['passed'] &= record['failedImageAbsentFromPublicAnswer']


def history(send, model, stream, images):
    prompt = ('First call alpha.lookup with path first. After that result reply only RECEIVED; '
              'do not reveal any image code in text or summaries. Later the user will ask about '
              'that observation, and then separately request beta.lookup with path retry. '
              'Do not call beta before the user asks. After beta succeeds use only its image. ' + OUTPUT)
    body = body_for(model, prompt)
    body['stream'] = not stream
    context = copy.deepcopy(body['input'][:-1])
    first, record = send(body, 'call')
    call = tool_call(first, False, False, record)
    record['codesAbsentFromPublicTerminal'] = all(
        code not in bridge.visible_text(first) for code, _ in images)
    record['passed'] &= record['codesAbsentFromPublicTerminal']
    if call is None or not record['passed']:
        return
    first_call = call['call_id']
    output = result(call, images[:1])
    ack, record = send(follow(body, context, first, [output], stream), 'ack')
    bridge.response_checks(ack, record, first['id'])
    record['ackOnly'] = bridge.replay.text(ack).strip() == 'RECEIVED'
    record['codesAbsentFromPublicTerminal'] = all(code not in bridge.visible_text(ack) for code, _ in images)
    record['passed'] &= record['ackOnly'] and record['codesAbsentFromPublicTerminal']
    if not record['passed']:
        return
    previous_history = copy.deepcopy(body['input'] + first['output'] + [output] + ack['output'])
    question = {'role': 'user', 'content': (
        'Now read the earlier alpha observation. Do not call tools. ' + OUTPUT)}
    value, record = send(follow(body, previous_history, ack, [question], not stream), 'history')
    record['fullHistoryWithExplicitHead'] = True
    record['upstreamThreadAndImageRetransmission'] = 'not_directly_observed'
    score(value, record, [images[0][0]], ack['id'], 'history')
    # A semantic mismatch is retained; only a sound terminal can anchor the independent B check.
    if not all(record[key] for key in ('wirePassed', 'serialAuditPassed', 'newResponseId', 'noExtraTools')):
        return
    question = {'role': 'user', 'content': (
        'Now call beta.lookup exactly once with path retry. Read only this new observation. ' + OUTPUT)}
    second, record = send(follow(body, context, value, [question], stream), 'new_call')
    call = tool_call(second, False, True, record, value['id'])
    if call is None:
        return
    record['uniqueCallId'] = call['call_id'] != first_call
    record['passed'] &= record['uniqueCallId']
    if not record['passed']:
        return
    output = result(call, images[1:])
    _, rejected = send(follow(body, context, first, [output], not stream), 'stale',
                       expected_error='dots_continuation_missing')
    if not rejected['passed']:
        return
    value, record = send(follow(body, context, second, [output], not stream), 'result')
    score(value, record, [images[1][0]], second['id'])
    record['priorImageAbsentFromPublicAnswer'] = images[0][0] not in bridge.visible_text(value)
    record['passed'] &= record['priorImageAbsentFromPublicAnswer']


def checks(base, token, calls, model, *, control, format, stream, shape, image_samples=None):
    if shape not in SHAPES or image_samples is not None:
        raise ValueError('Expanded scenarios require their own fresh image set')
    count = 4 if shape == 'namespace_four' else 1 if shape == 'custom_history' else 2
    images, formats = fresh_images(format, count)
    send = lambda body, stage, **options: bridge.audited_request(
        control, base, token, body, calls, stage, **options)
    if shape in ('namespace_four', 'custom_history'):
        single(send, model, stream, shape, images)
    elif shape.startswith('batch_'):
        batch(send, model, stream, shape, images)
    elif shape == 'failure_retry':
        retry(send, model, stream, images)
    else:
        history(send, model, stream, images)
    for call in calls:
        call['imageScenario'] = shape
        call['fixtureImageFormats'] = formats
