#!/usr/bin/env python3
"""Extract failed Nextest cases from the preceding main-push run for fast preflight.

Follows Otter v0.3.2's fail-safe preflight design:
- Queries only the immediately preceding push commit on main.
- Strips Authorization headers on HTTPS log redirects (Azure Blob Storage).
- Bounds log downloads to 32 MiB and matches only strict Nextest failure lines.
- Any error, missing token, or oversized filter produces an empty preflight and
  falls through directly to the mandatory test tier.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import urllib.request

LOG_LIMIT_BYTES = 32 * 1024 * 1024
MAX_FILTER_CHARS = 12_000
SHA_RE = re.compile(r"[0-9a-f]{40}")
ANSI_RE = re.compile(r"\x1b\[[0-9;]*m")
FAILED_LINE_RE = re.compile(
    r"^(?:\S+Z\s+)?\s*(?:FAIL|TIMEOUT|LEAK-FAIL)\s+\[[^\]\r\n]+\]\s+"
    r"(?:\(\s*\d+/\d+\)\s+)?([A-Za-z0-9_.:-]+)\s+([A-Za-z0-9_:]+)\s*$",
    re.MULTILINE,
)


class _SafeHttpsRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not newurl.startswith("https://"):
            raise ValueError("Refusing non-HTTPS log redirect")
        redirected = super().redirect_request(req, fp, code, msg, headers, newurl)
        if redirected is not None:
            redirected.remove_header("Authorization")
        return redirected


def fetch_github_api(repo: str, path: str, token: str) -> bytes:
    url = f"https://api.github.com/repos/{repo}/actions/{path}"
    req = urllib.request.Request(
        url,
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "User-Agent": "Gateway-CI-Preflight",
        },
    )
    opener = urllib.request.build_opener(_SafeHttpsRedirect())
    with opener.open(req, timeout=25) as resp:
        raw = resp.read(LOG_LIMIT_BYTES + 1)
    if len(raw) > LOG_LIMIT_BYTES:
        raise ValueError("Prior workflow log exceeds bounded size limit")
    return raw


def filter_from_log(log_text: str) -> str:
    cleaned = ANSI_RE.sub("", log_text)
    pairs = sorted(set(FAILED_LINE_RE.findall(cleaned)))
    if not pairs:
        return ""
    expr = " | ".join(f"(binary_id(={binary}) & test(={name}))" for binary, name in pairs)
    return expr if len(expr) <= MAX_FILTER_CHARS else ""


def previous_failure_filter(
    before_sha: str,
    *,
    repo: str,
    workflow_file: str = "ci.yml",
    job_name: str = "Windows product tests",
    reader=None,
) -> str:
    if not isinstance(before_sha, str) or not SHA_RE.fullmatch(before_sha) or before_sha == "0" * 40:
        return ""
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo or ""):
        return ""
    if reader is None:
        token = os.environ.get("GH_TOKEN", "").strip()
        if not token:
            return ""
        reader = lambda p: fetch_github_api(repo, p, token)

    runs_raw = reader(f"workflows/{workflow_file}/runs?branch=main&event=push&head_sha={before_sha}&per_page=1")
    runs = json.loads(runs_raw).get("workflow_runs", [])
    for run in runs[:1]:
        if (
            run.get("conclusion") != "failure"
            or run.get("head_sha") != before_sha
            or run.get("head_branch") != "main"
            or run.get("event") != "push"
            or type(run.get("id")) is not int
        ):
            continue
        jobs_raw = reader(f"runs/{run['id']}/jobs?filter=latest")
        for job in json.loads(jobs_raw).get("jobs", []):
            if job.get("name") == job_name and job.get("conclusion") == "failure" and type(job.get("id")) is int:
                log_text = reader(f"jobs/{job['id']}/logs").decode("utf-8-sig", errors="replace")
                return filter_from_log(log_text)
    return ""


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Extract previous main-push Nextest failures.")
    parser.add_argument("--workflow", default="ci.yml")
    parser.add_argument("--job-name", default="Windows product tests")
    args = parser.parse_args(argv)

    before_sha = os.environ.get("BEFORE_SHA", "")
    repo = os.environ.get("GITHUB_REPOSITORY", "")
    try:
        expr = previous_failure_filter(before_sha, repo=repo, workflow_file=args.workflow, job_name=args.job_name)
    except (OSError, ValueError, KeyError, TypeError):
        expr = ""

    if gh_out := os.environ.get("GITHUB_OUTPUT"):
        with open(gh_out, "a", encoding="utf-8", newline="\n") as handle:
            handle.write(f"filter={expr}\n")
    if expr:
        print(f"[ci-preflight] retesting prior failures first: {expr[:200]}")
    else:
        print("[ci-preflight] no prior main-push Nextest failures; proceeding to normal gate.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
