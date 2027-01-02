#!/usr/bin/env python3
"""Exercise the audit FK and reservation locks on isolated PG, Gateway and real TLS Nginx.

No external DB address is accepted. All keys, amounts, prices and receipts are
synthetic. Never retry a request, including in the baseline lock comparison.
"""
import argparse
import asyncio
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import secrets
import subprocess
import tempfile

import aiohttp
import psycopg
import zstandard as zstd

from ingress_instance import binary
from responses_transport import check_origin, headers, turns
from transport_contract import post, ws_request
from transport_fixture import CREATE, MODEL, REPORT, Origin, body, dump, endpoint, message, origin
from transport_legacy import cluster
from transport_storage import ACCESS, HOST, bootstrap, issue, postgres, server


class Receipts(Origin):
    def capture(self, request, wire):
        self.index = self.calls
        reply = super().capture(request, wire)
        check_origin(self)
        return reply


def key(gw, db, owner, units, mode="message_prepaid"):
    quota = dict(mode=mode, limit=units)
    if mode == "cash_prepaid":
        quota["currency"] = "USD"
    token, _ = issue(gw, db, owner, True, quota=quota)
    key_id, = db.execute("SELECT id FROM gateway_access_keys WHERE owner_id=%s", (owner,)).fetchone()
    return token, key_id


def balance(db, key_id):
    return db.execute("""SELECT remaining_messages, remaining_tokens FROM gateway_access_key_balances
                         WHERE access_key_id=%s""", (key_id,)).fetchone()


async def wait_for_lock(db, table, blocking_pid=None):
    # This loop only observes the ephemeral backend, never emitting query text.
    for _ in range(200):
        db.execute("SELECT pg_stat_clear_snapshot()")
        row = db.execute("""SELECT pid FROM pg_stat_activity WHERE wait_event_type='Lock'
            AND coalesce(%s::integer, pg_backend_pid())=ANY(pg_blocking_pids(pid))
            AND position(%s in lower(query)) > 0""", (blocking_pid, table)).fetchone()
        if row:
            return row[0]
        await asyncio.sleep(.01)
    raise AssertionError(("expected lock not observed", table))


async def audit_lock(gw, db, send, stock):
    # Same parent row lock as the PostgreSQL foreign-key trigger. The old
    # binary waits until we release it. The candidate must complete under it.
    token, key_id = key(gw, db, "fk", 1)
    with db.transaction():
        db.execute("SELECT id FROM gateway_access_keys WHERE id=%s FOR KEY SHARE", (key_id,))
        task = asyncio.create_task(send(token))
        if stock:
            await wait_for_lock(db, "gateway_access_keys")
            assert not task.done()
        else:
            assert await asyncio.wait_for(asyncio.shield(task), 6) == 200
            assert balance(db, key_id)[0] == 0
    assert await task == 200 and balance(db, key_id)[0] == 0
    return dict(blockedByForeignKey=stock, completedOnce=True, debits=1)


async def revoked(gw, db, mock, send):
    token, key_id = key(gw, db, "revocation", 1)
    before = mock.calls
    with db.transaction():
        db.execute("SELECT id FROM gateway_access_keys WHERE id=%s FOR NO KEY UPDATE", (key_id,))
        task = asyncio.create_task(send(token))
        await wait_for_lock(db, "gateway_access_keys")
        assert mock.calls == before
        # Simulate a revocation committing while the pre-check projection is
        # still warm. Reservation must recheck the key under its own row lock.
        db.execute("UPDATE gateway_access_keys SET status='revoked', revoked_at=now() WHERE id=%s", (key_id,))
    status = await task
    assert status in (401, 403) and mock.calls == before and balance(db, key_id)[0] == 1
    return dict(status=status, originSends=0, remaining=1)


async def rotation(gw, db, mock, send):
    token, key_id = key(gw, db, "rotation", 2)
    before = mock.calls
    with db.transaction():
        db.execute("SELECT access_key_id FROM gateway_access_key_balances WHERE access_key_id=%s FOR UPDATE",
                   (key_id,))
        task = asyncio.create_task(send(token))
        reservation = await wait_for_lock(db, "gateway_access_key_balances")
        # A real management rotation must queue behind the reservation, even
        # though the audit FK check above no longer queues behind that lock.
        rotate = asyncio.create_task(asyncio.to_thread(gw.api, "POST", f"{ACCESS}/keys/{key_id}/rotate", {}))
        await wait_for_lock(db, "gateway_access_keys", reservation)
        assert not rotate.done() and not task.done() and mock.calls == before
    replacement = json.loads(await rotate)
    assert await task == 200
    assert replacement["id"] != key_id and balance(db, replacement["id"])[0] == 1
    old = await send(token)
    assert old in (401, 403) and mock.calls == before + 1
    assert await send(replacement["token"]) == 200 and mock.calls == before + 2
    assert balance(db, replacement["id"])[0] == 0
    return dict(rotationWaited=True, previousKeyStatus=old, copiedRemaining=1, finalRemaining=0, originSends=2)


async def quota_race(gw, db, mock, send):
    token, key_id = key(gw, db, "last", 1)
    before = mock.calls
    results = await asyncio.gather(*(send(token) for _ in range(32)))
    assert results.count(200) == 1 and results.count(429) == 31, sorted(set(results))
    assert mock.calls == before + 1 and balance(db, key_id)[0] == 0
    return dict(attempts=32, accepted=1, denied=31, originSends=1, remaining=0)


async def token_and_cash(gw, db, mock, send):
    initial = 1_000_000
    token, key_id = key(gw, db, "token", initial, "token_prepaid")
    count = 16
    before = mock.calls
    assert await asyncio.gather(*(send(token) for _ in range(count))) == [200]*count
    for _ in range(200):
        if balance(db, key_id)[1] == initial - count*27:
            break
        await asyncio.sleep(.025)
    assert balance(db, key_id)[1] == initial-count*27 and mock.calls == before+count
    gw.api("POST", "/v1/internal/gateway/provider-accounts/fixture/model-pricing", {"entries": [{
        "model": MODEL, "promptMicrosPer1kTokens": 1000, "completionMicrosPer1kTokens": 2000}]})
    token, key_id = key(gw, db, "money", initial, "cash_prepaid")
    # Same compatibility requirement for the second parent check, inside
    # cash reservation. No real money or paid provider participates.
    with db.transaction():
        db.execute("SELECT id FROM gateway_access_keys WHERE id=%s FOR KEY SHARE", (key_id,))
        results = await asyncio.wait_for(asyncio.gather(*(send(token) for _ in range(count))), 10)
        assert results == [200]*count, sorted(set(results))
    assert mock.calls == before+2*count
    for _ in range(200):
        receipts = db.execute("SELECT payload::jsonb->>'status', (payload::jsonb->>'amountMicros')::bigint "
                              "FROM gateway_cash_requests").fetchall()
        if receipts == [("settled", 31)]*count:
            break
        await asyncio.sleep(.025)
    assert receipts == [("settled", 31)]*count, (len(receipts), set(receipts))
    amount = db.execute("SELECT payload::jsonb->'balance' FROM gateway_cash_accounts").fetchone()[0]
    assert amount["spentMicros"] == 31*count and amount["reservedMicros"] == amount["pendingRequests"] == 0
    return dict(tokenCalls=count, chargedTokens=27*count, syntheticCashCalls=count,
                chargedMicros=31*count, pending=0, settledReceipts=len(receipts))


async def cash_history(gw, db, client, base, tls, mock):
    token, key_id = key(gw, db, "cashhistory", 1_000_000, "cash_prepaid")
    history = [{"role": "user", "content": "first"}]
    before = mock.calls
    async with client.ws_connect(base+CREATE, headers=headers(token), ssl=tls) as ws:
        for i in range(2):
            doc = body(history, ws=True, max_output_tokens=16)
            reply = await ws_request(ws, doc)
            assert reply["type"] == "response.completed" and mock.document == doc
            assert "previous_response_id" not in mock.document
            latest = reply["response"]["id"]
            history.extend([message(before+i), {"role": "user", "content": "another"}])
        delta = body([history[-1]], ws=True, previous_response_id=latest, max_output_tokens=16)
        refused = await ws_request(ws, delta)
        assert refused["type"] == "error" and refused["status"] == 400
        # The WebSocket boundary exposes only allowlisted error codes.
        assert refused["error"]["code"] == "invalid_request_error"
        assert "完整输入历史" in refused["error"]["message"]
    assert mock.calls == before+2
    for _ in range(160):
        charges = db.execute("""SELECT payload::jsonb->>'status', (payload::jsonb->>'amountMicros')::bigint
            FROM gateway_cash_requests WHERE account_id IN
            (SELECT account_id FROM gateway_cash_keys WHERE key_id=%s)""", (key_id,)).fetchall()
        if charges == [("settled", 31)]*2:
            break
        await asyncio.sleep(.025)
    assert charges == [("settled", 31)]*2
    for _ in range(160):
        meters = db.execute("""SELECT route_trace->'networkTraffic' FROM gateway_request_audits
              WHERE access_key_id=%s AND status='completed'""", (key_id,)).fetchall()
        if len(meters) == 2 and all(r[0] for r in meters):
            break
        await asyncio.sleep(.025)
    assert len(meters) == 2
    for (meter,) in meters:
        assert meter["transport"] == "ws" and not meter["incremental"] and not meter["automatic"]
        assert meter["upstreamAttempts"] == 1 and not meter["incomplete"]
    return dict(fullHistory=2, automatic=0, explicitRefused=400, chargedMicros=62)


async def exercise(args, stock):
    options = argparse.Namespace(**vars(args))
    if stock:
        options.gateway = args.baseline
    async with origin(mock=Receipts()) as mock, aiohttp.ClientSession(
            auto_decompress=False, trust_env=False, timeout=aiohttp.ClientTimeout(total=18)) as client:
        with cluster(legacy=False) as (root, db, dsn, redis):
            (root/"routes.yaml").write_bytes(bootstrap(mock.port, enabled=not stock))
            with server(options, root, dsn, redis, secrets.token_hex(32)) as gw, endpoint(
                    args, gw, True) as (base, tls, _, _):
                data = dump(body(next(turns(1, 20000))[1], stream=False, max_output_tokens=16))
                wire = zstd.ZstdCompressor(level=1).compress(data) if not stock else data
                seen = set()

                async def send(token):
                    status, payload = await post(client, base+CREATE, tls, token, wire,
                                                 None if stock else "zstd")
                    if status == 200:
                        receipt = json.loads(payload)
                        identifier = receipt["id"]
                        assert receipt["status"] == "completed" and identifier not in seen
                        seen.add(identifier)
                    return status

                checks = {"foreignKey": await audit_lock(gw, db, send, stock)}
                if not stock:
                    checks["revocation"] = await revoked(gw, db, mock, send)
                    checks["rotation"] = await rotation(gw, db, mock, send)
                    checks["quotaRace"] = await quota_race(gw, db, mock, send)
                    checks["settlement"] = await token_and_cash(gw, db, mock, send)
                    for _ in range(160):
                        rows = json.loads(gw.api("GET", REPORT+"?hours=1"))["rows"]
                        if sum(row["attempts"] for row in rows) == mock.calls:
                            break
                        await asyncio.sleep(.025)
                    assert sum(row["attempts"] for row in rows) == mock.calls
                    assert sum(row["upstreamRequestDecodedBytes"] for row in rows) == mock.calls*len(data)
                    assert sum(row["zstd"] for row in rows) == mock.calls
                    assert sum(row["incomplete"] for row in rows) == 0
                assert len(seen) == mock.calls
                checks["httpOriginCalls"] = mock.calls
                if not stock:
                    checks["cashHistory"] = await cash_history(gw, db, client, base, tls, mock)
                checks["originCalls"] = mock.calls
            log = (root/"pg.log").read_bytes()
            assert b"deadlock detected" not in log and b"ERROR:" not in log
            checks["pgErrors"] = 0
            return checks


def reference_test(executable):
    """Supply the ignored Rust contract with its required *owned* database and guard."""
    name = "reference_routing_contract::pg::postgres_cooldown_writer_reader_and_candidate_contract"
    exe = executable.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="gw-pg-test-", dir="/tmp") as directory:
        root = Path(directory)
        with postgres(root) as (db, dsn):
            db.execute("CREATE DATABASE gateway_reference_fixture")
            url = dsn.rsplit("/", 1)[0] + "/gateway_reference_fixture"
            run = secrets.token_hex(16)
            with psycopg.connect(url, hostaddr=HOST, autocommit=True) as owned:
                owned.execute("CREATE TABLE reference_fixture_guard(run_id text NOT NULL)")
                owned.execute("INSERT INTO reference_fixture_guard VALUES (%s)", (run,))
            env = dict(HOME=directory, TMPDIR=directory, RUST_MIN_STACK="8388608",
                       GATEWAY_REFERENCE_TEST_DATABASE_URL=url, GATEWAY_REFERENCE_TEST_RUN_ID=run)
            for _ in range(3):
                result = subprocess.run([exe, "--ignored", "--exact", name], env=env, cwd=root,
                                        timeout=60, capture_output=True)
                assert result.returncode == 0 and b"test result: ok. 1 passed" in result.stdout, name
            assert b"ERROR:" not in (root/"pg.log").read_bytes()
    return dict(name=name, repeats=3, concurrentFailureWriters=16, concurrentRecoveryWriters=16, pgErrors=0)


def access_tests(executable):
    """Each ignored key test resets its schema. Give it a new, empty DB of its own."""
    names = ["db::access::tests::"+name for name in (
        "normal_projection_excludes_cross_project_bundle_bindings",
        "rotation_preserves_balances_memberships_and_projection_versions",
        "rotation_rolls_back_revoke_when_relationship_copy_fails",
    )]
    with cluster(legacy=False) as (root, db, dsn, redis):
        for i, name in enumerate(names):
            dbname = f"gateway_key_test_{i}"
            db.execute(psycopg.sql.SQL("CREATE DATABASE {}").format(psycopg.sql.Identifier(dbname)))
            url = dsn.rsplit("/", 1)[0] + "/" + dbname
            with psycopg.connect(url, hostaddr=HOST, autocommit=True) as owned:
                marker = owned.execute("SELECT current_database(), current_setting('data_directory')").fetchone()
                assert marker == (dbname, str(root/"db"))
            env = dict(HOME=str(root), TMPDIR=str(root), RUST_MIN_STACK="8388608",
                       GATEWAY_ACCESS_TEST_DATABASE_URL=url, GATEWAY_ACCESS_TEST_REDIS_URL=redis.url)
            result = subprocess.run([executable.resolve(strict=True), "--ignored", "--exact", name], env=env,
                                    cwd=root, timeout=60, capture_output=True)
            assert result.returncode == 0 and b"test result: ok. 1 passed" in result.stdout, name
    return names


def main():
    if not __debug__ or os.getuid() == 0:
        raise RuntimeError("requires normal Python as a non-root user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    parser.add_argument("--baseline", required=True)
    parser.add_argument("--reference-tests", type=Path, help="compiled suite_web_and_media_contracts test executable")
    parser.add_argument("--access-tests", type=Path, help="compiled Gateway library test executable")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.gateway, current = binary(args.gateway)
    args.baseline, old = binary(args.baseline)
    assert current != old
    result = dict(utc=datetime.now(timezone.utc).isoformat(), gatewaySha256=current, baselineSha256=old,
                  storage="PostgreSQL + Redis", origin="loopback synthetic only", path="nginx",
                  stock=asyncio.run(exercise(args, True)), candidate=asyncio.run(exercise(args, False)))
    if args.reference_tests:
        result["guardedPostgres"] = reference_test(args.reference_tests)
    if args.access_tests:
        result["accessTests"] = access_tests(args.access_tests)
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
