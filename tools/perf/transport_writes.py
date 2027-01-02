#!/usr/bin/env python3
"""Observe committed traffic writes, including the late-body fallback, on isolated databases."""
import argparse
import asyncio
import contextlib
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import secrets

import aiohttp
import zstandard as zstd

from ingress_http import HOST
from ingress_instance import binary
from responses_transport import audit, headers, turns
from transport_contract import post, ws_request
from transport_fixture import CREATE, MODEL, REPORT, ROOT, body, dump, endpoint, gateway, origin
from transport_legacy import cluster
from transport_storage import bootstrap, issue, reports, server


def observe_pg(db):
    db.execute("CREATE TABLE fixture_writes (audit text, joined boolean)")
    db.execute("""CREATE FUNCTION observe_fixture_write() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
          INSERT INTO fixture_writes VALUES (NEW.id, OLD.status='running' AND NEW.status<>'running');
          RETURN NEW;
        END $$""")
    db.execute("""CREATE TRIGGER observe_fixture_write AFTER UPDATE OF route_trace ON gateway_request_audits
        FOR EACH ROW WHEN (new.route_trace ? 'networkTraffic' AND old.route_trace->'networkTraffic' IS NULL)
        EXECUTE FUNCTION observe_fixture_write()""")


def observe_local(db):
    db.executescript("""
        CREATE TABLE fixture_writes (audit text, joined boolean);
        CREATE TRIGGER observe_fixture_write AFTER UPDATE OF payload ON request_audits
        WHEN json_type(NEW.payload,'$.routeTrace.networkTraffic')='object'
          AND json_type(OLD.payload,'$.routeTrace.networkTraffic') IS NULL
        BEGIN
          INSERT INTO fixture_writes VALUES (NEW.id, OLD.status='running' AND NEW.status<>'running');
        END;
    """)


async def embedded_assets(client, gw, base, tls):
    marker = json.loads((ROOT / "apps/desktop/dist/.gateway-web-ready").read_text("utf-8"))
    assert marker["schemaVersion"] == 1 and marker["files"]["index.html"] == marker["indexSha256"]
    seen = set()
    for path, digest in marker["files"].items():
        assert path and not path.startswith("/") and ".." not in path.split("/")
        request = f"http://{HOST}:{gw.port}/ui/" + ("" if path == "index.html" else path)
        async with client.get(request, headers={"Accept-Encoding": "identity"}, allow_redirects=False) as res:
            data = await res.read()
            assert res.status == 200 and hashlib.sha256(data).hexdigest() == digest, path
            if path == "index.html":
                assert res.headers["Cache-Control"] == "no-store"
                assert "frame-ancestors 'none'" in res.headers["Content-Security-Policy"]
            if path.endswith(".js"):
                for needle in (REPORT.encode(), b"responses_ws_delta", b"responses_zstd"):
                    if needle in data:
                        seen.add(needle)
    assert len(seen) == 3
    for path in ("/ui/", REPORT):
        async with client.get(base + path, ssl=tls, allow_redirects=False) as res:
            assert res.status == 404
    return {"filesMatchMarker": len(marker["files"]), "indexSha256": marker["indexSha256"],
            "trafficApiAndBothSettings": True, "publicUiAndReportClosed": True}


@contextlib.contextmanager
def temporary(args, mock, pg):
    if pg:
        with cluster(legacy=False) as (root, db, dsn, redis):
            (root/"routes.yaml").write_bytes(bootstrap(mock.port, enabled=True))
            observe_pg(db)
            with server(args, root, dsn, redis, secrets.token_hex(32)) as gw:
                token, _ = issue(gw, db, "authorized", True)
                yield gw, db, token
    else:
        with gateway(args, mock.port) as gw, contextlib.closing(gw.db()) as db:
            observe_local(db)
            yield gw, db, gw.key(True, MODEL)


async def earlier_terminal(pg, client, base, tls, key, mock, db, gw):
    """Force an idempotent no-op for the normal finalizer, in this test DB only."""
    mock.scenario = "pause"
    mock.index = start = mock.calls
    raw = dump(body("settlement race"))
    async with client.post(base+CREATE, ssl=tls, headers=headers(key), data=raw) as res:
        assert res.status == 200 and b"response.created" in await res.content.readuntil(b"\n\n")
        # A previous terminal update must not suppress or overwrite the late meter.
        if pg:
            changed = db.execute("""UPDATE gateway_request_audits SET status='completed',
                completed_at=now(), route_trace='{"fixtureWinner":true}'::jsonb
                WHERE status='running'""").rowcount
        else:
            with db:
                changed = db.execute("""UPDATE request_audits SET status='completed',
                    payload=json_set(payload,'$.status','completed','$.routeTrace',json('{"fixtureWinner":true}'))
                    WHERE status='running'""").rowcount
        assert changed == 1
        mock.hold.set()
        assert b"response.completed" in await res.read()
    assert mock.calls == start+1
    if pg:
        report = (await reports(db, start+1))[-1]
        winner = db.execute("""SELECT count(*) FROM gateway_request_audits
            WHERE route_trace->>'fixtureWinner'='true'""").fetchone()[0]
    else:
        report = (await audit(gw, start+1))[-1][1]
        winner = db.execute("""SELECT count(*) FROM request_audits
            WHERE json_extract(payload,'$.routeTrace.fixtureWinner')=1""").fetchone()[0]
    assert winner == 1 and report["clientRequestWireBytes"] == len(raw)
    assert report["clientResponseWireBytes"] == len(mock.download) and report["termination"] == "completed"
    assert db.execute("SELECT count(*) FROM fixture_writes").fetchone()[0] == start+1
    return {"earlierTerminalPreserved": True, "lateCountersPatchedOnce": True}


async def exercise(args, pg):
    async with origin() as mock, aiohttp.ClientSession(trust_env=False, auto_decompress=False,
            timeout=aiohttp.ClientTimeout(total=25)) as client:
        with temporary(args, mock, pg) as (gw, db, key), endpoint(args, gw, True) as (base, tls, _, _):
            checks = {}
            if args.embedded and pg:
                checks["embeddedUi"] = await embedded_assets(client, gw, base, tls)
            raw = next(turns(1, 32768))[1]
            expected = []
            for i in range(65):
                mock.index = i
                wire = zstd.ZstdCompressor(level=1).compress(dump(body(raw, stream=i != 0)))
                code, received = await post(client, base + CREATE, tls, key, wire)
                assert code == 200 and received == mock.download
                if i:
                    assert b"response.completed" in received
                expected.append((len(wire), len(received), len(mock.wire), len(mock.download)))
            async with client.ws_connect(base+CREATE, headers=headers(key), ssl=tls) as ws:
                for i in range(65, 81):
                    mock.index = i
                    doc = body("ws", ws=True, **({"previous_response_id": f"resp_test_{i-1}"} if i > 65 else {}))
                    assert (await ws_request(ws, doc))["type"] == "response.completed"
                    assert mock.document == doc
                    expected.append((len(dump(doc)), len(mock.download), len(mock.wire), len(mock.download)))
            assert mock.calls == len(expected)
            if pg:
                rows = await reports(db, len(expected))
            else:
                rows = [r for state, r in await audit(gw, len(expected)) if state == "completed"]
            for report, sizes in zip(rows, expected, strict=True):
                assert report["termination"] == "completed" and not report["incomplete"]
                assert (report["clientRequestWireBytes"], report["clientResponseWireBytes"],
                        report["upstreamRequestWireBytes"], report["upstreamResponseWireBytes"]) == sizes
            total, unique, joined = db.execute(
                "SELECT count(*), count(DISTINCT audit), count(*) FILTER(WHERE joined) FROM fixture_writes"
            ).fetchone()
            assert total == unique == len(expected)
            # The non-streaming JSON response is metered after settlement.
            # Stream completion must never wait for a handoff to be ready.
            assert joined < total
            if not args.before:
                assert joined > 0
            checks.update(total=total, json=1, sse=64, ws=16, merged=joined, separate=total-joined,
                          unique=unique, allFourDirectionsMatched=True)
            checks["separateRaceCase"] = await earlier_terminal(pg, client, base, tls, key, mock, db, gw)
            return checks


def main():
    if not __debug__ or os.getuid() == 0:
        raise RuntimeError("requires normal Python as a non-root user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--embedded", action="store_true", help="Also verify the bundled Web UI against dist")
    parser.add_argument("--before", action="store_true", help="Allow the pre-merge meter for comparison")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.gateway, digest = binary(args.gateway)
    result = {"utc": datetime.now(timezone.utc).isoformat(), "gatewaySha256": digest,
              "origin": "loopback synthetic only", "postgres": asyncio.run(exercise(args, True)),
              "sqlite": asyncio.run(exercise(args, False))}
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
