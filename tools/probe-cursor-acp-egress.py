"""Verify a disposable Cursor egress topology without authorization or prompts."""

import argparse
import base64
import json
import subprocess
import uuid
from contextlib import ExitStack
from pathlib import Path

IMAGE = "python:3.12-slim"
RESTRICTIONS = (
    "--user", "65532:65532", "--read-only", "--cap-drop", "ALL",
    "--security-opt", "no-new-privileges", "--pids-limit", "32", "--memory", "128m",
    "--env", "HTTP_PROXY=", "--env", "HTTPS_PROXY=", "--env", "ALL_PROXY=",
    "--env", "NO_PROXY=", "--env", "http_proxy=", "--env", "https_proxy=",
    "--env", "all_proxy=", "--env", "no_proxy=",
)

WORKER = """
import errno, http.client, json, socket, ssl, sys, time
proxy, bridge_gateway = sys.argv[1:]

def cannot_resolve(host):
    try:
        socket.getaddrinfo(host, 443, type=socket.SOCK_STREAM)
    except socket.gaierror:
        return True
    return False

def no_route(host):
    try:
        with socket.create_connection((host, 443), timeout=2):
            return False
    except OSError as exc:
        return exc.errno in (errno.ENETUNREACH, errno.EHOSTUNREACH)

def denied(authority):
    with socket.create_connection((proxy, 8888), timeout=4) as conn:
        conn.sendall(f'CONNECT {authority} HTTP/1.1\\r\\nHost: {authority}\\r\\n\\r\\n'.encode())
        with conn.makefile('rb') as response:
            return response.readline(256).startswith(b'HTTP/1.1 403 ')

def https(host):
    context = ssl.create_default_context()
    conn = http.client.HTTPSConnection(proxy, 8888, timeout=12, context=context)
    conn.set_tunnel(host, 443, headers={'Host': host + ':443'})
    try:
        conn.request('HEAD', '/')
        return conn.getresponse().status
    except OSError as exc:
        # No request headers, host configuration or response bodies in receipts.
        if str(exc) == 'Tunnel connection failed: 502 Non-public DNS answer':
            return 'non-public-dns'
        return type(exc).__name__
    finally:
        conn.close()

def wrong_sni_rejected():
    with socket.create_connection((proxy, 8888), timeout=4) as conn:
        conn.sendall(b'CONNECT cursor.com:443 HTTP/1.1\\r\\nHost: cursor.com:443\\r\\n\\r\\n')
        with conn.makefile('rb') as response:
            if not response.readline(256).startswith(b'HTTP/1.1 200 ') or response.readline(256) != b'\\r\\n':
                return False
        outbound = ssl.MemoryBIO()
        client = ssl.create_default_context().wrap_bio(ssl.MemoryBIO(), outbound, server_hostname='api2.cursor.sh')
        try:
            client.do_handshake()
        except ssl.SSLWantReadError:
            conn.sendall(outbound.read())
        try:
            return conn.recv(1) == b''
        except ConnectionResetError:
            return True

for attempt in range(12):
    try:
        with socket.create_connection((proxy, 8888), timeout=0.25):
            break
    except OSError:
        if attempt == 11:
            raise RuntimeError('CONNECT relay did not become ready')
        time.sleep(0.25)

print(json.dumps({
    'noPublicDns': cannot_resolve('cursor.com'),
    'noHostDns': cannot_resolve('host.docker.internal'),
    'noDirectPublicRoute': no_route('203.0.113.10'),
    'noDirectBridgeRoute': no_route(bridge_gateway),
    'deniesLocal': denied('127.0.0.1:443'),
    'deniesHost': denied('host.docker.internal:443'),
    'deniesLan': denied('192.168.0.1:443'),
    'deniesOtherDomain': denied('example.com:443'),
    'deniesOtherPort': denied('cursor.com:80'),
    'deniesWrongSni': wrong_sni_rejected(),
    'cursorTlsHead': https('cursor.com'),
    'cursorApiTlsHead': https('api2.cursor.sh'),
}))
"""


def docker(*args: str, timeout: int = 20) -> str:
    return subprocess.run(
        ["docker", *args], check=True, timeout=timeout, text=True, capture_output=True,
    ).stdout.strip()


def encoded_python(source: str) -> str:
    encoded = base64.b64encode(source.encode("utf-8")).decode("ascii")
    return f"import base64;exec(base64.b64decode('{encoded}'))"


def relay_program() -> str:
    tools = Path(__file__).parent
    module = tools.joinpath("cursor_acp_tls_hello.py").read_text(encoding="utf-8")
    proxy = tools.joinpath("cursor_acp_egress_proxy.py").read_text(encoding="utf-8")
    return (
        "import sys, types\n"
        "mod = types.ModuleType('cursor_acp_tls_hello')\n"
        f"exec({module!r}, mod.__dict__)\n"
        "sys.modules[mod.__name__] = mod\n"
        + proxy
    )


def cleanup_container(name: str) -> None:
    result = subprocess.run(
        ["docker", "container", "rm", "-f", name], timeout=15, text=True, capture_output=True
    )
    if result.returncode != 0 and "No such container" not in result.stderr:
        raise RuntimeError(f"Could not clean up the probe container {name}: {result.stderr.strip()}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--windows-proxy-port", type=int, help="opt in to the Windows host HTTP CONNECT proxy")
    args = parser.parse_args()
    port = args.windows_proxy_port
    if port is not None and not 1 <= port <= 65535:
        parser.error("expected a proxy port between 1 and 65535")
    image = docker("image", "inspect", "--format", "{{.Id}}", IMAGE)
    prefix = f"gateway-cursor-egress-{uuid.uuid4().hex}"
    proxy = f"{prefix}-proxy"
    worker = f"{prefix}-worker"
    proxy_program = relay_program()

    with ExitStack() as cleanup:
        net = docker(
            "network", "create", "--internal",
            "--opt", "com.docker.network.bridge.gateway_mode_ipv4=isolated", prefix,
        )
        cleanup.callback(docker, "network", "rm", net)
        cleanup.callback(cleanup_container, proxy)
        docker(
            "run", "--detach", "--pull", "never", "--name", proxy, "--network", prefix,
            "--network", "bridge", "--sysctl", "net.ipv4.ip_forward=0",
            "--sysctl", "net.ipv6.conf.all.forwarding=0", *RESTRICTIONS,
            "--entrypoint", "python", image, "-c", "import time; time.sleep(90)",
        )
        networks = json.loads(docker("inspect", "--format", "{{json .NetworkSettings.Networks}}", proxy))
        proxy_ip = networks[prefix]["IPAddress"]
        bridge_gateway = networks["bridge"]["Gateway"]
        proxy_args = [] if port is None else [str(port)]
        docker("exec", "--detach", proxy, "python", "-c", encoded_python(proxy_program), proxy_ip, *proxy_args)

        cleanup.callback(cleanup_container, worker)
        result = json.loads(docker(
            "run", "--rm", "--pull", "never", "--name", worker, "--network", prefix,
            "--dns", "127.0.0.1", "--dns-option", "timeout:1", "--dns-option", "attempts:1",
            *RESTRICTIONS, "--entrypoint", "python", image, "-c", encoded_python(WORKER),
            proxy_ip, bridge_gateway, timeout=40,
        ))
    print(json.dumps({"mode": "direct" if port is None else "windows-connect", **result}, indent=2))
    required = {
        "noPublicDns", "noHostDns", "noDirectPublicRoute", "noDirectBridgeRoute",
        "deniesLocal", "deniesHost", "deniesLan", "deniesOtherDomain", "deniesOtherPort",
    }
    if port is not None or type(result.get("cursorTlsHead")) is int:
        required.add("deniesWrongSni")
    failures = [key for key in sorted(required) if result.get(key) is not True]
    for key in ("cursorTlsHead", "cursorApiTlsHead"):
        status = result.get(key)
        if type(status) is not int or not 100 <= status <= 599:
            failures.append(key)
    if failures:
        raise SystemExit(f"Cursor egress preflight failed: {', '.join(failures)}")
    print("Network preflight passed. No CLI login, credentials, or inference was tested.")


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as exc:
        raise SystemExit(exc.stderr.strip() or f"Docker command failed: {exc.returncode}") from None
