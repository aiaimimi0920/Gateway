"""Use real partial uploads to check decoder admission, abort and read deadlines."""
import asyncio
import contextlib
import time
from urllib.parse import urlsplit

import aiohttp
import zstandard as zstd

from transport_contract import post
from transport_fixture import CREATE, MODEL, body, dump, endpoint, gateway, origin


@contextlib.asynccontextmanager
async def pending(base, tls, token):
    target = urlsplit(base)
    options = {"ssl": tls} if target.scheme == "https" else {}
    reader, writer = await asyncio.open_connection(target.hostname, target.port, **options)
    try:
        # A partial chunk and no zero terminator. No step here exposes an API
        # token outside this temporary instance's private loopback connection.
        fields = [f"POST {CREATE} HTTP/1.1", "Host: gateway.example.com",
                  "Content-Type: application/json", "Content-Encoding: zstd",
                  "Authorization: Bearer " + token, "Transfer-Encoding: chunked",
                  "Connection: close", "", ""]
        writer.write("\r\n".join(fields).encode() + b"4\r\n\x28\xb5\x2f\xfd\r\n")
        await writer.drain()
        yield reader
    finally:
        writer.close()
        with contextlib.suppress(ConnectionError):
            await asyncio.wait_for(writer.wait_closed(), timeout=3)


async def decoder_capacity(args, client, mock):
    mock.reset()
    before = mock.calls
    raw = dump(body("decoded after cancelled upload", stream=False))
    packed = zstd.ZstdCompressor(level=1).compress(raw)
    with gateway(args, mock.port) as gw, endpoint(args, gw, False) as (base, tls, _, _):
        key = gw.key(True, MODEL)
        async with contextlib.AsyncExitStack() as stack:
            readers = [await stack.enter_async_context(pending(base, tls, key)) for _ in range(4)]
            # Unknown sizes reserve 128 MiB each. No worker should be occupied
            # while the limit is tied up in unread bodies.
            await asyncio.sleep(.075)
            assert not any(r.at_eof() for r in readers)
            status, reply = await post(client, base + CREATE, tls, key, packed)
            assert status == 503 and b"decoder busy" in reply and mock.calls == before
            assert (await post(client, base + CREATE, tls, key, raw, None))[0] == 200
        for _ in range(60):
            status, _ = await post(client, base + CREATE, tls, key, packed)
            if status != 503:
                break
            await asyncio.sleep(.025)
        assert status == 200 and mock.calls == before + 2 and mock.raw == raw
    return {"unknownLengthUploads": 4, "overCapacity": 503, "identityUnaffected": True,
            "cancelReleasedCapacity": True, "abortedOriginSends": 0}


async def upload_timeout(args, proxy):
    async with origin() as mock:
        with gateway(args, mock.port) as gw, endpoint(args, gw, proxy) as (base, tls, _, _):
            key = gw.key(True, MODEL)
            async with pending(base, tls, key) as reader:
                start = time.monotonic()
                try:
                    first = await asyncio.wait_for(reader.readline(), timeout=145)
                except ConnectionResetError:
                    first = b""
                elapsed = time.monotonic() - start
                code = int(first.split()[1]) if first else None
                if proxy:
                    # The stock Nginx client_body_timeout can close the socket
                    # before forwarding the buffered request to Gateway.
                    assert 58 <= elapsed < 90 and code in (None, 408), (elapsed, code)
                else:
                    assert 118 <= elapsed < 145 and code == 408, (elapsed, code)
                assert mock.calls == 0
            raw = dump(body("after timeout", stream=False))
            async with aiohttp.ClientSession(trust_env=False) as client:
                packed = zstd.ZstdCompressor(level=1).compress(raw)
                assert (await post(client, base + CREATE, tls, key, packed))[0] == 200
                assert mock.raw == raw and mock.calls == 1
            return {"elapsedMs": round(elapsed * 1000), "status": code or "connection closed",
                    "timedOutOriginSends": 0, "subsequentZstd": 200,
                    "separateLocalAvailabilityProbes": mock.availability_probes}
