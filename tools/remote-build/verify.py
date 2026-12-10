"""Verify the frozen source manifest and the exact Git-visible build inputs."""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess

from receive import digest, safe_target, workspace_root


def verify(root: Path) -> dict:
    root = workspace_root(root)
    receipt = safe_target(root, ".build-tools/source.json")
    manifest = json.loads(receipt.read_text(encoding="utf-8"))
    if manifest.get("kind") != "source" or manifest.get("schema") != 1:
        raise ValueError("Invalid source receipt")
    expected = set()
    for record in manifest["files"]:
        path = safe_target(root, record["path"])
        if not path.is_file() or path.stat().st_size != record["bytes"] or digest(path) != record["sha256"]:
            raise ValueError(f"Source differs from frozen snapshot: {record['path']}")
        if not record["path"].startswith(".git/"):
            expected.add(record["path"])
    git = root / ".build-tools/git/cmd/git.exe"
    command = [str(git), "-C", str(root), "--git-dir", str(root / ".git"),
               "--work-tree", str(root)]
    head = subprocess.check_output([*command, "rev-parse", "HEAD"]).decode().strip()
    if head != manifest["head"]:
        raise ValueError("HEAD differs from frozen snapshot")
    names = subprocess.check_output([*command, "ls-files", "-z", "--cached", "--others",
                                     "--exclude-standard"]).decode("utf-8").split("\0")
    actual = {name for name in names if name and (root / name).is_file()
              and not name.startswith((".tmp/", "release/", "output/"))
              and not any(part in {"target", "node_modules", ".runtime"} for part in name.split("/"))}
    if actual != expected:
        raise ValueError("Unexpected Git-visible source set: " +
                         json.dumps({"extra": sorted(actual - expected),
                                     "missing": sorted(expected - actual)}))
    return {"head": head, "sourceReceiptSha256": digest(receipt), "files": len(expected),
            "omittedTracked": manifest["omittedTracked"]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", required=True, type=Path)
    print(json.dumps(verify(parser.parse_args().root), ensure_ascii=False))
