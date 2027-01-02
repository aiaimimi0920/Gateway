import hashlib
import json
import pathlib
import runpy
import subprocess
import sys
import unittest

try:
    from .powershell_test_utils import powershell_executable
except ImportError:
    from powershell_test_utils import powershell_executable


GATEWAY_ROOT = pathlib.Path(__file__).resolve().parents[2]


class GatewayStandaloneDeployTests(unittest.TestCase):
    def test_gateway_effective_edge_coding_patch_preserves_site_and_refuses_drift(self):
        root = GATEWAY_ROOT / "deploy/nginx"
        script = root / "prepare-responses-encoding.py"
        prepare = runpy.run_path(str(script))["prepare"]
        template = (root / "gateway-vps.conf").read_text(encoding="utf-8")
        for prefix in ("gateway_vps", "neuro"):
            site = template.replace("gateway_vps_", prefix + "_").replace("127.0.0.1:4200", "127.0.0.1:48484")
            mapping = ('map $request_method $' + prefix + '_request_encoding {\n'
                       '    default "";\n    POST $http_content_encoding;\n}\n')
            forward = f"        proxy_set_header Content-Encoding ${prefix}_request_encoding;\n"
            original = site.replace(mapping, "").replace(forward, "")
            patched = prepare(original, "site")
            self.assertEqual(patched.count(mapping), 1)
            self.assertEqual(patched.count(forward), 2)
            self.assertEqual(patched.replace(mapping, "").replace(forward, ""), original)
            self.assertEqual(prepare(patched, "site"), patched)
            self.assertEqual(prepare(site, "site"), site)
            for drift in (
                original.replace("location = /v1/responses {", "location /v1/responses {"),
                original.replace("128m;", "32m;", 1),
                original.replace("rate=2000r/m;", "rate=60r/m;"),
                original.replace("/v1/responses/compact;", "/v1/responses;"),
                original + original,
                patched.replace(forward, "", 1),
                patched.replace("POST $http_content_encoding;", "default $http_content_encoding;"),
                original + "proxy_set_header content-encoding $http_content_encoding;\n",
                original.replace("client_max_body_size 128m;", "proxy_set_header Content-Length $content_length;"),
            ):
                with self.assertRaises(ValueError):
                    prepare(drift, "site")
        blocked = subprocess.run([sys.executable, "-I", str(script), "site"],
                                 input=b"private-marker\n", capture_output=True)
        self.assertNotEqual(blocked.returncode, 0)
        self.assertEqual(blocked.stdout, b"")
        self.assertNotIn(b"private-marker", blocked.stderr)

    def test_gateway_effective_edge_validator_patch_is_exact_and_idempotent(self):
        root = GATEWAY_ROOT / "deploy/nginx"
        prepare = runpy.run_path(str(root / "prepare-responses-encoding.py"))["prepare"]
        current = (root / "gateway-commandcode-zdr.js").read_text(encoding="utf-8")
        old = current.replace('    "content-encoding": true,\n', "").replace("|content-type|content-encoding", "")
        old = old.replace('            if (name === "content-encoding" && !raw[i][1].trim()) return "invalid";\n', "")
        self.assertEqual(prepare(old, "validator"), current)
        self.assertEqual(prepare(current, "validator"), current)
        for broken in (old.replace("function header(r)", "function custom(r)"),
                       old.replace("x-goog-api-key", "example-field"),
                       current.replace("|content-encoding", ""), old.replace("rawHeaders(r)", "custom(r)")):
            with self.assertRaises(ValueError):
                prepare(broken, "validator")

    def test_gateway_effective_edge_fixture_keeps_listener_port_separate(self):
        root = GATEWAY_ROOT / "deploy/nginx"
        loopback = runpy.run_path(str(root / "check-example.py"))["loopback_example"]
        source = (root / "gateway-vps.conf").read_text(encoding="utf-8")
        for port in (42001, 42009, 65535):
            staged = loopback(source, port, 38765)
            self.assertIn(f"listen 127.0.0.1:{port} ssl;", staged)
            self.assertEqual(staged.count("proxy_pass http://127.0.0.1:38765"), source.count("proxy_pass "))
        for text in (source + "listen 8443;", source.replace("127.0.0.1:4200", "outside.invalid", 1)):
            with self.assertRaises(ValueError):
                loopback(text, 42001, 38765)
        with self.assertRaises(ValueError):
            loopback(source, 0, 38765)

    def test_gateway_effective_edge_dump_detects_drift_without_disclosing_configuration(self):
        root = GATEWAY_ROOT / "deploy/nginx"
        script = root / "check-effective.py"
        inspect = runpy.run_path(str(script))["inspect"]
        dump = (
            "# configuration file /etc/nginx/nginx.conf:\n"
            "http { include sites-enabled/*; }\n"
            "# configuration file /etc/nginx/sites-enabled/gateway:\n"
            + (root / "gateway-vps.conf").read_text(encoding="utf-8")
            + "\n# configuration file /etc/nginx/snippets/gateway-api-headers.conf:\n"
            + (root / "gateway-api-headers.conf").read_text(encoding="utf-8")
        ).replace("gateway_vps_", "neuro_")
        checks = inspect(dump, "gateway.example.com")
        self.assertTrue(all(checks.values()))
        with self.assertRaises(ValueError):
            inspect(dump, "unrelated.invalid")
        for original, replacement in [
            ("rate=2000r/m", "rate=60r/m"), ("burst=333", "burst=10"), ("_conn 200;", "_conn 6;"),
            ("proxy_buffering off;", "proxy_buffering on;"), ("128m;", "32m;"),
            ("proxy_next_upstream off;", "proxy_next_upstream error timeout;"),
            ("proxy_http_version 1.1;", "proxy_http_version 1.0;"), ("360s;", "30s;"),
            ("Connection $neuro_ws_connection;", "Connection upgrade;"),
            ("proxy_cache off;", "proxy_cache example;"),
            ("proxy_intercept_errors off;", "proxy_intercept_errors on;"),
            ("if ($neuro_session_invalid) { return 400; }", ""),
            ("if ($neuro_responses_disallowed) { return 405; }", ""),
            ('"GET:websocket" 0;', '"GET:" 0;'),
            ('"POST:" 0;', '"POST:" 0; "PUT:" 0;'),
            ('"~*^GET:/v1/responses:websocket:1:1$" websocket;',
             '"~*^GET:/v1/responses:websocket:1:1$" websocket; "~*^POST:.*" websocket;'),
            ("if ($request_method != POST) { return 405; }", ""),
            ("$neuro_canonical_session_id;", "$http_session_id;"),
            ("underscores_in_headers on;", "underscores_in_headers off;"),
            ("4200/v1/responses;", "4200/path/v1/responses;"),
            ("proxy_http_version 1.1;", "proxy_http_version 1.1; proxy_pass_request_body off;"),
            ("POST $http_content_encoding;", "default $http_content_encoding;"),
            ("proxy_pass_request_headers off;", "proxy_pass_request_headers on;"),
            ("proxy_set_header Accept $http_accept;", "proxy_set_header Content-Length $content_length;"),
            ("client_max_body_size 128m;", "client_max_body_size 128m; limit_req_dry_run on;"),
            ("proxy_set_header x-trace-id $http_x_trace_id;", "proxy_set_header X-Trace-Id $http_cookie;"),
            ("proxy_set_header originator $http_originator;", ""),
            ("proxy_set_header originator $http_originator;",
             "proxy_set_header originator $http_originator; proxy_set_header x-extra $args;"),
            ("if ($neuro_cmd_zdr_reject) { return 400; }", ""),
            ("auth_request /__neuro_ws_auth;", "auth_request off;"),
            ("internal;", ""),
            ("proxy_pass_request_body off;", "proxy_pass_request_body on;"),
            ("access_log off;", "access_log /logs/combined.log;"),
            ("client_max_body_size 128m;", "client_max_body_size 128m; access_log /logs/site.log combined;"),
        ]:
            with self.subTest(original=original):
                self.assertIn(original, dump)
                self.assertFalse(all(inspect(dump.replace(original, replacement)).values()))
        # A site with the former whitelist must flag both POST locations.
        old = dump.replace("proxy_set_header Content-Encoding $neuro_request_encoding;", "")
        self.assertEqual([k for k, v in inspect(old).items() if not v], [
            "/v1/responses postEncoding", "/v1/responses/compact postEncoding"])
        private_log = dump.replace("access_log off;", "access_log /logs/edge.log counters;").replace(
            "http {", "http { log_format counters '$status $request_length $bytes_sent';")
        self.assertTrue(all(inspect(private_log).values()))
        for field in ("$request", "$request_uri", "$args", "$arg_key", "$request_body", "$http_authorization",
                      "$http_cookie", "$http_x_api_key", "$custom_map", "$" + "{request_uri}", "$bytes_sent$1"):
            self.assertFalse(all(inspect(private_log.replace("$bytes_sent", field)).values()))
        for data, code in [(dump, 0), (old, 1), ("incomplete", 2)]:
            result = subprocess.run([sys.executable, str(script)], input=data + "\n# private-fixture",
                                    text=True, capture_output=True)
            self.assertEqual(result.returncode, code)
            for name in ("private-fixture", "gateway.example.com", "/etc/nginx", "$http_authorization"):
                self.assertNotIn(name, result.stdout + result.stderr)

    def test_gateway_edge_preserves_deployed_limits_and_scopes_request_encoding(self):
        root = GATEWAY_ROOT / "deploy/nginx"
        conf = (root / "gateway-vps.conf").read_text(encoding="utf-8")
        for line in [
            "limit_req_zone $binary_remote_addr zone=gateway_vps_gateway_api_rps:10m rate=2000r/m;",
            "limit_req zone=gateway_vps_gateway_api_rps burst=333 nodelay;",
            "limit_conn gateway_vps_gateway_api_conn 200;",
            "limit_req_status 429;", "limit_conn_status 429;", "POST $http_content_encoding;",
        ]:
            self.assertIn(line, conf)
        header = "proxy_set_header Content-Encoding $gateway_vps_request_encoding;"
        self.assertEqual(conf.count(header), 2)
        shared = (root / "gateway-api-headers.conf").read_text(encoding="utf-8")
        for name in ("Content-Encoding", "Content-Length", "Transfer-Encoding", "Sec-WebSocket-Extensions"):
            self.assertNotIn(f"proxy_set_header {name}", shared)
        for path in ("/v1/responses", "/v1/responses/compact"):
            block = conf.split(f"location = {path} {{", 1)[1].split("\n    }", 1)[0]
            self.assertIn(header, block)
            self.assertIn("proxy_next_upstream off;", block)
            self.assertNotIn("proxy_set_header Content-Length", block)
            self.assertNotIn("proxy_set_header Transfer-Encoding", block)

    def test_public_search_is_exact_post_only_and_does_not_retry(self):
        nginx = (GATEWAY_ROOT / "deploy/nginx/gateway-vps.conf").read_text(encoding="utf-8")
        block = nginx.split("location = /v1/search {", 1)[1].split("\n    }", 1)[0]
        for directive in ("if ($request_method != POST) { return 405; }",
                          "proxy_pass http://127.0.0.1:4200/v1/search;",
                          "include /etc/nginx/snippets/gateway-api-headers.conf;",
                          "proxy_cache off;", "proxy_next_upstream off;"):
            self.assertIn(directive, block)
        for private in ("/v1/fetch", "/v1/research", "/v1/internal/"):
            self.assertNotIn(f"location = {private}", nginx)

    def test_large_body_profile_is_scoped_to_responses_and_compact(self):
        deploy = GATEWAY_ROOT / "deploy"
        nginx = (deploy / "nginx/gateway-vps.conf").read_text(encoding="utf-8")
        limits = [line.strip() for line in nginx.splitlines()
                  if line.strip().startswith("client_max_body_size ")]
        self.assertCountEqual(limits, ["client_max_body_size 32m;"] + ["client_max_body_size 128m;"] * 2)
        self.assertIn("client_max_body_size 32m;", nginx.split("    location ", 1)[0])
        for path in ("/v1/responses", "/v1/responses/compact"):
            block = nginx.split(f"location = {path} {{", 1)[1].split("\n    }", 1)[0]
            self.assertIn("client_max_body_size 128m;", block)

        example = (deploy / ".env.example").read_text(encoding="utf-8").splitlines()
        for key, mib in [("MAX_REQUEST_BODY_BYTES", 128), ("MAX_BODY_RESPONSES", 128),
                         ("MAX_BODY_CHAT_COMPLETIONS", 50)]:
            self.assertIn(f"# GATEWAY_{key}={mib * 1024 * 1024}", example)

    def test_springbok_ssh_bootstrap_is_complete_and_pinned(self):
        deploy = GATEWAY_ROOT / "deploy"
        profile = json.loads((deploy / "springbok.ssh.json").read_text(encoding="utf-8"))
        files = ["docker-compose.yml"] + sorted(
            path.relative_to(deploy).as_posix() for path in (deploy / "postgres/initdb").glob("*.sql")
        )
        self.assertEqual(profile["files"], files)
        self.assertEqual(profile["id"], "gateway-standalone")
        self.assertRegex(profile["commit"], r"^[0-9a-f]{40}$")
        digest = hashlib.sha256()
        for name in files:
            data = (deploy / name).read_text(encoding="utf-8")
            digest.update(f"{name}\0{data}\0".encode())
        self.assertEqual(profile["bundleDigest"], "sha256:" + digest.hexdigest())
        self.assertEqual(set(profile["dependencies"]), {"postgres", "redis"})
        for service, image in profile["dependencies"].items():
            self.assertRegex(image, rf"^docker\.io/library/{service}@sha256:[0-9a-f]{{64}}$")

    def test_springbok_profile_only_targets_the_production_gateway(self):
        deploy = GATEWAY_ROOT / "deploy"
        profile = json.loads((deploy / "springbok.vps.json").read_text(encoding="utf-8"))
        self.assertEqual(profile, {
            "version": 1, "service": "gateway", "repository": "ghcr.io/aiaimimi0920/gateway",
            "dependencies": ["postgres", "redis"],
            "environment": {"GATEWAY_CONSOLE_REMOTE_ACCESS": "false"},
            "privateVariables": ["GATEWAY_MANAGEMENT_TOKEN"],
        })
        for filename in ("docker-compose.yml", "docker-compose.local.yml"):
            template = (deploy / filename).read_text(encoding="utf-8")
            self.assertIn(f"  {profile['service']}:\n    image: {profile['repository']}:", template)
            for dependency in profile["dependencies"]:
                self.assertIn(f"      {dependency}:\n        condition: service_healthy", template)

    def test_release_builder_copies_compile_time_schema_and_model_catalog(self):
        dockerfile = (GATEWAY_ROOT / "Dockerfile").read_text(encoding="utf-8")
        rust_stage = next(
            stage for stage in dockerfile.split("\nFROM ")
            if stage.splitlines()[0].endswith(" AS builder")
        )
        build = rust_stage.index("cargo build --locked --release --bin gateway")
        for source in (
            "deploy/postgres/initdb",
            "manifests/luma-mcp-creation-models.json",
        ):
            with self.subTest(source=source):
                self.assertTrue((GATEWAY_ROOT / source).exists())
                self.assertIn(f"\nCOPY {source} ./{source}\n", rust_stage[:build])

    def test_service_deploy_stack_exists_for_direct_docker_deployment(self):
        dockerfile = (GATEWAY_ROOT / "Dockerfile").read_text(encoding="utf-8")
        compose = (GATEWAY_ROOT / "deploy/docker-compose.yml").read_text(
            encoding="utf-8"
        )
        compose_local = (GATEWAY_ROOT / "deploy/docker-compose.local.yml").read_text(
            encoding="utf-8"
        )
        deploy_env = (GATEWAY_ROOT / "deploy/.env.example").read_text(
            encoding="utf-8"
        )
        deploy_readme = (GATEWAY_ROOT / "deploy/README.md").read_text(
            encoding="utf-8"
        )

        self.assertIn("ENV GATEWAY_RUNTIME_ROLE=standalone", dockerfile)
        self.assertIn("COPY routes.example.yaml ./routes.yaml", dockerfile)
        self.assertNotIn("COPY routes.yaml", dockerfile)
        dockerignore = (GATEWAY_ROOT / ".dockerignore").read_text(encoding="utf-8")
        self.assertIn("routes.yaml", dockerignore.splitlines())
        for compose_text in (compose, compose_local):
            self.assertIn("ghcr.io/aiaimimi0920/gateway", compose_text)
            self.assertIn("${GATEWAY_ENV_FILE:-.env}", compose_text)
            self.assertIn("redis:", compose_text)
            self.assertIn("redis://redis:6379/0", compose_text)
            self.assertIn("standalone", compose_text)
            self.assertIn("/healthz", compose_text)
        self.assertIn("IMAGE_TAG=latest", deploy_env)
        self.assertIn("docker compose -f docker-compose.local.yml up -d", deploy_readme)
        self.assertIn("redis_data", compose_local)
        self.assertIn("gateway_data", compose_local)

    def test_source_mounted_dev_docker_stack_exists_for_live_iteration(self):
        dockerfile_dev = (GATEWAY_ROOT / "Dockerfile.dev").read_text(
            encoding="utf-8"
        )
        compose_dev = (GATEWAY_ROOT / "deploy/docker-compose.dev.yml").read_text(
            encoding="utf-8"
        )
        entrypoint = (
            GATEWAY_ROOT / "deploy/docker-dev-entrypoint.sh"
        ).read_text(encoding="utf-8")
        rsbuild_config = (
            GATEWAY_ROOT / "apps/desktop/rsbuild.config.ts"
        ).read_text(encoding="utf-8")
        deploy_readme = (GATEWAY_ROOT / "deploy/README.md").read_text(
            encoding="utf-8"
        )

        self.assertIn("FROM node:22-bookworm-slim", dockerfile_dev)
        self.assertIn("cargo install cargo-watch", dockerfile_dev)
        self.assertIn("dockerfile: Dockerfile.dev", compose_dev)
        self.assertIn("context: ..", compose_dev)
        self.assertIn("..:/workspace", compose_dev)
        self.assertIn("/workspace/target", compose_dev)
        self.assertIn("gateway-dev-entrypoint", compose_dev)
        self.assertIn("start_period: 600s", compose_dev)
        self.assertIn("cargo watch", entrypoint)
        self.assertIn("npm run build:web --prefix apps/desktop -- --watch", entrypoint)
        self.assertIn("apps/desktop/dist/.gateway-web-ready", entrypoint)
        self.assertNotIn("--watch apps/desktop/dist/web", entrypoint)
        self.assertIn("cleanup_frontend_staging", entrypoint)
        self.assertIn('-name "web-staging-*"', entrypoint)
        self.assertNotIn('rm -rf "${FRONTEND_ROOT}/dist"', entrypoint)
        self.assertGreaterEqual(entrypoint.count("cleanup_frontend_staging"), 3)
        self.assertIn("const stagedPublish = isWeb;", rsbuild_config)
        self.assertNotIn("process.env.GATEWAY_WEB_STAGED_PUBLISH", rsbuild_config)
        self.assertIn("randomUUID", rsbuild_config)
        self.assertIn("process.pid", rsbuild_config)
        self.assertIn("if (!stats || stats.hasErrors())", rsbuild_config)
        self.assertIn("pruneLive", rsbuild_config)
        self.assertIn('!process.argv.includes("--watch")', rsbuild_config)
        self.assertIn("maxRetries: 5", rsbuild_config)
        self.assertIn("retryDelay: 100", rsbuild_config)
        self.assertIn("docker compose -f docker-compose.dev.yml up -d", deploy_readme)
        self.assertIn("health: starting", deploy_readme)
        self.assertIn("-Mode dev", deploy_readme)

    def test_repository_release_build_entrypoints_enforce_cargo_resource_policy(self):
        cargo_config = (GATEWAY_ROOT / ".cargo/config.toml").read_text(
            encoding="utf-8"
        )
        dockerfile = (GATEWAY_ROOT / "Dockerfile").read_text(encoding="utf-8")
        dockerfile_dev = (GATEWAY_ROOT / "Dockerfile.dev").read_text(
            encoding="utf-8"
        )
        release_builder = (
            GATEWAY_ROOT / "tools/build-gateway-release.ps1"
        ).read_text(encoding="utf-8")

        self.assertIn("jobs = 1", cargo_config)
        self.assertIn("incremental = false", cargo_config)
        self.assertIn("COPY .cargo/config.toml ./.cargo/config.toml", dockerfile)
        self.assertIn("CARGO_BUILD_JOBS=1", dockerfile)
        self.assertIn("CARGO_INCREMENTAL=0", dockerfile)
        self.assertNotIn("CARGO_BUILD_JOBS=1", dockerfile_dev)
        # Release parallelism is resource-assessed (never inherited) and stays non-incremental.
        self.assertIn("function Get-GatewayReleaseBuildJobs", release_builder)
        self.assertIn("$maxDefaultCargoBuildJobs = 6", release_builder)
        self.assertIn("$env:CARGO_BUILD_JOBS = [string]$selectedJobs", release_builder)
        self.assertIn('$env:CARGO_INCREMENTAL = "0"', release_builder)
        self.assertNotIn("using caller-provided CARGO_BUILD_JOBS", release_builder)

    def test_docker_readmes_document_one_click_deploy_script(self):
        for relative_path in ("README.md", "README.zh-CN.md", "deploy/README.md"):
            content = (GATEWAY_ROOT / relative_path).read_text(encoding="utf-8")
            with self.subTest(path=relative_path):
                self.assertIn("docker-deploy.sh", content)

    def test_docker_helper_scripts_are_powershell_parseable(self):
        probe = (
            "$ErrorActionPreference='Stop'; "
            "$scripts=@("
            "'tools/deploy-gateway-docker.ps1',"
            "'tools/verify-gateway-docker-stack.ps1',"
            "'tools/export-gateway-docker-deploy-bundle.ps1'"
            "); "
            "foreach($relative in $scripts){ "
            "$tokens=$null; $errors=$null; "
            "[System.Management.Automation.Language.Parser]::ParseFile((Join-Path $pwd $relative), [ref]$tokens, [ref]$errors) | Out-Null; "
            "if($errors.Count -ne 0){ throw ($relative + ': ' + (($errors | ForEach-Object { $_.Message }) -join ' | ')) } "
            "}"
        )
        result = subprocess.run(
            [powershell_executable(), "-NoLogo", "-NoProfile", "-NonInteractive", "-Command", probe],
            cwd=GATEWAY_ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=60,
            check=False,
        )
        self.assertEqual(result.returncode, 0, msg=result.stdout + result.stderr)

    def test_docker_helper_scripts_resolve_compose_filename_before_join_path(self):
        for relative_path in (
            "tools/deploy-gateway-docker.ps1",
            "tools/verify-gateway-docker-stack.ps1",
        ):
            script = (GATEWAY_ROOT / relative_path).read_text(encoding="utf-8")
            with self.subTest(script=relative_path):
                if relative_path.endswith("deploy-gateway-docker.ps1"):
                    self.assertIn('[ValidateSet("named", "local", "dev")]', script)
                    self.assertIn(
                        '$composeFileName = if ($Mode -eq "local") { "docker-compose.local.yml" } elseif ($Mode -eq "dev") { "docker-compose.dev.yml" } else { "docker-compose.yml" }',
                        script,
                    )
                else:
                    self.assertIn(
                        '$composeFileName = if ($Mode -eq "local") { "docker-compose.local.yml" } else { "docker-compose.yml" }',
                        script,
                    )
                self.assertNotIn("Join-Path $deployDir (", script)

    def test_docker_helper_env_writers_accept_blank_lines_from_env_templates(self):
        for relative_path in (
            "tools/deploy-gateway-docker.ps1",
            "tools/verify-gateway-docker-stack.ps1",
        ):
            script = (GATEWAY_ROOT / relative_path).read_text(encoding="utf-8")
            with self.subTest(script=relative_path):
                self.assertIn("[AllowEmptyString()][AllowEmptyCollection()][string[]]$Lines", script)

    def test_deploy_helper_avoids_non_dotnet_regex_escape_sequences(self):
        script = (GATEWAY_ROOT / "tools/deploy-gateway-docker.ps1").read_text(
            encoding="utf-8"
        )

        self.assertNotIn("\\Q", script)
        self.assertIn("[Regex]::Escape($Key)", script)

    def test_deploy_helper_seeds_loopback_console_defaults_for_fresh_local_users(self):
        script = (GATEWAY_ROOT / "tools/deploy-gateway-docker.ps1").read_text(
            encoding="utf-8"
        )

        self.assertIn("function Test-IsLoopbackBindHost", script)
        self.assertIn('Set-DotEnvValueIfMissing -Path $envPath -Key "GATEWAY_MANAGEMENT_TOKEN" -Value "11011101"', script)
        self.assertIn('Set-DotEnvValueIfMissing -Path $envPath -Key "GATEWAY_CONSOLE_REMOTE_ACCESS" -Value "true"', script)

    def test_readmes_explain_the_default_loopback_console_login_for_the_root_helper(self):
        readme = (GATEWAY_ROOT / "README.md").read_text(encoding="utf-8")
        deploy_readme = (GATEWAY_ROOT / "deploy/README.md").read_text(
            encoding="utf-8"
        )

        self.assertIn("GATEWAY_MANAGEMENT_TOKEN=11011101", readme)
        self.assertIn("127.0.0.1", readme)
        self.assertIn("GATEWAY_MANAGEMENT_TOKEN=11011101", deploy_readme)
        self.assertIn("/ui/", deploy_readme)
