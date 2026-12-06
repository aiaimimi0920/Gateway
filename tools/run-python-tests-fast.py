#!/usr/bin/env python3
"""Parallel runner for tests/python/test_*.py contract suites.

Standard `python -m unittest discover -s tests/python` executes all test modules
serially (~10+ minutes on Windows). Spawning too many packaging suites at once
(>4) can stall Windows Defender's synchronous `%TEMP%` scan and trip internal
30s/90s child timeouts. This runner schedules heavy suites first (LPT) across a
bounded 2-4 worker pool and supports optional filename substring filters.
"""
from __future__ import annotations

import argparse
import concurrent.futures
import os
import pathlib
import subprocess
import sys
import time

REPO_ROOT = pathlib.Path(__file__).resolve().parents[1]
TESTS_DIR = REPO_ROOT / "tests" / "python"
HEAVY_HINTS = ("package", "release", "standalone", "docker", "devtest", "evidence", "canary")


def _weight(path: pathlib.Path) -> tuple[int, int, str]:
    name = path.name.lower()
    heavy = sum(1 for token in HEAVY_HINTS if token in name)
    return (-heavy, -path.stat().st_size, name)


def _rustc_running() -> bool:
    if os.name != "nt":
        return False
    try:
        out = subprocess.run(
            ["tasklist", "/FI", "IMAGENAME eq rustc.exe", "/NH"],
            capture_output=True,
            text=True,
            timeout=5,
            check=False,
        ).stdout
        return "rustc.exe" in out.lower()
    except Exception:
        return False


def _default_workers() -> int:
    logical = max(1, os.cpu_count() or 4)
    if _rustc_running():
        return max(1, min(2, logical))
    return max(2, min(4, logical))


def _output_text(output: str | bytes | None) -> str:
    # POSIX can attach raw bytes to TimeoutExpired even with text=True.
    return output.decode("utf-8", errors="replace") if isinstance(output, bytes) else output or ""


def _run_module(module_name: str, timeout_secs: int) -> tuple[str, int, float, str]:
    started = time.perf_counter()
    env = os.environ.copy()
    existing_pp = env.get("PYTHONPATH", "")
    py_paths = [str(TESTS_DIR), str(REPO_ROOT)]
    if existing_pp:
        py_paths.append(existing_pp)
    env["PYTHONPATH"] = os.pathsep.join(py_paths)
    try:
        completed = subprocess.run(
            [sys.executable, "-m", "unittest", f"tests.python.{module_name}"],
            cwd=REPO_ROOT,
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout_secs,
            check=False,
        )
        elapsed = time.perf_counter() - started
        combined = (completed.stdout + "\n" + completed.stderr).strip()
        return (module_name, completed.returncode, elapsed, combined)
    except subprocess.TimeoutExpired as exc:
        elapsed = time.perf_counter() - started
        out = "\n".join((_output_text(exc.stdout), _output_text(exc.stderr))).strip()
        return (module_name, 124, elapsed, f"TIMEOUT after {timeout_secs}s\n{out}".strip())


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Run Gateway Python contract tests in parallel.")
    parser.add_argument("filters", nargs="*", help="Optional case-insensitive filename substrings.")
    parser.add_argument("-j", "--jobs", type=int, default=_default_workers(), help="Maximum concurrent unittest subprocesses.")
    parser.add_argument("--timeout", type=int, default=360, help="Per-file timeout in seconds.")
    args = parser.parse_args(argv)

    candidates = sorted(TESTS_DIR.glob("test_*.py"), key=_weight)
    if args.filters:
        lowered = [f.lower() for f in args.filters]
        candidates = [p for p in candidates if any(tok in p.name.lower() for tok in lowered)]

    if not candidates:
        print("[python-fast] no matching test_*.py files found.", file=sys.stderr, flush=True)
        return 1

    workers = max(1, min(args.jobs, len(candidates)))
    started = time.perf_counter()
    print(f"[python-fast] running {len(candidates)} suite(s) across {workers} worker(s)...", flush=True)

    failures: list[tuple[str, int, float, str]] = []
    slowest: list[tuple[float, str]] = []
    # The unittest subprocess is the isolation boundary; the scheduler only waits for I/O.
    with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
        future_map = {
            pool.submit(_run_module, path.stem, args.timeout): path.stem
            for path in candidates
        }
        done_count = 0
        for future in concurrent.futures.as_completed(future_map):
            done_count += 1
            module_name, code, elapsed, output = future.result()
            slowest.append((elapsed, module_name))
            status = "PASS" if code == 0 else f"FAIL({code})"
            print(f"[python-fast] [{done_count}/{len(candidates)}] {status} {module_name} ({elapsed:.1f}s)", flush=True)
            if code != 0:
                failures.append((module_name, code, elapsed, output))

    total = time.perf_counter() - started
    slowest.sort(reverse=True)
    top_slow = ", ".join(f"{name}={sec:.1f}s" for sec, name in slowest[:5])
    print(f"[python-fast] finished {len(candidates)} suite(s) in {total:.1f}s (slowest: {top_slow})", flush=True)

    if failures:
        print(f"[python-fast] {len(failures)} suite(s) failed:", file=sys.stderr, flush=True)
        for module_name, code, elapsed, output in failures:
            print(f"\n--- FAIL {module_name} (exit={code}, {elapsed:.1f}s) ---\n{output}", file=sys.stderr, flush=True)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
