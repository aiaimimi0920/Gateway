"""Immutable Git diff shared by CI planners. Unknown file modes must not reduce coverage."""

import pathlib
import re
import subprocess


ROOT = pathlib.Path(__file__).resolve().parents[1]
SHA = re.compile(r"[0-9a-f]{40}")


def git(root, *args):
    return subprocess.run(
        ["git", *args], cwd=root, capture_output=True, check=True, timeout=30,
    ).stdout


def changed_files(base, head, root=ROOT):
    for rev in (base, head):
        if not isinstance(rev, str) or not SHA.fullmatch(rev) or rev == "0" * 40:
            raise ValueError("Missing or invalid comparison SHA")
    # Do not let rename detection hide either owner, or name-only hide a symlink.
    raw = git(root, "diff", "--raw", "--no-ext-diff", "--no-renames", "-z", base, head, "--")
    if not raw:
        return {}
    entries = raw.decode("utf-8").removesuffix("\0").split("\0")
    result = {}
    for metadata, path in zip(entries[::2], entries[1::2], strict=True):
        old, new, _, _, status = metadata.removeprefix(":").split()
        if status not in {"A", "D", "M"} or {old, new} - {"100644", "000000"} or path in result:
            raise ValueError("Irregular compared file")
        if not path or "\\" in path or any(part in {"", ".", ".."} for part in path.split("/")):
            raise ValueError("Invalid compared filename")
        result[path] = status
    return result


def event_base(event_name, event):
    if event_name == "pull_request":
        return event["pull_request"]["base"]["sha"]
    if event_name == "push" and not any(event.get(key) for key in ("created", "deleted", "forced")):
        return event["before"]
    return None


def is_documentation(path):
    suffix = pathlib.PurePosixPath(path).suffix
    return (path in {"README.md", "README.zh-CN.md", "LICENSE", "AGENTS.md", "deploy/README.md"}
            or (path.startswith("docs/") and suffix == ".md")
            or (path.startswith("docs/assets/") and suffix in {".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp"}))
