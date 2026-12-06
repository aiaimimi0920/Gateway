import json
import pathlib
import subprocess
import tempfile
import unittest

from powershell_test_utils import powershell_executable


def manifest_ids(repo_root):
    return [
        json.loads(path.read_text(encoding="utf-8"))["id"]
        for path in (repo_root / "manifests/lines").rglob("*.json")
    ]


class VerifyGatewayLineListOnlyTests(unittest.TestCase):
    def test_list_only_reports_manifest_line_ids(self):
        repo_root = pathlib.Path(__file__).resolve().parents[2]
        script_path = repo_root / "tools" / "verify-gateway-line.ps1"

        result = subprocess.run(
            [
                powershell_executable(),
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                str(script_path),
                "-ListOnly",
                "-AsJson",
            ],
            cwd=repo_root,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=45,
        )

        self.assertEqual(
            result.returncode,
            0,
            msg=f"stdout:\n{result.stdout}\nstderr:\n{result.stderr}",
        )
        observed = [line["Id"] for line in json.loads(result.stdout)]
        self.assertGreater(len(observed), 0)
        self.assertCountEqual(observed, manifest_ids(repo_root))
        self.assertEqual(len(observed), len(set(observed)))

    def test_all_mode_reports_every_manifest_without_running_cargo_when_skipped(self):
        repo_root = pathlib.Path(__file__).resolve().parents[2]
        script_path = repo_root / "tools" / "verify-gateway-line.ps1"

        with tempfile.TemporaryDirectory() as target_dir:
            result = subprocess.run(
                [
                    powershell_executable(),
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    str(script_path),
                    "-All",
                    "-LibOnly",
                    "-SkipCargo",
                    "-SharedCargoTargetDir",
                    target_dir,
                    "-AsJson",
                ],
                cwd=repo_root,
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=90,
            )

        self.assertEqual(
            result.returncode,
            0,
            msg=f"stdout:\n{result.stdout}\nstderr:\n{result.stderr}",
        )
        payload = None
        for index in range(len(result.stdout) - 1, -1, -1):
            if result.stdout[index] != "{":
                continue
            try:
                candidate = json.loads(result.stdout[index:])
            except json.JSONDecodeError:
                continue
            if isinstance(candidate, dict):
                payload = candidate
                break

        self.assertIsNotNone(payload, msg=f"missing JSON payload:\n{result.stdout}")
        self.assertEqual(payload["status"], "pass")
        observed = [line["lineId"] for line in payload["results"]]
        self.assertCountEqual(observed, manifest_ids(repo_root))
        self.assertEqual(len(observed), len(set(observed)))
        self.assertEqual(payload["lineCount"], len(observed))
        self.assertIs(payload["cargoSkipped"], True)


if __name__ == "__main__":
    unittest.main()
