"""Regression contracts for Gateway CI test tiering, failure preflight, and suite consolidation."""
from __future__ import annotations

import importlib.util
import io
import json
import pathlib
import subprocess
import tempfile
import unittest
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]


def _load_tool(module_name: str, rel_path: str):
    spec = importlib.util.spec_from_file_location(module_name, ROOT / rel_path)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


TIER = _load_tool("plan_gateway_ci_tier", "tools/plan-gateway-ci-tier.py")
PREFLIGHT = _load_tool("ci_previous_failures", "tools/ci-previous-failures.py")


class GatewayCiTierAndPreflightTests(unittest.TestCase):
    def test_docs_only_selects_skip_while_irregular_or_empty_diffs_fail_closed(self):
        decision = TIER.decide_tier(["README.md", "docs/ci-validation.md", "deploy/README.md"])
        self.assertEqual(decision["tier"], "skip")
        self.assertTrue(decision["docsOnly"])
        self.assertEqual(decision["filter"], "")

        self.assertEqual(TIER.decide_tier([])["tier"], "full")
        self.assertEqual(TIER.decide_tier(["README.md"], regular_files=False)["tier"], "full")
        self.assertEqual(TIER.decide_tier(["README.md"], force_full=True)["tier"], "full")
        self.assertEqual(TIER.decide_tier(["docs/operations-alerts.yaml"])["tier"], "full")

    def test_bounded_leaf_domains_select_slim_with_base_and_domain_clauses(self):
        proto = TIER.decide_tier(["src/protocol/openai/mod.rs", "docs/ci-validation.md"])
        self.assertEqual(proto["tier"], "slim")
        self.assertIn("binary(smoke)", proto["filter"])
        self.assertFalse(proto["uiTargets"])
        self.assertIn("binary(suite_provider_contracts)", proto["filter"])
        self.assertIn("protocol::", proto["filter"])

        ui = TIER.decide_tier(["apps/desktop/src/App.tsx", "apps/desktop/public/favicon.svg"])
        self.assertEqual(ui["tier"], "slim")
        self.assertIn("binary(prebuilt_web_ui_build_contract)", ui["filter"])
        self.assertTrue(ui["uiTargets"])
        self.assertIn("http::management_ui::tests::", ui["filter"])
        self.assertNotIn("binary(suite_provider_contracts)", ui["filter"])
        combined = TIER.decide_tier(["apps/desktop/src/App.tsx", "src/upstream/jina_request_plan.rs"])
        self.assertFalse(combined["uiTargets"])
        self.assertEqual(TIER.decide_tier(["apps/desktop/src/unknown.rs"])["tier"], "full")

        suite_only = TIER.decide_tier(["tests/consolidated_suites/auth_and_billing/cash_billing_contract.rs"])
        self.assertEqual(suite_only["tier"], "slim")
        self.assertIn("binary(suite_auth_and_billing)", suite_only["filter"])

    def test_shared_core_locks_and_unknown_owners_select_full(self):
        for critical in (
            "Cargo.toml",
            "Cargo.lock",
            "src/lib.rs",
            "src/main.rs",
            "src/pipeline/mod.rs",
            "src/routing/mod.rs",
            "src/http/router.rs",
            "src/db/mod.rs",
            "crates/gateway-core/src/lib.rs",
            ".github/workflows/ci.yml",
            "tools/build-gateway-release.ps1",
            "apps/desktop/package-lock.json",
            "scripts/package.json",
            "unknown-dir/file.txt",
        ):
            with self.subTest(path=critical):
                decision = TIER.decide_tier(["README.md", critical])
                self.assertEqual(decision["tier"], "full")

    def test_git_rename_and_force_push_do_not_reduce_product_coverage(self):
        with tempfile.TemporaryDirectory(prefix="gw-tier-git-") as tmp:
            repo = pathlib.Path(tmp)

            def git(*args: str) -> str:
                return subprocess.check_output(["git", *args], cwd=repo).decode("utf-8").strip()

            git("init", "-q")
            git("config", "user.name", "Tier Fixture")
            git("config", "user.email", "tier@example.invalid")
            (repo / "src").mkdir()
            (repo / "src/core.rs").write_text("pub fn v() {}\n", encoding="utf-8")
            git("add", ".")
            git("commit", "-qm", "init")
            base = git("rev-parse", "HEAD")

            (repo / "docs").mkdir()
            (repo / "src/core.rs").rename(repo / "docs/notes.md")
            git("add", "-A")
            git("commit", "-qm", "rename")
            head = git("rev-parse", "HEAD")

            paths, regular = TIER.changed_paths_between(base, head, repo)
            self.assertTrue(regular)
            self.assertEqual(set(paths), {"src/core.rs", "docs/notes.md"})
            self.assertEqual(TIER.decide_tier(paths, regular_files=regular)["tier"], "full")

            (repo / "docs/notes.md").write_text("# Updated notes\n", encoding="utf-8")
            git("add", "-A")
            git("commit", "-qm", "docs")
            docs_head = git("rev-parse", "HEAD")
            # Same endpoint trees, but the second head replaces the old history.
            rewritten_head = git("commit-tree", f"{docs_head}^{{tree}}", "-p", base, "-m", "rewritten")
            for after, forced, expected in [(docs_head, False, "skip"), (rewritten_head, True, "full")]:
                with self.subTest(forced=forced):
                    paths, regular = TIER.resolve_event_paths(
                        "push", {"before": head, "forced": forced}, after, repo,
                    )
                    self.assertEqual(TIER.decide_tier(paths, regular_files=regular)["tier"], expected)

    def test_previous_failure_parser_extracts_ansi_and_plain_nextest_failures_only(self):
        sample_log = "\n".join([
            "2026-11-30T04:00:01.123Z   \x1b[31mFAIL\x1b[0m [   0.412s] ( 12/820) gateway::smoke auth_rejects_invalid_token",
            "2026-11-30T04:00:02.000Z TIMEOUT [  30.001s] ( 99/820) gateway::suite_routing_and_console console_config_contract::routes_file_inside_release_payload_is_rejected",
            "2026-11-30T04:00:03.000Z   PASS [   0.010s] (100/820) gateway::smoke healthz_ok",
            "arbitrary shell error: rm -rf / ; echo FAIL [bad] $(whoami)",
        ])
        expr = PREFLIGHT.filter_from_log(sample_log)
        self.assertEqual(
            expr,
            "(binary_id(=gateway::smoke) & test(=auth_rejects_invalid_token)) | "
            "(binary_id(=gateway::suite_routing_and_console) & test(=console_config_contract::routes_file_inside_release_payload_is_rejected))",
        )

    def test_previous_failure_redirect_handler_strips_authorization_and_blocks_http(self):
        handler = PREFLIGHT._SafeHttpsRedirect()
        origin_req = urllib.request.Request(
            "https://api.github.com/repos/aiaimimi0920/Gateway/actions/jobs/1/logs",
            headers={"Authorization": "Bearer secret-token", "User-Agent": "test"},
        )
        redirected = handler.redirect_request(
            origin_req, io.BytesIO(), 302, "Found", {}, "https://pipelines.actions.githubusercontent.com/log-blob"
        )
        self.assertIsNotNone(redirected)
        self.assertFalse(redirected.has_header("Authorization"))
        with self.assertRaises(ValueError):
            handler.redirect_request(origin_req, io.BytesIO(), 302, "Found", {}, "http://insecure.example/log")

    def test_previous_failure_lookup_handles_success_and_failed_main_runs(self):
        sha = "a" * 40

        def fake_reader(path: str) -> bytes:
            if path.startswith("workflows/"):
                return json.dumps({
                    "workflow_runs": [{
                        "id": 42,
                        "conclusion": "failure",
                        "head_sha": sha,
                        "head_branch": "main",
                        "event": "push",
                    }]
                }).encode("utf-8")
            if path.startswith("runs/42/jobs"):
                return json.dumps({
                    "jobs": [{"id": 99, "name": "Windows product tests", "conclusion": "failure"}]
                }).encode("utf-8")
            if path == "jobs/99/logs":
                return b"2026-11-30T05:00:00Z FAIL [ 0.12s] (1/10) gateway::smoke readyz_ok\n"
            raise AssertionError(f"unexpected API path: {path}")

        self.assertEqual(
            PREFLIGHT.previous_failure_filter(sha, repo="aiaimimi0920/Gateway", reader=fake_reader),
            "(binary_id(=gateway::smoke) & test(=readyz_ok))",
        )
        self.assertEqual(PREFLIGHT.previous_failure_filter("0" * 40, repo="aiaimimi0920/Gateway", reader=fake_reader), "")

    def test_top_level_integration_test_binaries_remain_consolidated(self):
        top_rs = {p.name for p in (ROOT / "tests").glob("*.rs")}
        allowed = {
            "gemini_web_disabled_execution_contract.rs",
            "prebuilt_web_ui_build_contract.rs",
            "smoke.rs",
            "suite_auth_and_billing.rs",
            "suite_bedrock_and_cloud_contracts.rs",
            "suite_console_probes_and_catalogs.rs",
            "suite_provider_contracts.rs",
            "suite_routing_and_console.rs",
            "suite_runtime_and_storage.rs",
            "suite_web_and_media_contracts.rs",
        }
        self.assertEqual(top_rs, allowed)


if __name__ == "__main__":
    unittest.main()
