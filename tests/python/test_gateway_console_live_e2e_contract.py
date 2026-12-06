import pathlib
import unittest


class GatewayConsoleLiveE2EContractTests(unittest.TestCase):
    def test_live_console_runner_uses_real_gateway_runtime_and_playwright_env(self):
        repo_root = pathlib.Path(__file__).resolve().parents[2]
        script_path = repo_root / "tools" / "run-gateway-console-live-e2e.ps1"
        spec_path = repo_root / "apps" / "desktop" / "e2e" / "console.live.spec.ts"

        self.assertTrue(script_path.is_file(), "Missing tools/run-gateway-console-live-e2e.ps1")
        self.assertTrue(spec_path.is_file(), "Missing apps/desktop/e2e/console.live.spec.ts")

        script = script_path.read_text(encoding="utf-8")
        self.assertIn(".runtime\\console-live-e2e", script)
        self.assertIn("GATEWAY_UI_BASE_URL", script)
        self.assertIn("PLAYWRIGHT_SKIP_WEBSERVER", script)
        self.assertIn("console.live.spec.ts", script)
        self.assertIn("console.refresh.live.spec.ts", script)
        self.assertIn('"--workers=1"', script)
        self.assertIn('"GATEWAY_LIVE_DISPOSABLE_FIXTURE", "1", "Process"', script)
        self.assertIn('"GATEWAY_BIND_HOST", "127.0.0.1", "Process"', script)
        self.assertIn('"GATEWAY_CONSOLE_REDIS_NAMESPACE", $RedisNamespace, "Process"', script)
        self.assertIn("target\\debug\\gateway.exe", script)
        self.assertIn("redis:7-alpine", script)

    def test_live_console_runner_covers_revision_restore_after_browser_mutation(self):
        repo_root = pathlib.Path(__file__).resolve().parents[2]
        script_path = repo_root / "tools" / "run-gateway-console-live-e2e.ps1"
        spec_path = repo_root / "apps" / "desktop" / "e2e" / "console.live.spec.ts"

        script = script_path.read_text(encoding="utf-8")
        spec = spec_path.read_text(encoding="utf-8")

        self.assertIn("GATEWAY_LIVE_EXPECT_ADDED_PROVIDER_ID", script)
        self.assertIn("await addProvider(page", spec)
        self.assertIn("await addModel(page", spec)
        self.assertIn("/v1/internal/gateway/console/revisions", spec)
        self.assertIn("encodeURIComponent(seed.revision.id)", spec)
        self.assertIn('Invoke-SmokeHttpRequest -Method "PUT" -Uri $routeConfigUri', script)
        self.assertIn("expectedRevision: active.revision.id", spec)
        self.assertIn("document: archive.routeConfig.document", spec)
        self.assertIn("expect(models).not.toContain(model)", spec)

    def test_live_console_runner_routes_chat_completions_through_local_fixture_upstream(self):
        repo_root = pathlib.Path(__file__).resolve().parents[2]
        script_path = repo_root / "tools" / "run-gateway-console-live-e2e.ps1"
        spec_path = repo_root / "apps" / "desktop" / "e2e" / "console.live.spec.ts"

        script = script_path.read_text(encoding="utf-8")
        spec = spec_path.read_text(encoding="utf-8")

        self.assertIn("Start-LiveOpenAiCompatibleUpstream", script)
        self.assertIn("GATEWAY_LIVE_UPSTREAM_BASE_URL", script)
        self.assertIn("GATEWAY_LIVE_CHAT_MODEL", script)
        self.assertIn("GATEWAY_LIVE_CHAT_EXPECT_TEXT", script)
        self.assertIn("GATEWAY_LIVE_DISPOSABLE_FIXTURE", spec)
        self.assertIn("/v1/chat/completions", spec)
        self.assertIn("GATEWAY_LIVE_UPSTREAM_BASE_URL", spec)
        self.assertIn("GATEWAY_LIVE_CHAT_MODEL", spec)


if __name__ == "__main__":
    unittest.main()
