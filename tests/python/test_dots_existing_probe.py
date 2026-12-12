"""Offline bounds and billing evidence for the persistent isolated scenario runner."""
import importlib.util
import json
import pathlib
import unittest
from unittest.mock import patch

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('existing', ROOT / 'tools/probe-dots-existing.py')
existing = importlib.util.module_from_spec(spec)
spec.loader.exec_module(existing)


class ExistingProbeTests(unittest.TestCase):
    def test_identity_check_is_bounded_and_rejects_changed_process_or_executable(self):
        process = {'pid': 1234, 'binary': str(ROOT / 'target' / 'fixture.exe')}
        with patch.object(existing.subprocess, 'CREATE_NO_WINDOW', 0, create=True), \
                patch.object(existing.subprocess, 'run') as run:
            run.return_value.stdout = json.dumps(process)
            existing.runtime_identity(process)
            self.assertLessEqual(run.call_args.kwargs['timeout'] + 2 * 15, 60)
            for changed in ({'pid': 1235}, {'binary': str(ROOT / 'other.exe')}):
                run.return_value.stdout = json.dumps({**process, **changed})
                with self.assertRaises(RuntimeError):
                    existing.runtime_identity(process)
            run.side_effect = existing.subprocess.TimeoutExpired('powershell.exe', 25)
            with self.assertRaises(existing.subprocess.TimeoutExpired):
                existing.runtime_identity(process)

    def test_invalid_inputs_require_exact_400_and_stop_on_first_failure(self):
        error = json.dumps({'error': {'code': 'dots_unsupported_request'}})
        for status, expected_count in [(400, 6), (200, 1), (409, 1)]:
            calls = []
            with patch.object(existing.probe, 'http', return_value=(status, error, True, None)) as http:
                existing.invalid_checks('unused', 'fixture', calls, 'model')
            self.assertEqual(http.call_count, expected_count)
            self.assertEqual(all(call['passed'] for call in calls), status == 400)
            if status == 400:
                self.assertEqual([call['stream'] for call in calls], [False, True] * 3)

    def test_usage_must_match_all_three_nonmissing_counters(self):
        row = {'promptTokens': 10, 'completionTokens': 2, 'totalTokens': 12}
        call = {'usage': {'prompt_tokens': 10, 'completion_tokens': 2, 'total_tokens': 12}}
        with patch.object(existing.probe, 'audit_matches', return_value=True):
            self.assertTrue(existing.usage_check(row, call, 'fixture'))
            self.assertFalse(existing.usage_check({**row, 'totalTokens': 13}, call, 'fixture'))
            self.assertFalse(existing.usage_check(row, {'usage': {}}, 'fixture'))
        with patch.object(existing.probe, 'audit_matches', return_value=False):
            self.assertFalse(existing.usage_check(row, call, 'fixture'))


if __name__ == '__main__':
    unittest.main()
