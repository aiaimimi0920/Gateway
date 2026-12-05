"""Use the production Windows verifier in every pass; never write Actions caches."""

import argparse
import collections
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time


ROOT = pathlib.Path(__file__).resolve().parents[2]
VERIFY = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
          str(ROOT / "tools/verify-gateway-line.ps1")]
BUILD = re.compile(r"^\[line-compile\] seconds=([\d.]+) executable=(\S+)$")
FILTER = re.compile(r"^\[line-filter\] filter=(\S+) passed=(\d+) seconds=([\d.]+)$")
CACHE_TAG = b"Signature: 8a477f597d28d172789f06886806bc55\n"


def verify_args(shard):
    return ["-BalancedShards", "-ShardCount", "6", "-ShardIndex", str(shard)]


def linker_metrics(directory):
    intervals = []
    for receipt in directory.glob("*.txt"):
        start, duration = map(int, receipt.read_text(encoding="utf-8").split())
        intervals.append((start, start + duration))
    union = end = 0
    for start, stop in sorted(intervals):
        union += max(0, stop - max(start, end))
        end = max(end, stop)
    return {"link_count": len(intervals), "link_seconds": union / 1e9,
            "link_process_seconds": sum(stop - start for start, stop in intervals) / 1e9}


def compile_and_test(shard, target, env):
    command = [*VERIFY, "-All", "-LibOnly", "-CompileOnce", "-SharedCargoTargetDir",
               str(target), *verify_args(shard)]
    builds, tests = [], []
    start = time.monotonic()
    with subprocess.Popen(command, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, text=True, errors="replace",
                          encoding="utf-8") as child:
        for raw in child.stdout:
            print(raw, end="", flush=True)
            line = raw.rstrip()
            if match := BUILD.fullmatch(line):
                builds.append({"seconds": float(match[1]), "executable": match[2], "tests": []})
            if match := FILTER.fullmatch(line):
                result = {"filter": match[1], "passed": int(match[2]), "seconds": float(match[3])}
                builds[-1]["tests"].append(result)
                tests.append(result)
        if child.wait():
            raise subprocess.CalledProcessError(child.returncode, command)
    return builds, tests, time.monotonic() - start


def round_trip(name, shard, target, receipts, env, lines, sccache=None):
    print(f"##[group]{name}", flush=True)
    link_dir = receipts / f"links-{name}"
    link_dir.mkdir()
    env = {**env, "LAB_LINK_RECEIPTS": str(link_dir)}
    if sccache:
        subprocess.run([sccache, "--zero-stats"], env=env, check=True, timeout=30)
    builds, tests, elapsed = compile_and_test(shard, target, env)
    if len(builds) != len(lines):
        raise ValueError(f"{name}: expected {len(lines)} builds, got {len(builds)}")
    for build, line in zip(builds, lines, strict=True):
        actual = [test["filter"] for test in build["tests"]]
        if actual != line["FocusedCargoFilters"] or not all(test["passed"] for test in build["tests"]):
            raise ValueError(f"{name}: incomplete filter replay for {line['Id']}")
        build["line"] = line["Id"]
        build["features"] = [feature for feature in [line["LineFeature"], *line["FamilyFeatures"]] if feature]
        build["no_default_features"] = line["UseNoDefaultFeatures"]
    link = linker_metrics(link_dir)
    cargo_seconds = sum(build["seconds"] for build in builds)
    if link["link_seconds"] > cargo_seconds or (name == "cold" and link["link_count"] == 0):
        raise ValueError(f"{name}: broken link measurement: {link}")
    result = {
        "sha": os.environ["GITHUB_SHA"], "run_id": os.environ["GITHUB_RUN_ID"],
        "runner_image": os.environ.get("ImageVersion"), "shard": shard, "round": name,
        "pass_seconds": elapsed, "cargo_seconds": cargo_seconds,
        "cargo_wall_without_active_lld_seconds": cargo_seconds - link["link_seconds"],
        "test_seconds": sum(test["seconds"] for test in tests),
        "filter_count": len(tests), "disk_free_bytes": shutil.disk_usage(target.parent).free,
        "builds": builds, **link,
    }
    if sccache:
        output = subprocess.check_output([sccache, "--show-stats", "--stats-format", "json"],
                                         env=env, encoding="utf-8", timeout=30)
        result["sccache"] = json.loads(output)
    (receipts / f"{name}.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(f"##[endgroup]\n[cache-lab] {name} cargo={cargo_seconds:.3f}s "
          f"lld-union={link['link_seconds']:.3f}s tests={result['test_seconds']:.3f}s", flush=True)
    return collections.Counter((build["line"], test["filter"], test["passed"])
                               for build in builds for test in build["tests"])


def clean(target, env, *args):
    if target.resolve() != ROOT / "target" / "line-cache-lab" or target.is_symlink():
        raise ValueError("refusing to clean outside the dedicated lab target")
    subprocess.run(["cargo", "clean", "--target-dir", str(target), *args],
                   cwd=ROOT, env=env, check=True)
    if not target.exists():
        prepare_target(target)


def prepare_target(target):
    # The verifier pre-creates the target directory, so Cargo does not mark
    # it itself. Mark only a directory this experimental runner just created.
    target.mkdir()
    (target / "CACHEDIR.TAG").write_bytes(CACHE_TAG)


def main():
    # Hosted PowerShell may emit mixed encodings in combined native output.
    # UTF-8 keeps an unrelated diagnostic from aborting the measured verifier.
    sys.stdout.reconfigure(encoding="utf-8", errors="backslashreplace", line_buffering=True)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cold-warm-only", action="store_true")
    args = parser.parse_args()
    if os.environ.get("GITHUB_REF") != "refs/heads/ci/compile-windows-cache-lab":
        raise ValueError("benchmarks are restricted to the isolated branch")
    shard = int(os.environ["LAB_SHARD"])
    if shard not in range(6):
        raise ValueError("invalid shard")
    target = ROOT / "target" / "line-cache-lab"
    receipts = ROOT / "target" / "line-cache-lab-receipts"
    if target.exists():
        raise ValueError("cold target is already present")
    receipts.mkdir(parents=True)
    prepare_target(target)
    lines = json.loads(subprocess.check_output([*VERIFY, "-ListOnly", "-AsJson", *verify_args(shard)],
                                               cwd=ROOT, encoding="utf-8"))
    linker = receipts / "timed-linker.exe"
    real_linker = shutil.which("lld-link.exe")
    if not real_linker:
        raise ValueError("standard lld-link.exe is missing")
    subprocess.run(["rustc", str(pathlib.Path(__file__).with_name("timed-linker.rs")),
                    "-C", f"linker={real_linker}", "-o", str(linker)], cwd=ROOT, check=True)
    env = {**os.environ, "LAB_REAL_LINKER": real_linker,
           "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER": str(linker), "CARGO_INCREMENTAL": "0"}
    expected = round_trip("cold", shard, target, receipts, env, lines)

    def compare(name, options=env, wrapper=None):
        if round_trip(name, shard, target, receipts, options, lines, wrapper) != expected:
            raise ValueError(f"{name}: different real test inventory or counts")

    compare("cargo-warm-1")
    compare("cargo-warm-2")
    if args.cold_warm_only:
        return
    clean(target, env, "-p", "gateway")
    compare("dependencies-resident")
    if shard == 1:
        sccache = os.environ["LAB_SCCACHE"]
        cache_dir = receipts / "local-sccache"
        # Do not inherit any optional remote backend selection from the runner.
        wrapped = {key: value for key, value in env.items() if not key.startswith("SCCACHE_")}
        wrapped.update(RUSTC_WRAPPER=sccache, SCCACHE_DIR=str(cache_dir), SCCACHE_CACHE_SIZE="2G")
        subprocess.run([sccache, "--start-server"], env=wrapped, check=True, timeout=30)
        try:
            for name in ("sccache-cold", "sccache-warm"):
                clean(target, env)
                compare(name, wrapped, sccache)
        finally:
            subprocess.run([sccache, "--stop-server"], env=wrapped, check=True, timeout=30)


if __name__ == "__main__":
    main()
