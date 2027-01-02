#!/usr/bin/env python3
"""Verify Responses transport over direct HTTP and the repository's TLS edge.

Run on Linux with a Gateway debug build. No external URL, deployed state or live
credential is accepted. A failed equality, billing or byte assertion stops the run.
"""
import argparse
import asyncio
import contextlib
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import platform
import statistics
import subprocess
import time

import aiohttp
import zstandard as zstd

from ingress_instance import binary
from responses_ingress import linux_process
from responses_fixture import percentiles
from transport_frames import counted_origin
from transport_fixture import (
    CREATE, MODEL, REPORT, body, dump, endpoint, events, gateway, message, origin,
)

MODES = ("http", "http-zstd-upstream", "http-zstd-both", "ws-full", "ws-auto", "ws-delta",
         "ws-full-deflate", "ws-auto-deflate", "ws-delta-deflate")
FIELDS = ("clientRequestWireBytes", "clientRequestDecodedBytes", "upstreamRequestWireBytes",
          "upstreamRequestDecodedBytes", "upstreamResponseWireBytes", "clientResponseWireBytes")


def turns(n, size):
    history = []
    for i in range(n):
        source = "".join(
            f"def edit_{j}(state): return state.apply('{hashlib.sha256(f'{i}-{j}'.encode()).hexdigest()[:32]}')\n"
            for j in range(size // 60 + 1))[:size]
        if i and i % 5 == 0:
            addition = [{"type": "function_call_output", "call_id": f"tool_{i-1}", "output": source}]
        else:
            addition = [{"role": "user", "content": [{"type": "input_text", "text": "编辑\n" + source}]}]
        output = [message(i)]
        if i % 5 == 4:
            output.append({"type": "function_call", "call_id": f"tool_{i}", "id": f"fc_{i}",
                           "name": "read_file", "arguments": '{"path":"fixture.py"}', "status": "completed"})
        history.extend(addition)
        yield i, history, addition, output
        history.extend(output)


def headers(key):
    return {"Authorization": "Bearer " + key, "Content-Type": "application/json",
            "session_id": "test-affinity", "thread-id": "test-thread",
            "X-Codex-Turn-State": "test-turn", "Cookie": "blocked=1"}


def check_origin(mock):
    h = mock.headers
    assert h.get("Authorization") == "Bearer selected-fixture"
    assert "Cookie" not in h and "x-management-token" not in h
    assert h.get("session-id") == "test-affinity" and "session_id" not in h
    assert h.get("thread-id") == "test-thread" and h.get("X-Codex-Turn-State") == "test-turn"


async def receive_ws(ws):
    chunks = []
    payloads = []
    first = None
    for _ in range(10):
        response = await ws.receive(timeout=20)
        assert response.type == aiohttp.WSMsgType.TEXT, response.type
        payload = json.loads(response.data)
        payloads.append(payload)
        chunks.append(response.data.encode())
        if first is None and payload["type"] == "response.output_text.delta":
            first = time.perf_counter()
        if payload["type"] in ("response.completed", "error", "response.failed",
                               "response.cancelled", "response.incomplete"):
            return first, b"".join(chunks), payloads
    raise AssertionError("no WS terminal")


async def receive_sse(response):
    assert response.status == 200 and response.content_type == "text/event-stream", response.status
    assert "Content-Encoding" not in response.headers and "Set-Cookie" not in response.headers
    chunks = []
    payloads = []
    first = None
    async for line in response.content:
        chunks.append(line)
        if line.startswith(b"data:") and line.strip() != b"data: [DONE]":
            payload = json.loads(line[5:])
            if first is None and payload["type"] == "response.output_text.delta":
                first = time.perf_counter()
            payloads.append(payload)
    return first, b"".join(chunks), payloads


async def exchange(client, target, tls, key, ws, doc, mode):
    raw = dump(doc)
    start = time.perf_counter()
    wire = raw
    if ws:
        await ws.send_str(raw.decode())
        first, data, payloads = await receive_ws(ws)
    else:
        h = headers(key)
        if mode == "http-zstd-both":
            wire = zstd.ZstdCompressor(level=1).compress(raw)
            h["Content-Encoding"] = "zstd"
        async with client.post(target, data=wire, headers=h, ssl=tls, allow_redirects=False) as r:
            first, data, payloads = await receive_sse(r)
    assert first, payloads[-1].get("error", {}).get("code") if payloads else "no events"
    return (first - start)*1000, raw, wire, data, payloads


async def audit(gw, count):
    deadline = time.monotonic() + 10
    while True:
        with contextlib.closing(gw.db()) as db:
            entries = list(db.execute("SELECT status, json_extract(payload,'$.routeTrace.networkTraffic') "
                                      "FROM request_audits ORDER BY rowid"))
        if len(entries) >= count and all(s != "running" and row for s, row in entries):
            return [(s, json.loads(row)) for s, row in entries]
        if time.monotonic() >= deadline:
            raise AssertionError(("missing accounting", count, len(entries),
                                  sum(1 for s, row in entries if s == "running" or not row)))
        await asyncio.sleep(.025)


async def edge_counts(log, expected):
    if not log:
        return None
    for _ in range(100):
        rows = log.read_text("utf-8").splitlines()
        if len(rows) >= expected:
            break
        await asyncio.sleep(.01)
    assert len(rows) == expected
    values = [list(map(int, row.split()[:5])) for row in rows]
    assert all(v[0] in (101, 200) for v in values)
    # request_length covers the HTTP upgrade only on WS. The local upstream
    # socket's sent counter includes subsequent tunneled WS frames.
    return dict(zip(("handshakesOrPosts", "httpRequestBytes", "bytesSent", "localUpstreamSent",
                     "localUpstreamReceived"), [expected, *(sum(v[i] for v in values) for i in range(1, 5))]))


def compare_audits(rows, expected, report):
    assert len(rows) == len(expected) and not report["truncated"]
    compression = []
    for (status, r), want in zip(rows, expected, strict=True):
        assert status == "completed" and r["termination"] == "completed", (status, r["termination"])
        assert not r["incomplete"] and r["upstreamAttempts"] == 1
        assert len(r["attempts"]) == 1
        hop = r["attempts"][0]
        assert (hop["provider"], hop["model"]) == ("fixture", MODEL)
        assert r["incremental"] == want["incremental"] and hop["requestEncoding"] == want["encoding"]
        assert r["automatic"] == hop["automatic"] == want["automatic"]
        assert all(r[k] == want[k] for k in FIELDS), (r, want)
        compression.append(hop["compressionUs"])
    result = {k: sum(row[k] for row in report["rows"]) for k in
              (*FIELDS, "requests", "attempts", "incremental", "automatic", "zstd", "compressionUs",
               "responses", "failed", "partial", "cancelled", "incomplete", "unmeasured")}
    assert result["requests"] == result["responses"] == result["attempts"] == len(rows)
    assert result["incremental"] == sum(want["incremental"] for want in expected)
    assert result["automatic"] == sum(want["automatic"] for want in expected)
    assert result["zstd"] == sum(want["encoding"] == "zstd" for want in expected)
    assert result["compressionUs"] == sum(compression)
    for field in FIELDS:
        assert result[field] == sum(want[field] for want in expected), field
    assert sum(result[k] for k in ("failed", "partial", "cancelled", "incomplete", "unmeasured")) == 0
    return result


async def benchmark(args, mock, mode, turns_count, proxy, port, frames):
    mock.reset()
    mock.deflate = frames is not None
    selection = mode.removesuffix("-deflate")
    expected, latency = [], []
    enabled = selection not in ("http", "ws-full")
    is_ws = mode.startswith("ws")
    delta = selection in ("ws-auto", "ws-delta")
    calls = mock.calls
    with gateway(args, port, enabled=enabled) as gw:
        key = gw.key(True, MODEL)
        with endpoint(args, gw, proxy) as (base, tls, log, pid):
            start_usage = linux_process(gw.pid)
            start_edge = linux_process(pid) if pid else None
            start_time = time.perf_counter()
            async with aiohttp.ClientSession(auto_decompress=False, trust_env=False,
                    timeout=aiohttp.ClientTimeout(total=45)) as client, contextlib.AsyncExitStack() as stack:
                target = base + CREATE
                ws, connect_ms = None, None
                if is_ws:
                    connecting = time.perf_counter()
                    ws = await stack.enter_async_context(client.ws_connect(target, headers=headers(key), ssl=tls))
                    connect_ms = round((time.perf_counter() - connecting)*1e3, 3)
                for i, history, addition, output in turns(turns_count, args.size):
                    mock.index, mock.output = i, output
                    doc = body(history, ws=is_ws)
                    if selection == "ws-delta" and i:
                        doc.update(input=addition, previous_response_id=f"resp_test_{i-1}")
                    ttft, raw, wire, data, payloads = await exchange(client, target, tls, key, ws, doc, mode)
                    latency.append(ttft)
                    assert payloads == events(i, output), (mode, i)
                    check_origin(mock)
                    incremental = bool(delta and i)
                    planned = dict(doc)
                    if incremental:
                        planned.update(input=addition, previous_response_id=f"resp_test_{i-1}")
                    assert mock.document == planned, (mode, i, "upstream payload changed")
                    if not incremental or selection == "ws-delta":
                        assert mock.raw == raw, (mode, i, "wire fidelity")
                    encoding = mock.headers.get("Content-Encoding", "identity")
                    if not is_ws:
                        assert int(mock.headers["Content-Length"]) == len(mock.wire)
                        assert (encoding == "zstd") == (enabled and len(mock.raw) >= 16384)
                    sent, received = len(mock.wire), len(mock.download)
                    if frames is not None:
                        assert mock.negotiated
                        sent, received = frames.incoming.take(1), frames.outgoing.take(len(payloads))
                        encoding = "permessage-deflate"
                    expected.append(dict(zip(FIELDS, (len(wire), len(raw), sent, len(mock.raw), received, len(data))),
                                         incremental=incremental, automatic=incremental and selection == "ws-auto",
                                         encoding=encoding))
            elapsed = time.perf_counter() - start_time
            assert mock.calls - calls == turns_count, "retry or missing send"
            assert not mock.availability_probes, "background probe overlapped timed portion"
            rows = await audit(gw, turns_count)
            end_usage = linux_process(gw.pid)
            edge_usage = linux_process(pid) if pid else None
            edge_metrics = await edge_counts(log, 1 if is_ws else turns_count)
            report = json.loads(gw.api("GET", REPORT + "?hours=1"))
            totals = compare_audits(rows, expected, report)
        gw.drain()
        balance = gw.reconcile(turns_count, True, False)
        assert balance["pending"] == 0 and balance["remainingMessages"] == 100000 - turns_count
    return dict(path="nginx" if proxy else "direct", mode=mode, turns=turns_count, **totals,
                clientSavingsPct=round((1-totals["clientRequestWireBytes"]/totals["clientRequestDecodedBytes"])*100, 3),
                upstreamCompressionPct=round((1-totals["upstreamRequestWireBytes"]/totals["upstreamRequestDecodedBytes"])*100, 3),
                incrementalPct=round(100*totals["incremental"]/turns_count, 3), errorPct=0,
                durationMs=round(elapsed*1000), ttftMs=percentiles(latency), wsConnectMs=connect_ms,
                gatewayCpuMs=end_usage["cpu_ms"] - start_usage["cpu_ms"],
                gatewayPeakRssKiB=end_usage["VmHWM"], edge=edge_metrics,
                nginxCpuMs=edge_usage["cpu_ms"]-start_edge["cpu_ms"] if pid else None,
                nginxPeakRssKiB=edge_usage["VmHWM"] if pid else None,
                settledMessages=100000-balance["remainingMessages"]), latency


def combine(trials):
    """Keep traffic per session. Pool turn latencies. Report median cost and max RSS."""
    results = [r for r, _ in trials]
    sample = results[0].copy()
    for row in results:
        for field in (*FIELDS, "path", "mode", "turns", "incremental", "automatic", "zstd", "attempts",
                      "requests", "settledMessages", "failed", "incomplete", "partial", "cancelled"):
            assert row[field] == sample[field], (field, row[field], sample[field])
    sample["ttftMs"] = percentiles([n for _, latencies in trials for n in latencies])
    for field in ("gatewayCpuMs", "nginxCpuMs", "durationMs", "compressionUs", "wsConnectMs"):
        if sample[field] is not None:
            sample[field] = statistics.median(r[field] for r in results)
    for field in ("gatewayPeakRssKiB", "nginxPeakRssKiB"):
        if sample[field] is not None:
            sample[field] = max(r[field] for r in results)
    if sample["edge"]:
        sample["edge"] = {k: statistics.median(r["edge"][k] for r in results) for k in sample["edge"]}
    sample["turnsPerSecond"] = round(1000 * sample["turns"] / max(1, sample["durationMs"]), 3)
    sample["perRunP95Ms"] = [r["ttftMs"]["p95"] for r in results]
    return sample


async def measurements(args, mock):
    samples = []
    for count in args.turns:
        for proxy in (False, True):
            runs = {mode: [] for mode in args.modes}
            for n in range(args.repeats):
                for mode in args.modes[::(-1 if n % 2 else 1)]:
                    async with counted_origin(mock.port, mode.endswith("-deflate")) as (port, frames):
                        result = await benchmark(args, mock, mode, count, proxy, port, frames)
                    runs[mode].append(result)
                    sample = result[0]
                    print(n+1, sample["path"], mode, count, sample["upstreamRequestWireBytes"],
                          "bytes", sample["ttftMs"], flush=True)
            samples.extend(combine(entries) for entries in runs.values())
    return samples


async def main():
    if not __debug__:
        raise RuntimeError("run without -O")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--turns", type=int, nargs="+", default=[10, 50, 100])
    parser.add_argument("--repeats", type=int, choices=range(1, 6), default=1)
    parser.add_argument("--size", type=int, default=4096)
    parser.add_argument("--modes", nargs="+", choices=MODES, default=MODES)
    parser.add_argument("--checks", action="store_true", help="Run protocol, negative and rate checks instead")
    parser.add_argument("--large", action="store_true", help="Exercise actual large-body boundaries during checks")
    parser.add_argument("--long", action="store_true", help="Wait for actual 120s WS heartbeats during checks")
    parser.add_argument("--soak", action="store_true",
                        help="Also test active WS/SSE past 360s and next-turn idle expiry during checks")
    args = parser.parse_args()
    if (args.large or args.long or args.soak) and not args.checks:
        parser.error("--large, --long and --soak require --checks")
    if len(set(args.modes)) != len(args.modes) or len(set(args.turns)) != len(args.turns):
        parser.error("choose distinct scenarios and turn counts")
    if min(args.turns) < 1 or max(args.turns) > 200 or not 1 <= args.size <= 64 * 1024:
        parser.error("choose 1–200 turns with 1–65536 bytes of new code per turn")
    args.gateway, digest = binary(args.gateway)
    result = {"gatewaySha256": digest, "utc": datetime.now(timezone.utc).isoformat(),
              "origin": "loopback synthetic only", "system": platform.system(), "python": platform.python_version(),
              "nginx": subprocess.check_output([args.nginx, "-v"], stderr=subprocess.STDOUT, text=True).strip(),
              "aiohttp": aiohttp.__version__, "zstandard": zstd.__version__}
    if args.checks:
        from transport_contract import check_all
        result["checks"] = await check_all(args)
    else:
        async with origin() as mock:
            result.update(turnInputBytes=args.size, repeats=args.repeats,
                          statistics="session bytes, median duration/CPU/edge, max RSS, pooled TTFT",
                          samples=await measurements(args, mock))
            result["verifiedRequests"] = sum(s["requests"] for s in result["samples"])*args.repeats
            assert result["verifiedRequests"] == mock.calls
    if args.output:
        args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    else:
        print(json.dumps(result, indent=2))


if __name__ == "__main__":
    asyncio.run(main())
