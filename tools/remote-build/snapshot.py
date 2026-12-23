"""Create a credential-free source snapshot, keeping the real HEAD identity.

The Git object subset is intentionally incomplete for omitted runtime outputs;
it supports ls-files/status/show, not checkout/reset/history traversal.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess

from bundle import archive, c_drive, git, safe_relative, tool_files, tools
from receive import safe_target

EXCLUDED_DIRS = {".git", ".ng", ".runtime", "node_modules", "target", "output",
                 ".playwright-cli", ".memsearch", ".build-tools", "__pycache__"}
EXCLUDED_ROOTS = {".tmp", "release"}
ALLOWED_ENV = {".env.example", "deploy/.env.example"}
# These are Rust modules, not generated output. Keep all other output trees excluded.
OUTPUT_MODULES = {"src/upstream/dots/output/search.rs", "src/upstream/dots/output/tool.rs"}
BUILD_EVIDENCE = {
    "docs/evidence/luma/gateway-luma-mcp-models-20261120/contracts/models.json",
    "docs/evidence/luma/gateway-luma-mcp-models-20261120/contracts/model-descriptions.json",
}


def permitted(name: str) -> bool:
    path = safe_relative(name)
    parts = path.split("/")
    if parts[0].lower() in EXCLUDED_ROOTS:
        return False
    if path not in OUTPUT_MODULES and any(part.lower() in EXCLUDED_DIRS for part in parts):
        return False
    if path.startswith("docs/evidence/") and path not in BUILD_EVIDENCE:
        return False
    if path.startswith(("deploy/gateway_data/", "deploy/redis_data/")):
        return False
    filename = parts[-1].lower()
    if filename.startswith(".env") and path not in ALLOWED_ENV:
        return False
    if filename in {"auth.json", ".git-credentials", "credentials.json", "antigravity-oauth-client.json"}:
        return False
    return not filename.endswith((".log", ".db", ".sqlite", ".sqlite3", ".pem", ".key"))


def source_files(root: Path, includes: list[str]) -> tuple[dict[str, Path], list[str]]:
    tracked = git(root, "ls-files", "-z").decode("utf-8").split("\0")
    names = {name for name in tracked if name}
    for pattern in includes:
        safe_relative(pattern)
        # pathlib's trailing ** matches directories only on supported Python versions.
        recursive = pattern + "/*" if pattern.endswith("/**") else pattern
        for source in root.glob(recursive):
            if source.is_file():
                name = source.relative_to(root).as_posix()
                if permitted(name) and name not in names:
                    check = subprocess.run(["git", "-C", str(root), "check-ignore", "-q", "--", name])
                    if check.returncode != 1:
                        raise ValueError(f"Untracked input is ignored or cannot be checked: {name}")
                    names.add(name)
    omitted = sorted(name for name in names if not permitted(name))
    files = {}
    for name in sorted(names):
        if not permitted(name):
            continue
        source = safe_target(root, name)
        if not source.exists():
            continue  # Tracked deletion remains a deletion in the index.
        if not source.is_file() or source.is_symlink() or not c_drive(source).is_relative_to(root):
            raise ValueError(f"Snapshot input is not a regular in-root file: {name}")
        files[name] = source
    return files, omitted


def source_snapshot(root: Path, output: Path, includes: list[str]) -> Path:
    root = c_drive(root)
    if not (root / ".git").is_dir():
        raise ValueError("Source snapshots require an explicit standalone Git root")
    head = git(root, "rev-parse", "HEAD").decode("ascii").strip()
    files, omitted = source_files(root, includes)
    tree = git(root, "ls-tree", "-r", "-t", "-z", "HEAD")
    object_ids = {head}
    for record in tree.split(b"\0"):
        if not record:
            continue
        meta, raw_name = record.split(b"\t", 1)
        mode, kind, object_id = meta.decode("ascii").split()
        name = raw_name.decode("utf-8")
        if kind == "tree" or (mode in {"100644", "100755"} and permitted(name)):
            object_ids.add(object_id)
        elif kind == "commit":
            raise ValueError(f"Submodule needs an explicit source contract: {name}")
    object_ids.add(git(root, "rev-parse", "HEAD^{tree}").decode("ascii").strip())
    # This directory is disposable but remains in the project; no automatic deletion.
    staging = output.parent / (output.name + "-git")
    staging.mkdir(parents=True, exist_ok=False)
    pack = staging / "snapshot.pack"
    with pack.open("xb") as stream:
        subprocess.run(["git", "-C", str(root), "--git-dir", str(root / ".git"),
                        "-c", "pack.threads=1",
                        "-c", "pack.window=0", "pack-objects", "--stdout"],
                       input=("\n".join(sorted(object_ids)) + "\n").encode("ascii"),
                       stdout=stream, check=True)
    pack_id = subprocess.check_output(["git", "index-pack", str(pack)]).decode("ascii").strip()
    files[f".git/objects/pack/pack-{pack_id}.pack"] = pack
    files[f".git/objects/pack/pack-{pack_id}.idx"] = pack.with_suffix(".idx")
    for name, value in {
        "HEAD": head + "\n", "shallow": head + "\n",
        "config": "[core]\nrepositoryformatversion = 0\nbare = false\nfilemode = false\nautocrlf = false\n",
    }.items():
        path = staging / name
        path.write_text(value, encoding="utf-8", newline="\n")
        files[f".git/{name}"] = path
    exclude = staging / "exclude"
    exclude.write_text(".build-tools/\nremote-build-manifest.json\n", encoding="utf-8", newline="\n")
    files[".git/info/exclude"] = exclude
    # Git requires refs/ even with detached HEAD; never allow discovery to fall through
    # into a containing checkout (especially in the in-repository test fixtures).
    files[".git/refs/heads/remote-build-snapshot"] = staging / "HEAD"
    result = archive(output, files, {
        "kind": "source", "head": head, "omittedTracked": omitted,
        "includedUntrackedPatterns": includes,
        "gitObjectScope": "HEAD plus source blobs; runtime outputs omitted",
    })
    if git(root, "rev-parse", "HEAD").decode("ascii").strip() != head:
        raise RuntimeError("HEAD changed while capturing source")
    final_files, final_omitted = source_files(root, includes)
    if set(final_files) != {name for name in files if not name.startswith(".git/")} or final_omitted != omitted:
        raise RuntimeError("Source candidate set changed while capturing source")
    return result


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    source = commands.add_parser("source")
    source.add_argument("--root", required=True, type=Path)
    source.add_argument("--output", required=True, type=Path)
    source.add_argument("--include", action="append", default=[])
    tool = commands.add_parser("tools")
    tool.add_argument("--output", required=True, type=Path)
    tool.add_argument("--git-root", required=True, type=Path)
    tool.add_argument("--node-root", required=True, type=Path)
    tool.add_argument("--pwsh-root", required=True, type=Path)
    native = commands.add_parser("native")
    native.add_argument("--output", required=True, type=Path)
    native.add_argument("--nasm-root", required=True, type=Path)
    native.add_argument("--llvm-root", required=True, type=Path)
    args = parser.parse_args()
    if args.command == "source":
        print(source_snapshot(args.root, args.output, args.include))
    elif args.command == "tools":
        print(tools(args.output, args.git_root, args.node_root, args.pwsh_root))
    else:
        files = tool_files({
            ".build-tools/native/nasm.exe": args.nasm_root / "nasm.exe",
            ".build-tools/native/nasm-LICENSE": args.nasm_root / "LICENSE",
            ".build-tools/native/libclang.dll": args.llvm_root / "libclang.dll",
            ".build-tools/native/llvm-mt.exe": args.llvm_root / "llvm-mt.exe",
        })
        print(archive(args.output, files, {"kind": "tools", "source": "existing-local-native-tools"}))


if __name__ == "__main__":
    main()
