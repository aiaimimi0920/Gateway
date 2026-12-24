import hashlib
import json
import pathlib
import re
import tempfile
import unittest

from gateway_package_fixture import (
    AISTUDIO_LICENSES, AISTUDIO_NOTICE, GATEWAY_ROOT, PACKAGE_DOCUMENTATION, GatewayPackageFixture,
)


class GatewayPackageLayoutContractTests(GatewayPackageFixture):
    def test_aistudio_notice_tracks_locked_release_and_attribution(self):
        crate = GATEWAY_ROOT / "crates/gateway-aistudio-waa"
        lock = json.loads((crate / "spidermonkey.lock.json").read_text(encoding="utf-8"))
        assets = (crate / "assets/NOTICE.md").read_text(encoding="utf-8")
        notice = (GATEWAY_ROOT / AISTUDIO_NOTICE).read_text(encoding="utf-8")
        self.assertIn(f"/releases/tag/v{lock['version']}", notice)
        revision = re.search(r"pinned revision `([a-f0-9]{40})`", assets)
        self.assertIsNotNone(revision)
        self.assertIn(f"/AIStudio2API/tree/{revision[1]}/internal/waa", notice)
        self.assertRegex(notice, r"/firefox/tree/[0-9a-f]{40}")
        for path in AISTUDIO_LICENSES:
            if path != AISTUDIO_NOTICE:
                self.assertIn(pathlib.PurePosixPath(path).name, notice)

    def test_missing_aistudio_license_blocks_publication(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source, releases = root / "source", root / "releases"
            self._write_fixture(source)
            (source / AISTUDIO_LICENSES["docs/licenses/aistudio-waa/MPL-2.0.txt"]).unlink()
            result = self._run_packager(source, releases)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("MPL-2.0.txt", "".join((result.stdout + result.stderr).split()))
            self.assertFalse((releases / "contract-v1").exists())
            self.assertFalse((source / "target/release-evidence/contract-v1").exists())

    def test_staged_package_has_deterministic_gateway_layout_and_metadata(self):
        with tempfile.TemporaryDirectory() as temporary_directory:
            temporary_root = pathlib.Path(temporary_directory)
            source_root = temporary_root / "Gateway-source"
            release_root = temporary_root / "release" / "Gateway"
            source_root.mkdir(parents=True)
            self._write_fixture(source_root)

            first = self._run_packager(source_root, release_root)
            self.assertEqual(
                first.returncode,
                0,
                msg=f"stdout:\n{first.stdout}\nstderr:\n{first.stderr}",
            )

            destination = release_root / "contract-v1"
            self.assertTrue(destination.is_dir())
            self.assertEqual([destination], list(release_root.iterdir()))

            required_files = {
                "gateway.exe",
                "gateway-ui.exe",
                "routes.yaml",
                "routes.example.yaml",
                ".env.example",
                "gateway-build-provenance.json",
                "manifests/schema/gateway.json",
                "manifests/lines/example/official.json",
                "scripts/worker.mjs",
                "scripts/package.json",
                "scripts/invoke-gateway-live-provider-canary.ps1",
                "deploy/.env.example",
                "deploy/README.md",
                "deploy/docker-compose.local.yml",
                "deploy/springbok.vps.json",
                "deploy/springbok.ssh.json",
                "deploy/docker-compose.yml",
                "deploy/docker-deploy.sh",
                "deploy/docker-entrypoint.sh",
                "tools/smoke-gateway-packaged-runtime.ps1",
                "manifest.json",
                "checksums.sha256",
            }
            schema_files = {
                f"deploy/postgres/initdb/{path.name}"
                for path in (GATEWAY_ROOT / "deploy/postgres/initdb").glob("*.sql")
            }
            required_files.update(schema_files)
            actual_files = {
                path.relative_to(destination).as_posix()
                for path in destination.rglob("*")
                if path.is_file()
            }
            self.assertTrue(required_files.issubset(actual_files), required_files - actual_files)
            for relative in schema_files:
                self.assertEqual(
                    (source_root / relative).read_bytes(),
                    (destination / relative).read_bytes(),
                    relative,
                )

            for forbidden in (
                "scripts/node_modules",
                "scripts/.runtime",
                "scripts/output",
                "tools/line-evidence",
                "deploy/.env",
                "deploy/gateway_data",
                "deploy/redis_data",
                "deploy/docker-compose.dev.yml",
                "deploy/docker-dev-entrypoint.sh",
            ):
                self.assertFalse((destination / pathlib.PurePosixPath(forbidden)).exists())

            manifest = json.loads((destination / "manifest.json").read_text(encoding="utf-8"))
            self._assert_aistudio_licenses(destination, manifest)
            self.assertEqual(manifest["schemaVersion"], 1)
            self.assertEqual(manifest["app"], "Gateway")
            self.assertEqual(manifest["sourceProject"], "Gateway")
            self.assertEqual(manifest["versionId"], "contract-v1")
            self.assertEqual(manifest["checksums"], "checksums.sha256")
            self.assertIn("sourceRevision", manifest)
            self.assertIn("buildTimestamp", manifest)
            self.assertIn("packagerVersion", manifest)
            self.assertIn("sourceTreeFingerprint", manifest)
            self.assertIn("sourceTreeDirty", manifest)
            self.assertIn("sourceTree", manifest)

            executable_records = {record["name"]: record for record in manifest["exes"]}
            self.assertEqual(
                set(executable_records),
                {"gateway.exe", "gateway-ui.exe"},
            )
            support_records = {
                record["path"]: record for record in manifest["supportFiles"]
            }
            support_paths = set(support_records)
            self.assertIn("routes.yaml", support_paths)
            self.assertIn("routes.example.yaml", support_paths)
            self.assertIn(".env.example", support_paths)
            self.assertEqual(
                support_records[".env.example"]["kind"],
                "environment-template",
            )
            self.assertIn("gateway-build-provenance.json", support_paths)
            self.assertEqual(
                support_records["gateway-build-provenance.json"]["kind"],
                "build-provenance",
            )
            self.assertEqual(manifest["layout"]["environmentTemplate"], ".env.example")
            self.assertEqual(
                manifest["layout"]["buildProvenance"],
                "gateway-build-provenance.json",
            )
            self.assertNotIn("routes.fixture.yaml", support_paths)
            self.assertFalse((destination / "routes.fixture.yaml").exists())
            self.assertIn("manifests/schema/gateway.json", support_paths)
            self.assertIn("scripts/worker.mjs", support_paths)
            for relative in required_files:
                if relative.startswith("deploy/postgres/initdb/"):
                    self.assertIn(relative, support_paths)
            self.assertIn("scripts/invoke-gateway-live-provider-canary.ps1", support_paths)
            self.assertEqual(
                {path for path in support_paths if path.startswith("docs/")},
                set(PACKAGE_DOCUMENTATION),
            )
            deploy_guide = (destination / "deploy/README.md").read_text(encoding="utf-8")
            for path in re.findall(r"\(\.\./(docs/[^)]+)\)", deploy_guide):
                self.assertIn(path, support_paths)
                self.assertTrue((destination / path).is_file(), path)
            for path in PACKAGE_DOCUMENTATION:
                self.assertEqual(support_records[path]["kind"], "documentation")
            self.assertIn("tools/smoke-gateway-packaged-runtime.ps1", support_paths)
            self.assertNotIn("tools/run-gateway-line-evidence.ps1", support_paths)
            self.assertFalse((destination / "tools/run-gateway-line-evidence.ps1").exists())

            for record in [*manifest["exes"], *manifest["supportFiles"]]:
                relative = pathlib.PurePosixPath(record["path"])
                self.assertFalse(relative.is_absolute())
                self.assertNotIn("..", relative.parts)
                self.assertNotIn("\\", record["path"])
                payload = destination / pathlib.PurePath(*relative.parts)
                self.assertEqual(record["bytes"], payload.stat().st_size)
                self.assertEqual(
                    record["sha256"],
                    hashlib.sha256(payload.read_bytes()).hexdigest(),
                )

            checksum_entries = {}
            for line in (destination / "checksums.sha256").read_text(encoding="utf-8").splitlines():
                digest, relative = line.split("  ", 1)
                checksum_entries[relative] = digest
            for relative in sorted(actual_files - {"checksums.sha256"}):
                payload = destination / pathlib.PurePath(*pathlib.PurePosixPath(relative).parts)
                self.assertEqual(
                    checksum_entries[relative],
                    hashlib.sha256(payload.read_bytes()).hexdigest(),
                )

            source_provenance = source_root / "target/release/gateway-build-provenance.json"
            packaged_provenance = destination / "gateway-build-provenance.json"
            evidence_provenance = (
                source_root
                / "target/release-evidence/contract-v1/gateway-build-provenance.json"
            )
            self.assertEqual(source_provenance.read_bytes(), packaged_provenance.read_bytes())
            self.assertEqual(packaged_provenance.read_bytes(), evidence_provenance.read_bytes())
            self.assertIn(".env.example", checksum_entries)
            self.assertIn("gateway-build-provenance.json", checksum_entries)

            manifest_bytes = (destination / "manifest.json").read_bytes()
            checksums_bytes = (destination / "checksums.sha256").read_bytes()
            second = self._run_packager(source_root, release_root)
            self.assertNotEqual(second.returncode, 0)
            self.assertEqual(manifest_bytes, (destination / "manifest.json").read_bytes())
            self.assertEqual(checksums_bytes, (destination / "checksums.sha256").read_bytes())
            self.assertFalse(any(path.name.startswith(".contract-v1.staging-") for path in release_root.iterdir()))


if __name__ == "__main__":
    unittest.main()
