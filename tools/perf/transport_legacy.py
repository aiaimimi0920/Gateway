#!/usr/bin/env python3
"""Compatibility with a pre-013 SpringBok database. Only creates private fixtures."""
import argparse
import asyncio
import contextlib
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import secrets
import tempfile

import aiohttp
import zstandard as zstd
from psycopg import sql

from ingress_instance import binary
from responses_transport import turns
from transport_contract import post
from transport_fixture import CREATE, REPORT, body, dump, endpoint, origin
from transport_storage import Redis, bootstrap, issue, postgres, reports, server

STATUS = "/v1/internal/gateway/server-storage/status"
TABLES = ("gateway_provider_accounts", "gateway_provider_credentials",
          "gateway_provider_capability_catalog", "gateway_platform_access_catalog")


@contextlib.contextmanager
def cluster(*, legacy):
    with tempfile.TemporaryDirectory(prefix="gw-legacy-", dir="/tmp") as name:
        root = Path(name)
        with postgres(root, legacy=legacy) as (db, dsn), contextlib.ExitStack() as stack:
            redis = Redis(root)
            stack.callback(redis.stop)
            redis.start()
            yield root, db, dsn, redis


def catalog(args, routes, signing):
    # Generate only the four pre-existing catalog tables with the real
    # projection code. No access keys, config authority or audit rows copied.
    fixture = {}
    with cluster(legacy=False) as (root, db, dsn, redis):
        (root/"routes.yaml").write_bytes(routes)
        with server(args, root, dsn, redis, signing) as gw:
            current = json.loads(gw.api("GET", STATUS))["serverStorage"]
            assert current["schemaReady"] and current["authorityState"] == "active"
        with db.cursor() as cursor:
            for name in TABLES:
                cmd = sql.SQL("COPY {} TO STDOUT").format(sql.Identifier(name))
                with cursor.copy(cmd) as stream:
                    fixture[name] = b"".join(stream)
                assert fixture[name]
    return fixture


def check_legacy(gw, db):
    state = json.loads(gw.api("GET", STATUS))["serverStorage"]
    assert not state["schemaReady"] and state["authorityState"] == "migration_required"
    assert state["pgProviderAccountCount"] == 1
    assert db.execute("SELECT to_regclass('public.gateway_route_config_state')").fetchone()[0] is None


async def run(args):
    async with origin() as mock, aiohttp.ClientSession(auto_decompress=False, trust_env=False,
                        timeout=aiohttp.ClientTimeout(total=30)) as client:
        signing = secrets.token_hex(32)
        routes = bootstrap(mock.port, enabled=False)
        existing = catalog(args, routes, signing)
        with cluster(legacy=True) as (root, db, dsn, redis):
            with db.transaction(), db.cursor() as cursor:
                for name, data in existing.items():
                    cmd = sql.SQL("COPY {} FROM STDIN").format(sql.Identifier(name))
                    with cursor.copy(cmd) as stream:
                        stream.write(data)
            source = root/"routes.yaml"
            source.write_bytes(routes)
            with server(args, root, dsn, redis, signing) as gw, endpoint(args, gw, True) as (base, tls, _, _):
                check_legacy(gw, db)
                token, _ = issue(gw, db, "authorized", True)
                denied, _ = issue(gw, db, "denied", False)
                raw = dump(body(next(turns(1, 40*1024))[2], stream=False))
                packed = zstd.ZstdCompressor(level=1).compress(raw)
                assert (await post(client, base+CREATE, tls, denied, packed))[0] == 403
                assert mock.calls == 0
                assert (await post(client, base+CREATE, tls, token, packed))[0] == 200
                assert mock.calls == 1 and mock.raw == mock.wire == raw
                rows = await reports(db, 1)
                assert len(rows) == 1 and rows[0]["clientRequestWireBytes"] == len(packed)
                assert rows[0]["upstreamRequestWireBytes"] == len(raw)
                before = json.loads(gw.api("GET", REPORT))
                assert sum(r["upstreamRequestWireBytes"] for r in before["rows"]) == len(raw)
                assert source.read_bytes() == routes
            assert redis.run(b"FLUSHDB") == b"+OK"
            with server(args, root, dsn, redis, signing) as gw:
                check_legacy(gw, db)
                assert source.read_bytes() == routes
                assert rows == await reports(db, 1) and before == json.loads(gw.api("GET", REPORT))
            return dict(sqlThrough=12, authorityState="migration_required", runtimeSchemaCreation=False,
                        authorized=200, ungranted=403, originCalls=mock.calls, clientUpload=len(packed),
                        originUpload=len(raw), upstreamEncoding="identity", yamlUnchanged=True,
                        totalsPreservedAfterRestartAndCacheFlush=True)


def main():
    if not __debug__ or os.getuid() == 0:
        raise RuntimeError("requires normal Python as a non-root user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.gateway, digest = binary(args.gateway)
    checks = asyncio.run(run(args))
    checks.update(utc=datetime.now(timezone.utc).isoformat(), gatewaySha256=digest)
    args.output.write_text(json.dumps(checks, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(checks))


if __name__ == "__main__":
    main()
