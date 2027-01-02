#!/usr/bin/env python3
"""Replay 50 turns with a paced loopback upload. No system network changes.

The TCP relay is present even in the uncapped control. It forwards in order
and never interprets or stores headers or transcripts. The return direction
is unpaced. This is a controlled sensitivity test, not a public network model.
"""
import argparse
import asyncio
import contextlib
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import statistics

from ingress_http import HOST
from ingress_instance import binary
from responses_transport import MODES, benchmark, combine
from transport_fixture import origin
from transport_frames import counted_origin


class Uplink:
    def __init__(self, port, megabits):
        self.target = port
        self.rate = megabits * 1_000_000 / 8
        self.ready = 0.0
        self.sent = self.received = 0
        self.connections = 0
        self.tasks = set()
        self.failures = []

    def accept(self, reader, writer):
        self.connections += 1
        task = asyncio.create_task(self.relay(reader, writer))
        self.tasks.add(task)
        task.add_done_callback(self.tasks.discard)

    async def pump(self, reader, writer, upload):
        loop = asyncio.get_running_loop()
        while chunk := await reader.read(65536):
            if upload and self.rate:
                # All connections share one non-bursting byte clock. Do not
                # accumulate credit during model think time or between turns.
                now = loop.time()
                self.ready = max(self.ready, now) + len(chunk)/self.rate
                await asyncio.sleep(self.ready-now)
            writer.write(chunk)
            await writer.drain()
            if upload:
                self.sent += len(chunk)
            else:
                self.received += len(chunk)

    async def relay(self, reader, writer):
        tasks, peers = [], [writer]
        try:
            src, dst = await asyncio.open_connection(HOST, self.target)
            peers.append(dst)
            tasks = [asyncio.create_task(self.pump(reader, dst, True)),
                     asyncio.create_task(self.pump(src, writer, False))]
            await asyncio.wait(tasks, return_when=asyncio.FIRST_COMPLETED)
        except Exception as exc:
            self.failures.append(type(exc).__name__)
        finally:
            for task in tasks:
                task.cancel()
            for result in await asyncio.gather(*tasks, return_exceptions=True):
                if isinstance(result, BaseException) and not isinstance(result, (asyncio.CancelledError, ConnectionError)):
                    self.failures.append(type(result).__name__)
            for peer in peers:
                peer.close()

    @contextlib.asynccontextmanager
    async def listen(self):
        server = await asyncio.start_server(self.accept, HOST, 0)
        try:
            yield server.sockets[0].getsockname()[1]
        finally:
            server.close()
            await server.wait_closed()
            for task in self.tasks:
                task.cancel()
            await asyncio.gather(*self.tasks, return_exceptions=True)
        assert self.connections > 0 and not self.failures, self.failures


async def trial(args, mock, mbps, mode):
    limiter = Uplink(mock.port, mbps)
    async with limiter.listen() as paced:
        async with counted_origin(paced, mode.endswith("-deflate")) as (port, frames):
            result, ttft = await benchmark(args, mock, mode, 50, True, port, frames)
    # The relay sees plaintext transport framing and handshakes as well as
    # the independently counted application entities.
    assert limiter.sent > result["upstreamRequestWireBytes"]
    assert limiter.received > result["upstreamResponseWireBytes"]
    if mbps:
        assert result["durationMs"]+1 >= 1000*result["upstreamRequestWireBytes"]/limiter.rate
    result.update(relayUploadBytes=limiter.sent, relayReturnBytes=limiter.received,
                  relayConnections=limiter.connections)
    return result, ttft


async def measure(args):
    samples = []
    async with origin() as mock:
        groups = {(rate, mode): [] for rate in (0, 100, 20) for mode in MODES}
        for i in range(args.repeats):
            for rate, mode in list(groups)[::(-1 if i % 2 else 1)]:
                report, latency = await trial(args, mock, rate, mode)
                groups[rate, mode].append((report, latency))
                print(i+1, rate, mode, report["ttftMs"], flush=True)
        for (rate, mode), runs in groups.items():
            row = combine(runs)
            row["uploadMbps"] = rate
            for key in ("relayUploadBytes", "relayReturnBytes", "relayConnections"):
                row[key] = statistics.median(r[key] for r, _ in runs)
            samples.append(row)
        assert mock.calls == 50 * len(groups) * args.repeats
    return samples, mock.calls


def main():
    if not __debug__ or os.getuid() == 0:
        raise RuntimeError("requires normal Python as a non-root user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--repeats", type=int, choices=(1, 3, 5), default=3)
    args = parser.parse_args()
    args.gateway, digest = binary(args.gateway)
    args.size = 4096
    samples, calls = asyncio.run(measure(args))
    payload = dict(gatewaySha256=digest, utc=datetime.now(timezone.utc).isoformat(),
                   origin="loopback synthetic only", repeats=args.repeats, turnInputBytes=args.size,
                   path="nginx", upload="TCP relay, decimal Mbps, 0 = unpaced, return unpaced",
                   statistics="session bytes, median duration/CPU/edge/relay, max RSS, pooled TTFT",
                   verifiedRequests=calls, samples=samples)
    args.output.write_text(json.dumps(payload, indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
