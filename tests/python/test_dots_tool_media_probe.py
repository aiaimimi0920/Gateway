"""Offline proof of media contrast isolation, strict scoring and sanitized receipts."""
import importlib.util
import json
import pathlib
import unittest
from unittest.mock import patch

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('contrast', ROOT / 'tools/probe-dots-tool-media.py')
contrast = importlib.util.module_from_spec(spec)
spec.loader.exec_module(contrast)


def answer(text, response_id='new'):
    return {'id': response_id, 'output': [{'type': 'message', 'content': [
        {'type': 'output_text', 'text': text}]}]}


class ToolMediaProbeTests(unittest.TestCase):
    def test_campaign_continues_independent_semantic_misses_but_stops_unsafe_exchange(self):
        result = {'auditPassed': True, 'dailyRoutesUnchanged': True,
                  'calls': [{'stage': 'call', 'passed': False, 'wirePassed': True}]}
        self.assertIsNone(contrast.stop_reason(result, ['call', 'result']))
        for change, expected in [
            ({'failureClass': 'TimeoutError'}, 'request_exception'),
            ({'auditPassed': False}, 'audit_or_isolation_failed'),
            ({'dailyRoutesUnchanged': False}, 'audit_or_isolation_failed'),
            ({'calls': []}, 'unexpected_stage_sequence'),
            ({'calls': [{'stage': 'result', 'passed': True}]}, 'unexpected_stage_sequence'),
            ({'calls': [{'stage': 'call', 'passed': False, 'wirePassed': False}]}, 'wire_failed'),
            ({'calls': [{'stage': 'call', 'passed': True, 'wirePassed': True}]}, 'unexpected_early_return'),
        ]:
            self.assertEqual(contrast.stop_reason({**result, **change}, ['call', 'result']), expected)

    def test_strict_scoring_never_confuses_missing_image_with_success(self):
        for text, expected in [
            ('{"text_code":"fixture","image_code":"1234"}', True),
            ('{"text_code":"fixture","image_code":"MISSING"}', False),
            ('{"text_code":"fixture","image_code":"1234","extra":0}', False),
            ('{"text_code":"fixture","image_code":"bad","image_code":"1234"}', False),
            ('["fixture","1234"]', False), ('not JSON', False),
        ]:
            record = {'passed': True}
            contrast.judge(answer(text), record, 'fixture', '1234', 'old')
            self.assertEqual(record['passed'], expected)
            self.assertTrue(record['wirePassed'])
            self.assertNotIn('1234', json.dumps(record))
            self.assertNotIn('fixture', json.dumps(record))

    def test_reused_id_extra_tools_and_wire_failure_cannot_pass(self):
        value = answer('{"text_code":"fixture","image_code":"1234"}')
        for wire, previous, tools in [(False, 'old', []), (True, 'new', []),
                                      (True, 'old', [{'type': 'function_call'}])]:
            record = {'passed': wire}
            contrast.judge({**value, 'output': value['output'] + tools}, record,
                           'fixture', '1234', previous)
            self.assertFalse(record['passed'])

    def test_five_arms_use_independent_sessions_and_control_images_without_leaking_code(self):
        captured, calls = [], []

        def request(base, token, body, rows, stage):
            captured.append(json.loads(json.dumps(body)))
            record = {'stage': stage, 'passed': True}
            rows.append(record)
            if stage.endswith('_call'):
                return {'id': stage, 'output': [{'type': 'function_call',
                        'name': 'read_observation', 'call_id': stage, 'arguments': '{}'}]}, record
            # Deliberately fail the image answer: controls must still run.
            return answer('{"text_code":"TEXT_nonce","image_code":"MISSING"}', stage), record

        url, single = 'data:image/jpeg;base64,mixed', 'data:image/jpeg;base64,single'
        with patch.object(contrast.media, 'image', side_effect=[('1234', url), ('5678', single)]), \
                patch.object(contrast.secrets, 'token_hex', return_value='nonce'), \
                patch.object(contrast.replay, 'request', side_effect=request):
            contrast.checks('unused', 'fixture', calls, 'model')
        self.assertEqual([r['stage'] for r in calls], contrast.STAGES)
        self.assertEqual([b['stream'] for b in captured], [True, False] * 5)
        for index in range(0, 10, 2):
            self.assertNotIn('previous_response_id', captured[index])
            self.assertNotIn('1234', json.dumps(captured[index]))
            self.assertNotIn('5678', json.dumps(captured[index]))
            self.assertNotIn('TEXT_nonce', json.dumps(captured[index]))
            self.assertEqual(captured[index + 1]['previous_response_id'], calls[index]['stage'])
            self.assertEqual(len(captured[index + 1]['input']), 1)
        self.assertEqual([item['type'] for item in captured[5]['input'][0]['output']],
                         ['input_text', 'input_image'])
        self.assertEqual([item['type'] for item in captured[1]['input'][0]['output']], ['input_text'])
        self.assertEqual(captured[6]['input'][0]['content'][1]['image_url'], url)
        self.assertEqual(captured[8]['input'][0]['content'][1]['image_url'], single)
        self.assertEqual(captured[3]['input'][0]['output'], [{'type': 'input_image', 'image_url': single}])
        self.assertTrue(calls[1]['passed'])
        self.assertFalse(calls[5]['passed'])

    def test_bad_tool_identity_stops_before_result(self):
        calls = []

        def request(base, token, body, rows, stage):
            record = {'stage': stage, 'passed': True}
            rows.append(record)
            return {'id': 'head', 'output': []}, record

        with patch.object(contrast.media, 'image', side_effect=[('1234', 'a'), ('5678', 'b')]), \
                patch.object(contrast.replay, 'request', side_effect=request):
            contrast.checks('unused', 'fixture', calls, 'model')
        self.assertEqual(len(calls), 1)
        self.assertFalse(calls[0]['passed'])

    def test_mixed_function_and_custom_call_cannot_pass_as_one_tool(self):
        calls = []

        def request(base, token, body, rows, stage):
            record = {'stage': stage, 'passed': True}
            rows.append(record)
            return {'id': 'head', 'output': [
                {'type': 'function_call', 'name': 'read_observation', 'call_id': 'a', 'arguments': '{}'},
                {'type': 'custom_tool_call', 'name': 'extra', 'call_id': 'b', 'input': ''}]}, record

        with patch.object(contrast.media, 'image', side_effect=[('1234', 'a'), ('5678', 'b')]), \
                patch.object(contrast.replay, 'request', side_effect=request):
            contrast.checks('unused', 'fixture', calls, 'model')
        self.assertEqual(len(calls), 1)
        self.assertFalse(calls[0]['passed'])

    def test_generated_jpeg_and_png_remain_images(self):
        import base64
        for format, mime, magic in [('JPEG', 'jpeg', b'\xff\xd8\xff'),
                                    ('PNG', 'png', b'\x89PNG\r\n\x1a\n')]:
            digits, url = contrast.media.image(format)
            self.assertRegex(digits, r'^[0-9]{4}$')
            self.assertTrue(url.startswith(f'data:image/{mime};base64,'))
            self.assertTrue(base64.b64decode(url.split(',', 1)[1]).startswith(magic))


if __name__ == '__main__':
    unittest.main()
