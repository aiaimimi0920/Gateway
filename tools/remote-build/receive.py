"""Verify and install only a manifest-bound remote build bundle on local C:."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import stat
import subprocess
import zipfile
from workspace import exclusive_workspace


def digest(path: Path) -> str:
    value = hashlib.sha256()
    with path.open("rb") as source:
        for part in iter(lambda: source.read(1024 * 1024), b""):
            value.update(part)
    return value.hexdigest()


def workspace_root(raw: Path) -> Path:
    if not raw.is_absolute() or (os.name == "nt" and raw.drive.lower() != "c:"):
        raise ValueError("Remote build workspace must be an absolute local C: path")
    root = Path(os.path.abspath(raw))
    for path in [root, *root.parents]:
        if os.path.lexists(path) and (path.is_symlink()
            or bool(getattr(path.lstat(), "st_file_attributes", 0) & 0x400)):
            raise ValueError("Workspace contains a reparse point")
    if not root.is_dir() or root == Path(root.anchor):
        raise ValueError("Workspace must be an existing project directory")
    return root


def safe_target(root: Path, raw: str) -> Path:
    relative = PurePosixPath(raw)
    if (not raw or "\\" in raw or ":" in raw or relative.is_absolute()
            or any(part in ("", ".", "..") for part in raw.split("/"))):
        raise ValueError("Unsafe bundle path")
    for part in relative.parts:
        stem = part.split(".")[0].upper()
        if (part.endswith((".", " ")) or any(ord(char) < 32 for char in part)
                or any(char in '<>"|?*' for char in part)
                or stem in {"CON", "PRN", "AUX", "NUL"}
                or stem in {f"{prefix}{number}" for prefix in ("COM", "LPT") for number in range(1, 10)}):
            raise ValueError("Ambiguous Windows bundle path")
    target = root.joinpath(*relative.parts)
    cursor = root
    for part in relative.parts:
        cursor /= part
        if os.path.lexists(cursor) and (cursor.is_symlink()
            or bool(getattr(cursor.lstat(), "st_file_attributes", 0) & 0x400)):
            raise ValueError("Bundle target contains a reparse point")
    if not target.resolve().is_relative_to(root):
        raise ValueError("Bundle target escapes workspace")
    return target


def check_source_owner(root: Path, records: dict) -> None:
    active = safe_target(root, ".build-tools/source.json")
    if not active.exists():
        if any(path.name != ".build-tools" for path in root.iterdir()):
            raise ValueError("First source install requires a dedicated empty workspace")
        return
    previous = json.loads(active.read_text(encoding="utf-8"))
    for record in previous["files"]:
        name = record["path"]
        path = safe_target(root, name)
        if not path.is_file() or digest(path) != record["sha256"]:
            raise ValueError(f"Existing source changed: {name}")
        if not name.startswith(".git/") and name not in records:
            raise ValueError(f"Snapshot removes an existing source; explicit cleanup required: {name}")


def extract(archive: Path, root: Path) -> dict:
    root = workspace_root(root)
    with zipfile.ZipFile(archive) as source:
        manifest = json.loads(source.read("remote-build-manifest.json"))
        if manifest.get("schema") != 1 or manifest.get("kind") not in {"source", "tools"}:
            raise ValueError("Unsupported bundle manifest")
        records = {record["path"]: record for record in manifest["files"]}
        if len(records) != len(manifest["files"]):
            raise ValueError("Duplicate manifest paths")
        entries = source.infolist()
        if len({entry.filename.casefold() for entry in entries}) != len(entries):
            raise ValueError("Duplicate case-insensitive archive paths")
        if set(records) | {"remote-build-manifest.json"} != {entry.filename for entry in entries}:
            raise ValueError("Unmanifested archive entries")
        for entry in entries:
            if entry.filename == "remote-build-manifest.json":
                continue
            record = records[entry.filename]
            lower = entry.filename.casefold()
            if entry.file_size != record["bytes"] or stat.S_ISLNK(entry.external_attr >> 16):
                raise ValueError("Invalid archive entry")
            if manifest["kind"] == "tools" and (
                len(entry.filename.split("/")) < 3
                or entry.filename.split("/")[:1] != [".build-tools"]
                or entry.filename.split("/")[1] not in {"git", "pwsh", "node", "bin", "native"}):
                raise ValueError("Tool bundle writes outside the declared tool directories")
            if manifest["kind"] == "source" and lower.startswith(".build-tools/"):
                raise ValueError("Source bundle may not overwrite its toolchain or ownership")
            if lower.startswith(".git/") and entry.filename not in {
                ".git/HEAD", ".git/shallow", ".git/config", ".git/info/exclude",
                ".git/refs/heads/remote-build-snapshot",
            } and not (entry.filename.startswith(".git/objects/pack/pack-")
                       and entry.filename.endswith((".pack", ".idx"))):
                raise ValueError("Unexpected Git metadata in source bundle")
            safe_target(root, entry.filename)
        if manifest["kind"] == "source":
            check_source_owner(root, records)
        # All manifest entries are validated before the first destination write.
        for name, record in records.items():
            target = safe_target(root, name)
            target.parent.mkdir(parents=True, exist_ok=True)
            staging = safe_target(root, name + ".remote-build-new")
            if staging.exists():
                raise ValueError("Stale staging path exists")
            if target.is_file() and target.stat().st_size == record["bytes"] and digest(target) == record["sha256"]:
                # Do not replace identical Windows files; still verify the incoming bytes.
                value = hashlib.sha256()
                with source.open(name) as incoming:
                    for part in iter(lambda: incoming.read(1024 * 1024), b""):
                        value.update(part)
                if value.hexdigest() != record["sha256"]:
                    raise ValueError("Unchanged file payload hash mismatch")
                continue
            with source.open(name) as incoming, staging.open("xb") as outgoing:
                shutil.copyfileobj(incoming, outgoing, 1024 * 1024)
            if staging.stat().st_size != record["bytes"] or digest(staging) != record["sha256"]:
                raise ValueError("Extracted file hash mismatch")
            os.replace(staging, target)
    receipt_dir = safe_target(root, ".build-tools/receipts")
    receipt_dir.mkdir(parents=True, exist_ok=True)
    receipt_path = receipt_dir / f'{manifest["kind"]}-{digest(archive)}.json'
    if manifest["kind"] == "source":
        git = root / ".build-tools/git/cmd/git.exe"
        command = [str(git), "-C", str(root), "--git-dir", str(root / ".git"),
                   "--work-tree", str(root)]
        actual = subprocess.check_output([*command, "rev-parse", "HEAD"]).decode().strip()
        if actual != manifest["head"]:
            raise ValueError("Restored HEAD does not match source receipt")
        subprocess.run([*command, "read-tree", "HEAD"], check=True)
        active = safe_target(root, ".build-tools/source.json")
        active.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
                          encoding="utf-8", newline="\n")
    receipt_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
                            encoding="utf-8", newline="\n")
    return {"kind": manifest["kind"], "files": len(records), "receipt": str(receipt_path)}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("--plan", required=True, type=Path)
    parser.add_argument("--plan-sha256", required=True)
    args = parser.parse_args()
    root = workspace_root(args.root)
    if digest(args.plan) != args.plan_sha256:
        raise ValueError("Transfer plan changed")
    plan = json.loads(args.plan.read_text(encoding="utf-8"))
    if plan.get("schema") != 1:
        raise ValueError("Unsupported transfer plan")
    for part in plan["parts"]:
        path = Path(part["remotePath"]).resolve(strict=True)
        if os.name == "nt" and path.drive.lower() != "c:":
            raise ValueError("Transfer input must be on C:")
        if path.stat().st_size != part["bytes"] or digest(path) != part["sha256"]:
            raise ValueError("Transfer chunk mismatch")
    safe_target(root, ".build-tools").mkdir(exist_ok=True)
    safe_target(root, ".build-tools/build.lock")
    with exclusive_workspace(root):
        archive = safe_target(root, ".build-tools/transfers/" + plan["archiveSha256"] + ".zip")
        archive.parent.mkdir(parents=True, exist_ok=True)
        if not archive.exists():
            with archive.open("xb") as target:
                for part in plan["parts"]:
                    with Path(part["remotePath"]).open("rb") as source:
                        shutil.copyfileobj(source, target, 1024 * 1024)
        if archive.stat().st_size != plan["archiveBytes"] or digest(archive) != plan["archiveSha256"]:
            raise ValueError("Reassembled archive mismatch")
        print(json.dumps(extract(archive, root), ensure_ascii=False))


if __name__ == "__main__":
    main()
