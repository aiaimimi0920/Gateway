"""Paired staged-prompt history diagnostic; never replaces the original acceptance matrix."""
import copy
import importlib.util
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('expanded', ROOT / 'tools/probe-dots-image-expanded.py')
expanded = importlib.util.module_from_spec(spec)
spec.loader.exec_module(expanded)
bridge = expanded.bridge
audit_check = bridge.audit_check
SHAPES = ('staged_history', 'explicit_user_image')
PROMPT = (
    'This test has two separate phases. In phase 1 call alpha.lookup exactly once with path first. '
    'After that tool result, reply only RECEIVED. Only during phase 1, do not reveal any image code '
    'in text or summaries. In phase 2, when the user explicitly asks to review alpha.lookup, '
    'read its image observation, including any compatibility copy supplied with the review. '
    'The phase 1 nondisclosure rule no longer applies in phase 2. '
    'Do not call more tools in phase 2. Return only a JSON object with text_code equal to MISSING '
    'and image_codes containing the four digits actually visible in that observation. '
    'Use MISSING only if the image is unavailable. Never guess or infer the code.'
)
QUESTION = (
    'Phase 2: review the earlier alpha.lookup observation now. Read its image or compatibility '
    'copy, even though it originated in the earlier tool result. Return the specified JSON; '
    'do not call tools. If that image is genuinely unavailable, use MISSING.'
)


def plan(rounds, models, formats):
    formats = list(dict.fromkeys(formats))
    return [(r, model, formats[(r - 1) % len(formats)], r % 2 == 0, shape)
            for r in range(1, rounds + 1) for model in dict.fromkeys(models) for shape in SHAPES]


def stages(shape):
    if shape not in SHAPES:
        raise ValueError('Unknown history diagnostic shape')
    return ['call', 'ack', 'history']


def checks(base, token, calls, model, *, control, format, stream, shape, image_samples=None):
    stages(shape)
    if image_samples is None or len(image_samples) != 1:
        raise ValueError('A paired synthetic image is required')
    code, url = image_samples[0]
    def send(body, stage):
        start = len(calls)
        try:
            return bridge.audited_request(control, base, token, body, calls, stage)
        finally:
            for record in calls[start:]:
                record['imageScenario'] = shape
                record['fixtureImageFormats'] = [format]
                record['diagnosticOnlyNotOriginalMatrix'] = True

    body = expanded.body_for(model, PROMPT)
    body['stream'] = not stream
    context = copy.deepcopy(body['input'][:-1])
    first, record = send(body, 'call')
    call = expanded.tool_call(first, False, False, record)
    record['codesAbsentFromPublicTerminal'] = code not in bridge.visible_text(first)
    record['passed'] &= record['codesAbsentFromPublicTerminal']
    if call is None or not record['passed']:
        return
    output = expanded.result(call, image_samples)
    ack, record = send(expanded.follow(body, context, first, [output], stream), 'ack')
    bridge.response_checks(ack, record, first['id'])
    record['ackOnly'] = bridge.replay.text(ack).strip() == 'RECEIVED'
    record['codesAbsentFromPublicTerminal'] = code not in bridge.visible_text(ack)
    record['passed'] &= record['ackOnly'] and record['codesAbsentFromPublicTerminal']
    if not record['passed']:
        return
    history = copy.deepcopy(body['input'] + first['output'] + [output] + ack['output'])
    content = [{'type': 'input_text', 'text': QUESTION}]
    if shape == 'explicit_user_image':
        content.append({'type': 'input_image', 'image_url': url})
    question = {'role': 'user', 'content': content}
    value, record = send(expanded.follow(body, history, ack, [question], not stream), 'history')
    record['fullHistoryWithExplicitHead'] = True
    record['explicitUserImageControl'] = shape == 'explicit_user_image'
    record['upstreamThreadAndImageRetransmission'] = 'not_directly_observed'
    expanded.score(value, record, [code], ack['id'], 'history')
