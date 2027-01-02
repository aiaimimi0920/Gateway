#!/usr/bin/env python3
"""Check model-visible history across simultaneous users using server-mode Gateway.

Every answer depends on the reconstructed input. A socket may use only its own
last server-issued ID. The two clients deliberately share every session header.
All language, code, tool data and opaque items are synthetic, local and ephemeral.
"""
import argparse
import asyncio
import contextlib
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import secrets
import time

import aiohttp

from ingress_instance import binary
from responses_fixture import percentiles
from responses_ingress import linux_process
from responses_transport import FIELDS, check_origin, compare_audits, edge_counts, exchange, headers, turns
from transport_fixture import CREATE, REPORT, Origin, body, dump, endpoint, message, origin, result, sse
from transport_legacy import cluster
from transport_storage import bootstrap, issue, reports, server

USERS = ("first", "second")
TURN_COUNT = 100
RESET = (0, 35, 60, 76)
MODES = ("http", "http-zstd-upstream", "ws-full", "ws-auto", "ws-delta")


def fingerprint(items):
    # Object key order can change when a full request becomes a new delta.
    # Array order, duplicate items and whitespace inside strings must not.
    canonical = json.dumps(items, sort_keys=True, ensure_ascii=False, separators=(",", ":"))
    return hashlib.sha256(canonical.encode()).hexdigest()


def instructions(user, i):
    return f"{user} — preserve all tool results, revision {int(i >= 76)}"


def output(i, digest):
    answer = message(i)
    text = "逐行核对，保留原始空白。\n" + "\n".join(f"assert context[{j}] == '{digest}'" for j in range(7))
    answer["content"][0]["text"] = text
    items = [{"type": "reasoning", "id": f"rs_{i}", "summary": [], "encrypted_content": digest * 3}, answer]
    if i % 5 == 4:
        items.append({"type": "function_call", "call_id": f"tool_{i}", "id": f"fc_{i}",
                      "name": "read_file", "arguments": '{"path":"fixture.py"}', "status": "completed"})
    return items


def reply(identifier, i, items):
    text = items[1]["content"][0]["text"]
    return [{"type": "response.created", "response": {"id": identifier, "status": "in_progress"}},
            *[{"type": "response.output_text.delta", "delta": text[j:j+160]} for j in range(0, len(text), 160)],
            {"type": "response.completed", "response": {**result(i, items), "id": identifier}}]


def reference(user):
    history = []
    for i, _, addition, _ in turns(TURN_COUNT, 4096):
        if not i:
            addition[0]["content"][0]["text"] += f"\nproject={user}"
        if i and i % 7 == 0 and i % 5:
            addition = [{"role": "user", "content": "重复同一行，不要合并。\n"}] * 2
        if i == 35:
            # Edit one old item while retaining the rest. A suffix-only
            # comparison or a match on the number of items loses this edit.
            history[0]["content"][0]["text"] += "\nkeep_empty_lines=True"
        history.extend(addition)
        digest = fingerprint(history)
        answer = output(i, digest)
        yield i, history, addition, digest, answer
        history.extend(answer)


class StatefulOrigin(Origin):
    def __init__(self, mode):
        super().__init__()
        self.mode = mode
        self.sockets, self.proof, self.hops = {}, {}, {}
        self.receipts = {}
        self.expected = {user: [row[3] for row in reference(user)] for user in USERS}
        self.next = dict.fromkeys(USERS, 0)
        self.wants_delta = mode in ("ws-auto", "ws-delta")
        self.ws = mode.startswith("ws")

    def capture(self, request, wire):
        super().capture(request, wire)
        check_origin(self)
        doc = self.document
        user = doc["instructions"].split()[0]
        i = self.next[user]
        self.next[user] += 1
        key = request.transport
        assert (request.method == "GET") == self.ws
        expected = body(doc["input"], ws=self.ws, instructions=instructions(user, i))
        if self.ws and i:
            assert self.sockets[key][0] == user
        delta = self.wants_delta and i not in RESET
        if delta:
            _, last, prior = self.sockets[key]
            expected["previous_response_id"] = last
            visible = prior + doc["input"]
        else:
            if i == 60:
                expected["previous_response_id"] = None
            visible = doc["input"]
        assert doc == expected
        digest = fingerprint(visible)
        assert digest == self.expected[user][i], ("incorrect context", self.mode, i)
        answer = output(i, digest)
        identifier = "resp_" + secrets.token_urlsafe(18)
        assert identifier not in self.hops
        if self.ws:
            self.sockets[key] = (user, identifier, visible + answer)
        response = reply(identifier, i, answer)
        encoding = self.headers.get("Content-Encoding", "identity")
        assert (encoding == "zstd") == (self.mode == "http-zstd-upstream" and len(self.raw) >= 16384)
        size = sum(len(dump(e) if self.ws else sse(e)) for e in response)
        self.proof[user, i] = digest
        self.hops[identifier] = (user, dict(upstreamRequestWireBytes=len(wire),
            upstreamRequestDecodedBytes=len(self.raw), upstreamResponseWireBytes=size, encoding=encoding,
            incremental=delta, automatic=delta and self.mode == "ws-auto"))
        return response


async def session(client, base, tls, token, mock, barrier, user):
    times, previous = [], None
    target = base + CREATE
    async with contextlib.AsyncExitStack() as stack:
        ws = None
        if mock.ws:
            ws = await stack.enter_async_context(client.ws_connect(target, headers=headers(token), ssl=tls))
        for i, history, addition, digest, answer in reference(user):
            await asyncio.wait_for(barrier.wait(), 30)
            doc = body(history, ws=mock.ws, instructions=instructions(user, i))
            if mock.mode == "ws-delta" and i not in RESET:
                doc.update(input=addition, previous_response_id=previous)
            if i == 60:
                doc["previous_response_id"] = None
            ttft, raw, wire, data, payloads = await exchange(client, target, tls, token, ws, doc, mock.mode)
            times.append(ttft)
            previous = payloads[-1]["response"]["id"]
            assert payloads == reply(previous, i, answer) and mock.proof[user, i] == digest
            author, counts = mock.hops[previous]
            assert author == user and "clientRequestWireBytes" not in counts
            mock.receipts[user, i] = previous, doc.get("previous_response_id")
            counts.update(clientRequestWireBytes=len(wire), clientRequestDecodedBytes=len(raw),
                          clientResponseWireBytes=len(data))
    return times


async def reconcile(gw, db, mock):
    count = TURN_COUNT * len(USERS)
    assert mock.calls == len(mock.hops) == len(mock.proof) == count
    assert mock.connections == len(mock.sockets) == (len(USERS) if mock.ws else 0)
    await reports(db, count)
    # Streaming audits keep their own gateway ID. Each user has a serial
    # delivery sequence. Match that order, the authenticated owner, explicit
    # parent if any, and all six lengths against the independent endpoints.
    audits = db.execute("""SELECT a.status, a.response_id, k.owner_id, a.route_trace->'networkTraffic',
        a.previous_response_id, row_number() over (partition by k.owner_id order by a.created_at)
        FROM gateway_request_audits a JOIN gateway_access_keys k ON a.access_key_id=k.id""").fetchall()
    assert len(audits) == len({row[1] for row in audits}) == count
    measured, expected = [], []
    for status, response_id, owner, report, parent, seq in audits:
        receipt, explicit = mock.receipts[owner, seq-1]
        assert response_id.startswith("gw-audit-") and parent == explicit
        user, counters = mock.hops[receipt]
        assert owner == user, "audit owner mismatch"
        measured.append((status, report))
        expected.append(counters)
    summary = json.loads(gw.api("GET", REPORT + "?hours=1"))
    return compare_audits(measured, expected, summary)


async def exercise(args, mode, proxy):
    async with origin(mock=StatefulOrigin(mode)) as mock, aiohttp.ClientSession(
            auto_decompress=False, trust_env=False, timeout=aiohttp.ClientTimeout(total=40)) as client:
        with cluster(legacy=False) as (root, db, dsn, redis):
            enabled = mode not in ("http", "ws-full")
            (root/"routes.yaml").write_bytes(bootstrap(mock.port, enabled=enabled))
            with server(args, root, dsn, redis, secrets.token_hex(32)) as gw, endpoint(
                    args, gw, proxy) as (base, tls, log, pid):
                tokens = {user: issue(gw, db, user, True)[0] for user in USERS}
                assert len(set(tokens.values())) == len(USERS)
                barrier = asyncio.Barrier(len(USERS))
                before = linux_process(gw.process.pid)
                start = time.perf_counter()
                async with asyncio.TaskGroup() as group:
                    tasks = [group.create_task(session(client, base, tls, tokens[user], mock, barrier, user))
                             for user in USERS]
                elapsed = time.perf_counter() - start
                totals = await reconcile(gw, db, mock)
                after = linux_process(gw.process.pid)
                edge = await edge_counts(log, len(USERS) if mock.ws else mock.calls)
                ttft = percentiles([value for task in tasks for value in task.result()])
                proof = fingerprint([mock.proof[k] for k in sorted(mock.proof)])
                assert not mock.availability_probes
    return dict(mode=mode, path="nginx" if proxy else "direct", ttftMs=ttft, **totals, errorPct=0,
                gatewayPeakRssKiB=after["VmHWM"], gatewayCpuMs=after["cpu_ms"] - before["cpu_ms"],
                verifiedContexts=mock.calls, verifiedAuditOwners=mock.calls, contextChainSha256=proof,
                gatewayEgressBytes=totals["upstreamRequestWireBytes"] + totals["clientResponseWireBytes"],
                elapsedMs=round(elapsed*1000), edge=edge)


async def run(args):
    samples = []
    for mode in MODES:
        for proxy in (False, True):
            sample = await exercise(args, mode, proxy)
            if proxy:
                for field in (*FIELDS, "incremental", "automatic", "zstd"):
                    assert samples[-1][field] == sample[field], (field, mode)
            samples.append(sample)
            print(mode, sample["path"], sample["verifiedContexts"], sample["incremental"],
                  sample["gatewayEgressBytes"], flush=True)
    assert len({r["contextChainSha256"] for r in samples}) == 1
    return samples


def main():
    if not __debug__ or os.getuid() == 0:
        raise RuntimeError("requires normal Python as a non-root user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.gateway, current = binary(args.gateway)
    result = dict(utc=datetime.now(timezone.utc).isoformat(), gatewaySha256=current,
                  origin="loopback synthetic only", storage="PostgreSQL + Redis", users=len(USERS),
                  turnsPerUser=TURN_COUNT, fullTurnsOneBased=[i+1 for i in RESET],
                  sameSessionHeaders=True, opaqueResponseIds=True, multiDeltaReplies=True,
                  samples=asyncio.run(run(args)))
    result["verifiedRequests"] = sum(row["requests"] for row in result["samples"])
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
