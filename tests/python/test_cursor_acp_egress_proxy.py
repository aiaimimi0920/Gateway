import asyncio
import socket
import ssl
import unittest
from unittest.mock import AsyncMock, patch

from tools.cursor_acp_egress_proxy import (
    Proxy, UnsafeDnsAnswer, dial, dial_via_windows_proxy, public_ipv4, resolve_public, target,
)
from tools.cursor_acp_tls_hello import read_hello


def request(authority, headers=b""):
    return b"CONNECT " + authority + b" HTTP/1.1\r\n" + headers + b"\r\n"


def answers(*addresses):
    return [
        (socket.AF_INET, socket.SOCK_STREAM, socket.IPPROTO_TCP, "", (address, 443))
        for address in addresses
    ]


def client_hello(host):
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    if host is None:
        # Generate the no-SNI negative test without connecting to a TLS peer.
        context.check_hostname = False
    outbound = ssl.MemoryBIO()
    client = context.wrap_bio(ssl.MemoryBIO(), outbound, server_hostname=host)
    with unittest.TestCase().assertRaises(ssl.SSLWantReadError):
        client.do_handshake()
    return outbound.read()


def record(payload):
    return b"\x16\x03\x01" + len(payload).to_bytes(2, "big") + payload


def synthetic_hello(extensions):
    body = (
        b"\x03\x03" + bytes(32) + b"\x00\x00\x02\x13\x01\x01\x00"
        + len(extensions).to_bytes(2, "big") + extensions
    )
    return record(b"\x01" + len(body).to_bytes(3, "big") + body)


def extension(kind, payload):
    return kind.to_bytes(2, "big") + len(payload).to_bytes(2, "big") + payload


def name_extension(*hosts):
    entries = b"".join(b"\x00" + len(host).to_bytes(2, "big") + host for host in hosts)
    return extension(0, len(entries).to_bytes(2, "big") + entries)


class CursorConnectPolicyTests(unittest.TestCase):
    def test_exact_official_hosts(self):
        self.assertEqual(target(request(b"Cursor.COM:443", b"Host: cursor.com:443\r\n")), "cursor.com")
        self.assertEqual(target(request(b"api2.cursor.sh:443")), "api2.cursor.sh")

    def test_other_targets(self):
        for authority in (
            b"cursor.com:80", b"cursor.com.:443", b"cursor.com.example.com:443",
            b"cursor.com@example.com:443", b"127.0.0.1:443", b"[::1]:443",
            b"host.docker.internal:443", b"198.18.0.1:443",
        ):
            with self.subTest(authority=authority):
                self.assertIsNone(target(request(authority)))

    def test_rejects_ambiguous_framing(self):
        for headers in (
            b"Host: example.com:443\r\n", b"Content-Length: 0\r\n",
            b"Transfer-Encoding: chunked\r\n", b"X-Test: abc\nOther: test\r\n",
            b"Host: cursor.com:443\r\nHost: cursor.com:443\r\n",
        ):
            with self.subTest(headers=headers):
                self.assertIsNone(target(request(b"cursor.com:443", headers)))
        self.assertIsNone(target(b"GET http://cursor.com/ HTTP/1.1\r\n\r\n"))
        self.assertIsNone(target(b"CONNECT cursor.com:443 HTTP/1.1"))

    def test_local_fake_ip_and_non_unicast_ranges(self):
        for address in (
            "0.0.0.0", "10.0.0.1", "100.64.0.1", "127.0.0.1", "169.254.169.254",
            "172.17.0.1", "192.168.0.1", "198.18.0.1", "203.0.113.1", "224.0.0.1",
        ):
            with self.subTest(address=address):
                self.assertFalse(public_ipv4(address))


class CursorResolverTests(unittest.IsolatedAsyncioTestCase):
    async def test_mixed_answer_set_fails_before_any_connect(self):
        loop = asyncio.get_running_loop()
        for resolved in ([], answers("1.1.1.1", "198.18.0.1")):
            with (
                patch.object(loop, "getaddrinfo", AsyncMock(return_value=resolved)),
                patch("asyncio.open_connection", new_callable=AsyncMock) as connect,
            ):
                with self.assertRaises(UnsafeDnsAnswer):
                    await resolve_public("cursor.com")
                connect.assert_not_awaited()

    async def test_dials_the_checked_ip_without_resolving_hostname_again(self):
        loop = asyncio.get_running_loop()
        with (
            patch.object(loop, "getaddrinfo", AsyncMock(return_value=answers("1.1.1.1"))) as resolve,
            patch("asyncio.open_connection", AsyncMock(return_value=("reader", "writer"))) as connect,
        ):
            self.assertEqual(await dial(await resolve_public("cursor.com")), ("reader", "writer"))
            resolve.assert_awaited_once()
            connect.assert_awaited_once_with("1.1.1.1", 443, family=socket.AF_INET)

    async def test_proxy_denial_never_dials(self):
        proxy = await asyncio.start_server(Proxy().accept, "127.0.0.1", 0)
        async with proxy, asyncio.timeout(3):
            reader, writer = await asyncio.open_connection("127.0.0.1", proxy.sockets[0].getsockname()[1])
            try:
                with patch("tools.cursor_acp_egress_proxy.resolve_public", new_callable=AsyncMock) as resolve:
                    writer.write(request(b"example.com:443"))
                    await writer.drain()
                    self.assertTrue((await reader.read()).startswith(b"HTTP/1.1 403 "))
                    resolve.assert_not_awaited()
            finally:
                writer.close()
                await writer.wait_closed()

    async def test_proxy_relays_bidirectionally_with_fake_upstream(self):
        hello = client_hello("cursor.com")

        async def echo(reader, writer):
            try:
                self.assertEqual(await reader.readexactly(len(hello)), hello)
                writer.write(await reader.readexactly(4))
                await writer.drain()
            finally:
                writer.close()
                await writer.wait_closed()

        upstream = await asyncio.start_server(echo, "127.0.0.1", 0)
        proxy = await asyncio.start_server(Proxy().accept, "127.0.0.1", 0)
        async with upstream, proxy, asyncio.timeout(3):
            reader, writer = await asyncio.open_connection("127.0.0.1", proxy.sockets[0].getsockname()[1])
            try:
                fake = await asyncio.open_connection("127.0.0.1", upstream.sockets[0].getsockname()[1])
                with (
                    patch("tools.cursor_acp_egress_proxy.resolve_public", AsyncMock(return_value=["1.1.1.1"])),
                    patch("tools.cursor_acp_egress_proxy.dial", AsyncMock(return_value=fake)) as connect,
                ):
                    writer.write(request(b"cursor.com:443") + hello + b"ping")
                    await writer.drain()
                    self.assertTrue((await reader.readuntil(b"\r\n\r\n")).startswith(b"HTTP/1.1 200 "))
                    self.assertEqual(await reader.readexactly(4), b"ping")
                    connect.assert_awaited_once_with(["1.1.1.1"])
            finally:
                writer.close()
                await writer.wait_closed()

    async def test_wrong_tls_name_does_not_open_upstream_even_with_allowed_connect(self):
        proxy = await asyncio.start_server(Proxy().accept, "127.0.0.1", 0)
        async with proxy, asyncio.timeout(3):
            reader, writer = await asyncio.open_connection("127.0.0.1", proxy.sockets[0].getsockname()[1])
            try:
                with (
                    patch("tools.cursor_acp_egress_proxy.resolve_public", AsyncMock(return_value=["1.1.1.1"])),
                    patch("tools.cursor_acp_egress_proxy.dial", new_callable=AsyncMock) as connect,
                ):
                    writer.write(request(b"cursor.com:443") + client_hello("api2.cursor.sh"))
                    await writer.drain()
                    self.assertTrue((await reader.readuntil(b"\r\n\r\n")).startswith(b"HTTP/1.1 200 "))
                    self.assertEqual(await reader.read(), b"")
                    connect.assert_not_awaited()
            finally:
                writer.close()
                await writer.wait_closed()


class CursorWindowsProxyTests(unittest.IsolatedAsyncioTestCase):
    async def test_parent_dial_requires_matching_sni_and_does_not_use_direct_dns(self):
        parent_dial = AsyncMock(side_effect=OSError("parent denied"))
        proxy = await asyncio.start_server(Proxy(42344).accept, "127.0.0.1", 0)
        with (
            patch("tools.cursor_acp_egress_proxy.dial_via_windows_proxy", parent_dial),
            patch("tools.cursor_acp_egress_proxy.resolve_public", new_callable=AsyncMock) as resolve,
        ):
            async with proxy, asyncio.timeout(3):
                for sni, expected_calls in (("api2.cursor.sh", 0), ("cursor.com", 1)):
                    reader, writer = await asyncio.open_connection("127.0.0.1", proxy.sockets[0].getsockname()[1])
                    try:
                        writer.write(request(b"Cursor.COM:443") + client_hello(sni))
                        await writer.drain()
                        self.assertTrue((await reader.readuntil(b"\r\n\r\n")).startswith(b"HTTP/1.1 200 "))
                        self.assertEqual(await reader.read(), b"")
                        self.assertEqual(parent_dial.await_count, expected_calls)
                    finally:
                        writer.close()
                        await writer.wait_closed()
            parent_dial.assert_awaited_once_with(42344, "cursor.com")
            resolve.assert_not_awaited()

    async def test_parent_refusal_is_not_a_tunnel(self):
        received = asyncio.get_running_loop().create_future()

        async def reject(reader, writer):
            try:
                received.set_result(await reader.readuntil(b"\r\n\r\n"))
                writer.write(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n")
                await writer.drain()
                self.assertEqual(await reader.read(), b"")
            finally:
                writer.close()
                await writer.wait_closed()

        server = await asyncio.start_server(reject, "127.0.0.1", 0)
        with patch("tools.cursor_acp_egress_proxy.WINDOWS_PROXY_HOST", "127.0.0.1"):
            async with server, asyncio.timeout(3):
                with self.assertRaisesRegex(OSError, "rejected CONNECT"):
                    await dial_via_windows_proxy(server.sockets[0].getsockname()[1], "cursor.com")
                self.assertEqual(await received, request(b"cursor.com:443", b"Host: cursor.com:443\r\n"))


class CursorTlsHelloTests(unittest.IsolatedAsyncioTestCase):
    async def test_fragmented_hello_returns_wire_and_leaves_following_bytes(self):
        hello = client_hello("Cursor.COM")
        self.assertEqual(len(hello), int.from_bytes(hello[3:5], "big") + 5)
        fragmented = record(hello[5:7]) + record(hello[7:21]) + record(hello[21:])
        reader = asyncio.StreamReader()
        reader.feed_data(fragmented + b"next")
        reader.feed_eof()
        self.assertEqual(await read_hello(reader, "cursor.com"), fragmented)
        self.assertEqual(await reader.read(), b"next")

    async def test_fails_closed_for_ambiguous_or_encrypted_hello(self):
        names = name_extension(b"cursor.com")
        for sample in (
            client_hello(None),
            synthetic_hello(names + extension(0xFE0D, b"opaque")),
            synthetic_hello(names + extension(0xFFCE, b"opaque")),
            synthetic_hello(names + names),
            synthetic_hello(name_extension(b"cursor.com", b"api2.cursor.sh")),
            synthetic_hello(name_extension(b"cursor.com.")),
            synthetic_hello(names + b"\x00"),
            b"\x16\x03\x03\x40\x01",
            record(b"\x01\x01\x00\x00"),
            b"\x17" + client_hello("cursor.com")[1:],
        ):
            with self.subTest(sample=sample[:12]):
                reader = asyncio.StreamReader()
                reader.feed_data(sample)
                reader.feed_eof()
                with self.assertRaises(ValueError):
                    await read_hello(reader, "cursor.com")
