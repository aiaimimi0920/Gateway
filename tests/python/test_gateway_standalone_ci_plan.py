"""Feature coverage decisions must never silently exclude an unknown code owner."""

import importlib.util
import json
import pathlib
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest import mock

from gateway_repository_text_fixture import GatewayRepositoryTextFixture


ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import gateway_ci_diff as ci_diff

SPEC = importlib.util.spec_from_file_location("line_plan", ROOT / "tools/plan-gateway-line-matrix.py")
PLANNER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PLANNER)
BASE = "a" * 40
HEAD = "b" * 40


class GatewayCiPlanTests(GatewayRepositoryTextFixture, unittest.TestCase):
    def test_only_known_ui_and_documentation_skip_feature_builds(self):
        paths = {
            "README.md", "docs/ci-validation.md", "apps/desktop/src/console.tsx",
            "apps/desktop/src/styles.css", "apps/desktop/e2e/pool.spec.ts",
        }
        with mock.patch.object(PLANNER, "changed_files", return_value=dict.fromkeys(paths, "M")):
            self.assertEqual(PLANNER.compare(BASE, HEAD)[:2], ("skip", []))
        for path in [
            "src/lib.rs", "tests/runtime.rs", "crates/new/Cargo.toml", "Cargo.lock",
            ".cargo/config.toml", "build_support/ui.rs", "manifests/lines/new.json",
            "tools/verify-gateway-line.ps1", ".github/workflows/ci.yml",
            "apps/desktop/src-tauri/src/lib.rs", "apps/desktop/src/embedded.rs",
            "apps/desktop/package-lock.json", "new-owner/unknown.txt", "docs/unreviewed.json",
        ]:
            with self.subTest(path=path), mock.patch.object(
                PLANNER, "changed_files", return_value={"README.md": "M", path: "A"},
            ):
                self.assertEqual(PLANNER.compare(BASE, HEAD)[:2], ("full", []))

    def test_pr_compares_event_base_with_checked_out_merge_revision(self):
        event = {"pull_request": {"base": {"sha": BASE}}}
        with mock.patch.object(PLANNER, "changed_files", return_value={"README.md": "M"}) as diff:
            self.assertEqual(PLANNER.plan("pull_request", event, HEAD)[0], "skip")
        diff.assert_called_once_with(BASE, HEAD, ROOT)

    def test_push_uses_before_and_full_events_do_not_need_git(self):
        with mock.patch.object(PLANNER, "changed_files", return_value={"src/lib.rs": "M"}) as diff:
            self.assertEqual(PLANNER.plan("push", {"before": BASE}, HEAD)[0], "full")
            diff.assert_called_once_with(BASE, HEAD, ROOT)
            diff.reset_mock()
            for event in ("schedule", "workflow_dispatch", "unknown", None):
                self.assertEqual(PLANNER.plan(event, {}, HEAD)[0], "full")
            self.assertEqual(PLANNER.plan("push", {"before": BASE}, HEAD, force_full=True)[0], "full")
            diff.assert_not_called()

    def test_missing_base_git_failure_and_empty_diff_run_full_coverage(self):
        self.assertEqual(PLANNER.plan("pull_request", {}, HEAD)[0], "full")
        for error in (OSError(), ValueError(), subprocess.TimeoutExpired("git", 30)):
            with mock.patch.object(PLANNER, "changed_files", side_effect=error):
                self.assertEqual(PLANNER.plan("push", {"before": BASE}, HEAD)[0], "full")
        with mock.patch.object(PLANNER, "changed_files", return_value={}):
            self.assertEqual(PLANNER.plan("push", {"before": BASE}, HEAD)[0], "full")

    def test_untrusted_revision_is_rejected_without_spawning_git(self):
        with mock.patch.object(PLANNER.subprocess, "run") as run:
            for base in (None, "--output=anything", "0" * 40, "a\n" * 20):
                with self.assertRaises(ValueError):
                    PLANNER.changed_files(base, HEAD)
            run.assert_not_called()

    def test_irregular_modes_do_not_enter_the_whitelist(self):
        diff = b":100644 120000 aaaaaaa bbbbbbb T\0docs/symlink.md\0"
        with mock.patch.object(ci_diff, "git", return_value=diff):
            self.assertEqual(PLANNER.plan("push", {"before": BASE}, HEAD)[0], "full")

    def test_rename_out_of_rust_owner_cannot_hide_deleted_path(self):
        with tempfile.TemporaryDirectory(prefix="ci-plan-") as directory:
            root = pathlib.Path(directory)

            def git(*args):
                return subprocess.check_output(["git", *args], cwd=root).decode().strip()

            git("init", "-q")
            git("config", "user.name", "CI fixture")
            git("config", "user.email", "fixture@example.invalid")
            (root / "src").mkdir()
            (root / "src/old.rs").write_text("fixture\n", encoding="utf-8")
            git("add", ".")
            git("commit", "-qm", "before")
            base = git("rev-parse", "HEAD")
            (root / "docs").mkdir()
            (root / "src/old.rs").rename(root / "docs/new.md")
            git("add", "-A")
            git("commit", "-qm", "rename")
            head = git("rev-parse", "HEAD")
            paths = PLANNER.changed_files(base, head, root)
            self.assertEqual(set(paths), {"src/old.rs", "docs/new.md"})
            self.assertEqual(PLANNER.compare(base, head, root)[0], "full")

    def test_selects_one_line_for_additive_manifest_filter_and_preserves_old_filters(self):
        path = "manifests/lines/jina/reader-official-vendor-api.json"
        after = json.loads((ROOT / path).read_text(encoding="utf-8"))
        newer = json.loads(json.dumps(after))
        newer["verification"]["focusedCargoFilters"].append("another_test")
        with mock.patch.object(PLANNER, "changed_files", return_value={path: "M"}), \
                mock.patch.object(PLANNER, "catalog", return_value={path: newer}), \
                mock.patch.object(PLANNER, "read_json", return_value=after):
            mode, matrix, _ = PLANNER.compare(BASE, HEAD)
            self.assertEqual(mode, "targeted")
            self.assertEqual(matrix, [{
                "line": after["id"],
                "features": f'{after["compilation"]["lineFeature"]},{PLANNER.SEARCH_FAMILY}',
            }])
            newer["verification"]["focusedCargoFilters"].pop(0)
            self.assertEqual(PLANNER.compare(BASE, HEAD)[:2], ("full", []))

    def test_regenerated_reference_identity_does_not_hide_report_or_manifest_changes(self):
        path = "manifests/lines/jina/reader-official-vendor-api.json"
        report_path = PLANNER.REFERENCE_REPORT
        before = json.loads((ROOT / path).read_text(encoding="utf-8"))
        after = json.loads(json.dumps(before))
        after["verification"]["focusedCargoFilters"].append("another_test")
        reference = {"schema": "fixture"}

        def read(root, revision, owner):
            if owner == path:
                return before if revision == BASE else after
            fingerprint = revision[0] * 64
            return {**reference, "sourceFingerprint": fingerprint,
                    "sourceRevision": f"manifest-source:{fingerprint}",
                    **({"actualChange": True} if mutated and revision == HEAD else {})}

        with mock.patch.object(PLANNER, "changed_files", return_value={path: "M", report_path: "M"}), \
                mock.patch.object(PLANNER, "catalog", return_value={path: after}), \
                mock.patch.object(PLANNER, "read_json", side_effect=read):
            mutated = False
            self.assertEqual(PLANNER.compare(BASE, HEAD)[0], "targeted")
            mutated = True
            self.assertEqual(PLANNER.compare(BASE, HEAD)[0], "full")

    def test_shared_family_leaf_selects_every_declared_family_member(self):
        files = list((ROOT / "manifests/lines").rglob("*.json"))
        catalog = {path.relative_to(ROOT).as_posix(): json.loads(path.read_text(encoding="utf-8"))
                   for path in files}
        expected = sorted(line["id"] for line in catalog.values()
                          if PLANNER.SEARCH_FAMILY in line["compilation"].get("familyCommonFeatures", []))
        self.assertGreater(len(expected), 1)
        with mock.patch.object(PLANNER, "changed_files", return_value={"src/upstream/jina_request_plan.rs": "M"}), \
                mock.patch.object(PLANNER, "catalog", return_value=catalog):
            mode, matrix, _ = PLANNER.compare(BASE, HEAD)
            self.assertEqual(mode, "targeted")
            self.assertEqual([entry["line"] for entry in matrix], expected)

    def test_outputs_are_fixed_booleans_and_summary_not_changed_file_content(self):
        with tempfile.TemporaryDirectory(prefix="ci-output-") as directory:
            root = pathlib.Path(directory)
            event = root / "event.json"
            event.write_text(json.dumps({}), encoding="utf-8")
            with mock.patch.object(PLANNER, "os", SimpleNamespace(environ={
                "GITHUB_EVENT_PATH": str(event), "GITHUB_EVENT_NAME": "schedule",
                "GITHUB_OUTPUT": str(root / "output"), "GITHUB_STEP_SUMMARY": str(root / "summary"),
            })):
                PLANNER.main([])
            output = dict(line.split("=", 1) for line in (root / "output").read_text().splitlines())
            self.assertEqual(output["line_mode"], "full")
            self.assertEqual(output["run_matrix"], "true")
            self.assertEqual(json.loads(output["windows_matrix"]), {"include": [{"shard": n} for n in range(6)]})
            self.assertEqual(json.loads(output["targeted_matrix"]), {"include": []})
            self.assertIn("Scheduled", (root / "summary").read_text())

    def test_product_gate_requires_both_product_and_conditional_feature_results(self):
        workflow = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        gate = self._workflow_job_block(workflow, "line-coverage")
        self.assertIn("name: Windows product validation", gate)
        self.assertIn("needs: [line-plan, line-matrix, line-check-linux, windows, frontend-and-workers]", gate)
        self.assertIn("if: always()", gate)
        for condition in ('test "$PLAN_RESULT" = success', 'test "$PRODUCT_RESULT" = success',
                          'test "$FRONTEND_RESULT" = success', 'case "$LINE_MODE:$RUN_MATRIX"',
                          'full:true) test "$MATRIX_RESULT:$LINUX_PROBE_RESULT" = success:skipped',
                          'targeted:true) test "$MATRIX_RESULT:$LINUX_PROBE_RESULT" = success:success',
                          'skip:false) test "$MATRIX_RESULT:$LINUX_PROBE_RESULT" = skipped:skipped',
                          'Invalid feature coverage plan'):
            self.assertIn(condition, gate)
        matrix = self._workflow_job_block(workflow, "line-matrix")
        self.assertIn("if: needs.line-plan.outputs.run_matrix == 'true'", matrix)
        self.assertIn("fromJSON(needs.line-plan.outputs.windows_matrix)", matrix)
        self.assertIn("-ShardCount 6", matrix)
        self.assertIn("-LineId $env:LINE_ID -LibOnly", matrix)
        self.assertIn("max-parallel: 6", matrix)
        self.assertIn("fail-fast: false", matrix)
        self.assertNotIn("continue-on-error", matrix)
        self.assertIn("workspaces: . -> target/line-matrix", matrix)
        self.assertIn('Join-Path $env:GITHUB_WORKSPACE "target/line-matrix"', matrix)
        self.assertIn("cache-workspace-crates: true", matrix)
        self.assertIn("save-if: ${{ github.ref == 'refs/heads/main' }}", matrix)
        self.assertIn("schedule:", workflow)
        self.assertIn("cancel-in-progress: true", workflow)
        frontend = self._workflow_job_block(workflow, "frontend-and-workers")
        self.assertIn("npm test -- --run", frontend)
        self.assertIn("npm run typecheck", frontend)
        for os_job in ("windows", "linux"):
            product = self._workflow_job_block(workflow, os_job)
            self.assertIn("npm run build:web", product)
            self.assertIn("Check Tauri wrapper", product)
            self.assertNotIn("npm test -- --run", product)


if __name__ == "__main__":
    unittest.main()
