"""Bounded, exact CONNECT target policy for the disposable Cursor preflight."""

import asyncio
import ipaddress
import re
import socket
import sys
from pathlib import Path

if __package__:
    from .cursor_acp_tls_hello import read_hello
else:
    from cursor_acp_tls_hello import read_hello

ALLOW = frozenset({b"cursor.com", b"api2.cursor.sh"})
MAX_HEADER = 8192
MAX_ACTIVE = 8
WINDOWS_PROXY_HOST = "host.docker.internal"


class UnsafeDnsAnswer(OSError):
    pass


def target(header: bytes) -> str | None:
    if not header.endswith(b"\r\n\r\n"):
        return None
    lines = header.removesuffix(b"\r\n\r\n").split(b"\r\n")
    if any(c < 32 or c > 126 for line in lines for c in line):
        return None
    parts = lines[0].split(b" ")
    if len(parts) != 3 or parts[0] != b"CONNECT" or parts[2] not in {b"HTTP/1.1", b"HTTP/1.0"}:
        return None
    authority = parts[1].lower()
    host, colon, port = authority.partition(b":")
    if host not in ALLOW or not colon or port != b"443":
        return None
    seen_host = False
    for line in lines[1:]:
        name, separator, value = line.partition(b":")
        name = name.lower()
        if not separator or not name or not name.replace(b"-", b"").isalnum():
            return None
        if name in {b"content-length", b"transfer-encoding"}:
            return None
        if name == b"host":
            if seen_host or value.strip().lower() != authority:
                return None
            seen_host = True
    return host.decode("ascii")


def public_ipv4(address: str) -> bool:
    ip = ipaddress.IPv4Address(address)
    return ip.is_global and not ip.is_multicast and not ip.is_reserved


async def resolve_public(host: str) -> list[str]:
    infos = await asyncio.get_running_loop().getaddrinfo(
        host, 443, family=socket.AF_INET, type=socket.SOCK_STREAM
    )
    addresses = list(dict.fromkeys(item[4][0] for item in infos))
    if not addresses or not all(public_ipv4(addr) for addr in addresses):
        raise UnsafeDnsAnswer("non-public or missing DNS answer")
    return addresses


async def dial(addresses: list[str]):
    for address in addresses:
        try:
            async with asyncio.timeout(2):
                return await asyncio.open_connection(address, 443, family=socket.AF_INET)
        except (OSError, TimeoutError):
            continue
    raise OSError("Cursor HTTPS connection failed")


async def dial_via_windows_proxy(port: int, host: str):
    # Construct a fresh CONNECT; never relay client headers or credentials.
    if host.encode("ascii") not in ALLOW:
        raise ValueError("unapproved proxy target")
    reader, writer = await asyncio.open_connection(
        WINDOWS_PROXY_HOST, port, family=socket.AF_INET, limit=MAX_HEADER,
    )
    accepted = False
    try:
        authority = f"{host}:443"
        writer.write(f"CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n\r\n".encode("ascii"))
        await writer.drain()
        response = await reader.readuntil(b"\r\n\r\n")
        status = response.split(b"\r\n", 1)[0]
        if len(response) > MAX_HEADER or not re.fullmatch(rb"HTTP/1\.[01] 200(?: [ -~]*)?", status):
            raise OSError("Windows proxy rejected CONNECT")
        accepted = True
        return reader, writer
    finally:
        if not accepted:
            writer.close()


async def copy(reader: asyncio.StreamReader, writer: asyncio.StreamWriter) -> None:
    while data := await reader.read(16 * 1024):
        writer.write(data)
        await writer.drain()
    if writer.can_write_eof():
        writer.write_eof()


class Proxy:
    def __init__(self, windows_proxy_port: int | None = None) -> None:
        self.active = 0
        self.windows_proxy_port = windows_proxy_port

    async def accept(self, reader: asyncio.StreamReader, writer: asyncio.StreamWriter) -> None:
        if self.active >= MAX_ACTIVE:
            writer.close()
            return
        self.active += 1
        upstream = None
        try:
            async with asyncio.timeout(30):
                async with asyncio.timeout(5):
                    header = await reader.readuntil(b"\r\n\r\n")
                    host = target(header) if len(header) <= MAX_HEADER else None
                    if host is None:
                        writer.write(b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n")
                        await writer.drain()
                        return
                    if self.windows_proxy_port is None:
                        try:
                            addresses = await resolve_public(host)
                        except UnsafeDnsAnswer:
                            writer.write(b"HTTP/1.1 502 Non-public DNS answer\r\nConnection: close\r\n\r\n")
                            await writer.drain()
                            return
                        except OSError:
                            writer.write(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n")
                            await writer.drain()
                            return
                    writer.write(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                    await writer.drain()
                async with asyncio.timeout(8):
                    initial = await read_hello(reader, host)
                    if self.windows_proxy_port is None:
                        remote, upstream = await dial(addresses)
                    else:
                        remote, upstream = await dial_via_windows_proxy(self.windows_proxy_port, host)
                    upstream.write(initial)
                    await upstream.drain()
                async with asyncio.TaskGroup() as group:
                    group.create_task(copy(reader, upstream))
                    group.create_task(copy(remote, writer))
        except (OSError, ValueError, EOFError, asyncio.LimitOverrunError, ExceptionGroup):
            # Probe deliberately never logs request headers, URLs or TLS payloads.
            pass
        finally:
            self.active -= 1
            writer.close()
            if upstream is not None:
                upstream.close()


async def main(bind: str, windows_proxy_port: int | None) -> None:
    # This relay must not become a router between the isolated and default bridge.
    for path in ("/proc/sys/net/ipv4/ip_forward", "/proc/sys/net/ipv6/conf/all/forwarding"):
        if Path(path).read_text().strip() != "0":
            raise SystemExit("IP forwarding is enabled")
    ipaddress.IPv4Address(bind)
    if windows_proxy_port is not None and not 1 <= windows_proxy_port <= 65535:
        raise SystemExit("Expected a valid Windows proxy port")
    server = await asyncio.start_server(
        Proxy(windows_proxy_port).accept, bind, 8888, limit=MAX_HEADER, backlog=16,
    )
    async with server:
        await server.serve_forever()


if __name__ == "__main__":
    asyncio.run(main(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else None))
