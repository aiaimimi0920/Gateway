"""Fail-closed initial TLS ClientHello inspection for the egress probe."""

import asyncio

MAX_RECORD = 16_384
MAX_HELLO = 32_768
MAX_RECORDS = 8


class Fields:
    def __init__(self, data: bytes) -> None:
        self.data = data
        self.pos = 0

    def take(self, size: int) -> bytes:
        end = self.pos + size
        if end > len(self.data):
            raise ValueError("truncated TLS field")
        data = self.data[self.pos:end]
        self.pos = end
        return data

    def number(self, size: int) -> int:
        return int.from_bytes(self.take(size), "big")

    def vector(self, size: int) -> bytes:
        return self.take(self.number(size))

    def done(self) -> bool:
        return self.pos == len(self.data)


def check_hello(body: bytes, host: str) -> None:
    hello = Fields(body)
    if hello.take(2) != b"\x03\x03":
        raise ValueError("unexpected TLS legacy version")
    hello.take(32)
    session = hello.vector(1)
    suites = hello.vector(2)
    compression = hello.vector(1)
    if len(session) > 32 or not suites or len(suites) % 2 or compression != b"\x00":
        raise ValueError("invalid ClientHello parameters")
    extensions = Fields(hello.vector(2))
    if not hello.done():
        raise ValueError("extra ClientHello bytes")
    seen = set()
    expected = host.encode("ascii")
    while not extensions.done():
        kind = extensions.number(2)
        data = extensions.vector(2)
        if kind in seen or kind in {0xFE0D, 0xFFCE}:  # ECH and legacy ESNI
            raise ValueError("duplicate or encrypted TLS extension")
        seen.add(kind)
        if kind == 0:
            extension = Fields(data)
            names = Fields(extension.vector(2))
            if (
                names.number(1) != 0
                or names.vector(2).lower() != expected
                or not names.done()
                or not extension.done()
            ):
                raise ValueError("TLS name differs from CONNECT authority")
    if 0 not in seen:
        raise ValueError("TLS name missing")


async def read_hello(reader: asyncio.StreamReader, host: str) -> bytes:
    """Verify before returning the exact original wire bytes to forward."""
    wire = bytearray()
    message = bytearray()
    for _ in range(MAX_RECORDS):
        header = await reader.readexactly(5)
        size = int.from_bytes(header[3:], "big")
        if header[:2] != b"\x16\x03" or not 1 <= header[2] <= 3 or not 0 < size <= MAX_RECORD:
            raise ValueError("invalid initial TLS record")
        fragment = await reader.readexactly(size)
        wire.extend(header)
        wire.extend(fragment)
        message.extend(fragment)
        if len(message) < 4:
            continue
        length = int.from_bytes(message[1:4], "big")
        if message[0] != 1 or length > MAX_HELLO or len(message) > length + 4:
            raise ValueError("invalid initial TLS handshake")
        if len(message) == length + 4:
            check_hello(bytes(message[4:]), host)
            return bytes(wire)
    raise ValueError("too many initial TLS records")
