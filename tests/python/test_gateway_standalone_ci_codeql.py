"""CodeQL keeps its full language inventory whenever ownership is uncertain."""

import importlib.util
import json
import pathlib
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest import mock


ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import gateway_ci_diff as ci_diff

SPEC = importlib.util.spec_from_file_location("codeql_plan", ROOT / "tools/plan-gateway-codeql.py")
PLANNER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PLANNER)
BASE = "a" * 40
HEAD = "b" * 40
ALL = {"actions", "javascript-typescript", "rust"}


class CodeQlPlanTests(unittest.TestCase):
    def test_selects_languages_for_reviewed_sources_and_unions_mixed_changes(self):
        docs = "docs/ci-validation.md"
        ui = "apps/desktop/src/console.tsx"
        rust = "src/lib.rs"
        for paths, expected in [
            ([docs], set()),
            ([docs, ui], {"javascript-typescript"}),
            ([rust], {"rust"}),
            ([ui, rust], {"javascript-typescript", "rust"}),
        ]:
            with self.subTest(paths=paths):
                self.assertEqual(PLANNER.languages_for(paths), expected)

    def test_build_config_workflow_and_unknown_inputs_use_every_language(self):
        self.assertEqual(PLANNER.languages_for([]), ALL)
        for path in [
            "Cargo.toml", "Cargo.lock", "crates/new/Cargo.toml",
            "apps/desktop/package-lock.json", "apps/desktop/vite.config.ts",
            "apps/desktop/src-tauri/build.rs", ".github/workflows/codeql.yml",
            ".github/codeql/config.yml", "tools/plan-gateway-codeql.py",
            "docs/example.rs", "docs/config.json", "unowned/file.txt",
        ]:
            with self.subTest(path=path):
                self.assertEqual(PLANNER.languages_for(["src/lib.rs", path]), ALL)

    def test_missing_failed_irregular_or_empty_comparison_never_reduces_coverage(self):
        self.assertEqual(PLANNER.plan("push", {}, HEAD), ALL)
        with mock.patch.object(ci_diff, "git", return_value=b":100644 120000 a b T\0docs/test.md\0"):
            self.assertEqual(PLANNER.plan("push", {"before": BASE}, HEAD), ALL)
        for error in (OSError(), ValueError(), subprocess.TimeoutExpired("git", 30)):
            with mock.patch.object(PLANNER, "changed_files", side_effect=error):
                self.assertEqual(PLANNER.plan("push", {"before": BASE}, HEAD), ALL)
        with mock.patch.object(PLANNER, "changed_files", return_value={}):
            self.assertEqual(PLANNER.plan("push", {"before": BASE}, HEAD), ALL)

    def test_checks_the_push_or_pull_request_diff_but_never_limits_periodic_or_manual_runs(self):
        with mock.patch.object(PLANNER, "changed_files", return_value={"README.md": "M"}) as diff:
            for name in ("schedule", "workflow_dispatch", "other"):
                self.assertEqual(PLANNER.plan(name, {"before": BASE}, HEAD), ALL)
            for flags in ({"created": True}, {"deleted": True}, {"forced": True}):
                self.assertEqual(PLANNER.plan("push", {"before": BASE, **flags}, HEAD), ALL)
            diff.assert_not_called()
            self.assertEqual(PLANNER.plan("push", {"before": BASE}, HEAD), set())
            self.assertEqual(PLANNER.plan("pull_request", {"pull_request": {"base": {"sha": BASE}}}, HEAD), set())
            self.assertEqual(diff.call_args_list, [mock.call(BASE, HEAD), mock.call(BASE, HEAD)])

    def test_matrix_has_stable_language_ids_and_never_uses_release_build_mode(self):
        with tempfile.TemporaryDirectory(prefix="codeql-plan-") as directory:
            root = pathlib.Path(directory)
            event = root / "event.json"
            event.write_text("{}", encoding="utf-8")
            output = root / "output"
            with mock.patch.object(PLANNER, "os", SimpleNamespace(environ={
                "GITHUB_EVENT_PATH": str(event), "GITHUB_EVENT_NAME": "workflow_dispatch",
                "GITHUB_OUTPUT": str(output), "GITHUB_STEP_SUMMARY": str(root / "summary"),
            })):
                PLANNER.main()
            results = dict(line.split("=", 1) for line in output.read_text(encoding="utf-8").splitlines())
            self.assertEqual(results["run_analysis"], "true")
            self.assertEqual(json.loads(results["matrix"]), {
                "include": [{"language": lang, "build-mode": "none"} for lang in sorted(ALL)],
            })
