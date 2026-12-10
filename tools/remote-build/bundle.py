"""Low-memory, hash-bound archive construction for a trusted Windows build host."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import zipfile

CHUNK_SIZE = 7 * 1024 * 1024  # Older Herdr hosts reject puts over 8 MiB.


def digest(path: Path) -> str:
    result = hashlib.sha256()
    with path.open("rb") as source:
        for data in iter(lambda: source.read(1024 * 1024), b""):
            result.update(data)
    return result.hexdigest()


def safe_relative(raw: str) -> str:
    path = PurePosixPath(raw)
    if (not raw or "\\" in raw or ":" in raw or path.is_absolute()
            or any(part in ("", ".", "..") for part in raw.split("/"))):
        raise ValueError(f"Unsafe archive path: {raw!r}")
    return path.as_posix()


def c_drive(path: Path) -> Path:
    path = path.resolve(strict=True)
    if os.name == "nt" and path.drive.lower() != "c:":
        raise ValueError(f"Hot build input must be on C: {path}")
    return path


def write_json(path: Path, value: object) -> None:
    with path.open("w", encoding="utf-8", newline="\n") as output:
        json.dump(value, output, ensure_ascii=False, indent=2)
        output.write("\n")


def archive(output: Path, files: dict[str, Path], metadata: dict) -> Path:
    """Write new bundles only; callers cannot silently overwrite a prior receipt."""
    output = Path(os.path.abspath(output))
    output.parent.mkdir(parents=True, exist_ok=True)
    c_drive(output.parent)
    output.mkdir(exist_ok=False)
    records = []
    archive_path = output / "payload.zip"
    with zipfile.ZipFile(archive_path, "x", zipfile.ZIP_DEFLATED,
                         compresslevel=1, allowZip64=True) as target:
        for name, source in sorted(files.items()):
            safe_relative(name)
            source = c_drive(source)
            before = (source.stat().st_size, source.stat().st_mtime_ns)
            sha = digest(source)
            target.write(source, name)
            after = (source.stat().st_size, source.stat().st_mtime_ns)
            if before != after or sha != digest(source):
                raise RuntimeError(f"Input changed during snapshot: {name}")
            records.append({"path": name, "bytes": before[0], "sha256": sha})
        manifest = {"schema": 1, **metadata, "files": records}
        target.writestr("remote-build-manifest.json",
                        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n")
    for record in records:
        path = files[record["path"]]
        if path.stat().st_size != record["bytes"] or digest(path) != record["sha256"]:
            raise RuntimeError(f"Input changed before snapshot completed: {record['path']}")
    archive_sha = digest(archive_path)
    parts = []
    with archive_path.open("rb") as source:
        for index in range((archive_path.stat().st_size + CHUNK_SIZE - 1) // CHUNK_SIZE):
            part = output / f"payload-{archive_sha[:16]}.{index:04d}.part"
            with part.open("xb") as target:
                target.write(source.read(CHUNK_SIZE))
            parts.append({"name": part.name, "bytes": part.stat().st_size,
                          "sha256": digest(part)})
    receipt = {"schema": 1, "archiveSha256": archive_sha,
               "archiveBytes": archive_path.stat().st_size, "parts": parts}
    write_json(output / "transfer.json", receipt)
    return output / "transfer.json"


def tool_files(sources: dict[str, Path]) -> dict[str, Path]:
    files = {}
    for destination, root in sources.items():
        root = c_drive(root)
        if root.is_file():
            files[safe_relative(destination)] = root
            continue
        for source in root.rglob("*"):
            if not source.is_file():
                continue
            resolved = c_drive(source)
            if not resolved.is_relative_to(root):
                raise ValueError(f"Tool link escapes its root: {source}")
            relative = source.relative_to(root).as_posix()
            files[safe_relative(f"{destination}/{relative}")] = source
    return files


def git(root: Path, *args: str, data: bytes | None = None) -> bytes:
    return subprocess.run(["git", "--no-optional-locks", "-C", str(root),
                           "--git-dir", str(root / ".git"), "--work-tree", str(root), *args],
                          input=data, capture_output=True, check=True).stdout


def tools(output: Path, git_root: Path, node_root: Path, pwsh_root: Path) -> Path:
    sources = {
        ".build-tools/git": git_root,
        ".build-tools/pwsh": pwsh_root,
    }
    node_root = c_drive(node_root)
    # Never copy global npm packages or their symlinks (coding CLIs, auth, etc.).
    for name in ["node.exe", "npm", "npm.cmd", "npm.ps1", "npx", "npx.cmd", "npx.ps1"]:
        if (node_root / name).is_file():
            sources[f".build-tools/node/{name}"] = node_root / name
    sources[".build-tools/node/node_modules/npm"] = node_root / "node_modules/npm"
    for command in ["cargo-nextest.exe", "rtk.exe"]:
        resolved = shutil.which(command)
        if not resolved:
            raise RuntimeError(f"Required trusted local tool missing: {command}")
        sources[f".build-tools/bin/{command}"] = Path(resolved)
    files = tool_files(sources)
    return archive(output, files, {"kind": "tools", "source": "existing-local-tools"})
