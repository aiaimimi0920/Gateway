"""Daily packaging keeps the release trust boundary without compiling paid/live workloads."""
import hashlib
import json
import os
import pathlib
import subprocess
import shutil
import tempfile
import tomllib

from gateway_package_fixture import GatewayPackageFixture, PACKAGER, REPO_ROOT, UI_SMOKE
from powershell_test_utils import powershell_environment, powershell_executable


class GatewayDevtestTests(GatewayPackageFixture):
    def run_ps(self, *args, cwd=REPO_ROOT, env=None):
        exe = powershell_executable()
        return subprocess.run(
            [exe, "-NoProfile", "-ExecutionPolicy", "Bypass", *map(str, args)],
            cwd=cwd, env=powershell_environment(exe, env),
            capture_output=True, text=True, check=False,
        )

    def test_profiles_are_independent_and_incremental(self):
        for relative in ("Cargo.toml", "apps/desktop/src-tauri/Cargo.toml"):
            profile = tomllib.loads((REPO_ROOT / relative).read_text(encoding="utf-8"))["profile"]["devtest"]
            self.assertEqual(profile["opt-level"], 1)
            self.assertFalse(profile["lto"])
            self.assertTrue(profile["incremental"])
            self.assertFalse(profile["debug-assertions"])

    def test_dry_run_respects_jobs_and_edition(self):
        for edition in ("api", "web", "desktop"):
            result = self.run_ps("-File", REPO_ROOT / "tools/package-gateway-devtest.ps1",
                                 "-DryRun", "-Edition", edition, "-Jobs", "6")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("--jobs 6", result.stdout)
            self.assertIn("--profile devtest", result.stdout)
            self.assertIn("apiPort=4200", result.stdout)
            self.assertIn("dataRoot=.ng", result.stdout)
            self.assertIn("managementLoginRequired=true", result.stdout)
            self.assertEqual("build:web" in result.stdout, edition != "api")
            self.assertEqual("tauri/custom-protocol" in result.stdout, edition == "desktop")
            self.assertNotIn("--release", result.stdout)

        isolated = self.run_ps("-File", REPO_ROOT / "tools/package-gateway-devtest.ps1",
                               "-DryRun", "-Edition", "desktop", "-Jobs", "6", "-Isolated")
        self.assertEqual(isolated.returncode, 0, isolated.stdout + isolated.stderr)
        self.assertIn("dataRoot=.ng-devtest-4300", isolated.stdout)
        self.assertIn("managementLoginRequired=false", isolated.stdout)

    def test_default_paths_are_anchored_to_the_checkout_not_the_caller(self):
        version = "gateway-devtest-path-contract"
        result = self.run_ps("-File", REPO_ROOT / "tools/package-gateway-devtest.ps1",
                             "-DryRun", "-VersionId", version, cwd=REPO_ROOT / "tests")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn(f"staging={REPO_ROOT / '.tmp/gateway-devtest-packages'}", result.stdout)
        self.assertIn(f"destination={REPO_ROOT.parent / 'Release/Gateway' / version}", result.stdout)

    def package_web(self, source, releases):
        return self.run_ps("-File", PACKAGER, "-SourceRoot", source,
                           "-ReleaseRoot", releases, "-AllowCustomReleaseRoot",
                           "-VersionId", "gateway-devtest-contract", "-Edition", "web",
                           "-BuildKind", "devtest", "-SkipBuild")

    def test_real_packager_enforces_kind_and_integrity(self):
        for recorded_kind in ("devtest", "release"):
            with self.subTest(kind=recorded_kind), tempfile.TemporaryDirectory() as directory:
                root = pathlib.Path(directory)
                source, releases = root / "source", root / "releases"
                self._write_fixture(source)
                path = self.write_devtest_receipt(source, recorded_kind)
                (source / "new-source.rs").write_text("fn changed() {}", encoding="utf-8")
                result = self.package_web(source, releases)
                if recorded_kind == "release":
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn("build kind mismatch", result.stdout + result.stderr)
                    continue
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                package = releases / "gateway-devtest-contract"
                manifest = json.loads((package / "manifest.json").read_text(encoding="utf-8"))
                self.assertEqual(manifest["buildKind"], "devtest")
                self.assertIn("Source changed after build", result.stdout)
                self.assertEqual(path.read_bytes(), (package / path.name).read_bytes())
                drift = manifest["sourceDrift"]
                self.assertIsNone(drift["changedDuringBuild"])
                self.assertTrue(drift["changedAfterBuild"])
                self.assertFalse(drift["changedDuringPackaging"])
                self.assertEqual(drift["afterBuild"], json.loads(path.read_text(encoding="utf-8"))["sourceTree"])
                self.assertEqual(manifest["sourceTree"], self._source_tree_state(source))
                self.assertNotEqual(drift["afterBuild"]["fingerprint"], manifest["sourceTreeFingerprint"])
                migration = "deploy/postgres/initdb/012-gateway-sap-probe-evidence.sql"
                self.assertEqual((package / migration).read_bytes(),
                                 (source / migration).read_bytes())
                support = {item["path"]: item for item in manifest["supportFiles"]}
                self.assertEqual(support[migration]["kind"], "docker-deploy")
                entry = next(item for item in manifest["files"] if item["path"] == migration)
                self.assertEqual(entry["kind"], "docker-deploy")
                smoke = self._run_smoke(UI_SMOKE, package)
                self.assertEqual(smoke.returncode, 0, smoke.stdout + smoke.stderr)

    def test_source_drift_does_not_allow_corrupt_receipts_or_changed_binaries(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source, releases = root / "source", root / "releases"
            self._write_fixture(source)
            path = self.write_devtest_receipt(source)
            original = path.read_text(encoding="utf-8")
            (source / "changed.rs").write_text("// merged", encoding="utf-8")
            for field, value in (("fingerprint", "f" * 64), ("fileCount", -1), ("algorithm", "wrong")):
                with self.subTest(field=field):
                    receipt = json.loads(original)
                    receipt["sourceTree"][field] = value
                    path.write_text(json.dumps(receipt), encoding="utf-8")
                    result = self.package_web(source, releases)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn("build provenance", (result.stdout + result.stderr).lower())
            path.write_text(original, encoding="utf-8")
            (path.parent / "gateway.exe").write_bytes(b"devtest-Fixture")
            result = self.package_web(source, releases)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("artifact no longer matches", result.stdout + result.stderr)
            self.assertFalse(releases.exists())

    def test_devtest_cannot_use_a_release_name(self):
        result = self.run_ps("-File", REPO_ROOT / "tools/package-gateway-devtest.ps1",
                             "-DryRun", "-VersionId", "gateway-release-wrong")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Invalid devtest VersionId", result.stdout + result.stderr)

    def test_required_aistudio_runtime_blocks_an_incomplete_build_before_compilation(self):
        script = REPO_ROOT / "tools/package-gateway-devtest.ps1"
        with tempfile.TemporaryDirectory() as directory:
            for runtime in ("", directory):
                result = self.run_ps("-File", script, "-WithAistudioWeb", "-DryRun",
                                     env=dict(os.environ, GATEWAY_AISTUDIO_RUNTIME_DIR=runtime,
                                              GATEWAY_AISTUDIO_BUILD_ROOT=""))
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("AI Studio", result.stdout + result.stderr)
                if not runtime:
                    self.assertIn("aistudio-proof.exe", result.stdout + result.stderr)
                self.assertNotIn("--profile devtest", result.stdout)

    def test_aistudio_build_output_is_consumed_by_the_real_devtest_packager(self):
        if os.name != "nt":
            self.skipTest("The native helper builder targets Windows drive paths.")
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source, releases = root / "source", root / "releases"
            self._write_fixture(source)
            for name in ("aistudio-proof", "package-release"):
                shutil.copytree(REPO_ROOT / "tools" / name, source / "tools" / name)
            for name in ("build-aistudio-proof.ps1", "release-editions.ps1", "package-gateway-devtest.ps1",
                         "package-gateway-release.ps1", "smoke-gateway-ui-release.ps1"):
                shutil.copyfile(REPO_ROOT / "tools" / name, source / "tools" / name)
            shutil.copyfile(REPO_ROOT / "scripts/aistudio-http-worker.mjs", source / "scripts/aistudio-http-worker.mjs")
            for path in (REPO_ROOT / "scripts/aistudio-http").glob("*.mjs"):
                destination = source / "scripts/aistudio-http" / path.name
                destination.parent.mkdir(exist_ok=True)
                shutil.copyfile(path, destination)
            (source / "tools/build-gateway-devtest.ps1").write_text(
                'param($Edition, $Jobs, [switch]$Isolated)\nif ($Edition -ne "desktop") { throw "expected desktop" }',
                encoding="utf-8")
            self.write_devtest_receipt(source, edition="desktop")
            inputs = root / "build inputs"
            for name in ("reference/internal/waa", "spidermonkey", "llvm/bin", "licenses"):
                (inputs / name).mkdir(parents=True)
            for name in ("reference/LICENSE", "licenses/MPL-2.0.txt", "licenses/NOTICE.txt", "licenses/unrelated.txt"):
                (inputs / name).write_text(f"fixture: {name}", encoding="utf-8")
            image = root / "native-image.fixture"
            image.write_bytes(subprocess.check_output([
                "node", "--input-type=module", "-e",
                "const m = await import(process.argv[1]); process.stdout.write(m.nativeImageFixture());",
                (REPO_ROOT / "scripts/tests/aistudio-native-fixture.mjs").as_uri(),
            ]))
            # Use fixture build outputs; run the real one-step wrapper, packager and checksum smoke.
            command = """
function git {
    if ($args -contains 'rev-parse') { '9b694a6b7c6439db1767a577994dfcc87a3cf588' }
    $global:LASTEXITCODE=0
}
function go {
    $out = $args[[array]::IndexOf($args, '-o') + 1]
    if ($env:TEST_NATIVE_IMAGE) { [IO.File]::Copy($env:TEST_NATIVE_IMAGE, $out) }
    else { [IO.File]::WriteAllText($out, 'not-an-executable') }
    $global:LASTEXITCODE=0
}
$ErrorActionPreference='Stop'
& ./tools/package-gateway-devtest.ps1 -Edition desktop -WithAistudioWeb -VersionId gateway-devtest-studio -ReleaseRoot $env:TEST_RELEASE_ROOT
if ($env:GATEWAY_AISTUDIO_RUNTIME_DIR) { throw 'runtime selection leaked' }
"""
            build_env = dict(
                os.environ, GATEWAY_AISTUDIO_BUILD_ROOT=str(inputs), GATEWAY_AISTUDIO_RUNTIME_DIR="",
                TEST_RELEASE_ROOT=str(releases), TEST_NATIVE_IMAGE="", AISTUDIO_WAA_HELPER_PATH="must-not-use.exe")
            invalid = self.run_ps("-Command", command, cwd=source, env=build_env)
            self.assertNotEqual(invalid.returncode, 0)
            self.assertIn("Windows x64", invalid.stdout + invalid.stderr)
            self.assertFalse(releases.exists())
            self.assertFalse(list((source / "target/aistudio-native").glob("*/build-receipt.json")))
            result = self.run_ps("-Command", command, cwd=source, env=dict(build_env, TEST_NATIVE_IMAGE=str(image)))
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("AI Studio Web resolved inside Gateway", result.stdout)
            self.assertEqual([p.name for p in releases.iterdir()], ["gateway-devtest-studio"])
            receipt_path, = (source / "target/aistudio-native").glob("*/build-receipt.json")
            receipt = json.loads(receipt_path.read_text(encoding="utf-8"))
            runtime = pathlib.Path(receipt["runtimeDir"])
            self.assertEqual(runtime.parent, pathlib.Path(receipt["executable"]).parent)
            env = dict(os.environ, GATEWAY_AISTUDIO_RUNTIME_DIR=str(runtime), GATEWAY_AISTUDIO_BUILD_ROOT="")
            check = ("-File", REPO_ROOT / "tools/package-gateway-devtest.ps1", "-WithAistudioWeb", "-DryRun")
            result = self.run_ps(*check, env=env)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("AI Studio native runtime verified", result.stdout)
            package = releases / "gateway-devtest-studio"
            self.assertTrue((package / "gateway-ui.exe").is_file())
            self.assertTrue((package / "gateway.exe").is_file())
            manifest = json.loads((package / "manifest.json").read_text(encoding="utf-8"))
            prefix = "scripts/aistudio-http/runtime/"
            included = {f["path"][len(prefix):]: f["sha256"] for f in manifest["files"]
                        if f["path"].startswith(prefix)}
            self.assertEqual(set(included), {"runtime-manifest.json", "aistudio-proof.exe", "licenses/NOTICE.txt",
                                             "licenses/MPL-2.0.txt", "licenses/AIStudio2API-LICENSE.txt"})
            for name, digest in included.items():
                self.assertEqual(digest.lower(), hashlib.sha256((runtime / name).read_bytes()).hexdigest())
            # Managed desktop ignores even a valid external file from another cwd.
            js = 'const m = await import(process.argv[1]); console.log(m.helperPath())'
            located = subprocess.check_output(["node", "--input-type=module", "-e", js,
                                               (package / "scripts/aistudio-http/native.mjs").as_uri()],
                                              env=dict(os.environ, GATEWAY_DESKTOP_MANAGED="1",
                                                       AISTUDIO_WAA_HELPER_PATH=str(image)), text=True, cwd=root)
            self.assertEqual(pathlib.Path(located.strip()), package / prefix / "aistudio-proof.exe")
            (runtime / "aistudio-proof.exe").write_bytes(b"tampered")
            result = self.run_ps(*check, env=env)
            self.assertNotEqual(result.returncode, 0)
            self.assertNotIn("--profile devtest", result.stdout)

    def test_release_packager_rejects_devtest_receipt(self):
        with tempfile.TemporaryDirectory() as directory:
            source = pathlib.Path(directory) / "source"
            self._write_fixture(source)
            self._write_build_provenance(source)
            path = source / "target/release/gateway-build-provenance.json"
            receipt = json.loads(path.read_text(encoding="utf-8"))
            receipt["buildKind"] = "devtest"
            path.write_text(json.dumps(receipt), encoding="utf-8")
            result = self._run_packager(source, pathlib.Path(directory) / "releases", write_provenance=False)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("build kind mismatch", result.stdout + result.stderr)

    def test_builder_writes_receipt_and_fails_closed_on_compiler_error(self):
        for exit_code in (0, 1):
            with self.subTest(exit_code=exit_code), tempfile.TemporaryDirectory() as directory:
                source = pathlib.Path(directory) / "source"
                self._write_fixture(source)
                for name in ("build-gateway-devtest.ps1", "release-editions.ps1",
                             "package-release/artifact-copy.ps1", "package-release/source-provenance.ps1"):
                    dest = source / "tools" / name
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(REPO_ROOT / "tools" / name, dest)
                # Substitute only the compiler process; execute the actual builder/receipt code.
                command = f"""
function rtk {{
    New-Item -ItemType Directory -Path target/devtest -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path (Get-Location) 'target/devtest/gateway.exe'), 'fixture')
    [IO.File]::WriteAllText((Join-Path (Get-Location) 'merged.rs'), 'fn merged() {{}}')
    $global:LASTEXITCODE={exit_code}
}}
& '{source.as_posix()}/tools/build-gateway-devtest.ps1' -Edition api -Jobs 2
"""
                result = self.run_ps("-Command", command)
                path = source / "target/devtest-editions/api/gateway-build-provenance.json"
                if exit_code:
                    self.assertNotEqual(result.returncode, 0)
                    self.assertFalse(path.exists())
                else:
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                    receipt = json.loads(path.read_text(encoding="utf-8"))
                    self.assertEqual(receipt["buildKind"], "devtest")
                    self.assertIn("Source changed during build", result.stdout)
                    self.assertTrue(receipt["sourceChangedDuringBuild"])
                    self.assertNotEqual(receipt["sourceTreeBeforeBuild"]["fingerprint"], receipt["sourceTreeFingerprint"])
                    self.assertEqual(receipt["sourceTree"], self._source_tree_state(source))
                    self.assertEqual(receipt["buildSettings"]["jobs"], 2)
                    self.assertEqual(receipt["buildSettings"]["defaultApiPort"], 4200)
                    self.assertEqual(receipt["buildSettings"]["dataDirectory"], ".ng")
                    self.assertFalse(receipt["buildSettings"]["isolated"])
                    self.assertTrue(receipt["managementLoginRequired"])
                    releases = source.parent / "releases"
                    version = "gateway-devtest-merged"
                    packed = self.run_ps("-File", PACKAGER, "-SourceRoot", source, "-VersionId", version,
                                         "-ReleaseRoot", releases, "-AllowCustomReleaseRoot", "-Edition", "api",
                                         "-BuildKind", "devtest", "-SkipBuild")
                    self.assertEqual(packed.returncode, 0, packed.stdout + packed.stderr)
                    manifest = json.loads((releases / version / "manifest.json").read_text(encoding="utf-8"))
                    self.assertTrue(manifest["sourceDrift"]["changedDuringBuild"])
                    self.assertEqual(manifest["sourceDrift"]["beforeBuild"], receipt["sourceTreeBeforeBuild"])
                    self.assertFalse(manifest["sourceDrift"]["changedAfterBuild"])

    def test_release_builder_rejects_the_same_mid_build_merge(self):
        with tempfile.TemporaryDirectory() as directory:
            source = pathlib.Path(directory)
            for name in ("build-gateway-release.ps1", "release-editions.ps1", "package-release/source-provenance.ps1"):
                destination = source / "tools" / name
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(REPO_ROOT / "tools" / name, destination)
            (source / "scripts").mkdir()
            # Only replace native processes, not source enumeration, artifact hashing or the receipt writer.
            command = """
function Start-Process {
    param($FilePath, $ArgumentList, $WorkingDirectory, $RedirectStandardOutput, $RedirectStandardError,
          $PassThru, $WindowStyle)
    if ($ArgumentList[0] -eq '-p') { [IO.File]::WriteAllText($RedirectStandardOutput, '22.22.0') }
    if ($ArgumentList[0] -eq 'build') {
        New-Item -ItemType Directory -Path target/release -Force | Out-Null
        [IO.File]::WriteAllText((Join-Path $WorkingDirectory 'target/release/gateway.exe'), 'fixture')
        [IO.File]::WriteAllText((Join-Path $WorkingDirectory 'merged.rs'), 'fn merged() {}')
    }
    $child = [pscustomobject]@{ Handle = 1; HasExited = $true; ExitCode = 0 }
    $child | Add-Member -MemberType ScriptMethod -Name WaitForExit -Value {}
    return $child
}
& ./tools/build-gateway-release.ps1 -Edition api -Jobs 2 -UseInstalledDependencies
"""
            result = self.run_ps("-Command", command, cwd=source)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("source tree changed during build", result.stdout + result.stderr)
            self.assertFalse((source / "target/release-editions/api/gateway-build-provenance.json").exists())
