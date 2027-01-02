#!/usr/bin/env python3
"""Rehearse a rolling binary change on a single isolated PostgreSQL catalog."""
import argparse
import asyncio
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import secrets

import aiohttp
import zstandard as zstd

from ingress_instance import binary
from responses_transport import headers, turns
from transport_contract import post, ws_request
from transport_fixture import CREATE, REPORT, body, dump, endpoint, message, origin
from transport_legacy import cluster
from transport_storage import bootstrap, issue, server

CONFIG = "/v1/internal/gateway/console/route-config"
GRANT = "/v1/internal/gateway/console/session/confirm-secret-access"
FLAGS = ("responses_zstd", "responses_ws_delta")


async def configure(client, gw, db, source, enabled):
    # Never reuse a pre-upgrade snapshot in place of the current revision.
    before = json.loads(gw.api("GET", CONFIG))["routeConfig"]
    config = before["document"]
    flow = config["providers"][0]["call_flow"]
    for key in FLAGS:
        if enabled:
            assert key not in flow
            flow[key] = "loopback"
        else:
            assert flow.pop(key) == "loopback"
    keep = [{"path": item["path"], "operation": "keep"} for item in before["secrets"]]
    assert keep
    change = {"document": config, "expectedRevision": before["revision"]["id"], "secretPatches": keep}
    grant = json.loads(gw.api("POST", GRANT, {"token": gw.secret}))["grant"]
    auth = {"x-management-token": gw.secret, "x-secret-grant": grant}
    async with client.put(f"http://127.0.0.1:{gw.port}" + CONFIG, json=change,
                          allow_redirects=False, headers=auth) as reply:
        assert reply.status == 200 and b"selected-fixture" not in await reply.read(), reply.status
    after = json.loads(gw.api("GET", CONFIG))["routeConfig"]
    assert after["revision"]["id"] != before["revision"]["id"]
    assert after["document"]["providers"][0]["call_flow"] == flow
    # The existing console publishes a canonical export on an explicit
    # route edit. Only that commit, never a traffic write, may change it.
    active, digest = db.execute(
        "SELECT active_revision_id,yaml_digest FROM gateway_route_config_state").fetchone()
    assert active == after["revision"]["id"] and hashlib.sha256(source.read_bytes()).hexdigest() == digest
    return source.read_bytes()


async def create(client, args, gw, token, mock, *, compressed):
    raw = dump(body(next(turns(1, 40*1024))[2], stream=False))
    payload = zstd.ZstdCompressor(level=1).compress(raw) if compressed else raw
    mock.index = start = mock.calls
    with endpoint(args, gw, True) as (base, tls, _, _):
        status, _ = await post(client, base+CREATE, tls, token, payload, "zstd" if compressed else None)
    assert status == 200 and mock.calls == start+1
    assert mock.raw == raw and mock.headers["Authorization"] == "Bearer selected-fixture"
    assert (mock.headers.get("Content-Encoding") == "zstd") == compressed
    assert (len(mock.wire) < len(raw)) == compressed


async def continuous(client, args, gw, token, mock):
    first = [{"role": "user", "content": "first"}]
    addition = [{"role": "user", "content": "last"}]
    start = mock.calls
    with endpoint(args, gw, True) as (base, tls, _, _):
        async with client.ws_connect(base+CREATE, ssl=tls, headers=headers(token)) as ws:
            mock.index = start
            assert (await ws_request(ws, body(first, ws=True)))["type"] == "response.completed"
            mock.index += 1
            full = body([*first, message(start), *addition], ws=True)
            assert (await ws_request(ws, full))["type"] == "response.completed"
            assert mock.document == body(addition, ws=True, previous_response_id=f"resp_test_{start}")
            assert mock.calls == start+2


def snapshot(db, count):
    rows = db.execute("""SELECT status, route_trace->'networkTraffic', response_id
        FROM gateway_request_audits ORDER BY created_at""").fetchall()
    assert len(rows) == count and all(s == "completed" for s, _, _ in rows)
    assert len({key for _, _, key in rows}) == count
    return rows


async def run(args):
    original = argparse.Namespace(**vars(args))
    original.gateway = args.baseline
    signing = secrets.token_hex(32)
    async with origin() as mock, aiohttp.ClientSession(auto_decompress=False, trust_env=False,
                        timeout=aiohttp.ClientTimeout(total=30)) as client:
        with cluster(legacy=False) as (root, db, dsn, redis):
            source = root/"routes.yaml"
            initial = bootstrap(mock.port, enabled=False)
            source.write_bytes(initial)
            with server(original, root, dsn, redis, signing) as stock:
                token, _ = issue(stock, db, "authorized", True)
                await create(client, original, stock, token, mock, compressed=False)
            assert snapshot(db, 1)[0][1] is None

            with server(args, root, dsn, redis, signing) as current:
                await create(client, args, current, token, mock, compressed=False)
                assert source.read_bytes() == initial
                enabled = await configure(client, current, db, source, True)
                await create(client, args, current, token, mock, compressed=True)
                await continuous(client, args, current, token, mock)
                assert source.read_bytes() == enabled
                removed = await configure(client, current, db, source, False)
                await create(client, args, current, token, mock, compressed=False)
            updated = snapshot(db, 6)
            measured = [row for _, row, _ in updated if row]
            assert len(measured) == 5 and sum(r["automatic"] for r in measured) == 1
            assert sum(r["attempts"][0]["zstd"] for r in measured) == 1
            assert source.read_bytes() == removed

            with server(original, root, dsn, redis, signing) as rolled_back:
                cfg = json.loads(rolled_back.api("GET", CONFIG))["routeConfig"]["document"]
                flow = cfg["providers"][0]["call_flow"]
                assert all(key not in flow for key in FLAGS)
                await create(client, original, rolled_back, token, mock, compressed=False)
            final = snapshot(db, 7)
            assert final[:-1] == updated and final[-1][1] is None and mock.calls == 7
            with server(args, root, dsn, redis, signing) as current:
                summary = json.loads(current.api("GET", REPORT))
                assert sum(r["unmeasured"] for r in summary["rows"]) == 2
                assert sum(r["requests"] for r in summary["rows"]) == 5
                assert sum(r["automatic"] for r in summary["rows"]) == 1
                assert sum(r["zstd"] for r in summary["rows"]) == 1
                assert final == snapshot(db, 7) and source.read_bytes() == removed
    return dict(binaryChanges=["stock", "candidate", "stock", "candidate"], database="same PostgreSQL",
                routeUpdate="management CAS", calls=7, legacyAudits=2, meteredAudits=5,
                zstdRequests=1, automaticDeltas=1, activeFlagsRemovedBeforeDowngrade=True,
                oldAuditRowsPreserved=True, sameAccessKeyAndSelectedCredential=True,
                bothExplicitExportsMatchPostgresDigest=True, yamlUnchangedByTraffic=True)


def main():
    if not __debug__ or os.getuid() == 0:
        raise RuntimeError("requires normal Python as a non-root user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    parser.add_argument("--baseline", required=True)
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.gateway, current = binary(args.gateway)
    args.baseline, old = binary(args.baseline)
    if current == old:
        parser.error("comparison requires distinct baseline and candidate binaries")
    checks = asyncio.run(run(args))
    checks.update(utc=datetime.now(timezone.utc).isoformat(), gatewaySha256=current, baselineSha256=old)
    args.output.write_text(json.dumps(checks, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(checks))


if __name__ == "__main__":
    main()
