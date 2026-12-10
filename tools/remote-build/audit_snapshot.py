"""Independently compare a source ZIP with Git inventory, not pathlib glob output."""
from __future__ import annotations

import argparse
from fnmatch import fnmatchcase
import json
from pathlib import Path
import zipfile

from bundle import c_drive, digest, git
from snapshot import permitted


def audit(root: Path, bundle: Path) -> dict:
    root = c_drive(root)
    with zipfile.ZipFile(bundle / "payload.zip") as archive:
        manifest = json.loads(archive.read("remote-build-manifest.json"))
    if manifest.get("kind") != "source":
        raise ValueError("A source snapshot is required")
    patterns = manifest["includedUntrackedPatterns"]
    tracked = {name for name in git(root, "ls-files", "-z").decode("utf-8").split("\0") if name}
    untracked = {name for name in git(root, "ls-files", "-z", "--others",
                 "--exclude-standard").decode("utf-8").split("\0") if name}
    approved_new = {name for name in untracked if any(fnmatchcase(name, pattern) for pattern in patterns)}
    expected = {name for name in tracked | approved_new if permitted(name) and (root / name).is_file()}
    records = {record["path"]: record for record in manifest["files"]
               if not record["path"].startswith(".git/")}
    if set(records) != expected:
        raise ValueError(json.dumps({"missing": sorted(expected - set(records)),
                                     "unexpected": sorted(set(records) - expected)}, ensure_ascii=False))
    changed = [name for name, record in records.items()
               if (root / name).stat().st_size != record["bytes"] or digest(root / name) != record["sha256"]]
    if changed:
        raise ValueError("Worktree changed after snapshot: " + json.dumps(changed, ensure_ascii=False))
    head = git(root, "rev-parse", "HEAD").decode("ascii").strip()
    if head != manifest["head"]:
        raise ValueError("HEAD changed after snapshot")
    return {"head": head, "files": len(records), "approvedUntracked": sorted(approved_new),
            "excludedUntracked": sorted(untracked - approved_new)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("--bundle", required=True, type=Path)
    print(json.dumps(audit(**vars(parser.parse_args())), ensure_ascii=False, indent=2))
