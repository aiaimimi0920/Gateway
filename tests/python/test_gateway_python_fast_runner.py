import runpy
import subprocess
import unittest
from pathlib import Path
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
RUNNER = runpy.run_path(str(ROOT / "tools" / "run-python-tests-fast.py"))


class PythonFastRunnerTests(unittest.TestCase):
    def test_module_timeout_reports_partial_output_without_aborting_the_runner(self):
        for stdout, stderr in ((b"partial \xff", b"failure"), ("partial \ufffd", "failure")):
            with self.subTest(stdout_type=type(stdout)):
                error = subprocess.TimeoutExpired("unittest", 2, output=stdout, stderr=stderr)
                with patch("subprocess.run", side_effect=error):
                    name, code, _, report = RUNNER["_run_module"]("test_fixture", 2)

                self.assertEqual((name, code), ("test_fixture", 124))
                self.assertEqual(report, "TIMEOUT after 2s\npartial \ufffd\nfailure")
