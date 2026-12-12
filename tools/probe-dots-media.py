"""Synthetic in-memory JPEG vision and tool-result media; no user files or external URLs."""
import base64
import importlib.util
import io
import json
import pathlib
import re
import secrets

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('controls', ROOT / 'tools/probe-dots-controls.py')
controls = importlib.util.module_from_spec(spec)
spec.loader.exec_module(controls)
depth, replay = controls.depth, controls.replay


def image(format='JPEG'):
    from PIL import Image, ImageDraw, ImageFont
    digits = str(secrets.randbelow(9000) + 1000)
    picture = Image.new('RGB', (480, 180), 'white')
    draw = ImageDraw.Draw(picture)
    font = ImageFont.truetype('C:/Windows/Fonts/arialbd.ttf', 112)
    draw.text((40, 20), digits, fill='black', font=font)
    buffer = io.BytesIO()
    if format not in ('JPEG', 'PNG'):
        raise ValueError('Only JPEG and PNG probe images are supported')
    picture.save(buffer, format=format, **({'quality': 95} if format == 'JPEG' else {}))
    mime = 'image/jpeg' if format == 'JPEG' else 'image/png'
    return digits, f'data:{mime};base64,' + base64.b64encode(buffer.getvalue()).decode('ascii')


def classify(value, record, marker, seen=None):
    record['wirePassed'] = record['passed']
    depth.exact(value, record, marker, seen)
    text = replay.text(value).strip()
    tokens = re.findall(r'(?<![0-9])[0-9]{4}(?![0-9])', text)
    record['answerClass'] = ('exact_digits' if text == marker else
                             'other_four_digits' if re.fullmatch(r'[0-9]{4}', text) else
                             'expected_digits_with_extra_text' if marker in tokens else
                             'empty' if not text else 'other_text')
    record['answerLength'] = len(text)
    record['expectedDigitsPresent'] = marker in tokens
    record['fourDigitTokenCount'] = len(tokens)


def tool_result(base, token, calls, model, marker, content, prefix):
    body = {'model': model, 'stream': True, 'tools': [depth.function('get_image')],
            'input': [{'role': 'user', 'content': (
                'Call get_image once with empty object arguments. The result contains four digits, '
                'either as text or as an image. Copy the text digits or read the image digits. '
                'Reply with only those four digits, without any further calls.')}]}
    head, record = replay.request(base, token, body, calls, prefix + '_call')
    functions = [item for item in head.get('output', []) if item.get('type') == 'function_call']
    try:
        record['toolIdentityPassed'] = (
            len(functions) == 1 and functions[0].get('name') == 'get_image'
            and bool(functions[0].get('call_id')) and bool(head.get('id'))
            and json.loads(functions[0]['arguments']) == {})
    except (ValueError, KeyError, TypeError):
        record['toolIdentityPassed'] = False
    record['passed'] &= record['toolIdentityPassed']
    if not record['passed']:
        return False
    body['previous_response_id'] = head['id']
    body['input'] = [{'type': 'function_call_output', 'call_id': functions[0]['call_id'],
                      'output': [content]}]
    body['stream'] = False
    value, record = replay.request(base, token, body, calls, prefix + '_result')
    classify(value, record, marker, {head['id']})
    record['sameImageAsUserControl'] = content['type'] == 'input_image'
    return record['wirePassed'] and record['noExtraTools']


def checks(base, token, calls, model):
    marker, url = image()
    content = [{'type': 'input_text', 'text': 'Read the four digits in this image. Reply with only those digits.'},
               {'type': 'input_image', 'image_url': url}]
    value, record = replay.request(base, token, {
        'model': model, 'stream': False, 'input': [{'role': 'user', 'content': content}]},
        calls, 'jpeg_user')
    classify(value, record, marker)
    if not record['wirePassed']:
        return
    text_marker = str(secrets.randbelow(9000) + 1000)
    if not tool_result(base, token, calls, model, text_marker,
                       {'type': 'input_text', 'text': text_marker}, 'text_tool'):
        return
    tool_result(base, token, calls, model, marker,
                {'type': 'input_image', 'image_url': url}, 'jpeg_tool')


STAGES = ['jpeg_user', 'text_tool_call', 'text_tool_result', 'jpeg_tool_call', 'jpeg_tool_result']


UNBOUND_STAGES = [f'unbound_{protocol}_{stream}_{failed}'
                  for protocol in ('responses', 'chat') for stream in (False, True)
                  for failed in (False, True)]


def unbound_history(base, token, calls, model):
    """Cold history must fail explicitly, never promote a tool image to a user role."""
    _, url = image('PNG')
    code = 'dots_tool_image_history_unbound'
    for protocol in ('responses', 'chat'):
        for stream in (False, True):
            for failed in (False, True):
                stage = f'unbound_{protocol}_{stream}_{failed}'
                body = {'model': model, 'stream': stream}
                if protocol == 'responses':
                    body.update(tools=[depth.function('get_image')], input=[
                        {'role': 'user', 'content': 'Historical fixture; do not execute any action.'},
                        {'type': 'function_call', 'call_id': 'foreign-image-call',
                         'name': 'get_image', 'arguments': '{}'},
                        {'type': 'function_call_output', 'call_id': 'foreign-image-call',
                         'is_error': failed, 'output': [{'type': 'input_image', 'image_url': url}]},
                        {'role': 'user', 'content': 'Review the historical image without calling tools.'}])
                    _, record = replay.request(base, token, body, calls, stage,
                                               expected_error=code, expected_status=400)
                    record['adapterRejection'] = True
                else:
                    function = depth.function('get_image')
                    function.pop('type')
                    body.update(tools=[{'type': 'function', 'function': function}], messages=[
                        {'role': 'user', 'content': 'Historical fixture; do not execute any action.'},
                        {'role': 'assistant', 'tool_calls': [{'id': 'foreign-image-call',
                         'type': 'function', 'function': {'name': 'get_image', 'arguments': '{}'}}]},
                        {'role': 'tool', 'tool_call_id': 'foreign-image-call', 'is_error': failed,
                         'content': [{'type': 'image_url', 'image_url': {'url': url}}]},
                        {'role': 'user', 'content': 'Review the historical image without calling tools.'}])
                    _, record = controls.chat(base, token, body, calls, stage, expected_error=code)
                if not record['passed']:
                    return
