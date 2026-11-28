"""Check which CONNECT authority the fixed Cursor CLI uses for browser login."""

import argparse
import json
import re
import subprocess

DOCKER = (
    r"C:\Program Files\Docker\Docker\resources\bin\docker.exe",
    "--host", "npipe:////./pipe/dockerDesktopLinuxEngine",
)

GUEST = r"""
import json
import os
import re
import socket
import subprocess
import time

assert os.getuid() == 65532
assert set(os.listdir('/sys/class/net')) == {'lo'}
os.umask(0o077)
os.mkdir('/tmp/home', 0o700)
os.mkdir('/tmp/work', 0o700)
cli = '/opt/cursor/dist-package/cursor-agent'
env = {'HOME': '/tmp/home', 'PATH': '/usr/bin:/bin', 'LANG': 'C.UTF-8',
       'NO_OPEN_BROWSER': '1', 'NODE_USE_ENV_PROXY': '1'}
base = dict(env)
status = subprocess.run([cli, 'status', '--format', 'json'], timeout=8, check=True,
    stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=base)
assert json.loads(status.stdout)['isAuthenticated'] is False

with socket.socket() as proxy:
    proxy.bind(('127.0.0.1', 0))
    proxy.listen(4)
    proxy.settimeout(0.5)
    endpoint = f'http://127.0.0.1:{proxy.getsockname()[1]}'
    env.update(HTTP_PROXY=endpoint, HTTPS_PROXY=endpoint)
    with subprocess.Popen([cli, 'login'], stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            cwd='/tmp/work', env=env) as child:
        found = set()
        deadline = time.monotonic() + 12
        try:
            while time.monotonic() < deadline and child.poll() is None:
                try:
                    conn, _ = proxy.accept()
                except TimeoutError:
                    continue
                with conn:
                    conn.settimeout(1)
                    with conn.makefile('rb') as stream:
                        line = stream.readline(512)
                    match = re.fullmatch(rb'CONNECT ([A-Za-z0-9.-]+):443 HTTP/1\.[01]\r\n', line)
                    if not match:
                        raise RuntimeError('Unexpected login proxy protocol')
                    authority = match[1].decode('ascii').lower()
                    found.add(authority)
                    # No upstream socket, no browser URL, and no request headers in the receipt.
                    conn.sendall(b'HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n')
                    if len(found) > 4:
                        raise RuntimeError('Unexpected number of login authorities')
            if child.poll() is None:
                raise RuntimeError('CLI did not finish after the local proxy rejected login')
            code = child.returncode
        finally:
            if child.poll() is None:
                child.kill()
report = {'freshHome': True, 'networkInterfaces': ['lo'],
          'connectAuthorities': sorted(found), 'loginExit': code}
print(json.dumps(report))
"""


def docker(*args: str, timeout: int = 25) -> str:
    result = subprocess.run(
        [*DOCKER, *args], timeout=timeout, capture_output=True,
        encoding="utf-8", errors="replace",
    )
    if result.returncode:
        raise RuntimeError(f"Docker {args[0]} failed with status {result.returncode}")
    return result.stdout.strip()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image_id", help="local immutable ID verified by the offline image builder")
    image = parser.parse_args().image_id
    if not re.fullmatch(r"sha256:[0-9a-f]{64}", image):
        parser.error("expected a local immutable image ID")
    data = json.loads(docker("image", "inspect", "--format", "{{json .}}", image))
    if data["Id"] != image or data["Config"].get("Volumes") or data["Config"]["User"] != "65532:65532":
        raise RuntimeError("Unexpected CLI image identity or configuration")
    result = json.loads(docker(
        "run", "--rm", "--pull", "never", "--network", "none", "--read-only",
        "--user", "65532:65532", "--cap-drop", "ALL", "--security-opt", "no-new-privileges",
        "--log-driver", "none", "--pids-limit", "64", "--memory", "384m",
        "--label", "org.neuro.gateway.cursor-cli-proxy-probe=true",
        "--tmpfs", "/tmp:rw,nodev,nosuid,noexec,size=32m,mode=1777",
        "--entrypoint", "/usr/local/bin/python", image, "-I", "-S", "-c", GUEST,
    ))
    print(json.dumps(result))
    if result["connectAuthorities"] != ["api2.cursor.sh"] or result["loginExit"] == 0:
        raise SystemExit("Pinned CLI login did not match the expected denied proxy flow")


if __name__ == "__main__":
    main()
