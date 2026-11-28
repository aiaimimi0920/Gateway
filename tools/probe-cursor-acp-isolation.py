"""Opt-in Docker namespace and offline Cursor ACP preflight. No credentials."""

import argparse
import base64
import hashlib
import json
import subprocess
import uuid
from pathlib import Path

CHECK = """
import json, os, socket

def resolves(host):
    try:
        socket.getaddrinfo(host, 443, type=socket.SOCK_STREAM)
        return True
    except socket.gaierror:
        return False

with open('/proc/self/status') as fp:
    status = dict(line.rstrip().split(':', 1) for line in fp if ':' in line)
with open('/proc/net/route') as fp:
    routes = [line.split() for line in fp.readlines()[1:]]
with open('/tmp/write-probe', 'xb') as fp:
    fp.write(b'probe')
proxies = ('http_proxy', 'https_proxy', 'all_proxy', 'no_proxy')
print(json.dumps({
    'interfaces': sorted(os.listdir('/sys/class/net')),
    'defaultIpv4Route': any(row[1] == '00000000' for row in routes),
    'publicDns': resolves('cursor.com'),
    'hostAliasDns': resolves('host.docker.internal'),
    'rootReadOnly': bool(os.statvfs('/').f_flag & os.ST_RDONLY),
    'tmpWritable': os.path.isfile('/tmp/write-probe'),
    'pidNamespace': os.getpid() == 1,
    'unprivileged': os.getuid() == 65532 and int(status['CapEff'], 16) == 0
        and int(status['NoNewPrivs']) == 1,
    'hostMountOrEngineSocket': any(os.path.exists(p) for p in (
        '/mnt/c', '/host_mnt/c', '/run/desktop/mnt/host/c', '/var/run/docker.sock',
    )),
    'proxyInjected': any(os.environ.get(k) or os.environ.get(k.upper()) for k in proxies),
}))
"""

CLI_VERSION = "2026.08.11-e8db854"
CLI_ARCHIVE_SIZE = 84_532_310
# Observed SHA-256 of the official Linux x64 download, not a vendor signature.
CLI_ARCHIVE_SHA256 = "bfff4bf6f4e9dd30c1d0ef0a70b6077b074015dd2948e4c50685d53afdcfce5a"
ACP_CHECK = """
import hashlib, json, pathlib, subprocess, tarfile

with open('/agent-cli-package.tar.gz', 'rb') as package:
    if hashlib.file_digest(package, 'sha256').hexdigest() != '__CURSOR_SHA256__':
        raise RuntimeError('Mounted archive hash mismatch')
    package.seek(0)
    with tarfile.open(fileobj=package) as archive:
        archive.extractall('/tmp/cursor', filter='data')
cwd = pathlib.Path('/tmp/work')
cwd.mkdir()
home = pathlib.Path('/tmp/home')
home.mkdir()
cli = '/tmp/cursor/dist-package/cursor-agent'
env = {'HOME': str(home), 'PATH': '/usr/bin:/bin', 'LANG': 'C.UTF-8'}
version = subprocess.check_output([cli, '--version'], env=env, cwd=cwd, timeout=8)
initialize = {
    'jsonrpc': '2.0', 'id': 1, 'method': 'initialize', 'params': {
        'protocolVersion': 1,
        'clientCapabilities': {
            'fs': {'readTextFile': False, 'writeTextFile': False}, 'terminal': False,
        },
    },
}
with subprocess.Popen(
    [cli, 'acp'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
    env=env, cwd=cwd,
) as child:
    child.stdin.write(json.dumps(initialize).encode() + b'\\n')
    child.stdin.flush()
    # The host caps lifetime and destroys the probe container if this read stalls.
    line = child.stdout.readline(262145)
    child.kill()
if not line.endswith(b'\\n') or len(line) > 262144:
    raise RuntimeError('Cursor initialize missing bounded response')
response = json.loads(line)
if response.get('jsonrpc') != '2.0' or response.get('id') != 1:
    raise RuntimeError('Cursor initialize returned an unrelated frame')
result = response['result']
print(json.dumps({
    'version': version.decode().strip(),
    'protocolVersion': result['protocolVersion'],
    'browserLoginAdvertised': any(item['id'] == 'cursor_login' for item in result['authMethods']),
}))
"""


def docker(*args: str, timeout: int = 25) -> str:
    result = subprocess.run(
        ["docker", *args], check=True, capture_output=True, text=True, timeout=timeout
    )
    return result.stdout.strip()


def run_probe(name: str, *args: str, timeout: int = 25) -> dict:
    try:
        return json.loads(docker(
            "run", "--rm", "--pull", "never", "--name", name, *args, timeout=timeout
        ))
    except (subprocess.TimeoutExpired, KeyboardInterrupt):
        # `docker run` is a client: its death alone does not stop the container.
        docker("container", "rm", "-f", name)
        raise


def python_command(script: str) -> str:
    payload = base64.b64encode(script.encode("utf-8")).decode("ascii")
    return f"import base64;exec(base64.b64decode('{payload}'))"


def inspect_worker(
    image: str, network: str, name: str, *, local_dns: bool
) -> dict:
    dns = ["--dns", "127.0.0.1"] if local_dns else []
    proxy = [
        option
        for key in ("http_proxy", "https_proxy", "all_proxy", "no_proxy")
        for option in ("--env", f"{key}=", "--env", f"{key.upper()}=")
    ]
    return run_probe(
        name, "--network", network, *dns, "--dns-option", "timeout:1", "--dns-option", "attempts:1",
        "--user", "65532:65532", "--read-only", "--cap-drop", "ALL",
        "--security-opt", "no-new-privileges", "--pids-limit", "64",
        "--memory", "128m", "--tmpfs", "/tmp:rw,nodev,nosuid,noexec,size=16m",
        *proxy, "--entrypoint", "python", image, "-c", python_command(CHECK),
    )


def verified_archive(input_path: Path) -> Path:
    archive = input_path.resolve(strict=True)
    if not archive.is_file() or any(c in str(archive) for c in ',"\r\n'):
        raise SystemExit("Expected one regular archive with a Docker-compatible path")
    with archive.open("rb") as handle:
        if (
            archive.stat().st_size != CLI_ARCHIVE_SIZE
            or hashlib.file_digest(handle, "sha256").hexdigest() != CLI_ARCHIVE_SHA256
        ):
            raise SystemExit(f"Cursor {CLI_VERSION} Linux x64 archive hash or size mismatch")
    return archive


def inspect_cursor(image: str, name: str, archive: Path) -> dict:
    return run_probe(
        name, "--network", "none", "--user", "65532:65532", "--read-only", "--cap-drop", "ALL",
        "--security-opt", "no-new-privileges", "--pids-limit", "128", "--memory", "768m",
        "--tmpfs", "/tmp:rw,nodev,nosuid,exec,size=384m,mode=1777",
        "--mount", f"type=bind,source={archive},target=/agent-cli-package.tar.gz,readonly",
        "--entrypoint", "python", image, "-c",
        python_command(ACP_CHECK.replace("__CURSOR_SHA256__", CLI_ARCHIVE_SHA256)),
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--image", default="python:3.12-slim", help="trusted local probe image")
    parser.add_argument("--cursor-archive", type=Path, help=f"optional pinned {CLI_VERSION} Linux x64 archive")
    args = parser.parse_args()
    archive = verified_archive(args.cursor_archive) if args.cursor_archive else None
    # Resolve the tag once. Do not pull or execute an externally provided image.
    image = docker("image", "inspect", "--format", "{{.Id}}", args.image)
    prefix = f"gateway-cursor-probe-{uuid.uuid4().hex}"
    isolated = docker(
        "network", "create", "--internal",
        "--opt", "com.docker.network.bridge.gateway_mode_ipv4=isolated",
        "--opt", "com.docker.network.bridge.gateway_mode_ipv6=isolated", prefix,
    )
    try:
        checks = {
            key: inspect_worker(image, network, f"{prefix}-{key}", local_dns=key != "bridge")
            for key, network in (("none", "none"), ("isolated", isolated), ("bridge", "bridge"))
        }
    finally:
        docker("network", "rm", isolated)
    print(json.dumps({"image": image, "checks": checks}, indent=2))
    for key, check in checks.items():
        expected = {
            "defaultIpv4Route": key == "bridge",
            "publicDns": key == "bridge",
            "rootReadOnly": True,
            "tmpWritable": True,
            "pidNamespace": True,
            "unprivileged": True,
            "hostMountOrEngineSocket": False,
            "proxyInjected": False,
        }
        if key != "bridge":
            expected["hostAliasDns"] = False
        for name, value in expected.items():
            if check[name] != value:
                raise SystemExit(f"Isolation preflight failed: {key}.{name} expected {value}")
        if key == "none" and check["interfaces"] != ["lo"]:
            raise SystemExit("Isolation preflight failed: none has a non-loopback interface")
    if archive is not None:
        acp = inspect_cursor(image, f"{prefix}-acp", archive)
        print(json.dumps({"offlineAcp": acp}))
        if acp != {"version": CLI_VERSION, "protocolVersion": 1, "browserLoginAdvertised": True}:
            raise SystemExit("Pinned Linux Cursor did not match the expected initialize contract")
    print("Baseline passed; no selective egress, Cursor authentication or prompt was tested.")


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as exc:
        raise SystemExit(exc.stderr.strip() or f"Docker command failed: {exc.returncode}") from None
