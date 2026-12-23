"""Local contract tests; disposable fixtures stay inside this repository."""
from __future__ import annotations

import json
import contextlib
import io
import base64
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from bundle import archive, digest
from receive import check_source_owner, extract, safe_target, workspace_root
from snapshot import permitted, source_snapshot
from workspace import exclusive_workspace
from audit_snapshot import audit
from artifact import pack, read_chunk


ROOT = Path(__file__).resolve().parents[2]
SCRATCH = ROOT / ".tmp" / "remote-build-tests"


class TransferTests(unittest.TestCase):
    def setUp(self):
        SCRATCH.mkdir(parents=True, exist_ok=True)
        if not SCRATCH.resolve().is_relative_to(ROOT):
            raise RuntimeError("Test scratch escapes repository")
        self.temporary = tempfile.TemporaryDirectory(dir=SCRATCH)
        self.addCleanup(self.temporary.cleanup)
        self.base = Path(self.temporary.name)
        self.root = self.base / "workspace"
        self.root.mkdir()

    def test_workspace_rejects_relative_and_drive_root(self):
        with self.assertRaises(ValueError):
            workspace_root(Path("relative"))
        with self.assertRaises(ValueError):
            workspace_root(Path(self.root.anchor))
        self.assertEqual(workspace_root(self.root), self.root)

    def test_archive_path_boundary(self):
        for value in ["../other", "x/../y", "/absolute", "C:/outside", "x\\y", "x//y",
                      "src./file", "src/file ", "NUL.txt", "COM1/file"]:
            with self.subTest(value=value), self.assertRaises(ValueError):
                safe_target(self.root, value)
        self.assertEqual(safe_target(self.root, "src/main.rs"), self.root / "src/main.rs")

    @unittest.skipUnless(os.name == "nt", "Windows shared lock contract")
    def test_receiver_and_runner_share_an_exclusive_lock(self):
        (self.root / ".build-tools").mkdir()
        with exclusive_workspace(self.root):
            with self.assertRaises(OSError):
                with exclusive_workspace(self.root):
                    self.fail("Concurrent receiver acquired the lock")
            path = str(self.root / ".build-tools/build.lock").replace("'", "''")
            script = (f"try {{$f=[IO.File]::Open('{path}', 'OpenOrCreate', 'ReadWrite', 'None');"
                      "$f.Dispose(); exit 1} catch {exit 0}")
            self.assertEqual(subprocess.run(["powershell", "-NoProfile", "-Command", script]).returncode, 0)

    def test_tool_roundtrip_and_tamper(self):
        source = self.base / "tool.exe"
        source.write_bytes(b"fixture")
        output = self.base / "bundle"
        archive(output, {".build-tools/bin/tool.exe": source}, {"kind": "tools"})
        result = extract(output / "payload.zip", self.root)
        self.assertEqual(result["files"], 1)
        self.assertEqual((self.root / ".build-tools/bin/tool.exe").read_bytes(), b"fixture")
        plan = json.loads((output / "transfer.json").read_text())
        self.assertEqual(plan["archiveSha256"], digest(output / "payload.zip"))

    def test_unmanifested_and_tool_escape_rejected_before_write(self):
        for name in ["unexpected", "src/main.rs"]:
            target = self.base / (name.replace("/", "-") + ".zip")
            data = b"bad"
            manifest = {"schema": 1, "kind": "tools", "files": []}
            if name.startswith("src/"):
                manifest["files"] = [{"path": name, "bytes": len(data), "sha256": "0" * 64}]
            with zipfile.ZipFile(target, "x") as output:
                output.writestr("remote-build-manifest.json", json.dumps(manifest))
                output.writestr(name, data)
            with self.assertRaises(ValueError):
                extract(target, self.root)
        self.assertEqual(list(self.root.iterdir()), [])

    def test_identical_payload_skips_replace_but_validates_incoming_and_staging(self):
        source = self.base / "tool.exe"
        source.write_bytes(b"fixture")
        output = self.base / "bundle"
        archive(output, {".build-tools/bin/tool.exe": source}, {"kind": "tools"})
        extract(output / "payload.zip", self.root)
        with patch("receive.os.replace", side_effect=AssertionError("Unchanged file replaced")):
            extract(output / "payload.zip", self.root)
        staging = self.root / ".build-tools/bin/tool.exe.remote-build-new"
        staging.write_bytes(b"fixture")
        with self.assertRaisesRegex(ValueError, "Stale staging"):
            extract(output / "payload.zip", self.root)
        staging.unlink()
        corrupted = self.base / "corrupted.zip"
        with zipfile.ZipFile(output / "payload.zip") as original, zipfile.ZipFile(corrupted, "x") as bad:
            for entry in original.infolist():
                data = original.read(entry.filename)
                if entry.filename.endswith("tool.exe"):
                    data = b"corrupt"
                bad.writestr(entry, data)
        with self.assertRaisesRegex(ValueError, "payload hash mismatch"):
            extract(corrupted, self.root)
        source.write_bytes(b"updated")
        changed = self.base / "changed"
        archive(changed, {".build-tools/bin/tool.exe": source}, {"kind": "tools"})
        extract(changed / "payload.zip", self.root)
        self.assertEqual((self.root / ".build-tools/bin/tool.exe").read_bytes(), b"updated")

    def test_source_install_never_overwrites_unowned_checkout(self):
        (self.root / "existing.rs").write_text("protected")
        with self.assertRaises(ValueError):
            check_source_owner(self.root, {"new.rs": {}})
        self.assertEqual((self.root / "existing.rs").read_text(), "protected")

    def test_source_update_detects_changed_or_removed_input(self):
        path = self.root / "src.rs"
        path.write_text("before")
        state = self.root / ".build-tools/source.json"
        state.parent.mkdir()
        state.write_text(json.dumps({"files": [{"path": "src.rs", "sha256": digest(path)}]}))
        check_source_owner(self.root, {"src.rs": {}})
        with self.assertRaises(ValueError):
            check_source_owner(self.root, {})
        path.write_text("changed")
        with self.assertRaises(ValueError):
            check_source_owner(self.root, {"src.rs": {}})

    def test_sensitive_inputs_are_excluded(self):
        for name in [".env", ".env.local", ".ng/a", "target/x", ".tmp/private.png",
                     "credentials.json", "logs/test.log", "x/private.key",
                     "x/antigravity-oauth-client.json", "docs/evidence/session.json",
                     "deploy/gateway_data/a.json", "src/upstream/dots/output/debug.rs",
                     "output/search.rs", "src/upstream/dots/output/session.json"]:
            self.assertFalse(permitted(name), name)
        for name in [".env.example", "deploy/.env.example", "src/main.rs",
                     "src/upstream/dots/output/search.rs", "src/upstream/dots/output/tool.rs"]:
            self.assertTrue(permitted(name), name)

    @unittest.skipUnless(os.name == "nt", "Windows package lock contract")
    def test_artifact_return_binds_successful_build_receipt(self):
        version = "gateway-devtest-fixture"
        relative = f".build-tools/packages/{version}/gateway.exe"
        binary = self.root / relative
        binary.parent.mkdir(parents=True)
        binary.write_bytes(b"fixture executable")
        receipts = self.root / ".build-tools/receipts"
        receipts.mkdir()
        proof = {"success": True, "artifacts": [
            {"path": relative, "bytes": binary.stat().st_size, "sha256": digest(binary)}]}
        (receipts / "package-fixture.json").write_text(json.dumps(proof))
        metadata = pack(self.root, version)
        archive = metadata.with_suffix(".zip")
        value = json.loads(metadata.read_text())
        self.assertEqual(value["sha256"], digest(archive))
        with zipfile.ZipFile(archive) as source:
            self.assertEqual(source.read(version + "/gateway.exe"), b"fixture executable")
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream):
            read_chunk(self.root, version, 0, 20)
        self.assertEqual(base64.b64decode(stream.getvalue()), archive.read_bytes()[:20])
        with self.assertRaises(ValueError):
            pack(self.root, version)

    def test_artifact_return_rejects_missing_success_receipt(self):
        (self.root / ".build-tools/receipts").mkdir(parents=True)
        with self.assertRaises(ValueError):
            pack(self.root, "gateway-devtest-missing")

    def test_real_head_subset_supports_provenance_git_commands(self):
        repo = self.base / "repo"
        repo.mkdir()
        def git(*args, data=None):
            return subprocess.check_output(["git", "-C", str(repo),
                                            "--git-dir", str(repo / ".git"),
                                            "--work-tree", str(repo), *args], input=data)
        git("init", "--quiet")
        (repo / "src.rs").write_text("base\n")
        (repo / "run.log").write_text("do not transmit\n")
        git("add", "src.rs", "run.log")
        tree = git("write-tree").decode().strip()
        commit = git("-c", "user.name=Fixture", "-c", "user.email=fixture@invalid",
                     "commit-tree", tree, data=b"fixture\n").decode().strip()
        git("update-ref", "HEAD", commit)
        (repo / "src.rs").write_text("modified\n")
        (repo / "new.rs").write_text("new\n")
        (repo / "tools/nested").mkdir(parents=True)
        (repo / "tools/nested/run.ps1").write_text("Write-Output fixture\n")
        output = self.base / "source-bundle"
        source_snapshot(repo, output, ["new.rs", "tools/**"])
        proof = audit(repo, output)
        self.assertIn("tools/nested/run.ps1", proof["approvedUntracked"])
        # Install the synthetic snapshot with local Git instead of a portable tool tree.
        with zipfile.ZipFile(output / "payload.zip") as bundle:
            manifest = json.loads(bundle.read("remote-build-manifest.json"))
            for record in manifest["files"]:
                path = safe_target(self.root, record["path"])
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(bundle.read(record["path"]))
        def restored(*args):
            return subprocess.check_output(["git", "-C", str(self.root),
                                            "--git-dir", str(self.root / ".git"),
                                            "--work-tree", str(self.root), *args]).decode()
        restored("read-tree", "HEAD")
        self.assertEqual(restored("rev-parse", "HEAD").strip(), commit)
        self.assertTrue(restored("show", "-s", "--format=%cI", "HEAD").strip())
        self.assertIn("new.rs", restored("ls-files", "--cached", "--others", "--exclude-standard"))
        self.assertIn("tools/nested/run.ps1", restored("ls-files", "--others", "--exclude-standard"))
        status = restored("status", "--porcelain=v1", "--untracked-files=all")
        self.assertIn(" D run.log", status)
        self.assertIn(" M src.rs", status)
        self.assertIn("?? new.rs", status)
        self.assertIn("run.log", manifest["omittedTracked"])
        self.assertFalse((self.root / "run.log").exists())
        # A self-consistent ZIP can still omit an approved new file. Git inventory
        # must independently reject the same trailing-** regression we encountered.
        bad = self.base / "omitted-bundle"
        bad.mkdir()
        missing = "tools/nested/run.ps1"
        with zipfile.ZipFile(output / "payload.zip") as original:
            with zipfile.ZipFile(bad / "payload.zip", "x") as incomplete:
                for entry in original.infolist():
                    if entry.filename == missing:
                        continue
                    content = original.read(entry.filename)
                    if entry.filename == "remote-build-manifest.json":
                        damaged = json.loads(content)
                        damaged["files"] = [record for record in damaged["files"] if record["path"] != missing]
                        content = json.dumps(damaged).encode("utf-8")
                    incomplete.writestr(entry.filename, content)
        with self.assertRaises(ValueError):
            audit(repo, bad)


if __name__ == "__main__":
    unittest.main()
