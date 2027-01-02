"""Functional parity and refusal checks for responses_transport.py."""
import asyncio
import contextlib
import json
import time
from urllib.parse import urlsplit

import aiohttp
import zstandard as zstd

from responses_transport import audit, check_origin, headers, receive_sse, receive_ws, turns
from transport_fixture import (
    COMPACT, CREATE, MIB, MODEL, OTHER, REPORT, body, dump, endpoint, gateway, message, origin,
)


async def raw_status(base, tls, path, headers, payload=b""):
    target = urlsplit(base)
    options = {"ssl": tls} if target.scheme == "https" else {}
    reader, writer = await asyncio.open_connection(target.hostname, target.port, **options)
    try:
        request = [f"POST {path} HTTP/1.1", "Host: gateway.example.com", "Connection: close",
                   "Content-Type: application/json", *headers, "", ""]
        writer.write("\r\n".join(request).encode() + payload)
        await writer.drain()
        line = await asyncio.wait_for(reader.readline(), timeout=6)
        return int(line.split()[1])
    finally:
        writer.close()


def big_document():
    return dump(body([{"role": "user", "content": "a" * 10_000 + "🧪" + str(i)}
                      for i in range(2)], stream=False))


async def post(client, target, tls, key, payload, encoding="zstd", **extra):
    h = headers(key)
    if encoding is not None:
        h["Content-Encoding"] = encoding
    h.update(extra)
    async with client.post(target, data=payload, ssl=tls, headers=h, allow_redirects=False) as response:
        return response.status, await response.read()


async def http_contract(client, base, tls, origin, gw, key, proxy):
    target = base + CREATE
    h = headers(key)
    compress = zstd.ZstdCompressor(level=1).compress
    raw = dump(body("原文  \nopaque \\u4e00", stream=False))
    packed = compress(raw)
    before = origin.calls
    for data, encoding in [(raw, None), (raw, "identity"), (packed, "Zstd")]:
        status, response = await post(client, target, tls, key, data, encoding)
        assert status == 200 and json.loads(response)["id"] == "resp_test_0", status
        assert origin.raw == raw and "Content-Encoding" not in origin.headers
        check_origin(origin)
        assert origin.headers.get("Upgrade") is None
    assert before + 3 == origin.calls
    async def pieces():
        for i in range(0, len(packed), 7):
            yield packed[i:i+7]
    status, _ = await post(client, target, tls, key, pieces())
    assert status == 200 and origin.raw == raw, status
    assert int(origin.headers["Content-Length"]) == len(raw) and "Transfer-Encoding" not in origin.headers
    window = dump({"model": MODEL, "instructions": "retain", "input": [{"role": "user", "content": "test"}]})
    for data, encoding in [(window, None), (compress(window), "zstd")]:
        status, reply = await post(client, base + COMPACT, tls, key, data, encoding)
        assert status == 200 and json.loads(reply)["object"] == "response.compaction", status
        assert origin.path == COMPACT and "Content-Encoding" not in origin.headers
        assert origin.document["input"] == json.loads(window)["input"]
    before = origin.calls
    for data, enc, expected in [(b"", "zstd", 400), (packed[:-1], "zstd", 400), (b"invalid", "zstd", 400),
                                (packed + packed, "zstd", 400), (packed + b"tail", "zstd", 400),
                                (compress(big_document()), "zstd", 413), (raw, "gzip", 415),
                                (packed, "gzip, zstd", 415), (packed, "zstd,zstd", 415),
                                (compress(b'{"model":"a","model":"b","input":"x"}'), "zstd", 400)]:
        status, _ = await post(client, target, tls, key, data, enc)
        assert status == expected, (len(data), enc, status, expected)
    status, _ = await post(client, target, tls, key, packed, **{"Content-Type": "application/octet-stream"})
    assert status == 415
    checksummed = zstd.ZstdCompressor(write_checksum=True).compress(raw)
    corrupt = checksummed[:-1] + bytes([checksummed[-1] ^ 1])
    assert (await post(client, target, tls, key, corrupt))[0] == 400
    # A non-single-segment zstd frame carries its window descriptor at byte 5.
    # Advertise 16 MiB over a small, otherwise decodable entity.
    unknown_size = zstd.ZstdCompressor(write_content_size=False).compress(raw)
    excessive_window = unknown_size[:5] + bytes([(24 - 10) << 3]) + unknown_size[6:]
    assert zstd.get_frame_parameters(excessive_window).window_size == 16 * MIB
    assert zstd.ZstdDecompressor().decompress(excessive_window, max_output_size=MIB) == raw
    assert (await post(client, target, tls, key, excessive_window))[0] == 400
    framed = ["Content-Encoding: zstd", f"Content-Length: {len(packed)}"]
    assert await raw_status(base, tls, CREATE, framed + ["Content-Encoding: zstd"], packed) == (400 if proxy else 415)
    assert await raw_status(base, tls, CREATE, framed + ["Content-Length: 1"], packed) == 400
    assert await raw_status(base, tls, CREATE, framed, packed[:-1] + b"\x00") in (400, 401)
    assert await raw_status(base, tls, CREATE, ["Content-Encoding: zstd",
                             f"Content-Length: {len(packed)-1}"], packed[:-1]) == 400
    if proxy:
        assert await raw_status(base, tls, CREATE, framed + ["Content_Encoding: gzip"], packed) == 400
        assert await raw_status(base, tls, CREATE, framed + ["Content-Type: text/plain"], packed) == 400
        async with client.get(base + REPORT, headers=h, ssl=tls) as r:
            assert r.status == 404
    else:
        async with client.get(base + REPORT, headers=h) as r:
            assert r.status in (401, 403)
        for query in ("?hours=0", "?hours=745", "?hours=1&token=ignored"):
            async with client.get(base + REPORT + query, headers={"x-management-token": gw.secret}) as r:
                assert r.status == 400
    assert origin.calls == before
    for encoding in (None, "zstd"):
        origin.scenario = "pause"
        origin.hold.clear()
        data = dump(body("stream"))
        passed = {**h, **({"Content-Encoding": encoding} if encoding else {})}
        async with client.post(target, data=compress(data) if encoding else data, ssl=tls, headers=passed) as r:
            assert r.status == 200 and r.content_type == "text/event-stream"
            prefix = await asyncio.wait_for(r.content.readuntil(b"\n\n"), timeout=4)
            assert b"response.created" in prefix
            origin.hold.set()
            suffix = await r.read()
            assert b"response.completed" in suffix and prefix + suffix == origin.download
    origin.reset()
    return {"jsonSseChunkedCompact": True, "encodingRefusals": True, "privateReport": True,
            "checksumAndOversizedWindowRejected": True}


async def ws_request(ws, request):
    await ws.send_str(dump(request).decode())
    _, _, frames = await receive_ws(ws)
    return frames[-1]


async def websocket_contract(client, base, tls, mock, gw, key):
    target = base + CREATE
    def connect(token=key):
        return client.ws_connect(target, headers=headers(token), ssl=tls)

    start = body([{"role": "user", "content": "read"}], ws=True)
    parent = body([{"role": "user", "content": "again"}], ws=True, previous_response_id="resp_test_0")
    try:
        async with connect("sk-gw-not-a-key"):
            raise AssertionError("unauthenticated upgrade")
    except aiohttp.WSServerHandshakeError as error:
        assert error.status in (401, 403), error.status
    before = mock.calls
    sockets = mock.connections
    async with connect() as ws:
        assert (await ws_request(ws, parent))["error"]["code"] == "previous_response_not_found"
        assert mock.calls == before
        assert (await ws_request(ws, start))["type"] == "response.completed"
        check_origin(mock)
        assert mock.document == start
        assert (await ws_request(ws, {**parent, "previous_response_id": "wrong"}))["status"] == 400
        assert (await ws_request(ws, {**parent, "previous_response_id": 12}))["status"] == 400
        assert (await ws_request(ws, {**parent, "input": [{"type":"compaction_trigger"}]}))["status"] == 400
        assert mock.calls == before + 1
        mock.index = 1
        assert (await ws_request(ws, parent))["type"] == "response.completed"
        assert mock.calls == before + 2 and mock.raw == dump(parent)
        assert (await ws_request(ws, parent))["error"]["code"] == "previous_response_not_found"
        # A caller's explicit reset must be forwarded in full.
        reset = {**start, "previous_response_id": None}
        assert (await ws_request(ws, reset))["type"] == "response.completed"
        assert mock.document == reset and mock.connections == sockets + 1
        assert (await ws_request(ws, start))["type"] == "response.completed"
        assert mock.document == start
        changed = {**start, "input": [*start["input"], message(1), *parent["input"]], "instructions": "edited"}
        assert (await ws_request(ws, changed))["type"] == "response.completed"
        assert mock.document == changed
        conflict = await ws_request(ws, {**parent, "user": "another", "previous_response_id": "resp_test_1"})
        assert conflict["error"]["code"] == "websocket_reconnect_required", conflict
    mock.reset()
    for token in [key, gw.key(True, MODEL)]:
        before = mock.calls
        async with connect(token) as ws:
            assert (await ws_request(ws, parent))["error"]["code"] == "previous_response_not_found"
            assert mock.calls == before
            assert (await ws_request(ws, start))["type"] == "response.completed"
            if token != key:
                gw.api("POST", f"/v1/internal/gateway/access/keys/{gw.key_id}/enabled", {"enabled": False})
                err = await ws_request(ws, parent)
                assert err["status"] in (401, 403) and mock.calls == before + 1, err
    for scenario in ("lost", "failed", "incomplete", "cancelled", "eof", "no_id",
                     "different_id", "duplicate_id"):
        mock.reset()
        async with connect() as ws:
            assert (await ws_request(ws, start))["type"] == "response.completed"
            mock.scenario = scenario
            before = mock.calls
            outcome = await ws_request(ws, parent)
            assert mock.calls == before + 1, scenario
            if scenario in ("eof", "different_id", "duplicate_id"):
                assert outcome["error"]["code"] == "native_stream_interrupted", outcome
                continue
            if scenario == "no_id":
                assert outcome["type"] == "response.completed" and "id" not in outcome["response"]
            else:
                assert outcome["type"] == ("error" if scenario == "lost" else "response." + scenario), outcome
            assert (await ws_request(ws, parent))["error"]["code"] == "previous_response_not_found"
            assert mock.calls == before + 1
            mock.scenario = "ok"
            assert (await ws_request(ws, {**start, "previous_response_id": None}))["type"] == "response.completed"
    mock.reset()
    mock.scenario = "hold"
    async with connect() as ws:
        await ws.send_str(dump(start).decode())
        assert (await ws.receive_json(timeout=4))["type"] == "response.created"
        await ws.send_json({"type": "response.cancel"})
        assert (await ws.receive(timeout=4)).type in (aiohttp.WSMsgType.CLOSE, aiohttp.WSMsgType.CLOSED,
                                                       aiohttp.WSMsgType.ERROR)
        await asyncio.wait_for(mock.disconnected.wait(), timeout=5)
    mock.reset()
    mock.deflate = True
    async with connect() as ws:
        assert (await ws_request(ws, body("test " * 2048, ws=True)))["type"] == "response.completed"
        assert mock.negotiated
        row = (await audit(gw, 1))[-1][1]
        hop = row["attempts"][0]
        assert hop["requestEncoding"] == hop["responseEncoding"] == "permessage-deflate", hop
        assert 0 < hop["requestWireBytes"] < len(mock.raw) == hop["requestDecodedBytes"]
        assert 0 < hop["responseWireBytes"] < len(mock.download) == hop["responseObservedBytes"]
    mock.reset()
    return {"wsResetReconnect": True, "userAndKeyIsolation": True, "reauthorization": True,
            "missingIdNotBound": True, "conflictingAndDuplicateIdsRejected": True,
            "wsNoReplay": True, "wsCancellation": True, "deflatePayloadMeter": True}


async def compact_and_continue(client, base, tls, mock, key):
    """Interleave a real compressed HTTP compact call with an active WS."""
    mock.reset()
    before, sockets = mock.calls, mock.connections
    async with client.ws_connect(base+CREATE, headers=headers(key), ssl=tls) as ws:
        initial = body([{"role": "user", "content": "检查源代码"}], ws=True)
        first = (await ws_request(ws, initial))["response"]
        history = [*initial["input"], *first["output"]]
        compact = dump({"model": MODEL, "instructions": initial["instructions"], "input": history})
        status, reply = await post(client, base+COMPACT, tls, key, zstd.ZstdCompressor().compress(compact))
        assert status == 200 and mock.path == COMPACT and mock.document["input"] == history
        assert mock.raw == compact and "Content-Encoding" not in mock.headers
        window = json.loads(reply)["output"]
        assert window == json.loads(mock.download)["output"] and window[0]["type"] == "compaction"
        fresh = body([*window, {"role": "user", "content": "继续检查"}], ws=True)
        wrong = {**fresh, "previous_response_id": first["id"]}
        assert (await ws_request(ws, wrong))["error"]["code"] == "previous_response_not_found"
        assert mock.calls == before+2
        mock.index = 1
        reset = {**fresh, "previous_response_id": None}
        second = (await ws_request(ws, reset))["response"]
        assert mock.raw == dump(reset) and second["id"] != first["id"]
        mock.index = 2
        delta = body([{"role": "user", "content": "复查"}], ws=True, previous_response_id=second["id"])
        third = (await ws_request(ws, delta))["response"]
        assert mock.raw == dump(delta)
        # A client that resends a compacted transcript must retain the
        # opaque window. Its prefix cannot be used for automatic conversion.
        mock.index = 3
        full = body([*fresh["input"], *second["output"], *delta["input"], *third["output"],
                     {"role": "user", "content": "再检查一次"}], ws=True)
        assert (await ws_request(ws, full))["type"] == "response.completed"
        assert mock.raw == dump(full) and mock.calls == before+5 and mock.connections == sockets+1
        check_origin(mock)
    mock.reset()
    return {"compactFullWindowRestored": True, "compactOldParentRefused": True,
            "compactNewExplicitDelta": True, "compactWindowNeverAutoReduced": True}


async def compatibility_alias(client, base, tls, mock, key, proxy):
    """Local aliases should work without becoming new public entry points."""
    mock.reset()
    before = mock.calls
    target = base + "/v1/new-api/responses"
    first = body([{"role": "user", "content": "检查"}], ws=True)
    window = {"model": MODEL, "input": first["input"]}
    for suffix, document in [("", body("hello", stream=False)), ("/compact", window)]:
        raw = dump(document)
        status, _ = await post(client, target+suffix, tls, key, zstd.ZstdCompressor().compress(raw))
        assert status == (404 if proxy else 200)
        if not proxy:
            assert mock.path == CREATE+suffix and mock.raw == raw
    try:
        async with client.ws_connect(target, headers=headers(key), ssl=tls) as ws:
            assert not proxy
            response = (await ws_request(ws, first))["response"]
            mock.index = 1
            follow = body([{"role": "user", "content": "next"}], ws=True, previous_response_id=response["id"])
            assert (await ws_request(ws, follow))["type"] == "response.completed"
            assert mock.raw == dump(follow)
    except aiohttp.WSServerHandshakeError as err:
        assert proxy and err.status == 404
    calls = mock.calls - before
    mock.reset()
    assert calls == (0 if proxy else 4)
    return {"newApiAliasOriginCalls": calls, "newApiAliasScopePreserved": True}


async def check_all(args):
    from transport_boundaries import limits, negative_delivery, retry_accounting, rotate_credentials, route_switch, large
    from transport_streaming import buffering, idle_sse, next_turn_timeout, quiet_sse, quiet_ws, verified_origin
    from transport_uploads import decoder_capacity, upload_timeout
    results = {}
    async with origin() as mock, aiohttp.ClientSession(auto_decompress=False, trust_env=False,
                        timeout=aiohttp.ClientTimeout(total=70)) as client:
        for proxy in (False, True):
            mock.reset()
            name = "nginx" if proxy else "direct"
            with gateway(args, mock.port) as gw, endpoint(args, gw, proxy) as (base, tls, _, _):
                key = gw.key(True, MODEL)
                status = await http_contract(client, base, tls, mock, gw, key, proxy)
                print(name, "HTTP", status, flush=True)
                status.update(await websocket_contract(client, base, tls, mock, gw, key))
                status.update(await compact_and_continue(client, base, tls, mock, key))
                status.update(await compatibility_alias(client, base, tls, mock, key, proxy))
                print(name, "WebSocket passed", flush=True)
                if args.large:
                    status.update(await large(client, base, tls, mock, key, proxy))
            status.update(await negative_delivery(args, client, mock, proxy))
            status.update(await retry_accounting(args, client, mock, proxy))
            status.update(await route_switch(args, client, mock, proxy))
            status.update(await rotate_credentials(args, client, mock, proxy))
            status.update(await idle_sse(args, client, mock, proxy))
            results[name] = status
        results["limits"] = await limits(args, mock)
        results["decoderCapacity"] = await decoder_capacity(args, client, mock)
        results["originTls"] = await verified_origin(args, client)
        if args.large:
            results["buffering"] = await buffering(args, client, mock)
        if args.long or args.soak:
            checks = {"quietWebSocket": quiet_ws, "slowUpload": upload_timeout}
            if args.soak:
                checks.update(quietSse=quiet_sse, idleWebSocket=next_turn_timeout)
            async def both(fn):
                direct, nginx = await asyncio.gather(fn(args, False), fn(args, True))
                return {"direct": direct, "nginx": nginx}
            print("Timing checks", *checks, flush=True)
            results.update(zip(checks, await asyncio.gather(*(both(fn) for fn in checks.values()))))
    return results
