"""Independent RFC 6455 payload counts at the loopback mock boundary.

The fixture library returns inflated messages. This test-only TCP relay for
deflate samples forwards the exact frames and counts data octets on the way.
No framing bytes, keys, payloads or protocol headers enter its output.
"""
import asyncio
import contextlib
from dataclasses import dataclass

from ingress_http import HOST


@dataclass
class Counts:
    wire: int = 0
    compressed: int = 0
    messages: int = 0

    def take(self, messages):
        assert self.messages == messages and 0 < self.compressed <= messages
        n = self.wire
        self.wire = self.messages = self.compressed = 0
        return n


async def forward(reader, writer, counts, *, masked):
    head = await reader.readuntil(b"\r\n\r\n")
    assert b"upgrade: websocket" in head.lower()
    writer.write(head)
    await writer.drain()
    while True:
        start = await reader.readexactly(2)
        mask, size = bool(start[1] & 128), start[1] & 127
        assert masked == mask
        extended = 8 if size == 127 else 2 if size == 126 else 0
        tail = await reader.readexactly(extended + (4 if masked else 0))
        if extended:
            size = int.from_bytes(tail[:extended], "big")
        kind = start[0] & 15
        assert size <= 16 * 1024 * 1024 and kind in (0, 1, 2, 8, 9, 10)
        if kind < 8:
            counts.wire += size
            counts.compressed += bool(start[0] & 64)
            counts.messages += bool(start[0] & 128)
        writer.write(start + tail)
        while size:
            chunk = await reader.readexactly(min(size, 16384))
            writer.write(chunk)
            size -= len(chunk)
        await writer.drain()


class Frames:
    def __init__(self, port):
        self.origin = port
        self.incoming, self.outgoing = Counts(), Counts()
        self.tasks, self.failures = set(), []
        self.connections = 0

    def accepted(self, reader, writer):
        self.connections += 1
        task = asyncio.create_task(self.relay(reader, writer))
        self.tasks.add(task)
        task.add_done_callback(self.tasks.discard)

    async def relay(self, reader, writer):
        peers, tasks = [writer], []
        try:
            source, sink = await asyncio.open_connection(HOST, self.origin)
            peers.append(sink)
            tasks = [asyncio.create_task(forward(reader, sink, self.incoming, masked=True)),
                     asyncio.create_task(forward(source, writer, self.outgoing, masked=False))]
            await asyncio.wait(tasks, return_when=asyncio.FIRST_COMPLETED)
        finally:
            for task in tasks:
                task.cancel()
            results = await asyncio.gather(*tasks, return_exceptions=True)
            for result in results:
                if isinstance(result, BaseException) and not isinstance(
                        result, (asyncio.IncompleteReadError, ConnectionError, asyncio.CancelledError)):
                    self.failures.append(result)
            for peer in peers:
                peer.close()


@contextlib.asynccontextmanager
async def counted_origin(port, deflate):
    if not deflate:
        yield port, None
        return
    frames = Frames(port)
    server = await asyncio.start_server(frames.accepted, HOST, 0)
    try:
        yield server.sockets[0].getsockname()[1], frames
    finally:
        server.close()
        await server.wait_closed()
        for task in frames.tasks:
            task.cancel()
        await asyncio.gather(*frames.tasks, return_exceptions=True)
    assert not frames.failures, frames.failures
    assert frames.connections == 1
    assert frames.incoming.wire == frames.outgoing.wire == 0
