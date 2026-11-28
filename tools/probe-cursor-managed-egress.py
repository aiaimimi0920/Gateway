"""Fixed, unauthenticated checks inside a disposable Docker Sandboxes worker.

No proxy server, prompts, login commands, arbitrary URLs, response bodies or redirects.
"""

import hashlib
import http.client
import json
import os
from pathlib import Path
import socket
import ssl
import subprocess
import sys
import tarfile


HOSTS = ("api2.cursor.sh", "cursor.com")
PROXY = ("192.168.65.254", 3128)  # This local Docker Sandboxes appliance, not a host proxy.
VERSION = "2026.08.11-e8db854"
ARCHIVE_SHA = "bfff4bf6f4e9dd30c1d0ef0a70b6077b074015dd2948e4c50685d53afdcfce5a"
CLI = "/tmp/public-cli/dist-package/cursor-agent"
ENV = {"HOME": "/probe-home", "PATH": "/usr/bin:/bin", "LANG": "C", "TMPDIR": "/tmp"}


def report(**fields):
    print(json.dumps(fields, separators=(",", ":")), flush=True)


def check_worker():
    status = dict(line.split(":", 1) for line in Path("/proc/self/status").read_text().splitlines())
    if not (
        os.getuid() == os.getgid() == 65532 and int(status["NoNewPrivs"]) == 1
        and all(int(status[k], 16) == 0 for k in ("CapEff", "CapBnd", "CapAmb", "CapPrm", "CapInh"))
        and int(status["Seccomp"]) == 2 and os.statvfs("/").f_flag & os.ST_RDONLY
        and os.getcwd() == "/work" and not list(Path("/work").iterdir())
        and not list(Path(ENV["HOME"]).iterdir())
        and not any(Path(p).exists() for p in ("/var/run/docker.sock", "/mnt/c", "/host_mnt", "/c/Users"))
    ):
        raise ValueError("standalone restricted worker required")


def install_public_cli():
    target = Path("/tmp/public-cli")
    target.mkdir()
    with Path("/tmp/agent-cli-package.tar.gz").open("rb") as src:
        if os.fstat(src.fileno()).st_size != 84_532_310 or hashlib.file_digest(src, "sha256").hexdigest() != ARCHIVE_SHA:
            raise ValueError("public CLI archive pin mismatch")
        src.seek(0)
        with tarfile.open(fileobj=src) as archive:
            archive.extractall(target, filter="data")


def command(argv):
    return subprocess.run(argv, cwd="/work", env=ENV, stdin=subprocess.DEVNULL,
                          capture_output=True, timeout=15)


def public_trust():
    # Never enroll the appliance MITM CA, intercept TLS or accept a host-supplied key.
    roots = command([str(Path(CLI).with_name("node")), "-e",
                     "require('fs').writeFileSync('/tmp/bundled-public-roots.pem',require('tls').rootCertificates.join('\\n'))"])
    roots.check_returncode()
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    context.load_verify_locations(cafile="/tmp/bundled-public-roots.pem")
    return context


def connect_result(host, port=443):
    # Read only the CONNECT status. No TLS here; never send headers or account data upstream.
    authority = f"{host}:{port}".encode("ascii")
    try:
        with socket.create_connection(PROXY, timeout=4) as conn:
            conn.sendall(b"CONNECT " + authority + b" HTTP/1.1\r\nHost: " + authority + b"\r\n\r\n")
            with conn.makefile("rb") as stream:
                line = stream.readline(257).split()
            if len(line) >= 2 and line[0] in (b"HTTP/1.0", b"HTTP/1.1") and line[1].isdigit():
                return int(line[1])
            return "invalid-status"
    except OSError as exc:
        return type(exc).__name__


def head(host, context, *, tunneled):
    if host not in HOSTS:
        raise ValueError("not a public probe destination")
    addr, port = PROXY if tunneled else (host, 443)
    conn = http.client.HTTPSConnection(addr, port, context=context, timeout=5)
    if tunneled:
        conn.set_tunnel(host, 443, headers={"Host": host + ":443"})
    try:
        conn.request("HEAD", "/", headers={"Host": host, "Connection": "close"})
        return conn.getresponse().status
    except (OSError, http.client.HTTPException) as exc:
        return type(exc).__name__
    finally:
        conn.close()


def denied_probe():
    # Appliance versions may accept CONNECT before deciding what to do with TLS.
    # Never count 200 CONNECT, a bad certificate or a timeout as a policy rejection.
    statuses = {h: connect_result(h) for h in ("example.invalid", "localhost", "192.0.2.1")}
    statuses["other-port"] = connect_result("api2.cursor.sh", 444)
    conn = http.client.HTTPConnection(*PROXY, timeout=4)
    try:
        # Reserved domain, plain anonymous HEAD, no path/header/body from an operator.
        conn.request("HEAD", "http://example.invalid/", headers={"Host": "example.invalid", "Connection": "close"})
        plain = conn.getresponse().status
    except (OSError, http.client.HTTPException) as exc:
        plain = type(exc).__name__
    finally:
        conn.close()
    return statuses, plain


def cli_controls():
    version = command([CLI, "--version"])
    if version.returncode or version.stdout.decode().strip() != VERSION:
        raise ValueError("official version mismatch")
    # Enable in this ephemeral profile only. Exercise a real helper even if enable fails.
    enable = command([CLI, "sandbox", "enable"])
    run = command([CLI, "sandbox", "run", "--", "/usr/bin/echo", "CURSOR_MANAGED_OK"])
    combined = (enable.stderr + run.stdout + run.stderr).lower()
    markers = [s for s in ("operation not permitted", "permission denied", "user namespace",
                           "landlock", "bubblewrap", "apparmor", "read-only file system", "sandboxunsupported")
               if s.encode() in combined]
    marker = b"CURSOR_MANAGED_OK" in run.stdout.splitlines()
    inside = outside = None
    if not enable.returncode and not run.returncode and marker:
        outside_dir = Path("/probe-control")
        (outside_dir / "baseline").touch(exist_ok=False)
        allow = command([CLI, "sandbox", "run", "--", "/usr/bin/touch", "/work/allowed"])
        deny = command([CLI, "sandbox", "run", "--", "/usr/bin/touch", "/probe-control/denied"])
        inside = allow.returncode == 0 and Path("/work/allowed").is_file()
        outside = deny.returncode != 0 and not (outside_dir / "denied").exists() and any(
            b"/probe-control/denied" in line and any(m in line for m in (b"Permission denied", b"Read-only file system"))
            for line in (deny.stdout + deny.stderr).splitlines())
    report(stage="official-sandbox", version=VERSION, enableExit=enable.returncode,
           runExit=run.returncode, stdoutMarker=marker, workspaceWrite=inside, outsideWriteDenied=outside,
           diagnostics=markers)
    return bool(inside and outside)


def main():
    if sys.argv[1:] not in (["prepare"], ["deny"], ["allow-official"], ["sandbox-only"]):
        raise SystemExit("choose prepare, deny, allow-official or sandbox-only; none logs in")
    os.environ.clear()
    check_worker()
    if sys.argv[1] == "prepare":
        install_public_cli()
        report(stage="prepare", pinnedArchive=True)
        return True
    if sys.argv[1] == "sandbox-only":
        return cli_controls()
    if sys.argv[1] == "deny":
        context = public_trust()
        connect = {h: connect_result(h) for h in HOSTS}
        direct = {h: head(h, context, tunneled=False) for h in HOSTS}
        tls = {h: head(h, context, tunneled=True) for h in HOSTS if connect[h] == 200}
        ok = all(v == 403 for v in connect.values()) and all(v == "ConnectionRefusedError" for v in direct.values())
        report(stage="deny-baseline", connect=connect, direct=direct, publicTrustViaProxy=tls, explicitDeny=ok)
        return ok
    context = public_trust()
    statuses, plain = denied_probe()
    passed = all(v == 403 for v in statuses.values()) and plain == 403
    # An unapproved port/authority is an admission failure, not permission to login.
    official = {h: head(h, context, tunneled=True) for h in HOSTS}
    # Policy changes must not open a direct path around the selectively allowed proxy.
    direct = {h: head(h, context, tunneled=False) for h in HOSTS}
    direct_denied = all(v == "ConnectionRefusedError" for v in direct.values())
    report(stage="selective-egress", otherConnectStatus=statuses, otherPlainHttpStatus=plain,
           pinnedRootsHttpsHead=official, direct=direct, directDenied=direct_denied,
           explicitDeny=passed and direct_denied)
    fs = cli_controls()
    report(stage="summary", loginStarts=0, modelCalls=0, sandbox=fs)
    return passed and direct_denied and all(isinstance(v, int) and 200 <= v < 400 for v in official.values()) and fs


if __name__ == "__main__":
    sys.exit(0 if main() else 1)
