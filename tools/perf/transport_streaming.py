"""Verify heartbeats and compare request buffering without changing any live service."""
import asyncio
import json
from pathlib import Path
import ssl
import subprocess
import tempfile
import time

import aiohttp
import zstandard as zstd

from responses_fixture import percentiles
from responses_ingress import linux_process
from responses_transport import audit, headers, receive_ws, turns
from transport_contract import post, ws_request
from transport_fixture import CREATE, MIB, MODEL, body, dump, endpoint, gateway, message, origin


def tls_origin(root):
    def openssl(*command):
        subprocess.run(["openssl", *command], cwd=root, check=True, stdout=subprocess.DEVNULL,
                       stderr=subprocess.PIPE)
    openssl("req", "-x509", "-nodes", "-newkey", "rsa:2048", "-keyout", "ca.key", "-out", "ca.crt",
            "-days", "1", "-subj", "/CN=temporary fixture", "-addext", "basicConstraints=critical,CA:TRUE")
    openssl("req", "-new", "-nodes", "-newkey", "rsa:2048", "-keyout", "leaf.key", "-out", "leaf.csr",
            "-subj", "/CN=127.0.0.1")
    (root/"ext").write_text("subjectAltName=IP:127.0.0.1\nbasicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\n")
    openssl("x509", "-req", "-in", "leaf.csr", "-CA", "ca.crt", "-CAkey", "ca.key", "-CAcreateserial",
            "-out", "leaf.crt", "-extfile", "ext", "-days", "1")
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(root/"leaf.crt", root/"leaf.key")
    return ctx


async def verified_origin(args, client):
    with tempfile.TemporaryDirectory(prefix="origin-") as directory:
        root = Path(directory)
        async with origin(tls_origin(root)) as mock:
            # A generated, untrusted certificate may not receive HTTP or a WS create.
            with gateway(args, mock.port, secure=True) as gw, endpoint(args, gw, False) as (base, tls, _, _):
                key = gw.key(True, MODEL)
                status, _ = await post(client, base + CREATE, tls, key, dump(body("test", stream=False)), None)
                assert status >= 400 and not mock.calls
                async with client.ws_connect(base + CREATE, headers=headers(key), ssl=tls) as ws:
                    error = await ws_request(ws, body("test", ws=True))
                    assert error["type"] == "error" and not mock.calls and not mock.connections
            with gateway(args, mock.port, secure=True, settings={"CODEX_CA_CERTIFICATE": root/"ca.crt"}) as gw, \
                    endpoint(args, gw, True) as (base, tls, _, _):
                key = gw.key(True, MODEL)
                raw = dump(body(next(turns(1, 32768))[1], stream=False))
                packed = zstd.ZstdCompressor(level=1).compress(raw)
                assert (await post(client, base + CREATE, tls, key, packed))[0] == 200
                assert mock.raw == raw and mock.headers.get("Content-Encoding") == "zstd"
                mock.deflate = True
                async with client.ws_connect(base + CREATE, headers=headers(key), ssl=tls) as ws:
                    first = [{"role": "user", "content": "first " * 2048}]
                    second = [{"role": "user", "content": "next " * 2048}]
                    assert (await ws_request(ws, body(first, ws=True)))["type"] == "response.completed"
                    mock.index += 1
                    reply = await ws_request(ws, body([*first, message(0), *second], ws=True))
                    assert reply["type"] == "response.completed"
                    assert mock.document == body(second, ws=True, previous_response_id="resp_test_0")
                    assert mock.connections == 1 and mock.negotiated
                rows = await audit(gw, 3)
                assert all(s == "completed" for s, _ in rows)
                assert all(0 < r["upstreamRequestWireBytes"] < r["upstreamRequestDecodedBytes"] for _, r in rows)
                assert [r["incremental"] for _, r in rows] == [False, False, True]
    return {"untrustedHttpsAndWssRejected": True, "verifiedHttpsZstd": True,
            "verifiedWssDeflateDelta": True, "oneWssHandshake": True}


async def idle_sse(args, client, mock, proxy):
    mock.reset()
    before = mock.calls
    with gateway(args, mock.port) as gw, endpoint(args, gw, proxy) as (base, tls, _, _):
        key = gw.key(True, MODEL)
        mock.scenario = "pause"
        h = {**headers(key), "Content-Encoding": "zstd"}
        packed = zstd.ZstdCompressor(level=1).compress(dump(body(next(turns(1, 32768))[1])))
        start = time.monotonic()
        async with client.post(base + CREATE, ssl=tls, data=packed, headers=h) as res:
            assert res.status == 200 and mock.headers.get("Content-Encoding") == "zstd"
            first = await asyncio.wait_for(res.content.readuntil(b"\n\n"), 4)
            second = await asyncio.wait_for(res.content.readuntil(b"\n\n"), 4)
            assert b"response.created" in first and b"response.output_text.delta" in second
            heartbeat = await asyncio.wait_for(res.content.readuntil(b"\n\n"), 9)
            elapsed = time.monotonic() - start
            assert heartbeat == b": keepalive\n\n" and elapsed >= 4
            mock.hold.set()
            last = await res.read()
            assert b"response.completed" in last and first + second + last == mock.download
        [(state, report)] = await audit(gw, 1)
        assert state == "completed" and mock.calls == before + 1
        assert report["upstreamResponseWireBytes"] == len(mock.download)
        assert report["clientResponseWireBytes"] == len(mock.download) + len(heartbeat)
    mock.reset()
    return {"idleSse": {"earlyDelta": True, "keepaliveMs": round(elapsed * 1000),
                        "terminal": True, "keepaliveBytes": len(heartbeat)}}


async def quiet_ws(args, proxy):
    async with origin() as mock, aiohttp.ClientSession(trust_env=False) as client:
        mock.scenario = "quiet"
        wait_seconds = 450 if args.soak else None
        with gateway(args, mock.port, wait_seconds=wait_seconds) as gw, \
                endpoint(args, gw, proxy) as (base, tls, _, _):
            key = gw.key(True, MODEL)
            async with client.ws_connect(base + CREATE, ssl=tls, autoping=False, headers=headers(key)) as ws:
                start = time.monotonic()
                await ws.send_str(dump(body("quiet", ws=True)).decode())
                created = await ws.receive(timeout=10)
                assert json.loads(created.data)["type"] == "response.created"
                pings = []
                for n in range(1, 4 if args.soak else 2):
                    ping = await ws.receive(timeout=150)
                    elapsed = time.monotonic() - start
                    assert ping.type == aiohttp.WSMsgType.PING and -1 <= elapsed-120*n <= 30, (ping.type, elapsed)
                    await ws.pong(ping.data)
                    pings.append(round(elapsed*1000))
                if args.soak:
                    await asyncio.sleep(5)
                mock.hold.set()
                first, _, events = await receive_ws(ws)
                duration = time.monotonic() - start
                assert first and events[-1]["type"] == "response.completed"
                if args.soak:
                    assert duration > 360
                mock.index += 1
                await ws.send_str(dump(body("next", ws=True, previous_response_id="resp_test_0")).decode())
                _, _, events = await receive_ws(ws)
                assert events[-1]["type"] == "response.completed" and mock.connections == 1
                assert mock.document["previous_response_id"] == "resp_test_0"
            rows = await audit(gw, 2)
            assert [s for s, _ in rows] == ["completed", "completed"] and mock.calls == 2, (
                proxy, mock.calls, [(s, r["termination"]) for s, r in rows])
            assert all(r["clientResponseWireBytes"] == r["upstreamResponseWireBytes"] for _, r in rows)
    return {"pingMs": pings, "durationMs": round(duration*1000), "pong": True, "continued": True,
            "originConnections": 1, "originCreates": 2, "controlFramesExcluded": True,
            "separateLocalAvailabilityProbes": mock.availability_probes}


async def next_turn_timeout(args, proxy):
    async with origin() as mock, aiohttp.ClientSession(trust_env=False) as client:
        with gateway(args, mock.port) as gw, endpoint(args, gw, proxy) as (base, tls, _, _):
            key = gw.key(True, MODEL)
            async with client.ws_connect(base + CREATE, ssl=tls, headers=headers(key)) as ws:
                assert (await ws_request(ws, body("first", ws=True)))["type"] == "response.completed"
                start = time.monotonic()
                close = await ws.receive(timeout=335)
                elapsed = time.monotonic() - start
                assert 299 <= elapsed <= 330 and close.type in {
                    aiohttp.WSMsgType.CLOSE, aiohttp.WSMsgType.CLOSED}, (close.type, elapsed)
            async with client.ws_connect(base + CREATE, ssl=tls, headers=headers(key)) as ws:
                stale = await ws_request(ws, body("next", ws=True, previous_response_id="resp_test_0"))
                assert stale["error"]["code"] == "previous_response_not_found" and mock.calls == 1
                mock.index += 1
                full = body([{"role": "user", "content": "first"}, message(0),
                             {"role": "user", "content": "next"}], ws=True, previous_response_id=None)
                assert (await ws_request(ws, full))["type"] == "response.completed"
                assert mock.document == full and mock.calls == mock.connections == 2
    return {"nextTurnIdleMs": round(elapsed*1000), "staleRejected": True, "newFullContext": True}


async def quiet_sse(args, proxy):
    async with origin() as mock, aiohttp.ClientSession(trust_env=False,
            timeout=aiohttp.ClientTimeout(total=425)) as client:
        mock.scenario = "soak"
        with gateway(args, mock.port, wait_seconds=450) as gw, endpoint(args, gw, proxy) as (base, tls, _, _):
            key = gw.key(True, MODEL)
            h = {**headers(key), "Content-Encoding": "zstd"}
            packed = zstd.ZstdCompressor(level=1).compress(dump(body(next(turns(1, 32768))[1])))
            start = time.monotonic()
            async with client.post(base + CREATE, ssl=tls, data=packed, headers=h) as res:
                assert res.status == 200 and mock.headers.get("Content-Encoding") == "zstd"
                first = await asyncio.wait_for(res.content.readuntil(b"\n\n"), 8)
                second = await asyncio.wait_for(res.content.readuntil(b"\n\n"), 8)
                assert b"response.created" in first and b"response.output_text.delta" in second
                beats = 0
                heartbeat = b": keepalive\n\n"
                while time.monotonic() - start < 364:
                    frame = await asyncio.wait_for(res.content.readuntil(b"\n\n"), 12)
                    assert frame == heartbeat, (proxy, beats, len(frame))
                    beats += 1
                mock.hold.set()
                last = await res.read()
                duration = time.monotonic() - start
                assert beats >= 70 and b"response.completed" in last and first + second + last == mock.download
            [(state, report)] = await audit(gw, 1)
            assert state == "completed" and mock.calls == 1
            assert report["upstreamResponseWireBytes"] == len(mock.download)
            assert report["clientResponseWireBytes"] == len(mock.download) + beats*len(heartbeat)
    return {"durationMs": round(duration*1000), "terminal": True, "keepalives": beats,
            "heartbeatBytes": beats*len(heartbeat), "separateLocalAvailabilityProbes": mock.availability_probes}


def io_counters(pid):
    pairs = [line.split(": ") for line in Path(f"/proc/{pid}/io").read_text().splitlines()]
    # write_bytes measures storage activity, including small access log writes.
    # Cancelled writes may never reach physical disk. Neither is network traffic.
    return {k: int(v) for k, v in pairs if k in {"write_bytes", "cancelled_write_bytes"}}


async def buffering(args, client, mock):
    mock.reset()
    block = next(turns(1, 128 * 1024))[1]
    raw = dump(body(block * 64, stream=False))
    params = zstd.ZstdCompressionParameters.from_level(1, window_log=16)
    packed = zstd.ZstdCompressor(compression_params=params).compress(raw)
    assert 8 * MIB < len(raw) < 9 * MIB and len(raw)/100 < len(packed) < len(raw)
    result = []
    with gateway(args, mock.port) as gw:
        key = gw.key(True, MODEL)
        for enabled in (True, False):
            with endpoint(args, gw, True, buffered=enabled) as (base, tls, _, pid):
                for chunked in (False, True):
                    async def chunks():
                        for offset in range(0, len(packed), 32768):
                            yield packed[offset:offset+32768]
                    before = io_counters(pid)
                    times = []
                    calls = mock.calls
                    for i in range(5):
                        mock.index += 1
                        start = time.monotonic()
                        data = chunks() if chunked else packed
                        status, _ = await post(client, base + CREATE, tls, key, data)
                        times.append((time.monotonic()-start)*1000)
                        assert status == 200 and mock.raw == raw
                    after = io_counters(pid)
                    assert mock.calls - calls == len(times)
                    delta = {k: after[k]-v for k, v in before.items()}
                    result.append({"buffered": enabled, "chunked": chunked, "packed": len(packed),
                        "decoded": len(raw), "requests": len(times), "roundTripMs": percentiles(times),
                        "nginxPeakRssKiB": linux_process(pid)["VmHWM"], "nginxProcessIo": delta})
        rows = await audit(gw, 20)
        assert all(s == "completed" and r["clientRequestWireBytes"] == len(packed) for s, r in rows)
    return result
