"""Rate, connection, body-size, no-replay and route isolation tests on real sockets."""
import asyncio
import contextlib
import json
import time

import aiohttp
import zstandard as zstd

from responses_transport import audit, headers, turns
from transport_contract import post, raw_status, ws_request
from transport_fixture import (
    COMPACT, CREATE, MIB, MODEL, OTHER, REPORT, body, dump, endpoint, gateway, message, origin,
)


async def limits(args, mock):
    mock.reset()
    before = mock.calls
    with gateway(args, mock.port) as gw:
        key = gw.key(True, MODEL)
        async with aiohttp.ClientSession(connector=aiohttp.TCPConnector(limit=230),
                timeout=aiohttp.ClientTimeout(total=30), trust_env=False) as client:
            with endpoint(args, gw, True) as (base, tls, log, _):
                async with contextlib.AsyncExitStack() as stack:
                    async def open_socket():
                        return await stack.enter_async_context(client.ws_connect(
                            base + CREATE, headers=headers(key), ssl=tls, timeout=aiohttp.ClientWSTimeout(ws_close=2)))
                    for _ in range(10):
                        sockets = await asyncio.gather(*(open_socket() for _ in range(20)))
                    try:
                        await open_socket()
                        raise AssertionError("201st socket should be rate limited")
                    except aiohttp.WSServerHandshakeError as error:
                        assert error.status == 429
                    for i in range(3):
                        mock.index = i
                        assert (await ws_request(sockets[0], body("test", ws=True)))["type"] == "response.completed"
                    await sockets[0].close()
                    await asyncio.sleep(.075)
                    await open_socket()
                assert mock.calls - before == 3
                counts = await read_log(log, 202)
                assert counts.count(429) == 1 and counts.count(101) == 201
            # A fresh Nginx has an empty token bucket. Use bounded concurrency
            # below 200 to isolate request-rate rejection from connection limits.
            with endpoint(args, gw, True) as (base, tls, log, _):
                gate = asyncio.Semaphore(48)
                async def unauthenticated():
                    async with gate, client.get(base + "/v1/models", ssl=tls,
                            headers={"Authorization": "Bearer sk-gw-test-invalid"}) as r:
                        await r.read()
                        return r.status
                started = time.monotonic()
                codes = await asyncio.gather(*(unauthenticated() for _ in range(520)))
                duration = time.monotonic() - started
                assert set(codes).issubset({401, 403, 429}) and 429 in codes, set(codes)
                admitted = len(codes) - codes.count(429)
                assert 334 <= admitted <= 335 + duration * 2000 / 60, (admitted, duration)
                await asyncio.sleep(.12)
                assert await unauthenticated() in (401, 403)
                assert (await read_log(log, 521)).count(429) == codes.count(429)
    return {"concurrentWs": 200, "socket201Status": 429, "reopen": True, "createsOnOneHandshake": 3,
            "ratePerMinute": 2000, "burst": 333, "burstRequests": 520,
            "burstDurationMs": round(duration*1000), "edge429": codes.count(429), "rateRecovery": True}


async def read_log(log, size):
    for _ in range(100):
        codes = [int(line.split()[0]) for line in log.read_text().splitlines()]
        if len(codes) >= size:
            return codes
        await asyncio.sleep(.02)
    raise AssertionError((size, len(codes)))


def randomish(size):
    # Compressible but safely under the 100x expansion limit.
    return next(turns(1, size))[2]


async def retry_accounting(args, client, mock, proxy):
    """Two usable routes: count a confirmed rejection, never replay a risky POST."""
    evidence = {}
    async with origin() as other:
        for scenario in ("limited", "unsupported", "redirect", "server_error", "eof",
                         "malformed_200", "early_sse", "empty_sse", "stall", "sse_conflict"):
            mock.reset()
            mock.scenario = scenario
            stream = scenario in ("early_sse", "empty_sse", "sse_conflict")
            raw = dump(body(randomish(40 * 1024), stream=stream))
            packed = zstd.ZstdCompressor(level=1).compress(raw)
            start = mock.calls, other.calls
            with gateway(args, mock.port, alternate=other.port, failover=True,
                         wait_seconds=1 if scenario == "stall" else None) as gw, \
                    endpoint(args, gw, proxy) as (base, tls, _, _):
                key = gw.key(True, MODEL)
                started = time.monotonic()
                try:
                    status, data = await asyncio.wait_for(post(client, base + CREATE, tls, key, packed), 6)
                finally:
                    mock.hold.set()
                assert mock.calls - start[0] == 1 and mock.raw == raw, (scenario, mock.calls - start[0])
                [(state, report)] = await audit(gw, 1)
                second = other.calls - start[1]
                assert report["upstreamAttempts"] == len(report["attempts"]) == 1 + second
                assert mock.headers.get("Content-Encoding") == "zstd"
                assert report["clientRequestWireBytes"] == len(packed)
                assert report["clientResponseWireBytes"] == len(data)
                if scenario == "sse_conflict":
                    assert not second and status == 200 and state == "failed"
                    assert b"response.failed" in data and b"response.completed" not in data
                    assert report["termination"] == "interrupted"
                    assert report["upstreamResponseWireBytes"] == len(mock.download) > len(data)
                    evidence[scenario] = {"failureDelivered": True, "suffixSuppressed": True,
                                          "alternateSends": second, "audit": state}
                    continue
                if scenario != "limited":
                    assert not second and status >= 300 and state == "failed", (scenario, status, state)
                    evidence[scenario] = {"clientStatus": status, "alternateSends": second}
                    if scenario == "stall":
                        assert status == 503 and json.loads(data)["error"]["code"] == "budget_exhausted"
                        elapsed = time.monotonic() - started
                        assert .90 <= elapsed < 5 and report["incomplete"]
                        evidence[scenario].update(budgetMs=1000, elapsedMs=round(1000*elapsed),
                                                  deliveryUncertain=True)
                    continue
                assert status == 200 and state == "completed" and second == 1
                assert other.raw == mock.raw and mock.headers["Content-Encoding"] == "zstd"
                assert other.headers["Authorization"] == "Bearer selected-alternate"
                assert [h["status"] for h in report["attempts"]] == [429, 200]
                summary = json.loads(gw.api("GET", REPORT + "?hours=1"))
                rows = {r["provider"]: r for r in summary["rows"]}
                assert len(rows) == len(summary["rows"]) == 2
                for provider, sent, owns in [("fixture", mock, 0), ("alternate", other, 1)]:
                    row = rows[provider]
                    assert row["attempts"] == row["zstd"] == 1 and row["requests"] == owns
                    assert row["upstreamRequestWireBytes"] == len(sent.wire)
                    assert row["upstreamResponseWireBytes"] == len(sent.download)
                    assert row["clientRequestWireBytes"] == owns*len(packed)
                    assert row["clientResponseWireBytes"] == owns*len(data)
                assert report["upstreamRequestWireBytes"] == len(mock.wire) + len(other.wire)
                assert report["upstreamResponseWireBytes"] == len(mock.download) + len(other.download)
                gw.drain()
                assert gw.reconcile(1, True, False, attempts=2)["remainingMessages"] == 99999
                evidence[scenario] = {"statuses": [429, 200], "clientRequests": 1,
                    "settledMessages": 1, "attempts": 2, "clientUpload": len(packed),
                    "originUpload": report["upstreamRequestWireBytes"],
                    "originDownload": report["upstreamResponseWireBytes"], "clientDownload": len(data)}
    mock.reset()
    return {"twoProviders": evidence}


async def negative_delivery(args, client, mock, proxy):
    mock.reset()
    raw = dump(body(randomish(40 * 1024), stream=False))
    packed = zstd.ZstdCompressor(level=1).compress(raw)
    # Check that a smaller deployment limit wins independently of wire size.
    for limit in ("GATEWAY_MAX_BODY_RESPONSES", "GATEWAY_MAX_REQUEST_BODY_BYTES"):
        with gateway(args, mock.port, settings={limit: len(raw)-1}) as gw, \
                endpoint(args, gw, proxy) as (base, tls, _, _):
            key = gw.key(True, MODEL)
            for data, enc in [(packed, "zstd"), (raw, None)]:
                status, _ = await post(client, base + CREATE, tls, key, data, enc)
                assert status == 413, (limit, enc, status)
            assert (await post(client, base + CREATE, tls, key, raw[:-1], None))[0] == 400
    with gateway(args, mock.port, enabled=False) as gw, endpoint(args, gw, proxy) as (base, tls, _, _):
        key = gw.key(True, MODEL)
        assert (await post(client, base + CREATE, tls, key, packed))[0] == 200
        assert mock.raw == raw == mock.wire

    observed = {}
    with gateway(args, mock.port, settings={"GATEWAY_UPSTREAM_TIMEOUT_SECS": 1}) as gw, \
            endpoint(args, gw, proxy) as (base, tls, _, _):
        key = gw.key(True, MODEL)
        for scenario in ("unsupported", "redirect", "server_error", "eof"):
            mock.scenario = scenario
            before = mock.calls
            status, _ = await post(client, base + CREATE, tls, key, packed)
            assert status >= 300 and mock.calls == before + 1, (scenario, status, mock.calls-before)
            assert mock.raw == raw and mock.headers.get("Content-Encoding") == "zstd"
            observed[scenario] = status
        mock.reset()
        mock.scenario = "stall"
        before = mock.calls
        try:
            status, _ = await asyncio.wait_for(post(client, base + CREATE, tls, key, packed), 2.5)
            assert status in (504, 502), status
            observed["timeout"] = status
        except asyncio.TimeoutError:
            observed["timeout"] = "client-deadline"
        finally:
            mock.hold.set()
        assert mock.calls == before + 1
        for scenario in ("failed", "truncate", "pause"):
            mock.reset()
            mock.scenario = scenario
            before = mock.calls
            async with client.post(base + CREATE, data=dump(body("stream")), ssl=tls, headers=headers(key)) as r:
                assert r.status == 200
                prefix = await asyncio.wait_for(r.content.readuntil(b"\n\n"), timeout=4)
                assert b"response.created" in prefix
                if scenario == "pause":
                    # TLS shutdown can finish after a fixed delay. Keep the
                    # terminal at the origin until the cancellation is durable.
                    assert r.connection and r.connection.transport
                    r.connection.transport.abort()
                    r.close()
                    try:
                        settled = await audit(gw, 8)
                        assert (settled[-1][0], settled[-1][1]["termination"]) == ("cancelled", "cancelled")
                        assert settled[-1][1]["clientResponseWireBytes"] >= len(prefix)
                    finally:
                        mock.hold.set()
                else:
                    try:
                        data = await r.read()
                        assert b"response.completed" not in data
                        if scenario == "failed":
                            assert b"response.failed" in data
                    except aiohttp.ClientPayloadError:
                        assert scenario == "truncate"
            assert mock.calls == before + 1
        rows = await audit(gw, 8)
        assert len(rows) == 8
        assert all(r["upstreamAttempts"] == 1 for _, r in rows)
        observed["streamOutcomes"] = [(s, r["termination"]) for s, r in rows[-3:]]
        assert observed["streamOutcomes"] == [("failed", "interrupted"), ("failed", "interrupted"),
                                               ("cancelled", "cancelled")], observed["streamOutcomes"]
    mock.reset()
    return {"upstreamOptInOnly": True, "independentLimits": True, "singleSubmission": observed}


async def route_switch(args, client, mock, proxy):
    mock.reset()
    async with origin() as other:
        for alternate in (None, other.port):
            with gateway(args, mock.port, alternate=alternate) as gw, \
                    endpoint(args, gw, proxy) as (base, tls, _, _):
                issued = json.loads(gw.api("POST", "/v1/internal/gateway/access/keys", {
                    "ownerType":"user","ownerId":"isolation","resolvedProjectId":"local",
                    "resolvedTenantId":"local","keyKind":"normal","publicKeyPrefix":"sk-gw",
                    "displayName":"isolation","metadata":{"models":[MODEL, OTHER]}}))
                async with client.ws_connect(base+CREATE, ssl=tls, headers=headers(issued["token"])) as ws:
                    assert (await ws_request(ws, body("A", ws=True)))["type"] == "response.completed"
                    before = mock.calls
                    changed = body("B", ws=True, previous_response_id="resp_test_0", model=OTHER)
                    error = await ws_request(ws, changed)
                    assert error["error"]["code"] == "websocket_reconnect_required", error
                    assert mock.calls == before and not other.calls
    return {"modelSwitchBlocked": True, "providerSwitchBlocked": True}


async def rotate_credentials(args, client, mock, proxy):
    """Keep the caller, model, route ID, provider ID and credential label identical."""
    mock.reset()
    before = mock.calls
    with gateway(args, mock.port, enabled=False) as gw, endpoint(args, gw, proxy) as (base, tls, _, _):
        private = f"http://127.0.0.1:{gw.port}"
        path = "/v1/internal/gateway/console/route-config"
        grant_path = "/v1/internal/gateway/console/session/confirm-secret-access"
        token = gw.key(True, MODEL)
        first = [{"role": "user", "content": "first"}]
        second = [{"role": "user", "content": "next"}]
        start = body(first, ws=True)
        async with client.ws_connect(base+CREATE, ssl=tls, headers=headers(token)) as ws:
            assert (await ws_request(ws, start))["type"] == "response.completed"
            assert mock.headers["Authorization"] == "Bearer selected-fixture"
            view = json.loads(gw.api("GET", path))["routeConfig"]
            grant = json.loads(gw.api("POST", grant_path, {"token": gw.secret}))["grant"]
            change = {"document": view["document"], "expectedRevision": view["revision"]["id"],
                      "secretPatches": [{"path": "/providers/0/api_key", "operation": "replace",
                                         "value": "selected-rotated"}]}
            # Authenticated CAS through the normal private management path.
            async with client.put(private + path, json=change, allow_redirects=False,
                    headers={"x-management-token": gw.secret, "x-secret-grant": grant}) as reply:
                assert reply.status == 200 and b"selected-rotated" not in await reply.read()
            error = await ws_request(ws, body(second, ws=True, previous_response_id="resp_test_0"))
            assert error["error"]["code"] == "websocket_reconnect_required" and mock.calls == before + 1
        async with client.ws_connect(base+CREATE, ssl=tls, headers=headers(token)) as ws:
            assert (await ws_request(ws, start))["type"] == "response.completed"
            assert mock.headers["Authorization"] == "Bearer selected-rotated"
            # Automatic rewriting is disabled, explicit same-socket deltas still work.
            mock.index = 1
            doc = body([*first, message(0), *second], ws=True)
            assert (await ws_request(ws, doc))["type"] == "response.completed"
            assert mock.raw == dump(doc)
            explicit = body(second, ws=True, previous_response_id="resp_test_1")
            mock.index = 2
            assert (await ws_request(ws, explicit))["type"] == "response.completed"
            assert mock.raw == dump(explicit) and mock.calls == before + 4
        rows = await audit(gw, 4)
        assert "selected-rotated" not in json.dumps(rows)
    return {"sameRouteCredentialRotationBlocked": True, "freshConnectionUsesNewKey": True,
            "automaticOffPreservesFull": True, "explicitDeltaStillWorks": True}


async def large(client, base, tls, mock, key, proxy):
    # Authenticate real large bodies with a synthetic key. Avoid megabytes of
    # random entropy while retaining an encoded size above the ratio floor.
    block = dump(randomish(128*1024))[1:-1]
    payload = b'{"model":"gpt-fixture","instructions":"","input":[' + b",".join([block]*416) + b']}'
    assert 50*MIB < len(payload) < 128*MIB
    encoder = zstd.ZstdCompressor(level=1)
    packed = encoder.compress(payload)
    if len(packed) * 100 < len(payload):
        params = zstd.ZstdCompressionParameters.from_level(1, window_log=16)
        packed = zstd.ZstdCompressor(compression_params=params).compress(payload)
    assert len(packed)*100 >= len(payload)
    for path in (CREATE, COMPACT):
        for data, enc in [(payload, None), (packed, "zstd")]:
            status, _ = await post(client, base + path, tls, key, data, enc)
            assert status == 200 and mock.path == path, (path, status)
            assert mock.document["input"] == json.loads(payload)["input"]
            mock.reset()
        assert await raw_status(base, tls, path, [f"Content-Length: {128*MIB+1}"]) == 413
    if proxy:
        assert await raw_status(base, tls, "/v1/chat/completions", [f"Content-Length: {32*MIB+1}"]) == 413
    return {"largeCreateAndCompact": {"bytes": len(payload), "packed": len(packed), "status": 200},
            "over128MiBStatus": 413, "chatOver32MiBStatus": 413 if proxy else None}
