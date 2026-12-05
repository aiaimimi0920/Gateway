"""Plan isolated feature-line contracts; unknown ownership always runs the full matrix."""

import argparse
import json
import os
import pathlib
import re
import subprocess


ROOT = pathlib.Path(__file__).resolve().parents[1]
SHA = re.compile(r"[0-9a-f]{40}")
TOKEN = re.compile(r"[a-z0-9][a-z0-9-]*")
SAFE_ROOT = {"README.md", "README.zh-CN.md", "LICENSE", "AGENTS.md", "deploy/README.md"}
SAFE_UI_ROOTS = ("apps/desktop/src/", "apps/desktop/e2e/", "apps/desktop/public/")
SAFE_UI_SUFFIXES = {".tsx", ".ts", ".css", ".svg", ".png", ".ico"}
SAFE_TESTS = {"scripts/tests/security-ci-policy.test.mjs"}
SEARCH_FAMILY = "family-search-api-compatible-official-api"
DESKTOP_PACKAGE = "apps/desktop/package.json"
DESKTOP_LOCK = "apps/desktop/package-lock.json"
TAURI_PINS = {"dependencies": "@tauri-apps/api", "devDependencies": "@tauri-apps/cli"}
# Unlisted Rust paths (including registry wiring and disabled implementations) are full.
# These private modules are compiled under the same family gate, including for non-Jina search.
REVIEWED_FAMILY_MODULES = {
    "src/upstream/jina_request_plan.rs": SEARCH_FAMILY,
}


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


def safe_path(path):
    suffix = pathlib.PurePosixPath(path).suffix
    return (
        path in SAFE_ROOT | SAFE_TESTS
        or (path.startswith("docs/") and suffix == ".md")
        or (path.startswith("docs/assets/") and suffix in {".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp"})
        or (path.startswith(SAFE_UI_ROOTS) and suffix in SAFE_UI_SUFFIXES)
    )


def read_json(root, sha, path):
    def unique_keys(pairs):
        result = dict(pairs)
        if len(result) != len(pairs):
            raise ValueError("Duplicate JSON key")
        return result

    return json.loads(git(root, "show", f"{sha}:{path}"), object_pairs_hook=unique_keys)


def catalog(root, head):
    prefix = "manifests/lines/"
    paths = git(root, "ls-tree", "-r", "--name-only", "-z", head, "--", prefix)
    result = {}
    ids = set()
    for path in paths.decode("utf-8").split("\0"):
        if not path.endswith(".json"):
            continue
        line = read_json(root, head, path)
        line_id = line["id"]
        if not TOKEN.fullmatch(line_id) or line_id in ids:
            raise ValueError("Invalid or duplicate line ID")
        ids.add(line_id)
        result[path] = line
    if not result:
        raise ValueError("Empty catalog")
    return result


def extract_tauri_pins(document):
    pins = {}
    for section, package in TAURI_PINS.items():
        version = document[section].pop(package)
        if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
            raise ValueError("Non-exact Tauri pin")
        pins[package] = version
    return pins


def project_desktop_inputs(root, sha):
    """Keep all build inputs other than exact registry payloads of already-present Tauri pins."""
    manifest = read_json(root, sha, DESKTOP_PACKAGE)
    lock = read_json(root, sha, DESKTOP_LOCK)
    if lock["lockfileVersion"] != 3:
        raise ValueError("Unexpected npm lock schema")
    packages = lock["packages"]
    versions = extract_tauri_pins(manifest)
    if extract_tauri_pins(packages[""]) != versions:
        raise ValueError("Manifest and lock Tauri pins disagree")
    cli_version = versions["@tauri-apps/cli"]
    optional = packages["node_modules/@tauri-apps/cli"]["optionalDependencies"]
    for package, version in optional.items():
        if not re.fullmatch(r"@tauri-apps/cli-[a-z0-9-]+", package) or version != cli_version:
            raise ValueError("Unexpected Tauri CLI closure")
        optional[package] = "<version>"
        versions[package] = version
    for package, version in versions.items():
        entry = packages[f"node_modules/{package}"]
        expected_url = f"https://registry.npmjs.org/{package}/-/{package.rsplit('/', 1)[1]}-{version}.tgz"
        if (entry.pop("version") != version or entry.pop("resolved") != expected_url
                or not re.fullmatch(r"sha512-[A-Za-z0-9+/]{86}==", entry.pop("integrity"))
                or entry.get("hasInstallScript", False) or entry.get("link", False)):
            raise ValueError("Unexpected Tauri package source or lifecycle")
    return manifest, lock


def additive_verification(before, after):
    # Nothing that changes registration, build options, or removes a contract is targeted.
    before = dict(before)
    after = dict(after)
    left = dict(before.pop("verification"))
    right = dict(after.pop("verification"))
    old_filters = left.pop("focusedCargoFilters")
    new_filters = right.pop("focusedCargoFilters")
    return before == after and left == right and bool(old_filters) and set(old_filters) <= set(new_filters)


def portable_contract(line):
    compilation = line["compilation"]
    feature = compilation["lineFeature"]
    families = compilation["familyCommonFeatures"]
    if (line["verification"]["useNoDefaultFeatures"] is not True
            or families != [SEARCH_FAMILY] or not TOKEN.fullmatch(feature)
            or not feature.startswith("line-")):
        raise ValueError("Line not reviewed for Linux compile probe")
    return {"line": line["id"], "features": ",".join([feature, *families])}


def compare(base, head, root=ROOT):
    changed = changed_files(base, head, root)
    if not changed:
        return "full", [], "Empty comparison."
    owners = {path: status for path, status in changed.items() if not safe_path(path)}
    dependency_inputs = {DESKTOP_PACKAGE, DESKTOP_LOCK}
    if dependency_inputs <= owners.keys() and all(owners[path] == "M" for path in dependency_inputs):
        if project_desktop_inputs(root, base) == project_desktop_inputs(root, head):
            for path in dependency_inputs:
                del owners[path]
    if not owners:
        return "skip", [], "Only reviewed documentation, UI inputs or test fixtures."
    if any(status != "M" or not (path in REVIEWED_FAMILY_MODULES or path.startswith("manifests/lines/"))
           for path, status in owners.items()):
        return "full", [], "Shared, newly added, removed or unknown build inputs."
    lines = catalog(root, head)
    selected = {}
    for path in owners:
        if family := REVIEWED_FAMILY_MODULES.get(path):
            affected = [line for line in lines.values()
                        if family in line["compilation"].get("familyCommonFeatures", [])]
            if not affected:
                raise ValueError("No line owns the reviewed family")
        else:
            line = lines[path]
            if not additive_verification(read_json(root, base, path), line):
                return "full", [], "Manifest ownership, capabilities or existing coverage changed."
            affected = [line]
        for line in affected:
            selected[line["id"]] = portable_contract(line)
    return "targeted", [selected[key] for key in sorted(selected)], "Reviewed search-line ownership."


def plan(event_name, event, head, *, force_full=False, comparison_base="", root=ROOT):
    if force_full:
        return "full", [], "Explicit full_lines requested."
    try:
        if event_name == "pull_request":
            base = event["pull_request"]["base"]["sha"]
        elif event_name == "push" and not event.get("created") and not event.get("deleted"):
            base = event["before"]
        elif event_name == "workflow_dispatch" and comparison_base:
            if not SHA.fullmatch(comparison_base) or not SHA.fullmatch(head or ""):
                raise ValueError("Invalid manual comparison revision")
            git(root, "merge-base", "--is-ancestor", comparison_base, head)
            base = comparison_base
        else:
            return "full", [], "Scheduled, manual without comparison, or unknown event."
        return compare(base, head, root)
    except (KeyError, AttributeError, TypeError, ValueError, OSError, subprocess.SubprocessError):
        return "full", [], "Comparison or ownership unavailable."


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--force-full", default="")
    parser.add_argument("--comparison-base", default="")
    args = parser.parse_args(argv)
    try:
        event = json.loads(pathlib.Path(os.environ["GITHUB_EVENT_PATH"]).read_text(encoding="utf-8"))
    except (KeyError, ValueError, OSError):
        event = {}
    mode, matrix, reason = plan(
        os.environ.get("GITHUB_EVENT_NAME"), event, os.environ.get("GITHUB_SHA"),
        force_full=args.force_full == "true", comparison_base=args.comparison_base,
    )
    decision = (
        f"line_mode={mode}\nrun_matrix={str(mode != 'skip').lower()}\n"
        f"windows_matrix={json.dumps({'include': matrix if mode == 'targeted' else [{'shard': n} for n in range(6)]}, separators=(',', ':'))}\n"
        f"targeted_matrix={json.dumps({'include': matrix}, separators=(',', ':'))}\n"
    )
    if output := os.environ.get("GITHUB_OUTPUT"):
        with open(output, "a", encoding="utf-8", newline="\n") as handle:
            handle.write(decision)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8", newline="\n") as handle:
            handle.write(f"## Feature-line coverage\n\n{reason}\n\n```\n{decision}```\n")
    print(decision + reason)


if __name__ == "__main__":
    main()
