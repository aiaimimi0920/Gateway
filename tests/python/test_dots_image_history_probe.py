"""Offline safeguards for staged history versus explicit image controls."""
import copy
import importlib.util
import json
import pathlib
import unittest
from unittest.mock import patch

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('history', ROOT / 'tools/probe-dots-image-history.py')
history = importlib.util.module_from_spec(spec)
spec.loader.exec_module(history)


def message(text, response_id):
    return {'id': response_id, 'output': [{'type': 'message', 'content': [
        {'type': 'output_text', 'text': text}]}]}


class HistoryImageProbeTests(unittest.TestCase):
    def exercise(self, shape, *, answer='1234', ack='RECEIVED', first_text=''):
        requests, calls = [], []

        def send(control, base, token, body, rows, stage):
            requests.append(copy.deepcopy(body))
            record = {'stage': stage, 'passed': True, 'wirePassed': True, 'serialAuditPassed': True}
            rows.append(record)
            if stage == 'call':
                output = [{'type': 'function_call', 'namespace': 'alpha', 'name': 'lookup',
                           'call_id': 'call-first', 'arguments': '{"path":"first"}'}]
                if first_text:
                    output += message(first_text, 'unused')['output']
                return {'id': 'head-call', 'output': output}, record
            if stage == 'ack':
                return message(ack, 'head-ack'), record
            return message(json.dumps({'text_code': 'MISSING', 'image_codes': [answer]}),
                           'head-history'), record

        with patch.object(history.bridge, 'audited_request', side_effect=send):
            history.checks('unused', 'fixture', calls, 'model', control={},
                           format='JPEG', stream=True, shape=shape,
                           image_samples=[('1234', 'fixture-url')])
        return requests, calls

    def test_plan_is_bounded_and_pairs_same_format_and_transport(self):
        jobs = history.plan(3, ['sol', 'astra'], ['JPEG', 'PNG'])
        self.assertEqual(len(jobs), 12)
        self.assertEqual(sum(len(history.stages(j[-1])) for j in jobs), 36)
        for left, right in zip(jobs[::2], jobs[1::2]):
            self.assertEqual(left[:-1], right[:-1])
            self.assertEqual((left[-1], right[-1]), history.SHAPES)

    def test_staged_history_preserves_delta_ack_full_review_and_strict_score(self):
        for shape in history.SHAPES:
            requests, calls = self.exercise(shape)
            self.assertEqual([c['stage'] for c in calls], history.stages(shape))
            self.assertTrue(all(c['passed'] for c in calls))
            self.assertEqual(requests[1]['previous_response_id'], 'head-call')
            self.assertEqual(requests[2]['previous_response_id'], 'head-ack')
            self.assertEqual(len(requests[1]['input']), len(requests[0]['input']))
            self.assertIn('fixture-url', json.dumps(requests[2]['input'][:-1]))
            content = requests[2]['input'][-1]['content']
            self.assertEqual(content[0]['text'], history.QUESTION)
            self.assertEqual(len(content), 2 if shape == 'explicit_user_image' else 1)
            for request in requests[1:]:
                for field in ('tools', 'parallel_tool_calls', 'reasoning', 'model'):
                    self.assertEqual(request[field], requests[0][field])
                self.assertEqual(request['input'][0], requests[0]['input'][0])
            self.assertNotIn('1234', json.dumps(requests))
            self.assertNotIn('fixture-url', json.dumps(calls))
            self.assertNotIn('1234', json.dumps(calls))

    def test_missing_and_wrong_images_remain_failures(self):
        for shape in history.SHAPES:
            for answer in ('MISSING', '9999'):
                _, calls = self.exercise(shape, answer=answer)
                self.assertFalse(calls[-1]['passed'])
                self.assertTrue(calls[-1]['wirePassed'])
                self.assertNotIn(answer if answer != 'MISSING' else '1234', json.dumps(calls))

    def test_disclosure_stops_before_review(self):
        for options, count in [({'first_text': '1234'}, 1), ({'ack': 'RECEIVED 1234'}, 2)]:
            requests, calls = self.exercise('staged_history', **options)
            self.assertEqual(len(requests), count)
            self.assertFalse(calls[-1]['passed'])
            self.assertNotIn('1234', json.dumps(calls))
            self.assertTrue(all(c['diagnosticOnlyNotOriginalMatrix'] for c in calls))
            self.assertTrue(all(c['imageScenario'] == 'staged_history' for c in calls))

    def test_unknown_shape_or_missing_pair_is_rejected(self):
        with self.assertRaises(ValueError):
            history.stages('unknown')
        with self.assertRaises(ValueError):
            history.checks('unused', 'fixture', [], 'model', control={},
                           format='JPEG', stream=True, shape='staged_history')


if __name__ == '__main__':
    unittest.main()
