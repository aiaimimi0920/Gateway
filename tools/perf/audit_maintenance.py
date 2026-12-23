"""Compare one real startup maintenance pass on identical synthetic SQLite snapshots (Linux)."""
import argparse
import contextlib
import hashlib
import json
from pathlib import Path
import resource
import shutil
import time

from ingress_http import upstream
from ingress_instance import SCRATCH_ROOT, binary, instance
from responses_fixture import Native, body, wave
from responses_ingress import reconcile, snapshot


def synthetic_rows(exe, mock):
    # Read only from this run's disposable fixture; no input database path is accepted.
    with instance(exe, mock.server_port, False, SCRATCH_ROOT, desktop=False) as gw:
        mock.payload, mock.frames = body(840000), 1
        mock.hold, mock.buffered = None, False
        wave(gw, mock, gw.key(True), 8, 1024)
        gw.drain()
        if mock.calls != 1032:
            raise RuntimeError("unexpected fixture attempts")
        reconcile(gw, mock.calls, 0, len(mock.payload), False)
        with contextlib.closing(gw.db()) as db:
            pages = db.execute("SELECT name,sum(pgsize),sum(payload),sum(unused) FROM dbstat "
                               "GROUP BY name ORDER BY sum(pgsize) DESC LIMIT 12").fetchall()
            rows = db.execute("SELECT id,payload,owner FROM request_audits ORDER BY rowid").fetchall()
            both, = db.execute("SELECT count(*) FROM request_audits WHERE "
                               "json_type(payload,'$.analysisProfile')='null' AND "
                               "json_type(payload,'$.routeTrace.selectedCandidate')='object' AND "
                               "json_type(payload,'$.routeTrace.lumaReconciliation') IS NULL").fetchone()
            if both != len(rows):
                raise RuntimeError("fixture no longer represents overlapping windows")
            print(json.dumps(dict(group="layout", rows=both, pages=pages)), flush=True)
            return rows


def rollup(db):
    return db.execute("SELECT * FROM local_audit_rollups ORDER BY 1,2,3").fetchall()


@contextlib.contextmanager
def seed(exe, port, rows, group):
    # Insert into a fresh empty schema. Use whole seconds for julianday expression
    # indexes shared between the fixture's Python SQLite and Gateway's bundled SQLite.
    with instance(exe, port, False, SCRATCH_ROOT, desktop=False) as gw:
        gw.drain()
        age = {"fresh": 0, "light": 14}.get(group, len(rows))
        with contextlib.closing(gw.db()) as db, db:
            for i, (key, payload, owner) in enumerate(rows):
                if group == "traces":
                    doc = json.loads(payload)
                    del doc["analysisProfile"]
                    payload = json.dumps(doc, separators=(",", ":"))
                db.execute("INSERT INTO request_audits(id,payload,created,status,owner) "
                           "VALUES(?,?,datetime('now',?,?),'completed',?)",
                           (key, payload, "-8 days" if i < age else "-1 day", f"+{i} seconds", owner))
            expected = rollup(db)
        source = gw.root / "local/state/runtime.sqlite3"
        if source.with_name("runtime.sqlite3-wal").exists():
            raise RuntimeError("fixture has an outstanding WAL")
        yield source, expected


def child_cpu():
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


def measure(exe, port, source, expected, group, counters):
    def prepare(gw):
        nonlocal start
        shutil.copyfile(source, gw.root / "local/state/runtime.sqlite3")
        if counters:
            gw.counters()
        start = time.perf_counter()

    start = None
    before = child_cpu()
    with instance(exe, port, False, SCRATCH_ROOT, desktop=False, prepare=prepare) as gw:
        ready = time.perf_counter() - start
        sample = snapshot(gw)
        gw.drain()
        cpu_ms = 1000 * (child_cpu() - before)
        with contextlib.closing(gw.db()) as db:
            if rollup(db) != expected or db.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
                raise RuntimeError("invalid rollup or database after startup")
            remaining = db.execute("SELECT count(*),sum(json_type(payload,'$.analysisProfile') IS NOT NULL),"
                                   "sum(json_type(payload,'$.routeTrace.selectedCandidate') IS NOT NULL) "
                                   "FROM request_audits").fetchone()
            windows = {"backlog": (832, 732), "light": (1018, 1018),
                       "traces": (0, 732), "fresh": (1032, 1032)}
            if remaining != (1032, *windows[group]):
                raise RuntimeError(f"unexpected maintenance result: {remaining}")
            digest = hashlib.sha256()
            for row in db.execute("SELECT * FROM request_audits ORDER BY rowid"):
                digest.update(json.dumps(row, separators=(",", ":")).encode())
            ops = dict(db.execute("SELECT k,n FROM bench_counts WHERE n>0")) if counters else None
        return digest.digest(), dict(cpu_ms=cpu_ms, ready_ms=ready*1000, sample=sample, ops=ops)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    bins = {"A": binary(args.baseline), "B": binary(args.candidate)}
    with upstream(Native) as mock:
        rows = synthetic_rows(bins["A"][0], mock)
        for group in ("backlog", "light", "traces", "fresh"):
            with seed(bins["A"][0], mock.server_port, rows, group) as (source, expected):
                reference = None
                for pair, order in enumerate(["AA", "AB", "BA", "AB", "BA", "AB", "AB"]):
                    for side in order:
                        exe, sha = bins[side]
                        digest, result = measure(exe, mock.server_port, source, expected, group, pair == 6)
                        reference = reference or digest
                        if digest != reference:
                            raise RuntimeError("startup changed the resulting audits")
                        print(json.dumps(dict(group=group, pair=pair, side=side, sha256=sha, **result)),
                              flush=True)


if __name__ == "__main__":
    main()
