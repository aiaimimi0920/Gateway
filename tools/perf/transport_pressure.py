#!/usr/bin/env python3
"""Compare stock, metered and Zstd POSTs through TLS Nginx, Gateway, PG and Redis.

Linux, disposable local services only. Pass a separately compiled baseline
binary from the same toolchain. Each run has a new database. Optional warmup
is settled and accounted separately before taking the measurement baseline.
"""
import argparse
import asyncio
import contextlib
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import re
import secrets
import statistics
import tempfile
import time

import aiohttp
import zstandard as zstd

from ingress_instance import binary
from responses_fixture import percentiles
from responses_ingress import linux_process
from responses_transport import check_origin, edge_counts, headers, receive_sse, turns
from transport_fixture import (
    CREATE, REPORT, Origin, body, dump, endpoint, events, message, origin, sse,
)
from transport_storage import Redis, bootstrap, issue, postgres, reports, server


class ParallelOrigin(Origin):
    def __init__(self, raw):
        super().__init__()
        self.expected = raw
        self.sent = self.received = self.encoded = 0

    def capture(self, request, wire):
        # All comparisons and counters complete before the next await. Each
        # identical input has a distinct server-issued receipt and SSE result.
        self.index = self.calls
        reply = super().capture(request, wire)
        assert self.raw == self.expected
        check_origin(self)
        assert int(self.headers["Content-Length"]) == len(wire)
        self.encoded += int(self.headers.get("Content-Encoding") == "zstd")
        self.received += len(wire)
        self.sent += sum(len(sse(event)) for event in reply)
        return reply


async def failed_response(response):
    """Keep unknown failures fatal. Do not copy upstream headers, errors or bodies to logs."""
    family = {"application/json": "json", "text/html": "html",
              "text/event-stream": "sse"}.get(response.content_type, "other")
    category = "unclassified"
    if family == "json":
        try:
            data = await response.content.read(8192)
            error = json.loads(data)["error"]
            detail = error.get("message", "").lower()
            for keyword in ("deadlock", "serialize access", "serialize sticky", "constraint", "database",
                            "broken pipe", "upstream", "invalid header", "connect", "worker",
                            "dispatch state", "credential state", "balance", "quota", "redis", "cache",
                            "provider", "audit", "auth", "payment", "projection", "routing", "model",
                            "token", "session", "timeout"):
                if keyword in detail:
                    category = keyword
                    break
        except (ValueError, KeyError, TypeError, AttributeError):
            pass
    return response.status, family, category


def pg_failures(pg_log):
    normalized = b" ".join(pg_log.lower().split())
    categories = [key for key in ("deadlock detected", "duplicate key value", "foreign key constraint",
                  "could not serialize", "current transaction is aborted", "canceling statement",
                  "violates check constraint", "violates not-null", "lock timeout", "connection reset",
                  "could not obtain lock", "concurrently updated", "more than once", "permission denied")
                  if key.encode() in normalized]
    tables = [name for name in ("request_audits", "access_keys", "access_key_balances", "usage_aggregates",
              "provider_credentials", "provider_accounts", "provider_credential_model_states", "cash_requests",
              "provider_capability_catalog", "platform_access_catalog", "user_credentials", "request_logs")
              if ("gateway_"+name).encode() in normalized]
    return dict(categories=categories, tables=tables, pgErrors=pg_log.count(b"ERROR:"),
                pgDeadlocks=pg_log.count(b"deadlock detected"),
                parentLock=b"select status, expires_at from gateway_access_keys where id = $1 for update" in normalized,
                auditInsert=b"insert into gateway_request_audits" in normalized)


def failure_counts(db, root, log, mock, phase):
    stats = db.execute("""SELECT count(*), count(*) filter(where status='completed'),
        count(*) filter(where status='failed') FROM gateway_request_audits""").fetchone()
    pg_log = (root/"pg.log").read_bytes()
    # The fixture log contains only status, counts and durations. Distinguish
    # a local edge rejection from a forwarded error by bytes from Gateway.
    errors = [line.split() for line in log.read_text().splitlines() if line.startswith("5")]
    upstream = sum(1 for fields in errors if fields[4].isdigit() and int(fields[4]) > 0)
    print("Failure counters", dict(phase=phase, originCalls=mock.calls, originZstd=mock.encoded,
          audits=stats[0], completed=stats[1], failed=stats[2], **pg_failures(pg_log),
          proxy5xx=len(errors), forwarded5xx=upstream),
          flush=True)


async def load(client, url, tls, token, raw, both, concurrency, count, offset=0):
    latencies, seen = [], set()
    uploaded = downloaded = 0

    async def worker():
        nonlocal uploaded, downloaded
        h = headers(token)
        if both:
            h["Content-Encoding"] = "zstd"
        for _ in range(count // concurrency):
            start = time.perf_counter()
            wire = zstd.ZstdCompressor(level=1).compress(raw) if both else raw
            async with client.post(url, data=wire, headers=h, ssl=tls, allow_redirects=False) as response:
                if response.status != 200 or response.content_type != "text/event-stream":
                    raise AssertionError(("unexpected response", await failed_response(response), len(seen)))
                first, received, payloads = await receive_sse(response)
            assert first is not None
            latencies.append((first - start) * 1000)
            uploaded += len(wire)
            downloaded += len(received)
            index = int(payloads[-1]["response"]["id"].removeprefix("resp_test_"))
            assert payloads == events(index, [message(index)]) and index not in seen
            seen.add(index)

    start = time.perf_counter()
    async with asyncio.TaskGroup() as tasks:
        for _ in range(concurrency):
            tasks.create_task(worker())
    elapsed = time.perf_counter() - start
    assert seen == set(range(offset, offset+count))
    return latencies, elapsed, uploaded, downloaded


async def settled(db, mode, count):
    if mode != "stock":
        assert len(await reports(db, count)) == count
    for _ in range(200):
        stats = db.execute("""select count(*), count(distinct response_id),
            count(*) filter(where status='completed') from gateway_request_audits""").fetchone()
        if stats == (count, count, count):
            return
        await asyncio.sleep(.035)
    raise AssertionError(("inconsistent pressure settlement", stats, count))


def verify(gw, mock, up, down):
    summary = json.loads(gw.api("GET", REPORT + "?hours=1"))
    assert not summary["truncated"]
    decoded = len(mock.expected)*mock.calls
    expected = dict(clientRequestWireBytes=up, clientRequestDecodedBytes=decoded,
                    upstreamRequestWireBytes=mock.received, upstreamRequestDecodedBytes=decoded,
                    upstreamResponseWireBytes=mock.sent, clientResponseWireBytes=down,
                    requests=mock.calls, responses=mock.calls, attempts=mock.calls, zstd=mock.encoded,
                    failed=0, partial=0, cancelled=0, incomplete=0, unmeasured=0)
    for field, value in expected.items():
        actual = sum(row[field] for row in summary["rows"])
        assert value == actual, (field, value, actual)
    return sum(row["compressionUs"] for row in summary["rows"])


async def stage_metrics(gw, expected):
    # Read only fixed diagnostic counters. Never serialize the raw scrape.
    for _ in range(100):
        text = gw.api("GET", "/metrics").decode()
        samples = {(name, stat): int(value) for stat, name, value in re.findall(
            r'^gateway_perf_stage_us_(sum|count)\{stage="(\w+)"\} (\d+)$', text, re.M)}
        if samples.get(("async_finalize", "count")) == expected:
            return samples
        await asyncio.sleep(.035)
    raise AssertionError("diagnostic samples incomplete")


async def diagnostic(gw, db, calls, warm, stages, wal):
    current = await stage_metrics(gw, calls)
    avg = {}
    for (name, stat), total in current.items():
        if stat != "sum":
            continue
        count = current[name, "count"] - stages[name, "count"]
        if count == calls-warm:
            avg[name] = round((total-stages[name, "sum"])/count, 1)
    assert {"first_header", "async_finalize", "pipeline_to_send"} <= set(avg)
    delta, = db.execute("SELECT pg_wal_lsn_diff(pg_current_wal_insert_lsn(), %s::pg_lsn)", (wal,)).fetchone()
    size, = db.execute("SELECT avg(pg_column_size(route_trace)) FROM gateway_request_audits").fetchone()
    # Drain the disposable process first so PostgreSQL backends publish their
    # table counters. The row counts include warmup, no trigger is installed.
    gw.api("POST", "/v1/internal/gateway/runtime/drain", {"reason": "storage_test"})
    gw.draining = True
    assert gw.process.wait(25) == 0
    inserted, updated, hot = db.execute("""SELECT n_tup_ins,n_tup_upd,n_tup_hot_upd
        FROM pg_stat_user_tables WHERE relname='gateway_request_audits'""").fetchone()
    assert inserted == calls and updated >= inserted
    return dict(meanStageUs=avg, measuredClusterWalBytes=int(delta), averageRouteTraceBytes=round(float(size), 2),
                auditInserts=inserted, auditUpdates=updated, auditHotUpdates=hot)


async def trial(config, mode, raw, *, upload_mbps=None):
    count = config.count
    enabled = mode.startswith("zstd")
    args = argparse.Namespace(**vars(config))
    if mode == "stock":
        args.gateway = config.baseline
    async with contextlib.AsyncExitStack() as channels, origin(mock=ParallelOrigin(raw)) as mock, aiohttp.ClientSession(
            auto_decompress=False, trust_env=False, timeout=aiohttp.ClientTimeout(total=60)) as client:
        port = mock.port
        if upload_mbps is not None:
            from transport_uplink import Uplink
            relay = Uplink(mock.port, upload_mbps)
            port = await channels.enter_async_context(relay.listen())
        with tempfile.TemporaryDirectory(prefix="gw-transport-", dir="/tmp") as name, contextlib.ExitStack() as stack:
            root = Path(name)
            db, dsn = stack.enter_context(postgres(root))
            redis = Redis(root)
            stack.callback(redis.stop)
            redis.start()
            (root/"routes.yaml").write_bytes(bootstrap(port, enabled=enabled))
            gw = stack.enter_context(server(args, root, dsn, redis, secrets.token_hex(32), timing=args.diagnose))
            base, tls, log, pid = stack.enter_context(endpoint(args, gw, True))
            token, _ = issue(gw, db, "authorized", True)

            async def batch(phase, size, offset=0):
                try:
                    return await load(client, base+CREATE, tls, token, raw, mode == "zstd-both",
                                      args.concurrency, size, offset)
                except Exception:
                    failure_counts(db, root, log, mock, phase)
                    raise

            warm_up = warm_down = warm_cost = 0
            if args.warmup:
                _, _, warm_up, warm_down = await batch("warmup", args.warmup)
                assert mock.calls == args.warmup
                await settled(db, mode, args.warmup)
                warm_edge = await edge_counts(log, args.warmup)
                if mode != "stock":
                    warm_cost = verify(gw, mock, warm_up, warm_down)
            sent, received, encoded = mock.sent, mock.received, mock.encoded
            if upload_mbps is not None:
                # All warmup responses were consumed and settled. Exclude prior
                # bytes whether sockets are reused or opened again.
                prior = relay.sent, relay.received, relay.connections
            if args.diagnose:
                stages = await stage_metrics(gw, args.warmup)
                wal, = db.execute("SELECT pg_current_wal_insert_lsn()").fetchone()
            before, edge_start = linux_process(gw.process.pid), linux_process(pid)
            latency, elapsed, up, down = await batch("timed", count, args.warmup)
            assert mock.calls == count+args.warmup and not mock.availability_probes
            compressed = mock.encoded - encoded
            if enabled and len(raw) >= 16384:
                assert compressed > 0
            else:
                assert mock.encoded == 0
            # Include settlement CPU but keep post-stream polling out of TTFT and throughput.
            await settled(db, mode, mock.calls)
            after, edge_end = linux_process(gw.process.pid), linux_process(pid)
            edge = await edge_counts(log, mock.calls)
            if args.warmup:
                edge = {k: v-warm_edge[k] for k, v in edge.items()}
            totals = dict(clientRequestWireBytes=up, clientRequestDecodedBytes=len(raw)*count,
                          upstreamRequestWireBytes=mock.received-received, upstreamRequestDecodedBytes=len(raw)*count,
                          upstreamResponseWireBytes=mock.sent-sent, clientResponseWireBytes=down)
            compression = None
            if mode != "stock":
                compression = verify(gw, mock, up+warm_up, down+warm_down) - warm_cost
            details = {}
            if upload_mbps is not None:
                pushed, pulled = relay.sent - prior[0], relay.received - prior[1]
                assert pushed > totals["upstreamRequestWireBytes"]
                assert pulled > totals["upstreamResponseWireBytes"]
                assert relay.connections > 0
                if relay.rate:
                    assert elapsed + .001 >= pushed / relay.rate
                details.update(relayUploadBytes=pushed, relayReturnBytes=pulled,
                               relayConnections=relay.connections, newConnections=relay.connections-prior[2])
            if args.diagnose:
                details["diagnostic"] = await diagnostic(gw, db, mock.calls, args.warmup, stages, wal)
            # A failed background audit need not change the HTTP status.
            pg_log = (root/"pg.log").read_bytes()
            details["pgDeadlocks"] = pg_log.count(b"deadlock detected")
            details["pgErrors"] = pg_log.count(b"ERROR:")
            details["pgCredentialStateConflicts"] = pg_log.count(
                b'ERROR:  duplicate key value violates unique constraint '
                b'"gateway_provider_credential_m_provider_account_id_provider__key"')
            # Keep completed stock samples with this exact known background
            # error visible, so their removal cannot bias a comparison. The
            # candidate, all client failures and any other PG error fail hard.
            if mode == "stock" and details["pgCredentialStateConflicts"]:
                print("Stock credential state conflicts", details["pgCredentialStateConflicts"], flush=True)
            allowed = details["pgCredentialStateConflicts"] if mode == "stock" else 0
            assert details["pgDeadlocks"] == 0 and details["pgErrors"] == allowed, pg_failures(pg_log)
    return dict(**totals, mode=mode, requests=count, errorPct=0, zstd=compressed, compressionUs=compression,
                gatewayCpuMs=after["cpu_ms"] - before["cpu_ms"], gatewayPeakRssKiB=after["VmHWM"],
                nginxCpuMs=edge_end["cpu_ms"] - edge_start["cpu_ms"], nginxPeakRssKiB=edge_end["VmHWM"],
                ttftMs=percentiles(latency), durationMs=round(elapsed*1000), edge=edge,
                requestsPerSecond=round(count/elapsed, 3), **details), latency


async def run(args):
    modes = ("stock", "metered") if args.diagnose else ("stock", "metered", "zstd-upstream", "zstd-both")
    if args.candidate_only:
        modes = modes[1:]
    tests = []
    for history in args.history:
        for _, full, _, _ in turns(history, 4096):
            raw = dump(body(full))
        runs = {mode: [] for mode in modes}
        for i in range(args.repeats):
            for mode in modes[::(-1 if i % 2 else 1)]:
                try:
                    row, times = await trial(args, mode, raw)
                except Exception:
                    print("Stopped trial", i+1, history, mode, flush=True)
                    raise
                runs[mode].append((row, times))
                print(i+1, history, mode, row["ttftMs"], row["requestsPerSecond"], row["zstd"], flush=True)
        for mode, entries in runs.items():
            rows = [r for r, _ in entries]
            tests.append(dict(mode=mode, historyTurns=history, jsonBytes=len(raw),
                              medianRequestsPerSecond=statistics.median(r["requestsPerSecond"] for r in rows),
                              pooledTtftMs=percentiles([v for _, values in entries for v in values]), runs=rows))
    return tests


def main():
    if not __debug__ or os.getuid() == 0:
        raise RuntimeError("requires normal Python as a non-root user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    comparison = parser.add_mutually_exclusive_group(required=True)
    comparison.add_argument("--baseline")
    comparison.add_argument("--candidate-only", action="store_true", help="stress the candidate without a stock run")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--history", nargs="+", type=int, default=[1, 140])
    parser.add_argument("--count", type=int, default=96)
    parser.add_argument("--warmup", type=int, default=0,
                        help="additional requests per run before timing, 0 to 64 (RSS peak includes warmup)")
    parser.add_argument("--diagnose", action="store_true",
                        help="compare stock and metered with existing stage timers and PostgreSQL write counters")
    parser.add_argument("--concurrency", type=int, default=8)
    parser.add_argument("--repeats", type=int, choices=range(1, 33), default=3,
                        help="independent stacks per mode and history length, up to 32 for startup probes")
    args = parser.parse_args()
    if not 1 <= args.concurrency <= 32 or not 1 <= args.count <= 256 or args.count % args.concurrency:
        parser.error("choose 1–256 requests evenly divided between 1–32 workers")
    if not 0 <= args.warmup <= 64 or args.warmup % args.concurrency:
        parser.error("choose 0–64 warmup requests evenly divided between workers")
    if min(args.history) < 1 or max(args.history) > 160 or len(set(args.history)) != len(args.history):
        parser.error("choose distinct history lengths from 1 to 160 turns")
    args.gateway, current = binary(args.gateway)
    if args.baseline:
        args.baseline, old = binary(args.baseline)
        if current == old:
            parser.error("comparison requires distinct baseline and candidate binaries")
    results = dict(utc=datetime.now(timezone.utc).isoformat(), gatewaySha256=current,
                   origin="loopback synthetic only", path="nginx", storage="PostgreSQL + Redis",
                   concurrency=args.concurrency, requestsPerRun=args.count, repeats=args.repeats,
                   samples=asyncio.run(run(args)))
    if args.baseline:
        results["baselineSha256"] = old
    results["verifiedRequests"] = sum(row["requests"] for s in results["samples"] for row in s["runs"])
    if args.warmup:
        results["warmupPerRun"] = args.warmup
        results["untimedWarmupRequests"] = args.warmup * args.repeats * len(results["samples"])
    args.output.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
