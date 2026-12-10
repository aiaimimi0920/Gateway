"""Return a receipt-verified devtest ZIP through Herdr, without opening a server."""
from __future__ import annotations

import argparse
import base64
import json
from pathlib import Path
import re
import subprocess
import zipfile

from bundle import c_drive, digest, write_json
from receive import safe_target, workspace_root
from workspace import exclusive_workspace

CHUNK = 768 * 1024


def version_paths(root: Path, version: str) -> tuple[Path, Path]:
    if not re.fullmatch(r"gateway-devtest-[A-Za-z0-9][A-Za-z0-9._-]*", version):
        raise ValueError("Invalid devtest version")
    return (safe_target(root, f".build-tools/returns/{version}.zip"),
            safe_target(root, f".build-tools/returns/{version}.json"))


def pack(root: Path, version: str) -> Path:
    root = workspace_root(root)
    target, metadata = version_paths(root, version)
    package = safe_target(root, f".build-tools/packages/{version}")
    prefix = f".build-tools/packages/{version}/"
    with exclusive_workspace(root):
        receipts = safe_target(root, ".build-tools/receipts")
        proof = None
        for path in sorted(receipts.glob("package-*.json"), reverse=True):
            candidate = json.loads(path.read_text(encoding="utf-8"))
            files = candidate.get("artifacts", [])
            if candidate.get("success") and files and all(record["path"].startswith(prefix) for record in files):
                proof = candidate
                break
        if proof is None:
            raise ValueError("No successful package receipt for this exact version")
        records = {record["path"]: record for record in proof["artifacts"]}
        actual = {path.relative_to(root).as_posix() for path in package.rglob("*") if path.is_file()}
        if actual != set(records):
            raise ValueError("Package file set differs from successful receipt")
        if target.exists() or metadata.exists():
            raise ValueError("Return artifact already exists; preserve the prior delivery")
        target.parent.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(target, "x", zipfile.ZIP_DEFLATED, compresslevel=1) as output:
            for name, record in sorted(records.items()):
                path = safe_target(root, name)
                if path.stat().st_size != record["bytes"] or digest(path) != record["sha256"]:
                    raise ValueError(f"Package artifact changed: {name}")
                output.write(path, version + "/" + name.removeprefix(prefix))
                if digest(path) != record["sha256"]:
                    raise ValueError(f"Package artifact changed during archive: {name}")
        write_json(metadata, {"schema": 1, "version": version, "bytes": target.stat().st_size,
                              "sha256": digest(target), "buildReceipt": proof})
    return metadata


def read_chunk(root: Path, version: str, offset: int, length: int) -> None:
    root = workspace_root(root)
    archive, _ = version_paths(root, version)
    if offset < 0 or not 1 <= length <= CHUNK:
        raise ValueError("Invalid chunk bounds")
    with archive.open("rb") as source:
        source.seek(offset)
        print(base64.b64encode(source.read(length)).decode("ascii"))


def pull(machine: str, root: Path, version: str, python: str, output: Path) -> None:
    _, metadata = version_paths(root, version)
    raw = subprocess.check_output(["hc", "file", "read", "--on", machine, str(metadata)])
    proof = json.loads(raw.decode("utf-8"))
    if (proof.get("schema") != 1 or proof.get("version") != version
            or not isinstance(proof.get("bytes"), int) or not 0 < proof["bytes"] <= 8 * 1024**3
            or not re.fullmatch(r"[0-9a-f]{64}", proof.get("sha256", ""))):
        raise ValueError("Invalid remote return metadata")
    output = output.absolute()
    output.parent.mkdir(parents=True, exist_ok=True)
    c_drive(output.parent)
    partial = output.with_name(output.name + ".partial")
    receipt = output.with_suffix(output.suffix + ".receipt.json")
    if output.exists() or partial.exists() or receipt.exists():
        raise ValueError("Local return target already exists")
    script = str(root / "tools/remote-build/artifact.py")
    with partial.open("xb") as target:
        for offset in range(0, proof["bytes"], CHUNK):
            length = min(CHUNK, proof["bytes"] - offset)
            encoded = subprocess.check_output(["hc", "exec", "--on", machine, "--cwd", str(root),
                python, script, "read", "--root", str(root), "--version", version,
                "--offset", str(offset), "--length", str(length)])
            data = base64.b64decode(encoded.strip(), validate=True)
            if len(data) != length:
                raise ValueError("Remote artifact chunk length mismatch")
            target.write(data)
            if offset % (CHUNK * 32) == 0:
                print(f"received {offset + length}/{proof['bytes']}", flush=True)
    if partial.stat().st_size != proof["bytes"] or digest(partial) != proof["sha256"]:
        raise ValueError("Returned artifact hash mismatch; partial file retained")
    partial.rename(output)
    write_json(receipt, proof)
    print(json.dumps({"path": str(output), "bytes": proof["bytes"], "sha256": proof["sha256"]}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["pack", "read", "pull"])
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--machine")
    parser.add_argument("--python")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--offset", type=int, default=0)
    parser.add_argument("--length", type=int, default=CHUNK)
    args = parser.parse_args()
    if args.action == "pack":
        print(pack(args.root, args.version))
    elif args.action == "read":
        read_chunk(args.root, args.version, args.offset, args.length)
    else:
        if not all([args.machine, args.python, args.output]):
            parser.error("pull requires --machine, --python and --output")
        pull(args.machine, args.root, args.version, args.python, args.output)
