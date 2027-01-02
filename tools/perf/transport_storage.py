#!/usr/bin/env python3
"""Disposable PostgreSQL, Redis and Gateway processes. No existing DSNs accepted."""
import argparse
import asyncio
import contextlib
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import secrets
import socket
import subprocess
import tempfile
import time

import aiohttp
import psycopg
import zstandard as zstd

from ingress_http import HOST, ephemeral
from ingress_instance import binary, Instance
from responses_transport import headers, turns
from transport_contract import post, ws_request
from transport_fixture import (
    CREATE, MODEL, REPORT, ROOT, body, dump, endpoint, message, origin, providers,
)

ACCESS = "/v1/internal/gateway/access"


@contextlib.contextmanager
def postgres(root, *, legacy=False):
    port = ephemeral()
    # A developer may already have a production libpq service or PGHOSTADDR
    # in the shell. Keep every CLI, script and driver on our disposable host.
    local_env = {k: v for k, v in os.environ.items() if not k.startswith("PG")}
    local_env["HOME"] = str(root)
    password = secrets.token_hex(24)
    password_file = root / "pgsecret"
    password_file.write_text(password + "\n")
    data = root / "db"
    subprocess.run(["initdb", "-D", data, "-U", "gateway", "-A", "scram-sha-256",
                    "--pwfile", password_file, "--no-locale", "-E", "UTF8", "--no-sync"],
                   env=local_env, check=True, stdout=subprocess.DEVNULL)
    ctl = ["pg_ctl", "-D", data, "-w", "-t", "20"]
    subprocess.run([*ctl, "-o", f"-p {port} -h {HOST} -k {root}", "-l", root/"pg.log", "start"],
                   env=local_env, check=True, stdout=subprocess.DEVNULL)
    try:
        env = dict(local_env, PGPASSWORD=password)
        scripts = sorted((ROOT / "deploy/postgres/initdb").glob("*.sql"))
        if legacy:
            scripts = scripts[:12]
            assert [p.name[:3] for p in scripts] == [f"{i:03d}" for i in range(1, 13)]
        for script in scripts:
            subprocess.run(["psql", "-X", "-v", "ON_ERROR_STOP=1", "-U", "gateway", "-h", HOST,
                            "-p", str(port), "-d", "postgres", "-f", script],
                           env=env, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        dsn = f"postgresql://gateway:{password}@{HOST}:{port}/postgres"
        with psycopg.connect(dsn, hostaddr=HOST, autocommit=True) as db:
            address, actual = db.execute("SELECT host(inet_server_addr()), inet_server_port()").fetchone()
            assert (address, actual) == (HOST, port)
            yield db, dsn
    finally:
        subprocess.run([*ctl, "stop", "-m", "fast"], env=local_env, check=True, stdout=subprocess.DEVNULL)


class Redis:
    def __init__(self, root):
        self.root, self.port, self.password = root, ephemeral(), secrets.token_hex(24)
        self.url = f"redis://:{self.password}@{HOST}:{self.port}/0"
        self.conf = root / "redis.conf"
        self.conf.write_text(f"bind {HOST}\nport {self.port}\nrequirepass {self.password}\n"
                             f'dir "{root}"\nsave ""\nappendonly no\n', encoding="utf-8")
        self.process = None

    def run(self, command):
        assert self.process is not None and self.process.poll() is None
        with socket.create_connection((HOST, self.port), timeout=3) as sock, sock.makefile("rb") as reader:
            sock.sendall(f"AUTH {self.password}\r\n".encode())
            assert reader.readline() == b"+OK\r\n"
            sock.sendall(command + b"\r\n")
            return reader.readline().strip()

    def start(self):
        assert self.process is None
        self.process = subprocess.Popen(["redis-server", self.conf], cwd=self.root, stdout=subprocess.DEVNULL)
        for _ in range(100):
            try:
                if self.run(b"PING") == b"+PONG":
                    return
            except ConnectionRefusedError:
                time.sleep(.025)
        raise RuntimeError("test Redis did not start")

    def stop(self):
        if self.process is not None:
            self.process.terminate()
            self.process.wait(8)
            self.process = None


@contextlib.contextmanager
def server(args, root, dsn, redis, signing, *, timing=False):
    port, token = ephemeral(), secrets.token_hex(32)
    env = dict(HOME=str(root), TMPDIR=str(root), NO_PROXY="*", GATEWAY_API_KEY_SECRET=signing,
               GATEWAY_STORAGE_MODE="server", GATEWAY_RUNTIME_ROLE="standalone",
               GATEWAY_DATABASE_URL=dsn, GATEWAY_REDIS_URL=redis.url,
               GATEWAY_MANAGEMENT_TOKEN=token, GATEWAY_BIND_HOST=HOST, PORT=str(port),
               GATEWAY_ROUTES_FILE=str(root/"routes.yaml"), GATEWAY_STATE_DIR=str(root/"state"),
               AI_GATEWAY_OBJECT_STORAGE_DRIVER="local", AI_GATEWAY_OBJECT_STORAGE_LOCAL_DIR=str(root/"objects"),
               GATEWAY_PROVIDER_CREDENTIAL_REFRESH_ENABLED="false", GATEWAY_CREDENTIAL_STOCK_MONITOR_ENABLED="false",
               GATEWAY_CREDENTIAL_POOL_AUTOMATION_ENABLED="false")
    if timing:
        env["GATEWAY_PERF_STAGE_TIMING"] = "1"
    gw = Instance(port, token, root)
    with subprocess.Popen([args.gateway], env=env, cwd=root, stdout=subprocess.DEVNULL,
                          stderr=subprocess.DEVNULL) as process:
        try:
            deadline = time.monotonic() + 20
            while time.monotonic() < deadline:
                if process.poll() is not None:
                    raise RuntimeError("isolated server startup failed")
                try:
                    gw.api("GET", "/readyz")
                    break
                except (OSError, RuntimeError):
                    time.sleep(.05)
            else:
                raise TimeoutError("server readiness")
            gw.process = process
            gw.draining = False
            yield gw
            if not gw.draining:
                gw.api("POST", "/v1/internal/gateway/runtime/drain", {"reason": "storage_test"})
            assert process.wait(25) == 0
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(10)


def issue(gw, db, owner, granted, *, quota=None):
    bundle = json.loads(gw.api("POST", ACCESS + "/bundles", {
        "projectId": "platform-default-project", "slug": owner, "displayName": owner,
        "billingMode": "time_pass", "status": "active"}))
    if granted:
        ids = [row[0] for row in db.execute(
            "select a.id from gateway_platform_access_catalog a join gateway_provider_capability_catalog p "
            "on a.provider_capability_id=p.id where p.provider_account_id='fixture'")]
        assert ids, "missing provider projection"
        bind(gw, bundle["id"], ids)
    key = json.loads(gw.api("POST", ACCESS + "/keys", {
        "ownerType": "user", "ownerId": owner, "resolvedProjectId": "platform-default-project",
        "resolvedTenantId": "platform-default-tenant", "keyKind": "normal", "publicKeyPrefix": "neuro",
        "displayName": owner, "bundleIds": [bundle["id"]], **({"quota": quota} if quota else {})}))
    if quota:
        return key["token"], bundle["id"]
    db.execute("""insert into gateway_access_key_balances(access_key_id,balance_mode,status,unlimited_until,updated_at)
                  values(%s,'time_pass','active',now()+interval '1 day',now())
                  on conflict (access_key_id) do update set balance_mode='time_pass',status='active',
                  unlimited_until=now()+interval '1 day',updated_at=now()""", (key["id"],))
    return key["token"], bundle["id"]


def bind(gw, bundle, ids):
    gw.api("POST", ACCESS + f"/bundles/{bundle}/items/replace", {"platformAccessIds": ids})


async def reports(db, count):
    for _ in range(200):
        values = db.execute("""select status,route_trace->'networkTraffic',route_trace->>'authoritySource'
            from gateway_request_audits where status='completed' order by created_at""").fetchall()
        if len(values) >= count and all(row[1] for row in values):
            return [row[1] for row in values]
        await asyncio.sleep(.035)
    stats = db.execute("""select status, response_id like 'gw-audit-%', route_trace ? 'networkTraffic',count(*)
        from gateway_request_audits group by 1,2,3""").fetchall()
    raise AssertionError(("missing PostgreSQL traffic record", len(values), count, stats))


async def blocked_drain(gw, db, client, token, packed, mock):
    """Block *only* the counter patch inside this disposable cluster."""
    db.execute("""CREATE FUNCTION block_fixture_counter() RETURNS trigger LANGUAGE plpgsql AS $$
      BEGIN
        PERFORM pg_advisory_xact_lock(917154);
        RETURN NEW;
      END $$""")
    db.execute("""CREATE TRIGGER block_fixture BEFORE UPDATE OF route_trace ON gateway_request_audits
        FOR EACH ROW WHEN (new.route_trace ? 'networkTraffic' AND old.route_trace->'networkTraffic' IS NULL)
        EXECUTE FUNCTION block_fixture_counter()""")
    db.execute("SELECT pg_advisory_lock(917154)")
    try:
        mock.index = 1234
        before = mock.calls
        status, _ = await post(client, f"http://{HOST}:{gw.port}" + CREATE, True, token, packed)
        assert status == 200 and mock.calls == before + 1
        for _ in range(100):
            blocked = db.execute("""SELECT count(*) FROM pg_locks WHERE locktype='advisory'
                                   AND objid=917154 AND NOT granted""").fetchone()[0]
            if blocked == 1:
                break
            await asyncio.sleep(.01)
        assert blocked == 1
        reply = json.loads(gw.api("POST", "/v1/internal/gateway/runtime/drain", {"reason": "test_patch"}))
        gw.draining = True
        assert reply["draining"]
        await asyncio.sleep(.4)
        assert gw.process.poll() is None, "drain exited while the counter patch was blocked"
    finally:
        assert db.execute("SELECT pg_advisory_unlock(917154)").fetchone()[0]
    assert gw.process.wait(20) == 0
    result = db.execute("""SELECT status, route_trace->'networkTraffic' FROM gateway_request_audits
        WHERE response_id='resp_test_1234'""").fetchall()
    assert len(result) == 1 and result[0][0] == "completed"
    assert result[0][1]["clientRequestWireBytes"] == len(packed)
    assert result[0][1]["upstreamRequestWireBytes"] == len(mock.wire)
    assert result[0][1]["upstreamAttempts"] == 1
    return {"observedBlockedWrite": True, "waitedForUnlock": True, "cleanExit": True,
            "persistedExactlyOnce": True}


def monthly_summary(gw, db):
    """Create only synthetic counter rows, in the disposable cluster after functional checks."""
    count = 52041
    before = json.loads(gw.api("GET", REPORT + "?hours=720"))
    sample = db.execute("""select route_trace->'networkTraffic'
        from gateway_request_audits where status='completed' order by created_at limit 1""").fetchone()[0]
    with db.transaction():
        db.execute("""insert into gateway_request_audits
            (id, project_id, access_key_id, protocol_family, endpoint_kind, status,
             response_id, created_at, updated_at, completed_at, route_trace)
            select 'scale-'||i, project_id, access_key_id, protocol_family, endpoint_kind, status,
                'resp-scale-'||i, now()-interval '48 hours'-i*interval '43 seconds', now(), now(),
                case when i>0 then jsonb_build_object('networkTraffic', route_trace->'networkTraffic') end
            from (select * from gateway_request_audits where status='completed'
                order by created_at limit 1) a cross join generate_series(0,%s) i""", (count,))
    db.execute("analyze gateway_request_audits")
    started = time.monotonic()
    after = json.loads(gw.api("GET", REPORT + "?hours=720"))
    elapsed = time.monotonic()-started
    assert not after["truncated"]

    def added(field):
        return sum(r[field] for r in after["rows"])-sum(r[field] for r in before["rows"])

    assert added("unmeasured") == 1 and added("requests") == added("attempts") == count
    for field in ("clientRequestWireBytes", "clientRequestDecodedBytes", "clientResponseWireBytes",
                  "upstreamRequestWireBytes", "upstreamRequestDecodedBytes", "upstreamResponseWireBytes"):
        assert added(field) == count * sample[field], field
    # Size of the JSONB values only. Indexes, row overhead, TOAST compression,
    # WAL, backups and the original audit data are deployment-specific.
    size, measured = db.execute("""select sum(pg_column_size(route_trace->'networkTraffic')),
            count(route_trace->'networkTraffic') from gateway_request_audits where id like 'scale-%'""").fetchone()
    assert measured == count
    # Confirm the limit is enforced in the real management endpoint. Never
    # return an apparently complete report on high-cardinality synthetic data.
    db.execute("""update gateway_request_audits set route_trace=jsonb_set(route_trace,
            '{networkTraffic,attempts,0,model}',to_jsonb(id)), created_at=now()-interval '5 minutes'
            where id in (select 'scale-'||i from generate_series(1,2050) i)""")
    crowded = json.loads(gw.api("GET", REPORT + "?hours=1"))
    assert crowded["truncated"] and len(crowded["rows"]) == 2048
    return {"syntheticMeasuredRows": count, "legacyRowsWithoutCounters": 1,
            "allSixTotalsMatched": True, "windowHours": 720, "readMs": round(elapsed*1000),
            "counterJsonbBytes": size, "bytesPerSingleAttemptCounter": round(size/count),
            "groups": len(after["rows"]), "highCardinalityCap": 2048, "truncationVisible": True}


def bootstrap(port, *, enabled):
    selected = providers(port)[0]
    selected.update(protocol_family="openai_responses", adapter="openai_compatible")
    # A managed SSH deployment may seal .env. Both switches must work
    # through the trusted PG route alone, including after a cold restart.
    if enabled:
        selected["call_flow"].update(responses_zstd="loopback", responses_ws_delta="loopback")
    selected["credentials"] = [{"id": "test-key", "api_key": selected.pop("api_key"),
                                "supported_models": [MODEL], "enabled": True}]
    selected["supported_models"] = [MODEL]
    return dump({"providers": [selected], "model_routes": [{"pattern": MODEL, "provider_ids": ["fixture"]}]})


async def run(args, root, db, dsn, redis):
    signing = secrets.token_hex(32)
    async with origin() as mock, aiohttp.ClientSession(auto_decompress=False, trust_env=False,
                        timeout=aiohttp.ClientTimeout(total=25)) as client:
        routes = root/"routes.yaml"
        initial = bootstrap(mock.port, enabled=True)
        routes.write_bytes(initial)
        with server(args, root, dsn, redis, signing) as gw, endpoint(args, gw, True) as (base, tls, _, _):
            token, _ = issue(gw, db, "authorized", True)
            denied, _ = issue(gw, db, "denied", False)
            second, bundle = issue(gw, db, "secondary", True)
            raw = dump(body(next(turns(1, 40*1024))[2], stream=False))
            packed = zstd.ZstdCompressor(level=1).compress(raw)
            assert (await post(client, base+CREATE, tls, denied, packed))[0] == 403
            assert mock.calls == 0
            assert (await post(client, base+CREATE, tls, token, packed))[0] == 200
            assert mock.raw == raw and mock.headers["Content-Encoding"] == "zstd"
            http = (await reports(db, 1))[0]
            assert http["clientRequestWireBytes"] == len(packed)
            assert http["clientRequestDecodedBytes"] == http["upstreamRequestDecodedBytes"] == len(raw)
            assert http["upstreamRequestWireBytes"] == len(mock.wire)
            assert http["upstreamResponseWireBytes"] == len(mock.download)
            start = body([{"role": "user", "content": "first"}], ws=True)
            addition = [{"role": "user", "content": "second"}]
            parent = body(addition, ws=True, previous_response_id="resp_test_0")
            async with client.ws_connect(base+CREATE, ssl=tls, headers=headers(token)) as ws:
                assert (await ws_request(ws, start))["type"] == "response.completed"
                assert redis.run(b"FLUSHDB") == b"+OK"
                mock.index = 1
                full = body([*start["input"], message(0), *addition], ws=True)
                response = await ws_request(ws, full)
                assert response["type"] == "response.completed", response.get("error", {}).get("code")
                assert mock.document == parent
            async with client.ws_connect(base+CREATE, ssl=tls, headers=headers(second)) as ws:
                assert (await ws_request(ws, parent))["error"]["code"] == "previous_response_not_found"
                mock.index = 0
                assert (await ws_request(ws, start))["type"] == "response.completed"
                bind(gw, bundle, [])
                assert (await ws_request(ws, parent))["status"] == 403
            assert mock.calls == 4
            snapshots = await reports(db, 4)
            assert [r["incremental"] for r in snapshots] == [False, False, True, False]
            assert routes.read_bytes() == initial
            encoded = json.dumps(snapshots)
            for secret in (token, second, signing, "test-affinity", "selected-fixture", "Bearer", "resp_test_0"):
                assert secret not in encoded
            redis.stop()
            offline = json.loads(gw.api("GET", REPORT + "?hours=24"))
            assert sum(r["incremental"] for r in offline["rows"]) == 1
            assert sum(r["automatic"] for r in offline["rows"]) == 1
            assert sum(r["upstreamRequestWireBytes"] for r in offline["rows"]) == sum(
                r["upstreamRequestWireBytes"] for r in snapshots)
            assert snapshots == await reports(db, 4)
            redis.start()
        # A stale bootstrap file and an empty cache cannot replace PG authority.
        stale = dump({"providers": [], "model_routes": []})
        routes.write_bytes(stale)
        with server(args, root, dsn, redis, signing) as gw:
            restored = json.loads(gw.api("GET", REPORT + "?hours=24"))
            assert restored == offline and snapshots == await reports(db, 4)
            url = f"http://{HOST}:{gw.port}" + CREATE
            assert (await post(client, url, True, token, packed))[0] == 200
            assert mock.headers.get("Content-Encoding") == "zstd"
            assert (await post(client, url, True, second, packed))[0] == 403
            assert mock.calls == 5 and routes.read_bytes() == stale
            rows = await reports(db, 5)
            assert rows[:4] == snapshots and len(rows) == 5
            # Repeated input deliberately returns the same provider ID. All
            # actual sends count, with a single response-ID lookup owner.
            assert db.execute("""select count(*) filter(where response_id='resp_test_0'),
                count(*) filter(where route_trace->>'responseIdConflict'='true'),
                count(*) filter(where status='running') from gateway_request_audits""").fetchone() == (1, 1, 0)
            drain = await blocked_drain(gw, db, client, token, packed, mock)
        with server(args, root, dsn, redis, signing) as gw:
            rows = await reports(db, 6)
            restored = json.loads(gw.api("GET", REPORT + "?hours=24"))
            assert sum(r["upstreamRequestWireBytes"] for r in restored["rows"]) == sum(
                r["upstreamRequestWireBytes"] for r in rows)
            assert len(rows) == mock.calls == 6 and rows[:4] == snapshots and routes.read_bytes() == stale
            drain["restartTotalsMatched"] = True
            monthly = monthly_summary(gw, db) if args.scale else None
    return {"postgres": db.execute("show server_version").fetchone()[0],
            "redis": subprocess.check_output(["redis-server", "--version"], text=True).split("v=")[1].split()[0],
            "completed": len(rows), "originCalls": mock.calls, "wsIncremental": 1,
            "authDenied": True, "separateUsers": True, "removedGrantDeniedOnOpenSocket": True,
            "cacheFlushRecovery": True, "offlineRedisReport": True,
            "restartWithStaleYaml": True, "auditUnchanged": True, "noBodyOrCredentials": True,
            "duplicateProviderIdSettled": True, "postgresRouteOptInWithoutEnv": True, "monthlySummary": monthly,
            "gracefulDrain": drain}


def main():
    if not __debug__ or os.getuid() == 0:
        raise RuntimeError("requires normal Python as a non-root user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--scale", action="store_true", help="Add 52,041 synthetic counters and one legacy row")
    args = parser.parse_args()
    args.gateway, digest = binary(args.gateway)
    with tempfile.TemporaryDirectory(prefix="gw-transport-", dir="/tmp") as tmp:
        root = Path(tmp)
        with postgres(root) as (db, dsn), contextlib.ExitStack() as stack:
            redis = Redis(root)
            stack.callback(redis.stop)
            redis.start()
            checks = asyncio.run(run(args, root, db, dsn, redis))
        checks.update(utc=datetime.now(timezone.utc).isoformat(), gatewaySha256=digest)
        if args.output:
            args.output.write_text(json.dumps(checks, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(checks))


if __name__ == "__main__":
    main()
