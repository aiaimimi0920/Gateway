"""Offline control-flow proof for the bounded live session concurrency probe."""
import importlib.util
import pathlib
import threading
import unittest
from unittest.mock import patch

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('race', ROOT / 'tools/probe-dots-session-race.py')
race = importlib.util.module_from_spec(spec)
spec.loader.exec_module(race)


class SessionRaceTests(unittest.TestCase):
    def test_followup_does_not_resend_initial_marker(self):
        body = race.followup('fixture', {'id': 'resp_dots_fixture'}, True)
        self.assertEqual(body['previous_response_id'], 'resp_dots_fixture')
        self.assertEqual(len(body['input']), 1)
        self.assertNotIn('DOTS_RACE_', body['input'][0]['content'])

    def test_complete_rejects_missing_or_duplicate_stages(self):
        self.assertFalse(race.complete([]))
        stages = ['independent_0', 'independent_1', 'racing_claim_0', 'racing_claim_1',
                  'stale_head', 'winner_next_turn', 'independent_next_turn']
        calls = [{'stage': stage, 'racingClaim': index == 3} for index, stage in enumerate(stages)]
        self.assertTrue(race.complete(calls))
        self.assertFalse(race.complete(calls[:-1]))
        self.assertFalse(race.complete(calls + calls[-1:]))
        calls[2]['racingClaim'] = True
        self.assertFalse(race.complete(calls))

    def test_two_successful_claims_are_a_failure_not_a_pass(self):
        self.run_case(double_success=True)

    def test_one_claim_wins_and_both_independent_heads_survive(self):
        self.run_case()

    def test_racing_local_attempt_keeps_exact_credential_and_model(self):
        row = {'status': 'failed', 'routeAttemptCount': 1, 'attemptedProviderIds': ['dots'],
               'providerAccountId': 'dots', 'realCredentialRef': 'selected',
               'requestedModel': 'fixture', 'resolvedModel': 'fixture', 'stream': True,
               'endpointKind': 'responses', 'upstreamStatus': 409,
               'errorCode': 'dots_continuation_missing'}
        call = {'racingClaim': True, 'model': 'fixture', 'stream': True,
                'expectedError': 'dots_continuation_missing'}
        self.assertTrue(race.audit_check(row, call, 'selected'))
        for field, value in [('realCredentialRef', 'other'), ('resolvedModel', 'other'),
                             ('routeAttemptCount', 2), ('attemptedProviderIds', ['dots', 'other']),
                             ('errorCode', 'other'), ('upstreamStatus', 200)]:
            self.assertFalse(race.audit_check({**row, field: value}, call, 'selected'))
        self.assertFalse(race.audit_check(row, {**call, 'racingClaim': False}, 'selected'))

    def test_audit_matching_is_bijective_not_chronological(self):
        match = race.replay.probe.correlate_audits
        predicate = lambda row, call, credential: row['kind'] in call['allowed']
        calls = [{'allowed': ['a', 'b']}, {'allowed': ['a']}]
        self.assertTrue(match(calls, [{'kind': 'a'}, {'kind': 'b'}], 'fixture', predicate))
        self.assertTrue(all(call['auditPassed'] for call in calls))
        self.assertFalse(match(calls, [{'kind': 'b'}, {'kind': 'b'}], 'fixture', predicate))
        self.assertFalse(match(calls, [{'kind': 'a'}], 'fixture', predicate))
        self.assertFalse(match(calls, [{'kind': 'a'}] * 3, 'fixture', predicate))
        self.assertFalse(match([], [], 'fixture', predicate))

    def run_case(self, double_success=False):
        markers, sent = {}, []
        lock = threading.Lock()

        def respond(base, token, body, calls, stage, expected_error=None):
            self.assertEqual(body['model'], 'fixture')
            with lock:
                sent.append(stage)
                if stage.startswith('independent_'):
                    index = stage.removeprefix('independent_')
                    if index in ('0', '1'):
                        markers[index] = body['input'][0]['content'].rsplit(': ', 1)[1]
                rejected = (stage == 'stale_head' or
                            (stage == 'racing_claim_1' and not double_success))
                record = {'stage': stage, 'passed': not rejected, 'httpStatus': 409 if rejected else 200,
                          'transportComplete': True,
                          'errorCode': 'dots_continuation_missing' if rejected else None}
                if expected_error:
                    self.assertEqual(expected_error, 'dots_continuation_missing')
                    record.update(passed=rejected, expectedError=expected_error)
                calls.append(record)
                if rejected:
                    return {}, record
                index = '1' if stage in ('independent_1', 'independent_next_turn') else '0'
                value = {'id': 'resp_dots_' + stage, 'output': [
                    {'type': 'message', 'content': [{'type': 'output_text', 'text': markers[index]}]}]}
                return value, record

        calls = []
        with patch.object(race.replay, 'request', side_effect=respond):
            race.checks('unused', 'fixture-token', calls, 'fixture')
        self.assertEqual(len(sent), 4 if double_success else 7)
        self.assertEqual(race.complete(calls), not double_success)
        self.assertEqual(all(call['passed'] for call in calls), not double_success)


if __name__ == '__main__':
    unittest.main()
