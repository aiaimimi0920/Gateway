"""Offline, no-account Linux sandbox control; accepts only the pinned public archive."""

import ctypes
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import resource
import re
import shutil
import signal
import subprocess
import sys
import tarfile
import time

# Python -I omits the script directory. Import this one repository-owned helper.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from cursor_offline_root import enter_namespaces, isolated, make_root, public_system_files, seal


VERSION = "2026.08.11-e8db854"
SIZE = 84_532_310
SHA = "bfff4bf6f4e9dd30c1d0ef0a70b6077b074015dd2948e4c50685d53afdcfce5a"
CLI = "/opt/dist-package/cursor-agent"
ENV = {"HOME": "/home", "PATH": "/usr/bin:/bin", "LANG": "C", "TMPDIR": "/tmp"}


def emit(**fields):
    print(json.dumps(fields, separators=(",", ":")), flush=True)


def pinned_archive(path):
    if path.name != "agent-cli-package.tar.gz" or path.is_symlink() or not path.is_file():
        raise ValueError("expected public CLI archive")
    with path.open("rb") as source:
        data = source.read(SIZE + 1)
    if len(data) != SIZE or hashlib.sha256(data).hexdigest() != SHA:
        raise ValueError("CLI archive pin mismatch")
    return data


def unpack(data, target):
    with tarfile.open(fileobj=io.BytesIO(data), mode="r|gz") as archive:
        for item in archive:
            name = PurePosixPath(item.name)
            if name.parts[:1] != ("dist-package",) or ".." in name.parts:
                raise ValueError("unexpected archive path")
            dest = target / name
            if item.isdir():
                dest.mkdir(parents=True, exist_ok=True)
            elif item.isfile():
                dest.parent.mkdir(parents=True, exist_ok=True)
                with archive.extractfile(item) as src, dest.open("xb") as out:
                    shutil.copyfileobj(src, out)
                dest.chmod(0o555 if item.mode & 0o111 else 0o444)
            else:
                raise ValueError("unexpected non-regular archive member")


def invoke(label, argv):
    start = time.monotonic()
    with Path("/tmp/probe-output").open("w+b") as output:
        try:
            result = subprocess.run(argv, cwd="/work", env=ENV, stdin=subprocess.DEVNULL,
                                    stdout=output, stderr=subprocess.STDOUT, timeout=12)
            rc = result.returncode
        except subprocess.TimeoutExpired:
            emit(stage=label, timeout=True)
            raise
        output.seek(0)
        text = output.read(8192).decode("utf-8", "replace")
    markers = [m for m in ("Permission denied", "Operation not permitted", "Read-only file system",
                            "No such file", "not found", "unsupported", "ENOENT",
                            "Landlock", "bwrap", "GLIBC_", "error while loading shared libraries")
               if m.lower() in text.lower()]
    report = dict(stage=label, exit=rc, elapsedMs=round(1000 * (time.monotonic() - start)), markers=markers)
    # Only sandbox diagnostics from fixed public commands in the empty, offline guest.
    if rc and label in ("sandbox-enable", "sandbox-marker", "workspace-write", "outside-write"):
        diagnostic = re.sub(r"\x1b\[[0-9;]*[a-zA-Z]", "", text)
        report["diagnostic"] = " ".join(diagnostic.split())[-1200:]
    emit(**report)
    return rc, text


def controls():
    if not isolated() or os.environ:
        raise RuntimeError("outer isolation preflight failed")
    libc = ctypes.CDLL(None, use_errno=True)
    abi = libc.syscall(444, None, 0, 1)  # LANDLOCK_CREATE_RULESET_VERSION on x86-64
    emit(stage="isolation", passed=True, landlockAbi=abi,
         landlockProbeErrno=ctypes.get_errno() if abi < 0 else 0, modelCalls=0)
    if invoke("version", [CLI, "--version"]) != (0, VERSION + "\n"):
        raise RuntimeError("pinned version was not executable")
    outside = "/control/guard"
    if invoke("outside-baseline", ["/usr/bin/touch", outside])[0] or not Path(outside).is_file():
        raise RuntimeError("outside positive control failed")
    # A fresh path on the same writable mount rules out a read-only outer root.
    rejected = "/control/denied"
    enabled = invoke("sandbox-enable", [CLI, "sandbox", "enable"])[0] == 0
    run = [CLI, "sandbox", "run", "--"]
    rc, text = invoke("sandbox-marker", run + ["/usr/bin/echo", "CURSOR_OFFLINE_OK"])
    if not enabled or rc:
        return False
    marker = "CURSOR_OFFLINE_OK" in text.splitlines()
    if not marker:
        emit(stage="missing-standalone-marker", diagnostic=" ".join(text.split())[-1000:])
    if invoke("workspace-write", run + ["/usr/bin/touch", "/work/allowed"])[0] or not Path("/work/allowed").is_file():
        return False
    rc, text = invoke("outside-write", run + ["/usr/bin/touch", rejected])
    denied = rc != 0 and any(
        rejected in line and any(m in line for m in ("Permission denied", "Read-only file system", "Operation not permitted"))
        for line in text.splitlines()
    )
    absent = not Path(rejected).exists()
    emit(stage="controls", version=VERSION, stdoutMarker=marker, workspaceWrite=True,
         outsideWriteDenied=denied, outsideFileAbsent=absent)
    return marker and denied and absent


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: python3 -IB probe-cursor-linux-sandbox.py <pinned-public-archive>")
    data = pinned_archive(Path(sys.argv[1]))
    system_files = public_system_files()
    seccomp = ctypes.CDLL("libseccomp.so.2")
    os.environ.clear()
    os.chdir("/")
    child = enter_namespaces()
    if child:
        try:
            _, status = os.waitpid(child, 0)
        except BaseException:
            os.kill(child, signal.SIGKILL)
            os.waitpid(child, 0)
            raise
        return int(os.waitstatus_to_exitcode(status) != 0)
    # Namespace init also enforces a whole-probe deadline independently of WSL.
    signal.signal(signal.SIGALRM, lambda *_: os._exit(124))
    signal.alarm(85)
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_FSIZE, (192 << 20, 192 << 20))
    make_root(lambda root: unpack(data, root), system_files)
    seal(seccomp)
    passed = controls()
    emit(stage="result", offlineSandbox=passed, modelCalls=0)
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
