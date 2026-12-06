#!/usr/bin/env python3
"""Select Gateway CI test tier ('skip', 'slim', or 'full') and Nextest filterset.

Inspired by Otter v0.3.2's fail-closed diff tiering:
- Only regular (100644) documentation files can select 'skip'.
- Bounded leaf domains (provider protocol/upstream, desktop UI, worker scripts,
  line manifests, Python/consolidated suite edits) select 'slim' with foundational
  crates + smoke + diff-impacted suites/namespaces.
- Core runtime/pipeline/routing/http/db/crates/Cargo/workflow/tool or unknown paths,
  missing history, empty diffs, schedules, tags, or --force-full select 'full'.
"""
from __future__ import annotations

import argparse
import json
import os
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parents[1]
SHA_RE = re.compile(r"[0-9a-f]{40}")

DOC_ROOT_FILES = {
    "README.md",
    "README.zh-CN.md",
    "LICENSE",
    "AGENTS.md",
    "ARCHITECTURE.md",
    "INTEGRATION_CONTRACT.md",
    "ERROR_HANDLING_STRATEGY.md",
    "PROMPT_CACHE_MONITORING_DESIGN.md",
    "REQUEST_BODY_LIMIT_DESIGN.md",
}
DOC_IMAGE_SUFFIXES = {".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp"}

BASE_SLIM_CLAUSES = (
    "binary(smoke)",
    "binary(prebuilt_web_ui_build_contract)",
)

UI_PREFIXES = ("apps/desktop/src/", "apps/desktop/public/", "apps/desktop/e2e/")
UI_SUFFIXES = {".tsx", ".ts", ".css", ".svg", ".png", ".ico"}


def ui_leaf(path: str) -> bool:
    return path.startswith(UI_PREFIXES) and pathlib.PurePosixPath(path).suffix in UI_SUFFIXES


DOMAIN_RULES: tuple[tuple[tuple[str, ...], tuple[str, ...], tuple[str, ...]], ...] = (
    (
        UI_PREFIXES,
        ("^http::management_ui::tests::",),
        (),
    ),
    (
        ("scripts/",),
        (),
        (),
    ),
    (
        ("manifests/lines/",),
        ("implementation_lines::", "preset::", "provider_discovery::"),
        (),
    ),
    (
        ("tests/python/",),
        (),
        (),
    ),
    (
        ("src/protocol/", "src/upstream/", "src/preset/", "src/implementation_lines/"),
        ("protocol::", "upstream::", "preset::", "implementation_lines::", "pipeline::", "routing::"),
        (
            "binary(suite_provider_contracts)",
            "binary(suite_bedrock_and_cloud_contracts)",
            "binary(suite_web_and_media_contracts)",
        ),
    ),
    (
        ("src/console/", "src/provider_discovery/", "src/provider_credential_probe_scheduler/", "src/site_health/"),
        ("console::", "provider_discovery::", "provider_credential_probe_scheduler::", "site_health::", "http::"),
        (
            "binary(suite_routing_and_console)",
            "binary(suite_console_probes_and_catalogs)",
        ),
    ),
    (
        (
            "src/auth/",
            "src/access_balance/",
            "src/access_key_groups/",
            "src/access_store/",
            "src/cash_billing/",
            "src/credential_",
            "src/token_refresh/",
            "src/provider_credential_folder_sync/",
            "src/provider_credential_refresh/",
            "src/provider_quota/",
        ),
        (
            "auth::",
            "access_",
            "cash_billing::",
            "credential_",
            "token_refresh::",
            "provider_credential_",
            "provider_quota::",
        ),
        (
            "binary(suite_auth_and_billing)",
            "binary(suite_runtime_and_storage)",
        ),
    ),
)

SUITE_PREFIX_MAP = {
    "tests/suite_auth_and_billing.rs": "binary(suite_auth_and_billing)",
    "tests/consolidated_suites/auth_and_billing/": "binary(suite_auth_and_billing)",
    "tests/suite_bedrock_and_cloud_contracts.rs": "binary(suite_bedrock_and_cloud_contracts)",
    "tests/consolidated_suites/bedrock_and_cloud_contracts/": "binary(suite_bedrock_and_cloud_contracts)",
    "tests/suite_console_probes_and_catalogs.rs": "binary(suite_console_probes_and_catalogs)",
    "tests/consolidated_suites/console_probes_and_catalogs/": "binary(suite_console_probes_and_catalogs)",
    "tests/suite_provider_contracts.rs": "binary(suite_provider_contracts)",
    "tests/consolidated_suites/provider_contracts/": "binary(suite_provider_contracts)",
    "tests/suite_routing_and_console.rs": "binary(suite_routing_and_console)",
    "tests/consolidated_suites/routing_and_console/": "binary(suite_routing_and_console)",
    "tests/suite_runtime_and_storage.rs": "binary(suite_runtime_and_storage)",
    "tests/consolidated_suites/runtime_and_storage/": "binary(suite_runtime_and_storage)",
    "tests/suite_web_and_media_contracts.rs": "binary(suite_web_and_media_contracts)",
    "tests/consolidated_suites/web_and_media_contracts/": "binary(suite_web_and_media_contracts)",
    "tests/smoke.rs": "binary(smoke)",
    "tests/prebuilt_web_ui_build_contract.rs": "binary(prebuilt_web_ui_build_contract)",
}


def is_documentation(path: str) -> bool:
    parts = pathlib.PurePosixPath(path).parts
    if not parts or path.startswith("/") or ".." in parts or "\\" in path:
        return False
    if path in DOC_ROOT_FILES or path == "deploy/README.md":
        return True
    if path.startswith("docs/") and path.endswith(".md"):
        return True
    return path.startswith("docs/assets/") and pathlib.PurePosixPath(path).suffix.lower() in DOC_IMAGE_SUFFIXES


def _git(root: pathlib.Path, *args: str) -> bytes:
    return subprocess.check_output(["git", *args], cwd=root, stderr=subprocess.PIPE, timeout=30)


def changed_paths_between(base: str, head: str, root: pathlib.Path = ROOT) -> tuple[list[str], bool]:
    for rev in (base, head):
        if not isinstance(rev, str) or not SHA_RE.fullmatch(rev) or rev == "0" * 40:
            raise ValueError("Missing or invalid commit SHA")
        _git(root, "cat-file", "-e", f"{rev}^{{commit}}")
    raw = _git(root, "diff", "--no-ext-diff", "--no-renames", "--name-only", "-z", base, head, "--")
    paths = [entry.decode("utf-8") for entry in raw.split(b"\0") if entry]
    regular = True
    for rev in (base, head):
        modes: dict[str, bytes] = {}
        for item in _git(root, "ls-tree", "-r", "-z", rev).split(b"\0"):
            if item:
                meta, rel = item.split(b"\t", 1)
                modes[rel.decode("utf-8")] = meta.split(b" ")[0]
        regular = regular and all(modes.get(p, b"100644") == b"100644" for p in paths)
    return paths, regular


def local_changed_paths(root: pathlib.Path = ROOT) -> list[str]:
    tracked = _git(root, "diff", "--no-ext-diff", "--no-renames", "--name-only", "-z", "HEAD", "--")
    untracked = _git(root, "ls-files", "--others", "--exclude-standard", "-z")
    combined = {p.decode("utf-8") for p in (tracked.split(b"\0") + untracked.split(b"\0")) if p}
    return sorted(combined)


def slim_filter_for_paths(paths: list[str]) -> str | None:
    if not paths:
        return None
    lib_patterns: list[str] = []
    extra_clauses: list[str] = []
    for path in paths:
        parts = pathlib.PurePosixPath(path).parts
        if not parts or path.startswith("/") or ".." in parts or "\\" in path:
            return None
        if is_documentation(path):
            continue
        matched = False
        for suite_prefix, clause in SUITE_PREFIX_MAP.items():
            if path == suite_prefix or (suite_prefix.endswith("/") and path.startswith(suite_prefix)):
                matched = True
                if clause not in extra_clauses and clause not in BASE_SLIM_CLAUSES:
                    extra_clauses.append(clause)
        for prefixes, lib_pats, bin_clauses in DOMAIN_RULES:
            if any(path.startswith(prefix) for prefix in prefixes):
                # Security/policy scripts or package locks inside scripts/ or apps/desktop/ run full.
                if (prefixes == UI_PREFIXES and not ui_leaf(path)
                        or path.endswith(("package.json", "package-lock.json", "Cargo.toml", "Cargo.lock"))):
                    return None
                matched = True
                for pat in lib_pats:
                    if pat not in lib_patterns:
                        lib_patterns.append(pat)
                for clause in bin_clauses:
                    if clause not in extra_clauses and clause not in BASE_SLIM_CLAUSES:
                        extra_clauses.append(clause)
        if not matched:
            return None

    clauses = list(BASE_SLIM_CLAUSES) + extra_clauses
    if lib_patterns:
        joined = "|".join(lib_patterns)
        clauses.append(f"(package(gateway) & kind(lib) & test(/{joined}/))")
    return " | ".join(clauses)


def decide_tier(paths: list[str] | None, *, regular_files: bool = True, force_full: bool = False) -> dict[str, object]:
    if force_full:
        return {"tier": "full", "reason": "manual-or-scheduled-force-full", "filter": "", "docsOnly": False}
    if not paths or not regular_files:
        return {"tier": "full", "reason": "missing-or-irregular-diff", "filter": "", "docsOnly": False}
    if all(is_documentation(p) for p in paths):
        return {"tier": "skip", "reason": "documentation-only", "filter": "", "docsOnly": True}
    filt = slim_filter_for_paths(paths)
    if not filt:
        return {"tier": "full", "reason": "shared-core-or-unbounded-paths", "filter": "", "docsOnly": False}
    narrow_ui_targets = all(is_documentation(path) or ui_leaf(path) for path in paths)
    return {"tier": "slim", "reason": "bounded-domain-diff", "filter": filt,
            "docsOnly": False, "uiTargets": narrow_ui_targets}


def resolve_event_paths(event_name: str, event: dict, head_sha: str, root: pathlib.Path = ROOT) -> tuple[list[str] | None, bool]:
    if event_name == "pull_request":
        base = event["pull_request"]["base"]["sha"]
        merge_base = _git(root, "merge-base", base, head_sha).decode("ascii").strip()
        return changed_paths_between(merge_base, head_sha, root)
    if event_name == "push" and not any(event.get(key) for key in ("created", "deleted", "forced")):
        base = event["before"]
        return changed_paths_between(base, head_sha, root)
    return None, False


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Plan Gateway CI test tier.")
    parser.add_argument("--local", action="store_true", help="Inspect uncommitted working-tree changes against HEAD.")
    parser.add_argument("--base", default="", help="Explicit 40-hex base commit SHA.")
    parser.add_argument("--head", default="", help="Explicit 40-hex head commit SHA.")
    parser.add_argument("--force-full", default="", help="Force full tier when truthy.")
    parser.add_argument("--comparison-base", default="", help="Manual replay using a full ancestor SHA.")
    parser.add_argument("--json", action="store_true", help="Print JSON decision to stdout.")
    args = parser.parse_args(argv)

    force = str(args.force_full).strip().lower() in {"1", "true", "yes"}
    event_name = os.environ.get("GITHUB_EVENT_NAME", "")
    if event_name in {"schedule", "release"} or os.environ.get("GITHUB_REF", "").startswith("refs/tags/"):
        force = True

    paths: list[str] | None = None
    regular = True
    if not force:
        try:
            if args.local:
                paths = local_changed_paths(ROOT)
            elif args.base and args.head:
                paths, regular = changed_paths_between(args.base, args.head, ROOT)
            elif event_name == "workflow_dispatch" and args.comparison_base:
                head_sha = os.environ.get("GITHUB_SHA", "")
                paths, regular = changed_paths_between(args.comparison_base, head_sha)
                _git(ROOT, "merge-base", "--is-ancestor", args.comparison_base, head_sha)
            else:
                event_path = os.environ.get("GITHUB_EVENT_PATH", "")
                event = json.loads(pathlib.Path(event_path).read_text(encoding="utf-8")) if event_path else {}
                head_sha = os.environ.get("GITHUB_SHA", "")
                paths, regular = resolve_event_paths(event_name, event, head_sha, ROOT)
        except (KeyError, TypeError, ValueError, UnicodeError, OSError, subprocess.SubprocessError):
            paths, regular = None, False

    decision = decide_tier(paths, regular_files=regular, force_full=force)
    if gh_out := os.environ.get("GITHUB_OUTPUT"):
        with open(gh_out, "a", encoding="utf-8", newline="\n") as handle:
            handle.write(f"tier={decision['tier']}\n")
            handle.write(f"reason={decision['reason']}\n")
            handle.write(f"docs_only={str(decision['docsOnly']).lower()}\n")
            handle.write(f"nextest_filter={decision['filter']}\n")
            handle.write(f"ui_targets={str(decision.get('uiTargets', False)).lower()}\n")
    if gh_summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(gh_summary, "a", encoding="utf-8", newline="\n") as handle:
            handle.write(f"## Gateway test tier\n\n- Tier: `{decision['tier']}` (`{decision['reason']}`)\n"
                         f"- Restricted UI targets: `{str(decision.get('uiTargets', False)).lower()}`\n")
    if args.json:
        print(json.dumps(decision))
    else:
        print(f"[ci-tier] tier={decision['tier']} reason={decision['reason']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
