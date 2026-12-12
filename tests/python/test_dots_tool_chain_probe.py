"""Offline safeguards for the opt-in Dots scenario runner; no credentials or network."""
import importlib.util
import json
import pathlib
import unittest
from unittest.mock import patch

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('chain', ROOT / 'tools/probe-dots-tool-chain.py')
chain = importlib.util.module_from_spec(spec)
spec.loader.exec_module(chain)


class ToolChainTests(unittest.TestCase):
    def test_namespace_and_plain_custom_are_different_shapes(self):
        function = chain.initial_body('fixture-model', False)
        custom = chain.initial_body('fixture-model', True)
        self.assertEqual(function['tools'][0]['name'], 'alpha')
        self.assertEqual(function['input'][1]['tools'][0]['name'], 'beta')
        self.assertEqual(custom['tools'][0]['type'], 'custom')
        self.assertFalse(any(item.get('type') == 'additional_tools' for item in custom['input']))
        self.assertEqual(custom['model'], 'fixture-model')

    def test_exact_custom_input_and_namespace_are_checked(self):
        call = {'type': 'custom_tool_call', 'call_id': 'fixture', 'name': 'probe_step', 'input': 'first:中文'}
        self.assertIsNotNone(chain.tool_call({'output': [call]}, True, False, {'passed': True}))
        for bad in ({**call, 'input': 'first:中文 '}, {**call, 'namespace': 'unexpected'}):
            record = {'passed': True}
            self.assertIsNone(chain.tool_call({'output': [bad]}, True, False, record))
            self.assertFalse(record['passed'])

    def test_partial_chain_cannot_pass_completion(self):
        self.assertFalse(chain.complete([]))
        stages = [prefix + suffix for prefix in ('mixed_namespace', 'custom')
                  for suffix in ('_first', '_failure_full_replay', '_success_delta', '_next_user_delta')]
        records = [{'stage': stage} for stage in stages]
        self.assertTrue(chain.complete(records))
        self.assertFalse(chain.complete(records[:-1]))
        self.assertFalse(chain.complete(records + records[-1:]))

    def test_failure_stops_without_another_request(self):
        calls = []

        def failed(base, token, body, records, stage):
            record = {'stage': stage, 'passed': False, 'httpStatus': 429}
            records.append(record)
            return {}, record

        with patch.object(chain.replay, 'request', side_effect=failed) as request:
            chain.checks('unused', 'fixture-token', calls, 'fixture-model')
        self.assertEqual(request.call_count, 1)
        self.assertFalse(chain.complete(calls))

    def test_successful_chain_preserves_full_failure_then_delta(self):
        self.run_chain(False)

    def test_summary_branch_tampers_then_replays_same_head(self):
        self.run_chain(True)

    def test_summary_terminal_with_extra_tool_cannot_pass(self):
        calls = self.run_chain(True, extra_tool=True)
        self.assertFalse(calls[-1]['passed'])
        self.assertFalse(chain.complete(calls))

    def run_chain(self, summary, extra_tool=False):
        sent = []

        def respond(base, token, body, calls, stage, expected_error=None):
            sent.append(json.loads(json.dumps(body)))
            custom = stage.startswith('custom')
            if expected_error:
                self.assertNotIn('previous_response_id', body)
                self.assertTrue(chain.replay.receipts(body['input'])[-1]['id'].endswith('_tampered'))
                record = {'stage': stage, 'passed': True, 'expectedError': expected_error}
                calls.append(record)
                return {}, record
            if stage.endswith(('_first', '_failure_full_replay')):
                retry = stage.endswith('_failure_full_replay')
                call = {'type': 'custom_tool_call' if custom else 'function_call', 'call_id': stage}
                if custom:
                    call.update(name='probe_step', input=('retry' if retry else 'first') + ':中文')
                else:
                    call.update(name='lookup', namespace='beta' if retry else 'alpha',
                                arguments=json.dumps({'path': 'retry' if retry else 'first'}))
                output = [call]
                if summary:
                    output.insert(0, {'type': 'reasoning', 'id': 'rs_resp_dots_' + stage,
                                      'summary': [{'type': 'summary_text', 'text': 'public fixture'}]})
            else:
                marker = next(item['output'] for request in reversed(sent)
                              for item in request['input'] if str(item.get('output', '')).startswith('DOTS_CHAIN_'))
                output = [{'type': 'message', 'content': [{'type': 'output_text', 'text': marker}]}]
                if stage.endswith('_summary_full_replay'):
                    self.assertNotIn('previous_response_id', body)
                    self.assertFalse(chain.replay.receipts(body['input'])[-1]['id'].endswith('_tampered'))
                    if extra_tool:
                        output.append({'type': 'function_call'})
            record = {'stage': stage, 'passed': True,
                      'replayedSummaryCount': len(chain.replay.receipts(body['input']))}
            calls.append(record)
            return {'id': stage, 'output': output}, record

        calls = []
        with patch.object(chain.replay, 'request', side_effect=respond):
            chain.checks('unused', 'fixture', calls, 'fixture-model')
        if extra_tool:
            return calls
        self.assertTrue(chain.complete(calls))
        self.assertEqual(len(sent), 12 if summary else 8)
        self.assertIsInstance(sent[1]['input'][-2]['arguments'], dict)
        self.assertTrue(sent[1]['input'][-1]['is_error'])
        self.assertEqual(sent[2]['previous_response_id'], 'mixed_namespace_failure_full_replay')
        self.assertEqual(len(sent[2]['input']), 3)
        self.assertTrue(all(call['passed'] for call in calls))
        self.assertTrue(all(request['model'] == 'fixture-model' for request in sent))
        return calls

    def test_audit_cannot_substitute_another_model(self):
        row = {'status': 'completed', 'upstreamStatus': 200, 'stream': True,
               'endpointKind': 'responses',
               'realCredentialRef': 'fixture', 'requestedModel': 'fixture-model',
               'resolvedModel': 'fixture-model', 'providerAccountId': 'dots',
               'routeAttemptCount': 1, 'attemptedProviderIds': ['dots']}
        call = {'stream': True, 'model': 'fixture-model', 'endpointKind': 'responses'}
        audit = chain.replay.probe.audit_matches
        self.assertTrue(audit(row, call, 'fixture'))
        self.assertFalse(audit({**row, 'resolvedModel': 'gpt-6-astra'}, call, 'fixture'))
        self.assertTrue(audit({**row, 'endpointKind': 'chat_completions'},
                              {'stream': True, 'model': 'fixture-model'}, 'fixture'))

    def test_probe_rejects_non_loopback_origin_before_authorization(self):
        for base in ('https://example.invalid', 'http://localhost', 'http://127.0.0.1/path'):
            with self.assertRaises(RuntimeError):
                chain.replay.probe.http(base, '/v1/responses', 'fixture-token')
        self.assertIsNone(chain.replay.probe.NoRedirect().redirect_request(
            None, None, 302, 'redirect', {}, 'https://example.invalid'))


if __name__ == '__main__':
    unittest.main()
