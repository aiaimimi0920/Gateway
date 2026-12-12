"""Offline campaign safety, completion and extended-scenario checks."""
import importlib.util
import json
import pathlib
import unittest
from unittest.mock import patch, Mock

ROOT = pathlib.Path(__file__).resolve().parents[2]


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools' / (name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


scenarios = load('probe-dots-scenarios')
depth, controls, cancel = scenarios.depth, scenarios.controls, scenarios.cancellation
keys = load('probe-dots-campaign-keys')
wire = controls.probe.wire_checks


class ExtendedTests(unittest.TestCase):
    def test_strict_sse_needs_committed_events(self):
        for raw in ('data: [DONE]', 'data: {}\ndata: [DONE]\n'):
            with self.assertRaises(ValueError):
                wire.frames(raw)
        self.assertEqual(wire.frames('data: one\r\ndata: two\r\n\r\n'), ['one\ntwo'])

    def test_missing_lifecycle_response_is_rejected(self):
        raw = ('data: {"type":"response.created","sequence_number":0}\n\n'
               'data: {"type":"response.completed","sequence_number":1,'
               '"response":{"id":"r","model":"m","output":[]}}\n\n')
        with self.assertRaises(ValueError):
            wire.validate_responses(raw, {'id': 'r', 'model': 'm', 'output': []})

    def test_extended_plan_has_exact_completion_contracts(self):
        jobs = scenarios.plan({'data': 'unused'}, 'other', 2)
        self.assertEqual(len(jobs), 40)
        self.assertEqual(len({job[0] for job in jobs}), 40)
        for _, _, _, options in jobs:
            expected = options['result_check'].keywords['expected']
            calls = [{'stage': stage} for stage in expected]
            self.assertTrue(options['result_check'](calls))
            self.assertFalse(options['result_check'](calls[:-1]))
            self.assertFalse(options['result_check'](calls + calls[:1]))

    def test_unbound_images_cover_protocol_stream_and_failure_without_leaking_fixture(self):
        media = scenarios.media
        for fail_first in (False, True):
            captured, calls = [], []

            def send(base, token, body, rows, stage, **options):
                captured.append((body, options))
                record = {'stage': stage, 'passed': not fail_first}
                rows.append(record)
                return {}, record

            with patch.object(media, 'image', return_value=('1234', 'fixture-image-url')), \
                    patch.object(media.replay, 'request', side_effect=send), \
                    patch.object(media.controls, 'chat', side_effect=send):
                media.unbound_history('unused', 'fixture', calls, 'fixture-model')
            expected = 1 if fail_first else 8
            self.assertEqual(len(captured), expected)
            self.assertEqual([row['stage'] for row in calls], media.UNBOUND_STAGES[:expected])
            for body, options in captured:
                self.assertNotIn('previous_response_id', body)
                self.assertIn('fixture-image-url', json.dumps(body))
                self.assertNotIn('1234', json.dumps(body))
                self.assertEqual(options['expected_error'], 'dots_tool_image_history_unbound')
                output = body.get('input', body.get('messages'))[2]
                self.assertIs(type(output['is_error']), bool)
            self.assertNotIn('fixture-image-url', json.dumps(calls))

    def test_audit_retains_only_fixed_new_guard_codes(self):
        probe = scenarios.media.replay.probe
        for code in ('dots_tool_image_history_unbound', 'dots_turn_limit', 'PRIVATE_UPSTREAM_CODE'):
            db = Mock()
            db.execute.return_value.fetchall.return_value = [
                (json.dumps({'routeTrace': {'errorCode': code}}),)]
            with patch.object(probe.sqlite3, 'connect', return_value=db):
                row = probe.audit(ROOT / 'target' / 'offline-fixture')[0]
            self.assertEqual(row['errorCode'], None if code.startswith('PRIVATE') else code)
            db.close.assert_called_once()

    def test_depth_keeps_full_history_only_at_midpoint(self):
        captured = []
        def request(base, token, body, calls, stage, expected_error=None, expected_status=409):
            captured.append(json.loads(json.dumps(body)))
            marker = captured[0]['input'][0]['content'].split(': ')[-1]
            value = {'id': 'response_' + str(len(calls)), 'output': [
                {'type': 'message', 'content': [{'type': 'output_text', 'text': marker}]}]}
            record = {'stage': stage, 'passed': True}
            calls.append(record)
            return value, record
        calls = []
        with patch.object(depth.replay, 'request', side_effect=request):
            depth.depth('unused', 'fixture', calls, 'model')
        self.assertTrue(depth.stages(calls, depth.DEPTH))
        self.assertTrue(all(call['passed'] for call in calls))
        self.assertEqual([len(body['input']) for body in captured[:11]], [1] * 5 + [11, 11] + [1] * 4)
        self.assertNotIn('DOTS_DEPTH_', json.dumps(captured[1]['input']))
        self.assertEqual(captured[6]['previous_response_id'], 'response_4')

    def test_delegation_keeps_original_context_and_stops_on_invalid_head(self):
        for bad in (True, False):
            calls, captured = [], []

            def request(base, token, body, rows, stage, expected_error=None, expected_status=409):
                captured.append(json.loads(json.dumps(body)))
                record = {'stage': stage, 'passed': True}
                rows.append(record)
                if expected_error:
                    self.assertEqual((expected_error, expected_status), ('dots_unsupported_request', 400))
                    return {}, record
                note = body['input'][1]
                self.assertNotIn('call_id', note)
                marker = note['output'].split('exactly ')[1].split(' ')[0]
                return {'id': 7 if bad else f'resp_{len(rows)}', 'output': [
                    {'type': 'message', 'content': [{'type': 'output_text', 'text': marker}]}]}, record

            with patch.object(depth.replay, 'request', side_effect=request):
                depth.delegation('unused', 'fixture', calls, 'model')
            self.assertEqual(len(calls), 2 if bad else 6)
            self.assertNotIn('DOTS_NOTE_', json.dumps(calls))
            if bad:
                self.assertFalse(calls[-1]['passed'])
            else:
                self.assertTrue(depth.stages(calls, depth.DELEGATION))
                self.assertTrue(all(c['passed'] for c in calls))
                for index in (2, 5):
                    self.assertEqual(captured[index]['input'][:2], captured[index - 1]['input'])
                    self.assertEqual(captured[index]['previous_response_id'], f'resp_{index}')
                    self.assertNotEqual(captured[index]['stream'], captured[index - 1]['stream'])

    def test_exact_rejects_reused_id_and_extra_tool(self):
        value = {'id': 'old', 'output': [{'type': 'message', 'content': [
            {'type': 'output_text', 'text': 'expected'}]}, {'type': 'function_call'}]}
        record = {'passed': True}
        self.assertFalse(depth.exact(value, record, 'expected', {'old'}))

    def test_duplicate_schema_keys_are_not_hidden_by_parser(self):
        with self.assertRaises(ValueError):
            json.loads('{"marker":"wrong","marker":"right"}', object_pairs_hook=controls.unique_object)

    def test_hidden_public_usage_still_requires_internal_usage(self):
        call = {'requireAuditUsage': True}
        with patch.object(controls.probe, 'audit_matches', return_value=True):
            self.assertFalse(controls.audit_check({}, call, 'credential'))
            self.assertTrue(controls.audit_check(
                {'promptTokens': 7, 'completionTokens': 3, 'totalTokens': 10}, call, 'credential'))

    def test_ambiguous_key_creation_is_not_reported_clean(self):
        with patch.object(keys, 'selected', return_value=[]):
            self.assertFalse(keys.revoke(Mock(), {}, ['attempted']))

    def test_revoke_continues_after_one_failure_and_verifies_readback(self):
        rows = [{'id': 'one', 'displayName': 'a', 'status': 'active'},
                {'id': 'two', 'displayName': 'b', 'status': 'active'}]
        probe = Mock()
        probe.json_request.side_effect = [ConnectionError(), {}]
        final = [{**row, 'status': 'revoked'} for row in rows]
        with patch.object(keys, 'selected', side_effect=[rows, final]):
            self.assertTrue(keys.revoke(probe, {'base': 'unused', 'admin': 'fixture'}, ['a', 'b']))
        self.assertEqual(probe.json_request.call_count, 2)
        with patch.object(keys, 'selected', return_value=rows):
            self.assertFalse(keys.revoke(probe, {'base': 'unused', 'admin': 'fixture'}, ['a', 'b']))

    def test_cancel_audit_cannot_accept_completion(self):
        row = {'status': 'completed', 'terminationReason': 'stream_consumer_closed'}
        self.assertFalse(cancel.audit_check(row, {'expectedCancellation': True}, 'fixture'))

    def test_media_classification_does_not_confuse_explanation_with_exact_answer(self):
        for text, expected in [('1234', 'exact_digits'), ('5678', 'other_four_digits'),
                               ('The digits are 1234.', 'expected_digits_with_extra_text'),
                               ('unable to comply', 'other_text'), ('', 'empty')]:
            value = {'id': 'new', 'output': [{'type': 'message', 'content': [
                {'type': 'output_text', 'text': text}]}]}
            record = {'passed': True}
            scenarios.media.classify(value, record, '1234', {'old'})
            self.assertEqual(record['answerClass'], expected)
            self.assertEqual(record['passed'], expected == 'exact_digits')
            if text and text.isdigit():
                self.assertNotIn(text, json.dumps(record))


if __name__ == '__main__':
    unittest.main()
