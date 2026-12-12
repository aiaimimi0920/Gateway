"""Loopback transport and strict public lifecycle regression checks; no live account."""
import copy
import importlib.util
import json
import os
import pathlib
import socketserver
import threading
import time
import unittest
from unittest.mock import patch

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('wire', ROOT / 'tools/probe-dots-wire.py')
wire = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wire)


def sse(values):
    return ''.join('data: ' + (value if isinstance(value, str) else json.dumps(value)) + '\n\n'
                   for value in values)


def chat():
    def frame(choices, **extra):
        return {'id': 'response', 'model': 'model', 'choices': choices, **extra}
    return [
        frame([{'index': 0, 'delta': {'content': 'ok'}, 'finish_reason': None}]),
        frame([{'index': 0, 'delta': {}, 'finish_reason': 'stop'}]),
        frame([], usage={'prompt_tokens': 1, 'completion_tokens': 1, 'total_tokens': 2}),
        '[DONE]',
    ]


def responses():
    item = {'id': 'message', 'type': 'message', 'content': [{'type': 'output_text', 'text': 'ok'}]}
    terminal = {'id': 'response', 'model': 'model', 'status': 'completed', 'output': [item]}
    frames = [
        {'type': 'response.created', 'response': {**terminal, 'status': 'in_progress', 'output': []}},
        {'type': 'response.output_text.delta', 'item_id': 'message', 'content_index': 0, 'delta': 'ok'},
        {'type': 'response.output_text.done', 'item_id': 'message', 'content_index': 0, 'text': 'ok'},
        {'type': 'response.output_item.done', 'item': item},
        {'type': 'response.completed', 'response': terminal},
    ]
    return [{**frame, 'sequence_number': index} for index, frame in enumerate(frames)], terminal


class WireTests(unittest.TestCase):
    def test_campaign_deadline_caps_each_request(self):
        with patch.dict(os.environ, {'DOTS_PROBE_DEADLINE_MONOTONIC': '105'}):
            with patch.object(wire.time, 'monotonic', return_value=100):
                self.assertEqual(wire.bounded_timeout(90), 5)
                self.assertEqual(wire.bounded_timeout(2), 2)
            with patch.object(wire.time, 'monotonic', return_value=105):
                with self.assertRaises(TimeoutError):
                    wire.http('http://127.0.0.1:1', '/', 'fixture')
        with patch.dict(os.environ, {'DOTS_PROBE_DEADLINE_MONOTONIC': 'nan'}):
            with self.assertRaises(TimeoutError):
                wire.bounded_timeout(90)

    def test_chat_validates_requested_usage(self):
        wire.validate_chat(sse(chat()), 'model')
        wire.validate_chat(sse(chat()[:2] + ['[DONE]']), 'model', False)
        with self.assertRaises(ValueError):
            wire.validate_chat(sse(chat()), 'model', False)

    def test_chat_rejects_order_identity_and_duplicates(self):
        mutations = [
            lambda v: v.insert(2, v[1]),
            lambda v: v.insert(3, v[2]),
            lambda v: v.append(v[0]),
            lambda v: v[1].update(id='changed'),
            lambda v: v[1].update(model='changed'),
            lambda v: v.insert(1, '[DONE]'),
            lambda v: v.pop(1),
            lambda v: v[0]['choices'][0]['delta'].update(tool_calls=[{}]),
        ]
        for mutation in mutations:
            values = chat()
            mutation(values)
            with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                wire.validate_chat(sse(values), 'model')

    def test_responses_validates_text_and_items(self):
        values, terminal = responses()
        wire.validate_responses(sse(values), terminal)

    def test_responses_rejects_sequence_identity_and_content_drift(self):
        mutations = [
            lambda v: v[1].update(sequence_number=99),
            lambda v: v[0]['response'].update(id='changed'),
            lambda v: v[0]['response'].update(model='changed'),
            lambda v: v[1].update(delta='changed'),
            lambda v: v[2].update(text='changed'),
            lambda v: v[2].update(type='response.created'),
            lambda v: v[3]['item'].update(id='extra'),
        ]
        for mutation in mutations:
            values, terminal = responses()
            terminal = copy.deepcopy(terminal)
            mutation(values)
            with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                wire.validate_responses(sse(values), terminal)

    def test_loopback_only_and_close_failed_request(self):
        for base in ('https://127.0.0.1:42', 'http://example.com', 'http://127.0.0.1/path',
                     'http://user@127.0.0.1', 'http://127.0.0.1?query'):
            with self.assertRaises(RuntimeError):
                wire.http(base, '/', 'fixture')
        with patch.object(wire, 'HTTPConnection') as connection:
            connection.return_value.request.side_effect = ConnectionError()
            with self.assertRaises(ConnectionError):
                wire.connect('http://127.0.0.1:42', '/', 'fixture', None, 1)
            connection.return_value.close.assert_called_once()

    def exercise(self, payload, slow=False, timeout=2):
        class Handler(socketserver.BaseRequestHandler):
            def handle(self):
                self.request.recv(8192)
                self.request.sendall(payload)
                if slow:
                    try:
                        for _ in range(100):
                            self.request.sendall(b'x')
                            time.sleep(0.02)
                    except OSError:
                        pass
        with socketserver.TCPServer(('127.0.0.1', 0), Handler) as server:
            thread = threading.Thread(target=server.handle_request, daemon=True)
            thread.start()
            started = time.monotonic()
            result = wire.http(f'http://127.0.0.1:{server.server_address[1]}',
                               '/', 'fixture', timeout=timeout)
            elapsed = time.monotonic() - started
            thread.join(3)
            return result, elapsed

    def test_complete_and_truncated_content_length(self):
        for length, complete in [(2, True), (10, False)]:
            result, _ = self.exercise(f'HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\nok'.encode())
            self.assertEqual(result[:3], (200, 'ok', complete))

    def test_does_not_follow_redirect(self):
        result, _ = self.exercise(b'HTTP/1.1 302 Found\r\nLocation: http://example.com/'
                                  b'\r\nContent-Length: 0\r\n\r\n')
        self.assertEqual(result[0], 302)

    def test_continuous_bytes_cannot_extend_deadline(self):
        result, elapsed = self.exercise(b'HTTP/1.1 200 OK\r\nContent-Length: 10000\r\n\r\n',
                                        slow=True, timeout=0.15)
        self.assertFalse(result[2])
        self.assertLess(elapsed, 1)

    def test_campaign_plan_is_finite(self):
        spec = importlib.util.spec_from_file_location('campaign', ROOT / 'tools/probe-dots-campaign.py')
        campaign = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(campaign)
        plan = campaign.plan(3)
        self.assertEqual(len(plan), 18)
        self.assertEqual(len(set(plan)), 18)


if __name__ == '__main__':
    unittest.main()
