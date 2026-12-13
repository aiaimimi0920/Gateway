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

    def test_removed_aistudio_runtime_inputs_do_not_affect_the_plan(self):
        script = REPO_ROOT / "tools/package-gateway-devtest.ps1"
        removed = self.run_ps("-File", script, "-WithAistudioWeb", "-DryRun")
        self.assertNotEqual(removed.returncode, 0)
        self.assertNotIn("--profile devtest", removed.stdout)
        # Former Go/DLL build inputs are ignored: the provider is always compiled into gateway.exe.
        with tempfile.TemporaryDirectory() as directory:
            result = self.run_ps("-File", script, "-DryRun",
                                 env=dict(os.environ, GATEWAY_AISTUDIO_RUNTIME_DIR=directory,
                                          GATEWAY_AISTUDIO_BUILD_ROOT=directory))
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("--profile devtest", result.stdout)
        self.assertNotIn("AI Studio", result.stdout + result.stderr)

    def test_devtest_package_ships_no_aistudio_native_runtime(self):
        if os.name != "nt":
            self.skipTest("The devtest packager targets Windows drive paths.")
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source, releases = root / "source", root / "releases"
            self._write_fixture(source)
            shutil.copytree(REPO_ROOT / "tools/package-release", source / "tools/package-release")
            for name in ("release-editions.ps1", "package-gateway-devtest.ps1",
                         "package-gateway-release.ps1", "smoke-gateway-ui-release.ps1"):
                shutil.copyfile(REPO_ROOT / "tools" / name, source / "tools" / name)
            for path in (REPO_ROOT / "scripts/aistudio-http").glob("*.mjs"):
                destination = source / "scripts/aistudio-http" / path.name
                destination.parent.mkdir(exist_ok=True)
                shutil.copyfile(path, destination)
            (source / "tools/build-gateway-devtest.ps1").write_text(
                'param($Edition, $Jobs, [switch]$Isolated)\nif ($Edition -ne "desktop") { throw "expected desktop" }',
                encoding="utf-8")
            self.write_devtest_receipt(source, edition="desktop")
            command = """
$ErrorActionPreference='Stop'
& ./tools/package-gateway-devtest.ps1 -Edition desktop -VersionId gateway-devtest-studio -ReleaseRoot $env:TEST_RELEASE_ROOT
"""
            env = dict(os.environ, TEST_RELEASE_ROOT=str(releases), GATEWAY_AISTUDIO_BUILD_ROOT="",
                       GATEWAY_AISTUDIO_RUNTIME_DIR="")
            result = self.run_ps("-Command", command, cwd=source, env=env)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            package = releases / "gateway-devtest-studio"
            self.assertTrue((package / "gateway.exe").is_file())
            self.assertTrue((package / "scripts/aistudio-http/auth.mjs").is_file())
            manifest = json.loads((package / "manifest.json").read_text(encoding="utf-8"))
            self._assert_aistudio_licenses(package, manifest)
            shipped = [f["path"] for f in manifest["files"]]
            shipped += [p.relative_to(package).as_posix() for p in package.rglob("*") if p.is_file()]
            for path in shipped:
                name = path.rsplit("/", 1)[-1].lower()
                self.assertNotIn(name, {"aistudio-proof.exe", "aistudio-runtime.dll", "aistudio-http-worker.mjs"})
                self.assertFalse(path.startswith("scripts/aistudio-http/runtime/"), path)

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

    def test_skip_build_requires_boolean_link_evidence(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source, releases = root / "source", root / "releases"
            self._write_fixture(source)
            self._write_build_provenance(source)
            devtest = self.write_devtest_receipt(source)
            release = source / "target/release/gateway-build-provenance.json"
            for path in (release, devtest):
                original = json.loads(path.read_text(encoding="utf-8"))
                for invalid in (None, False, "true", 1):
                    with self.subTest(kind=path.parent.name, invalid=invalid):
                        receipt = original.copy()
                        if invalid is None:
                            del receipt["aistudioWaaLinked"]
                        else:
                            receipt["aistudioWaaLinked"] = invalid
                        path.write_text(json.dumps(receipt), encoding="utf-8")
                        if path == devtest:
                            result = self.package_web(source, releases)
                        else:
                            result = self._run_packager(source, releases, write_provenance=False)
                        self.assertNotEqual(result.returncode, 0)
                        self.assertIn("aistudioWaaLinked=true", "".join((result.stdout + result.stderr).split()))
                        self.assertFalse(releases.exists())

    def _link_probe_fixture(self):
        # A real, isolated child exercises argv, stdout and native exit handling.
        # Only the edition snapshot has the fixture response beside the executable.
        directory = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        binary = directory / "gateway.exe"
        if os.name == "nt":
            compiler = pathlib.Path(os.environ["SystemRoot"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
            program = directory / "Probe.cs"
            program.write_text("""
using System;
using System.IO;
class Probe {
    static int Main(string[] args) {
        if (args.Length != 2 || args[0] != "--aistudio-runtime" || args[1] != "--check-linked") return 99;
        var response = File.ReadAllText("probe.txt");
        Console.Write(response.Substring(1));
        return int.Parse(response.Substring(0, 1));
    }
}
""", encoding="utf-8")
            subprocess.run([compiler, "/nologo", "/target:exe", f"/out:{binary}", program],
                           cwd=directory, check=True, capture_output=True, timeout=30)
        else:
            binary.write_text("""#!/bin/sh
[ "$#" = 2 ] && [ "$1" = "--aistudio-runtime" ] && [ "$2" = "--check-linked" ] || exit 99
code=$(head -c 1 probe.txt)
tail -c +2 probe.txt
exit "$code"
""", encoding="utf-8")
            binary.chmod(0o755)
        return binary

    def test_builder_writes_receipt_and_fails_closed_on_compiler_error(self):
        binary = self._link_probe_fixture()
        marker = "aistudio-waa-linked\n"
        for exit_code, probe_code, reply in (
            (0, 0, marker), (1, 0, marker), (0, 2, marker), (0, 0, marker * 2), (0, 0, marker.upper()),
        ):
            with self.subTest(compiler=exit_code, probe=probe_code, reply=reply), tempfile.TemporaryDirectory() as directory:
                source = pathlib.Path(directory) / "source"
                self._write_fixture(source)
                snapshot = source / "target/devtest-editions/api"
                snapshot.mkdir(parents=True)
                (snapshot / "probe.txt").write_text(f"{probe_code}{reply}", encoding="utf-8")
                for name in ("build-gateway-devtest.ps1", "release-editions.ps1",
                             "package-release/artifact-copy.ps1", "package-release/source-provenance.ps1"):
                    dest = source / "tools" / name
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(REPO_ROOT / "tools" / name, dest)
                # Substitute only the compiler process; execute the actual builder/receipt code.
                command = f"""
function rtk {{
    New-Item -ItemType Directory -Path target/devtest -Force | Out-Null
    Copy-Item -LiteralPath $env:FIXTURE_BINARY -Destination target/devtest/gateway.exe
    [IO.File]::WriteAllText((Join-Path (Get-Location) 'merged.rs'), 'fn merged() {{}}')
    $global:LASTEXITCODE={exit_code}
}}
& ./tools/build-gateway-devtest.ps1 -Edition api -Jobs 2
"""
                result = self.run_ps("-Command", command, cwd=source, env=dict(os.environ, FIXTURE_BINARY=str(binary)))
                path = snapshot / "gateway-build-provenance.json"
                if exit_code or probe_code or reply != marker:
                    self.assertNotEqual(result.returncode, 0)
                    self.assertFalse(path.exists())
                    reason = "devtest command failed" if exit_code else "AI Studio link check failed"
                    self.assertIn(reason, result.stdout + result.stderr)
                else:
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                    receipt = json.loads(path.read_text(encoding="utf-8"))
                    self.assertEqual(receipt["buildKind"], "devtest")
                    self.assertIs(receipt["aistudioWaaLinked"], True)
                    self.assertEqual(receipt["artifacts"][0]["sha256"], hashlib.sha256(binary.read_bytes()).hexdigest())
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
            for name in ("build-gateway-release.ps1", "release-editions.ps1",
                         "package-release/artifact-copy.ps1", "package-release/source-provenance.ps1"):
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
