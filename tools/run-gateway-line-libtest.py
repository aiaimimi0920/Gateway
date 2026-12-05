"""Build the isolated Gateway library test harness once, then replay each Cargo filter."""

import argparse
import json
import os
import pathlib
import re
import signal
import subprocess
import sys
import tempfile
import time
import tomllib


PASS_RESULT = re.compile(r"^test result: ok\. ([0-9]+) passed;", re.MULTILINE)


def build_artifact(messages, manifest, target_root):
    executable = None
    searches = []
    finished = False
    for raw in messages:
        message = json.loads(raw)
        reason = message["reason"]
        if reason == "compiler-message":
            rendered = message["message"].get("rendered")
            if rendered:
                print(rendered, end="", file=sys.stderr)
        elif reason == "build-script-executed":
            for entry in message["linked_paths"]:
                path = pathlib.Path(entry.split("=", 1)[-1]).resolve()
                if path.is_relative_to(target_root):
                    searches.append(str(path))
        elif reason == "compiler-artifact" and message.get("executable"):
            target = message["target"]
            if (pathlib.Path(message["manifest_path"]).resolve() == manifest
                    and target["kind"] == ["lib"] and target["name"] == "neuro_gateway"
                    and message["profile"]["test"] is True):
                if executable is not None:
                    raise ValueError("Multiple Gateway library test executables")
                executable = pathlib.Path(message["executable"]).resolve()
        elif reason == "build-finished":
            finished = message.get("success") is True
    if not finished or executable is None or not executable.is_relative_to(target_root) or not executable.is_file():
        raise ValueError("Missing or invalid Gateway library test executable")
    return executable, searches


def test_environment(root, executable, searches):
    env = os.environ.copy()
    # Cargo's repository-local environment applies to both build scripts and test processes.
    config = root / ".cargo/config.toml"
    if config.is_file():
        with config.open("rb") as stream:
            values = tomllib.load(stream).get("env", {})
        for key, entry in values.items():
            spec = {"value": entry} if isinstance(entry, str) else entry
            value = spec["value"]
            if spec.get("relative", False):
                value = str(root / value)
            if spec.get("force", False) or key not in env:
                env[key] = value
    root_lib = subprocess.check_output(
        [env.get("RUSTC", "rustc"), "--print", "target-libdir"], cwd=root,
        text=True, timeout=30, env=env,
    ).strip()
    platform_path = {"win32": "PATH", "darwin": "DYLD_FALLBACK_LIBRARY_PATH",
                     "aix": "LIBPATH"}.get(sys.platform, "LD_LIBRARY_PATH")
    additions = [*searches, str(executable.parent), str(executable.parent.parent), root_lib]
    original = env.get(platform_path)
    if original:
        additions.append(original)
    elif sys.platform == "darwin":
        additions.extend([str(pathlib.Path.home() / "lib"), "/usr/local/lib", "/usr/lib"])
    env[platform_path] = os.pathsep.join(dict.fromkeys(additions))
    return env


def wait_for_test(child, timeout):
    try:
        return child.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        if os.name == "nt":
            try:
                subprocess.run(["taskkill", "/PID", str(child.pid), "/T", "/F"],
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=15, check=False)
            except (OSError, subprocess.SubprocessError):
                pass  # Still terminate and reap the original child below.
        else:
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        if child.poll() is None:
            child.kill()
        child.wait(timeout=15)
        raise


def run_filter(executable, test_filter, root, env, timeout):
    start = time.monotonic()
    command = [str(executable), test_filter, "--nocapture", "--test-threads=1"]
    with tempfile.TemporaryFile() as logs:
        with subprocess.Popen(command, cwd=root, env=env, stdout=logs, stderr=subprocess.STDOUT,
                              start_new_session=os.name != "nt") as child:
            code = wait_for_test(child, timeout)
        logs.seek(0)
        passed = 0
        for raw in logs:
            line = raw.decode("utf-8", errors="replace")
            print(line, end="")
            if match := PASS_RESULT.match(line):
                passed = int(match[1])
    if code != 0:
        raise ValueError(f"Test filter {test_filter!r} failed with status {code}")
    if passed == 0:
        raise ValueError(f"Test filter {test_filter!r} executed no passing tests")
    print(f"[line-filter] filter={test_filter} passed={passed} seconds={time.monotonic() - start:.3f}", flush=True)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest-path", type=pathlib.Path, required=True)
    parser.add_argument("--no-default-features", action="store_true")
    parser.add_argument("--features", default="")
    parser.add_argument("--filter", action="append", required=True)
    args = parser.parse_args(argv)
    manifest = args.manifest_path.resolve()
    root = manifest.parent
    target_root = (root / os.environ.get("CARGO_TARGET_DIR", "target")).resolve()
    command = ["cargo", "test", "--manifest-path", str(manifest), "--target-dir", str(target_root),
               "--locked", "--lib", "--no-run", "--message-format=json"]
    if args.no_default_features:
        command.append("--no-default-features")
    if args.features:
        command.extend(["--features", args.features])
    if not all(re.fullmatch(r"[a-zA-Z0-9_:]+", value) for value in args.filter):
        parser.error("Expected non-empty Rust test-name substring filters")
    try:
        start = time.monotonic()
        with tempfile.TemporaryFile() as messages:
            result = subprocess.run(command, cwd=root, stdout=messages, timeout=3600, check=False)
            messages.seek(0)
            executable, searches = build_artifact(messages, manifest, target_root)
            result.check_returncode()
        print(f"[line-compile] seconds={time.monotonic() - start:.3f} executable={executable.name}", flush=True)
        env = test_environment(root, executable, searches)
        for test_filter in args.filter:
            run_filter(executable, test_filter, root, env, timeout=600)
        return 0
    except (ValueError, KeyError, OSError, subprocess.SubprocessError) as error:
        print(f"[line-libtest] {error}", file=sys.stderr, flush=True)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
