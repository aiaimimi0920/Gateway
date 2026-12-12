"""Offline safeguards for the opt-in matrix, score and request-to-audit binding."""
import copy
import importlib.util
import json
import pathlib
import unittest
from unittest.mock import patch

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('bridge', ROOT / 'tools/probe-dots-image-bridge.py')
bridge = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bridge)


def answer(text, response_id='new'):
    return {'id': response_id, 'output': [{'type': 'message', 'content': [
        {'type': 'output_text', 'text': text}]}]}


class ImageBridgeProbeTests(unittest.TestCase):
    def test_matrix_has_eight_positive_cells_and_failed_control_at_twenty_requests(self):
        jobs = bridge.plan(1, ['gpt-6.2-sol', 'gpt-6-astra'], ['JPEG', 'PNG'])
        self.assertEqual(len(jobs), 9)
        self.assertEqual(sum(len(bridge.stages(job[-1])) for job in jobs), 20)
        self.assertEqual(len({job[1:4] for job in jobs if job[-1] != 'failed'}), 8)
        self.assertEqual(sum(job[-1] == 'relook' for job in jobs), 2)
        self.assertEqual(sum(job[-1] == 'double' for job in jobs), 2)

    def test_diagnostic_plan_is_bounded_and_keeps_mixed_transport_controls(self):
        jobs = bridge.diagnostic_plan(2, ['gpt-6.2-sol', 'gpt-6-astra'], ['JPEG'])
        self.assertEqual(len(jobs), 16)
        self.assertEqual(sum(len(bridge.stages(job[-1])) for job in jobs), 36)
        self.assertEqual(jobs[:4], [(1, 'gpt-6.2-sol', 'JPEG', stream, shape)
                                   for stream, shape in ((False, 'text_only'), (False, 'mixed'),
                                                         (True, 'mixed'), (True, 'relook'))])

    def test_score_requires_exact_order_schema_no_extra_tools_and_new_response(self):
        for text, expected in [
            ('{"text_code":"fixture","image_codes":["1234","5678"]}', True),
            ('{"text_code":"fixture","image_codes":["5678","1234"]}', False),
            ('{"text_code":"fixture","image_codes":["MISSING"]}', False),
            ('{"text_code":"fixture","image_codes":["1234","5678"],"x":1}', False),
            ('{"text_code":"fixture","image_codes":[],"image_codes":["1234","5678"]}', False),
        ]:
            record = {'passed': True}
            bridge.judge(answer(text), record, 'fixture', ['1234', '5678'], 'old')
            self.assertEqual(record['passed'], expected)
            self.assertNotIn('1234', json.dumps(record))
            self.assertNotIn('fixture', json.dumps(record))
        for previous, extra in [('new', []), ('old', [{'type': 'function_call'}])]:
            value = answer('{"text_code":"fixture","image_codes":["1234","5678"]}')
            value['output'] += extra
            record = {'passed': True}
            bridge.judge(value, record, 'fixture', ['1234', '5678'], previous)
            self.assertFalse(record['passed'])

    def test_answer_classes_do_not_weaken_exact_scoring_or_persist_values(self):
        for text, images, text_class, image_class in [
            ('MISSING', ['MISSING'], 'missing', 'missing'),
            ('TEXT_CODE=fixture', ['5678', '1234'], 'copied_assignment', 'wrong_order'),
            ('fixture extra', ['9999', '5678'], 'expected_with_extra', 'wrong_value'),
            ('', [], 'empty', 'empty'),
            ('other', ['1234'], 'other', 'wrong_count'),
        ]:
            record = {'passed': True}
            bridge.judge(answer(json.dumps({'text_code': text, 'image_codes': images})),
                         record, 'fixture', ['1234', '5678'], 'old')
            self.assertFalse(record['passed'])
            self.assertEqual(record['textAnswerClass'], text_class)
            self.assertEqual(record['imageAnswerClass'], image_class)
            for private in ('fixture', '1234', '5678', '9999'):
                self.assertNotIn(private, json.dumps(record))

    def test_positional_diagnostics_are_bounded_and_never_contain_image_codes(self):
        record = {'passed': True}
        bridge.judge(answer(json.dumps({
            'text_code': 'fixture', 'image_codes': ['5678', '1234', 'MISSING', '9999', '1234']})),
            record, 'fixture', ['1234', '5678'], 'old')
        self.assertEqual(record['imageAnswerCount'], 5)
        self.assertEqual(record['imageAnswerSources'],
                         ['expected_image_1', 'expected_image_0', 'missing', 'other'])
        self.assertFalse(record['passed'])
        for private in ('fixture', '1234', '5678', '9999'):
            self.assertNotIn(private, json.dumps(record))

    def exercise(self, shape, ack='RECEIVED'):
        captured, calls = [], []

        def send(control, base, token, body, rows, stage):
            captured.append(copy.deepcopy(body))
            record = {'stage': stage, 'passed': True, 'serialAuditPassed': True}
            rows.append(record)
            if stage == 'call':
                return {'id': 'head', 'output': [{'type': 'function_call', 'call_id': 'call',
                        'name': 'read_observation', 'arguments': '{}'}]}, record
            if shape == 'relook' and stage == 'result':
                return answer(ack), record
            codes = (['MISSING'] if shape in ('failed', 'text_only') else
                     ['1234', '5678'] if shape == 'double' else ['1234'])
            text = 'MISSING' if shape == 'image_only' else 'TEXT_nonce'
            return answer(json.dumps({'text_code': text, 'image_codes': codes}), stage), record

        with patch.object(bridge, 'audited_request', side_effect=send), \
                patch.object(bridge.secrets, 'token_hex', return_value='nonce'), \
                patch.object(bridge.media, 'image', side_effect=[('1234', 'url-a'), ('5678', 'url-b')]):
            bridge.checks('unused', 'fixture', calls, 'model', control={},
                          format='PNG', stream=False, shape=shape)
        return captured, calls

    def test_matrix_does_not_send_expected_codes_as_text_or_retransmit_for_relook(self):
        for shape in ('double', 'mixed', 'image_only', 'failed', 'relook', 'text_only'):
            bodies, calls = self.exercise(shape)
            self.assertTrue(all(call['passed'] for call in calls))
            self.assertEqual([call['stage'] for call in calls], bridge.stages(shape))
            self.assertTrue(bodies[0]['stream'])
            self.assertFalse(bodies[1]['stream'])
            self.assertNotIn('1234', json.dumps(bodies))
            self.assertNotIn('5678', json.dumps(bodies))
            self.assertEqual(bodies[1]['input'][0]['is_error'], shape == 'failed')
            self.assertEqual(bodies[1]['previous_response_id'], 'head')
            parts = bodies[1]['input'][0]['output']
            self.assertEqual(sum(part['type'] == 'input_image' for part in parts),
                             2 if shape == 'double' else 0 if shape == 'text_only' else 1)
            if shape == 'relook':
                self.assertEqual(bodies[2]['previous_response_id'], 'new')
                self.assertEqual(bodies[2]['tools'], bodies[1]['tools'])
                self.assertNotIn('tool_choice', bodies[2])
                self.assertNotIn('url-a', json.dumps(bodies[2]))
                self.assertNotIn('TEXT_nonce', json.dumps(bodies[2]))
                self.assertTrue(calls[2]['noImageRetransmission'])
            if shape == 'failed':
                self.assertEqual(calls[1]['failureImageEvidence'],
                                 'model_observation_only_not_outbound_proof')

    def test_relook_cannot_pass_if_codes_are_disclosed_before_later_question(self):
        bodies, calls = self.exercise('relook', ack='RECEIVED 1234')
        self.assertEqual(len(bodies), 2)
        self.assertFalse(calls[-1]['passed'])
        self.assertFalse(calls[-1]['codesNotDisclosed'])

    def test_visible_content_includes_summaries_but_not_ids(self):
        value = answer('RECEIVED', response_id='1234')
        value['output'].append({'type': 'reasoning', 'id': '5678',
                                'summary': [{'type': 'summary_text', 'text': 'TEXT_nonce'}]})
        public = bridge.visible_text(value)
        self.assertIn('TEXT_nonce', public)
        self.assertNotIn('1234', public)
        self.assertNotIn('5678', public)

    def test_serial_audit_requires_unique_new_terminal_id_without_filtering_extra_rows(self):
        control = {'data': str(ROOT), 'credentialId': 'fixture'}
        body = {'stream': False, 'model': 'fixture'}
        row = {'id': 'only-new', 'status': 'completed'}

        def send(base, token, body, calls, stage):
            record = {'stage': stage, 'passed': True}
            calls.append(record)
            return {}, record

        for rows, expected in [([row], True), ([row, {**row, 'id': 'other'}], False)]:
            calls = []
            with patch.object(bridge.probe, 'audit', side_effect=[[], rows]), \
                    patch.object(bridge.replay, 'request', side_effect=send), \
                    patch.object(bridge.controls, 'audit_check', return_value=True):
                _, record = bridge.audited_request(control, 'unused', 'fixture', body, calls, 'call')
            self.assertEqual(record['serialAuditPassed'], expected)
            self.assertEqual(record['passed'], expected)
            self.assertTrue(record['wirePassed'])
            if expected:
                self.assertEqual(record['auditId'], 'only-new')
        with patch.object(bridge.controls, 'audit_check', return_value=True):
            self.assertFalse(bridge.audit_check(row, {'auditId': 'other', 'serialAuditPassed': True}, 'fixture'))
            self.assertFalse(bridge.audit_check(row, {'auditId': row['id'], 'serialAuditPassed': False}, 'fixture'))

    def test_transport_exception_is_recorded_without_secret_or_retry(self):
        calls = []
        with patch.object(bridge.probe, 'audit', return_value=[]), \
                patch.object(bridge.replay, 'request', side_effect=TimeoutError('secret')) as send:
            with self.assertRaises(TimeoutError):
                bridge.audited_request({'data': str(ROOT)}, 'unused', 'fixture',
                                       {'stream': True, 'model': 'model'}, calls, 'call')
        self.assertEqual(send.call_count, 1)
        self.assertEqual(calls[0]['failureClass'], 'TimeoutError')
        self.assertFalse(calls[0]['passed'])
        self.assertNotIn('secret', json.dumps(calls))

    def test_expected_rejection_is_classified_before_serial_audit(self):
        calls = []

        def request(base, token, body, rows, stage, **options):
            self.assertEqual(options, {'expected_error': 'dots_tool_results_mismatch', 'expected_status': 409})
            record = {'stage': stage, 'passed': True, 'expectedError': options['expected_error']}
            rows.append(record)
            return {}, record

        def check(row, record, credential):
            self.assertTrue(record['adapterRejection'])
            self.assertTrue(record['wirePassed'])
            return True

        with patch.object(bridge.probe, 'audit', side_effect=[[], [{'id': 'new', 'status': 'failed'}]]), \
                patch.object(bridge.replay, 'request', side_effect=request), \
                patch.object(bridge.controls, 'audit_check', side_effect=check):
            _, record = bridge.audited_request({'data': str(ROOT), 'credentialId': 'fixture'},
                                               'unused', 'fixture', {'stream': True}, calls, 'partial',
                                               expected_error='dots_tool_results_mismatch',
                                               adapter_rejection=True)
        self.assertTrue(record['passed'])
        self.assertTrue(record['serialAuditPassed'])
        with patch.object(bridge.replay, 'audit_check', return_value=True) as early:
            self.assertTrue(bridge.expected_audit({}, {'expectedError': 'dots_continuation_missing'}, 'fixture'))
            early.assert_called_once()


if __name__ == '__main__':
    unittest.main()
