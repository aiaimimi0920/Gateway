#!/usr/bin/env python3
"""Measure eight concurrent Responses uploads sharing one paced local origin.

Each sample gets an isolated TLS Nginx, Gateway, PostgreSQL, Redis and TCP
relay. Even the unpaced control traverses the relay. The body seen by the
synthetic model is identical across modes. No host shaping or external calls.
"""
import argparse
import asyncio
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import statistics

from ingress_instance import binary
from responses_fixture import percentiles
from responses_transport import turns
from transport_fixture import body, dump
from transport_pressure import trial

MODES = ("stock", "metered", "zstd-upstream")
RATES = (0, 400, 100, 20)
HISTORY = 140


async def measure(args):
    for _, full, _, _ in turns(HISTORY, 4096):
        raw = dump(body(full))
    assert len(raw) == 614554
    results = {(rate, mode): [] for rate in RATES for mode in MODES}
    for repeat in range(3):
        # Rotate the three versions/configurations so that each occupies
        # every position once per speed, including the unpaced control.
        for rate in RATES[::(-1 if repeat % 2 else 1)]:
            for mode in MODES[repeat:] + MODES[:repeat]:
                row, times = await trial(args, mode, raw, upload_mbps=rate)
                assert len(times) == args.count and row["mode"] == mode
                assert row["clientRequestWireBytes"] == len(raw) * args.count
                assert 0 <= row["newConnections"] <= row["relayConnections"]
                results[rate, mode].append((row, times))
                print(repeat + 1, rate, mode, row["ttftMs"], row["requestsPerSecond"],
                      row["zstd"], flush=True)

    samples = []
    for (rate, mode), runs in results.items():
        rows = [r for r, _ in runs]
        assert len(rows) == 3
        samples.append(dict(
            uploadMbps=rate, mode=mode, historyTurns=HISTORY, jsonBytes=len(raw),
            medianRequestsPerSecond=statistics.median(r["requestsPerSecond"] for r in rows),
            pooledTtftMs=percentiles([v for _, values in runs for v in values]), runs=rows,
        ))
    return samples


def main():
    if not __debug__ or os.getuid() == 0:
        raise RuntimeError("requires normal Python as a non-root user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    parser.add_argument("--baseline", required=True, help="stock Gateway executable")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.gateway, current = binary(args.gateway)
    args.baseline, old = binary(args.baseline)
    if current == old:
        parser.error("comparison requires distinct baseline and candidate binaries")
    args.diagnose = False
    args.concurrency, args.warmup, args.count = 8, 64, 128
    result = dict(utc=datetime.now(timezone.utc).isoformat(), gatewaySha256=current,
                  baselineSha256=old, origin="loopback synthetic only", path="nginx",
                  storage="PostgreSQL + Redis", concurrency=args.concurrency,
                  upload="one shared TCP relay, decimal Mbps, 0 = unpaced, return unpaced",
                  warmupPerRun=args.warmup, requestsPerRun=args.count, repeats=3,
                  samples=asyncio.run(measure(args)))
    result["verifiedRequests"] = sum(row["requests"] for s in result["samples"] for row in s["runs"])
    result["untimedWarmupRequests"] = args.warmup * 3 * len(result["samples"])
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
