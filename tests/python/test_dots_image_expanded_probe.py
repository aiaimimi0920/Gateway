"""Offline contract checks before the explicitly authorized expanded live matrix."""
import copy
import importlib.util
import json
import pathlib
import unittest
from unittest.mock import patch

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('expanded', ROOT / 'tools/probe-dots-image-expanded.py')
expanded = importlib.util.module_from_spec(spec)
spec.loader.exec_module(expanded)
CODES = ['1234', '5678', '2468', '1357']
URLS = ['fixture-image-a', 'fixture-image-b', 'fixture-image-c', 'fixture-image-d']


def function(namespace, call_id):
    return {'type': 'function_call', 'name': 'lookup', 'namespace': namespace,
            'call_id': call_id, 'arguments': json.dumps({
                'path': 'first' if namespace == 'alpha' else 'retry'})}


def message(text, response_id):
    return {'id': response_id, 'output': [{'type': 'message', 'content': [
        {'type': 'output_text', 'text': text}]}]}


class ExpandedImageProbeTests(unittest.TestCase):
    def exercise(self, shape, *, wrong_result=False, ack='RECEIVED', single_batch=False,
                 head_id='head-call', second_id='head-second', first_text='', wrong_history=False,
                 ack_id='head-ack', history_id='response-history'):
        requests, rows = [], []

        def send(control, base, token, body, calls, stage, **options):
            requests.append((stage, copy.deepcopy(body), options))
            record = {'stage': stage, 'passed': True, 'wirePassed': True, 'serialAuditPassed': True}
            calls.append(record)
            if options.get('expected_error'):
                record['expectedError'] = options['expected_error']
                return {}, record
            if stage == 'call':
                tools = [function('alpha', 'alpha-first')]
                if shape.startswith('batch_') and not single_batch:
                    tools.insert(0, function('beta', 'beta-first'))
                if shape == 'custom_history':
                    tools = [{'type': 'custom_tool_call', 'name': 'probe_step',
                              'call_id': 'custom-first', 'input': 'first:中文'}]
                if first_text:
                    tools += message(first_text, 'unused')['output']
                return {'id': head_id, 'output': tools}, record
            if stage in ('retry_call', 'new_call'):
                return {'id': second_id, 'output': [function('beta', 'beta-second')]}, record
            if stage == 'ack':
                return message(ack, ack_id), record
            codes = (CODES[:4] if shape == 'namespace_four' else
                     [CODES[0], 'MISSING'] if shape == 'batch_mixed_failure' else
                     CODES[:2] if shape == 'batch_reversed' else
                     CODES[1:2] if shape == 'failure_retry' or
                     (shape == 'thread_history' and stage == 'result') else CODES[:1])
            if (wrong_result and stage == 'result') or (wrong_history and stage == 'history'):
                codes = ['9999']
            return message(json.dumps({'text_code': 'MISSING', 'image_codes': codes}),
                           history_id if stage == 'history' else 'response-' + stage), record

        with patch.object(expanded.bridge, 'audited_request', side_effect=send), \
                patch.object(expanded.bridge.media, 'image', side_effect=list(zip(CODES, URLS))):
            expanded.checks('unused', 'fixture', rows, 'gpt-6.2-sol', control={},
                            format='JPEG', stream=True, shape=shape)
        return requests, rows

    def test_plan_is_finite_and_alternates_formats_and_transports(self):
        jobs = expanded.plan(3, ['gpt-6.2-sol', 'gpt-6-astra'], ['JPEG', 'PNG'])
        self.assertEqual(len(jobs), 36)
        self.assertEqual(sum(len(expanded.stages(j[-1])) for j in jobs), 120)
        for shape in expanded.SHAPES:
            selected = [j for j in jobs if j[-1] == shape]
            self.assertEqual({j[2] for j in selected}, {'JPEG', 'PNG'})
            self.assertEqual({j[3] for j in selected}, {False, True})

    def test_selected_plan_preserves_cells_and_rejects_unknown_scenarios(self):
        shapes = ['batch_reversed', 'thread_history', 'batch_mixed_failure']
        full = expanded.plan(3, ['gpt-6.2-sol'], ['JPEG', 'PNG'])
        subset = expanded.plan(3, ['gpt-6.2-sol'], ['JPEG', 'PNG'], shapes)
        self.assertEqual(subset, [job for job in full if job[-1] in shapes])
        self.assertEqual(sum(len(expanded.stages(j[-1])) for j in subset), 36)
        for invalid in ([], ['unknown']):
            with self.assertRaises(ValueError):
                expanded.plan(1, ['model'], ['PNG'], invalid)

    def test_all_shapes_keep_codes_out_of_text_and_require_complete_stages(self):
        for shape in expanded.SHAPES:
            requests, rows = self.exercise(shape)
            self.assertEqual([r['stage'] for r in rows], expanded.stages(shape))
            self.assertTrue(all(r['passed'] for r in rows), shape)
            serialized = json.dumps(requests)
            for code in CODES:
                self.assertNotIn(code, serialized)
            for private in CODES + URLS:
                self.assertNotIn(private, json.dumps(rows))

    def test_four_images_retain_attachment_order_and_mixed_formats(self):
        requests, rows = self.exercise('namespace_four')
        output = requests[-1][1]['input'][-1]
        self.assertEqual([part['image_url'] for part in output['output']], URLS)
        self.assertEqual(rows[-1]['fixtureImageFormats'], ['JPEG', 'PNG', 'JPEG', 'PNG'])
        self.assertEqual(rows[-1]['expectedSuccessfulImages'], 4)

    def test_custom_wrong_type_rejects_then_exact_anchored_full_history_recovers(self):
        requests, rows = self.exercise('custom_history')
        initial, wrong, valid = [request for _, request, _ in requests]
        self.assertEqual(wrong['input'][-1]['type'], 'function_call_output')
        self.assertEqual(valid['input'][-1]['type'], 'custom_tool_call_output')
        self.assertEqual(wrong['previous_response_id'], valid['previous_response_id'])
        self.assertEqual(valid['input'][:len(initial['input'])], initial['input'])
        self.assertEqual(valid['input'][-2]['input'], 'first:中文')
        self.assertTrue(requests[1][2]['adapter_rejection'])
        self.assertTrue(rows[-1]['fullHistoryWithExplicitHead'])

    def test_batch_is_reversed_relative_to_actual_call_order_after_refusals(self):
        requests, rows = self.exercise('batch_reversed')
        self.assertEqual([r['call_id'] for r in requests[-1][1]['input'][-2:]],
                         ['alpha-first', 'beta-first'])
        partial = [item for item in requests[1][1]['input']
                   if item.get('type') in ('function_call_output', 'custom_tool_call_output')]
        self.assertEqual(len(partial), 1)
        self.assertEqual(requests[1][2]['expected_status'], 409)
        self.assertEqual(requests[1][2]['expected_error'], 'dots_tool_results_mismatch')
        duplicate = requests[2][1]['input'][-2:]
        self.assertEqual(duplicate[0], duplicate[1])
        self.assertEqual(requests[2][2]['expected_status'], 400)
        self.assertTrue(requests[1][2]['adapter_rejection'])
        self.assertFalse(requests[2][2]['adapter_rejection'])
        self.assertEqual({r[1]['previous_response_id'] for r in requests[1:]}, {'head-call'})
        self.assertTrue(rows[-1]['resultsReverseObservedCallOrder'])

    def test_missing_parallel_precondition_never_fabricates_second_call(self):
        requests, rows = self.exercise('batch_reversed', single_batch=True)
        self.assertEqual(len(requests), 1)
        self.assertFalse(rows[0]['parallelBatchObserved'])
        self.assertFalse(rows[0]['passed'])

    def test_failed_image_is_still_original_tool_data_and_not_a_user_message(self):
        requests, rows = self.exercise('batch_mixed_failure')
        outputs = requests[-1][1]['input'][-2:]
        self.assertFalse(outputs[0]['is_error'])
        self.assertTrue(outputs[1]['is_error'])
        self.assertEqual(outputs[1]['output'][0]['image_url'], URLS[1])
        self.assertEqual(rows[-1]['expectedSuccessfulImages'], 1)
        self.assertEqual(rows[-1]['failureImageEvidence'], 'model_observation_only_not_outbound_proof')

    def test_retry_uses_distinct_call_and_only_new_successful_image(self):
        requests, rows = self.exercise('failure_retry')
        failed, recovered = requests[1][1]['input'][-1], requests[2][1]['input'][-1]
        self.assertTrue(failed['is_error'])
        self.assertEqual(failed['output'], [{'type': 'input_image', 'image_url': URLS[0]}])
        self.assertNotEqual(failed['call_id'], recovered['call_id'])
        self.assertEqual(recovered['call_id'], 'beta-second')
        self.assertEqual(recovered['output'][0]['image_url'], URLS[1])
        self.assertTrue(rows[1]['uniqueCallId'])
        self.assertTrue(rows[1]['validResponseId'])

    def test_history_has_explicit_anchor_then_stale_refusal_does_not_change_latest(self):
        requests, rows = self.exercise('thread_history')
        history = requests[2][1]
        self.assertEqual(history['previous_response_id'], 'head-ack')
        self.assertIn(URLS[0], json.dumps(history['input']))
        self.assertEqual(rows[2]['imageObservation'], 'history')
        self.assertEqual(rows[2]['upstreamThreadAndImageRetransmission'], 'not_directly_observed')
        self.assertNotIn(URLS[0], json.dumps(requests[3][1]))
        self.assertEqual(requests[4][1]['previous_response_id'], 'head-call')
        self.assertEqual(requests[5][1]['previous_response_id'], 'head-second')
        self.assertEqual(requests[4][1]['input'], requests[5][1]['input'])
        self.assertNotIn('adapter_rejection', requests[4][2])
        self.assertTrue(rows[-1]['priorImageAbsentFromPublicAnswer'])

    def test_history_ack_disclosure_stops_before_history_question(self):
        requests, rows = self.exercise('thread_history', ack='RECEIVED 1234')
        self.assertEqual(len(requests), 2)
        self.assertFalse(rows[-1]['codesAbsentFromPublicTerminal'])
        self.assertFalse(rows[-1]['passed'])

    def test_history_invalid_terminal_identity_never_anchors_followup(self):
        for field, previous, count in [('ack_id', 'head-call', 2), ('history_id', 'head-ack', 3)]:
            for bad in (None, '', ' ', 7, previous):
                requests, rows = self.exercise('thread_history', **{field: bad})
                self.assertEqual(len(requests), count)
                self.assertFalse(rows[-1]['newResponseId'])
                self.assertFalse(rows[-1]['passed'])

    def test_bad_head_or_reused_retry_head_stops_before_result(self):
        for shape in expanded.SHAPES:
            for bad in (None, '', ' ', 7):
                requests, rows = self.exercise(shape, head_id=bad)
                self.assertEqual(len(requests), 1)
                self.assertFalse(rows[0]['passed'])
        requests, rows = self.exercise('failure_retry', second_id='head-call')
        self.assertEqual(len(requests), 2)
        self.assertFalse(rows[-1]['validResponseId'])

    def test_bad_call_ids_never_reach_result_submission(self):
        for bad in (7, '', ' '):
            row = {'passed': True}
            head = {'id': 'valid', 'output': [function('alpha', bad), function('beta', 'b')]}
            self.assertIsNone(expanded.batch_calls(head, row))
            self.assertFalse(row['passed'])
            row = {'passed': True}
            self.assertIsNone(expanded.tool_call(
                {'id': 'valid', 'output': [function('alpha', bad)]}, False, False, row))
            self.assertFalse(row['passed'])
        row = {'passed': True}
        self.assertIsNone(expanded.batch_calls(
            {'id': 'valid', 'output': [function('alpha', 'same'), function('beta', 'same')]}, row))

    def test_first_head_disclosure_is_not_replayed_as_history(self):
        requests, rows = self.exercise('thread_history', first_text='1234')
        self.assertEqual(len(requests), 1)
        self.assertFalse(rows[0]['codesAbsentFromPublicTerminal'])
        self.assertNotIn('1234', json.dumps(rows))

    def test_history_semantic_miss_does_not_skip_independent_latest_head_recovery(self):
        requests, rows = self.exercise('thread_history', wrong_history=True)
        self.assertEqual([r['stage'] for r in rows], expanded.stages('thread_history'))
        self.assertFalse(rows[2]['passed'])
        self.assertTrue(rows[-1]['passed'])
        self.assertNotIn('9999', json.dumps(requests[3:]))

    def test_continuations_keep_signature_fields_and_instruction_context(self):
        for shape in expanded.SHAPES:
            requests, _ = self.exercise(shape)
            initial = requests[0][1]
            for _, request, _ in requests[1:]:
                for field in ('model', 'tools', 'parallel_tool_calls', 'reasoning'):
                    self.assertEqual(request[field], initial[field], (shape, field))
                context = initial['input'][:-1]
                self.assertEqual(request['input'][:len(context)], context)

    def test_wrong_semantics_do_not_turn_successful_wire_into_acceptance(self):
        for shape in expanded.SHAPES:
            _, rows = self.exercise(shape, wrong_result=True)
            self.assertTrue(rows[-1]['wirePassed'])
            self.assertFalse(rows[-1]['imagesMatchedInOrder'])
            self.assertFalse(rows[-1]['passed'])


if __name__ == '__main__':
    unittest.main()
