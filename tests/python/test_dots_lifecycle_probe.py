"""Offline proof of finite terminal-close reads and empty tool result round trips."""
import importlib.util
import json
import pathlib
import unittest
from unittest.mock import Mock, patch

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('lifecycle', ROOT / 'tools/probe-dots-lifecycle.py')
lifecycle = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lifecycle)


class LifecycleTests(unittest.TestCase):
    def test_terminal_reader_never_polls_eof_and_handles_split_crlf(self):
        response = Mock()
        response.read1.side_effect = [
            b'data: {"content":"[DONE]"}\n\n',
            b'data: [DO', b'NE]\r\n\r', b'\n',
            AssertionError('Must not poll EOF')]
        raw = lifecycle.read_terminal(response)
        self.assertTrue(raw.endswith('data: [DONE]\r\n\r\n'))
        self.assertEqual(response.read1.call_count, 4)

    def test_uncommitted_done_and_premature_eof_fail(self):
        response = Mock()
        response.read1.side_effect = [b'data: [DONE]\n', b'']
        with self.assertRaises(ValueError):
            lifecycle.read_terminal(response)

    def test_terminal_close_releases_socket_and_connection(self):
        connection, response = Mock(), Mock()
        connection.getresponse.return_value = response
        response.status = 200
        response.read1.side_effect = [b'data: [DONE]\n\n', AssertionError('EOF')]
        with patch.object(lifecycle.probe.wire_checks, 'connect', return_value=connection):
            lifecycle.close_after_done('unused', 'fixture', {})
        self.assertEqual(response.read1.call_count, 1)
        connection.sock.shutdown.assert_called_once()
        response.close.assert_called_once()
        connection.close.assert_called_once()

    def test_empty_shapes_are_sent_without_synthetic_body_and_markers_are_private(self):
        captured = []

        def request(base, token, body, calls, stage):
            captured.append(json.loads(json.dumps(body)))
            record = {'stage': stage, 'passed': True}
            calls.append(record)
            step = stage.rsplit('_', 1)[-1]
            if step == 'success':
                marker = body['input'][-1]['output']
                output = [{'type': 'message', 'content': [{'type': 'output_text', 'text': marker}]}]
            else:
                retry = step == 'retry'
                output = [{'type': 'function_call', 'namespace': 'beta' if retry else 'alpha',
                           'name': 'lookup', 'call_id': 'call_' + str(len(calls)),
                           'arguments': json.dumps({'path': 'retry' if retry else 'first'})}]
            return {'id': 'response_' + str(len(calls)), 'output': output}, record

        calls = []
        with patch.object(lifecycle.replay, 'request', side_effect=request):
            lifecycle.empty_checks('unused', 'fixture', calls, 'model')
        self.assertEqual([call['stage'] for call in calls], lifecycle.STAGES[3:])
        self.assertTrue(all(call['passed'] for call in calls))
        for index, (kind, output) in enumerate(lifecycle.EMPTY_OUTPUTS):
            result = captured[index * 3 + 1]['input'][-1]
            self.assertIs(result['is_error'], True)
            if kind == 'missing':
                self.assertNotIn('output', result)
            else:
                self.assertEqual(result['output'], output)
        self.assertNotIn('DOTS_EMPTY_', json.dumps(calls))

    def test_failure_stops_before_success_and_other_shapes(self):
        def request(base, token, body, calls, stage):
            record = {'stage': stage, 'passed': False}
            calls.append(record)
            return {}, record
        calls = []
        with patch.object(lifecycle.replay, 'request', side_effect=request):
            lifecycle.empty_checks('unused', 'fixture', calls, 'model')
        self.assertEqual(len(calls), 1)


if __name__ == '__main__':
    unittest.main()
