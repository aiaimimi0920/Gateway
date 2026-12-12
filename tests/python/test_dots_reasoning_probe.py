"""Offline framing contracts for the opt-in live Dots reasoning probe."""
import importlib.util
import json
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('dots_reasoning_probe', ROOT / 'tools/probe-dots-reasoning.py')
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)


class ReasoningProbeTests(unittest.TestCase):
    def test_json_response(self):
        response = {'object': 'response', 'status': 'completed', 'output': []}
        self.assertEqual(probe.decode(json.dumps(response), False), (response, None))

    def test_sse_requires_terminal(self):
        self.assertEqual(probe.decode('data: {"type":"response.created"}\n\n', True), ({}, None))

    def test_sse_terminal_and_late_error(self):
        frames = [
            {'type': 'response.completed', 'response': {'status': 'completed'}},
            {'type': 'error', 'error': {'code': 'late_error'}},
        ]
        raw = ''.join('data: ' + json.dumps(frame) + '\n\n' for frame in frames)
        self.assertEqual(probe.decode(raw, True),
                         ({'status': 'completed'}, {'code': 'late_error'}))

    def test_sse_duplicate_terminal(self):
        raw = 'data: {"type":"response.completed","response":{}}\n\n'
        with self.assertRaises(ValueError):
            probe.decode(raw * 2, True)

    def test_summary_is_not_answer_text(self):
        value = {'output': [
            {'type': 'reasoning', 'summary': [{'type': 'summary_text', 'text': 'not answer'}]},
            {'type': 'message', 'content': [{'type': 'output_text', 'text': 'marker'}]},
        ]}
        self.assertEqual(probe.text(value), 'marker')

    def test_receipt_requires_owned_id_and_nonempty_summary(self):
        owned = {'type': 'reasoning', 'id': 'rs_resp_dots_fixture_0',
                 'summary': [{'type': 'summary_text', 'text': 'public summary'}]}
        foreign = {**owned, 'id': 'foreign'}
        empty = {**owned, 'summary': []}
        self.assertEqual(probe.receipts([owned, foreign, empty]), [owned])

    def test_rejection_audit_requires_zero_attempts(self):
        row = {'status': 'failed', 'routeAttemptCount': 0,
               'attemptedProviderIds': [], 'realCredentialRef': None, 'upstreamStatus': None,
               'providerAccountId': None, 'resolvedModel': None, 'requestedModel': 'fixture',
               'endpointKind': 'responses', 'stream': True,
               'errorCode': 'dots_continuation_missing'}
        call = {'expectedError': 'dots_continuation_missing', 'model': 'fixture', 'stream': True}
        self.assertTrue(probe.audit_check(row, call, 'dots-2'))
        self.assertFalse(probe.audit_check({**row, 'routeAttemptCount': 1}, call, 'dots-2'))
        self.assertFalse(probe.audit_check({**row, 'attemptedProviderIds': None}, call, 'dots-2'))

    def test_sse_tool_terminal_must_match_item_and_input_done(self):
        for kind, field, event in [('function_call', 'arguments', 'function_call_arguments'),
                                    ('custom_tool_call', 'input', 'custom_tool_call_input')]:
            item = {'id': 'tool', 'type': kind, field: 'opaque'}
            frames = [
                {'type': 'response.output_item.done', 'item': item},
                {'type': 'response.' + event + '.done', 'item_id': 'tool', field: 'opaque'},
                {'type': 'response.completed', 'response': {'status': 'completed', 'output': [item]}},
            ]
            wire = lambda values: ''.join('data: ' + json.dumps(frame) + '\n\n' for frame in values)
            self.assertIsNone(probe.decode(wire(frames), True)[1])
            with self.assertRaises(ValueError):
                probe.decode(wire(frames[1:]), True)
            frames[1][field] = 'changed'
            with self.assertRaises(ValueError):
                probe.decode(wire(frames), True)
            frames[1][field] = 'opaque'
            with self.assertRaises(ValueError):
                probe.decode(wire(frames[:2] + [frames[1], frames[2]]), True)
            frames[1]['type'] = ('response.custom_tool_call_input.done' if field == 'arguments'
                                else 'response.function_call_arguments.done')
            with self.assertRaises(ValueError):
                probe.decode(wire(frames), True)

    def test_sse_rejects_late_tool_frames(self):
        wire = ('data: {"type":"response.completed","response":{}}\n\n'
                'data: {"type":"response.output_item.done","item":{"id":"late"}}\n\n')
        with self.assertRaises(ValueError):
            probe.decode(wire, True)

    def test_queens_input_checks_every_diagonal(self):
        self.assertTrue(probe.valid_queens('{"placement":[1,3,6,8,2,4,9,7,5]}'))
        self.assertFalse(probe.valid_queens('{"placement":[1,2,3,4,5,6,7,8,9]}'))
        self.assertFalse(probe.valid_queens('{}'))


if __name__ == '__main__':
    unittest.main()
