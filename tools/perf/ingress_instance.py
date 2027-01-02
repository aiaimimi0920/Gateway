"""Own one synthetic Gateway process, private SQLite database and management key."""
import contextlib
import hashlib
import json
import os
from pathlib import Path
import secrets
import sqlite3
import subprocess
import tempfile
import time

from ingress_http import HOST, MODEL, connection, ephemeral, request

SCRATCH_ROOT = Path(__file__).resolve().parents[2] / ".tmp"


def binary(path):
    p = Path(path).resolve(strict=True)
    package = p.is_dir()
    exe = (p/"gateway.exe") if package else p
    with exe.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    if package:
        doc = json.loads((p/"manifest.json").read_text("utf-8-sig"))
        records = [r for r in doc["files"] if r["path"] == "gateway.exe"]
        if (doc["app"] != "Gateway" or len(records) != 1
                or records[0]["bytes"] != exe.stat().st_size
                or records[0]["sha256"].lower() != digest):
            raise ValueError("Gateway manifest mismatch")
    return exe, digest


class Instance:
    def __init__(self, port, secret, root):
        self.port, self.secret, self.root = port, secret, root

    def api(self, method, path, body=None):
        with contextlib.closing(connection(self.port)) as conn:
            res = request(conn, method, path, body, {"x-management-token": self.secret})
            return res.read()

    def key(self, prepaid, model=MODEL):
        key = json.loads(self.api("POST", "/v1/internal/gateway/access/keys", {
            "ownerType":"user","ownerId":"fixture","resolvedProjectId":"local",
            "resolvedTenantId":"local","keyKind":"normal","publicKeyPrefix":"sk-gw",
            "displayName":"perf","metadata":{"models":[model]}}))
        self.key_id = key["id"]
        if prepaid:
            self.api("POST", f"/v1/internal/gateway/access/keys/{self.key_id}/balances/adjust",
                     {"balanceMode":"message_prepaid","remainingMessages":100000,"totalMessages":100000})
        return key["token"]

    def db(self):
        matches = list(self.root.rglob("runtime.sqlite3"))
        if len(matches) != 1:
            raise ValueError("isolated runtime database missing or ambiguous")
        return sqlite3.connect(matches[0].as_uri()+"?mode=rw", uri=True, timeout=10)

    def counters(self):
        with contextlib.closing(self.db()) as db, db:
            db.execute("CREATE TABLE bench_counts(k PRIMARY KEY,n INTEGER NOT NULL)")
            for table in ["local_balance_accounts","local_balance_inflight","request_audits","local_audit_rollups"]:
                for op in ["INSERT","UPDATE","DELETE"]:
                    k = f"{table}_{op}"
                    db.execute("INSERT INTO bench_counts VALUES (?,0)", (k,))
                    db.execute(f"CREATE TRIGGER bench_{k} AFTER {op} ON {table} BEGIN "
                               f"UPDATE bench_counts SET n=n+1 WHERE k='{k}'; END")
            db.execute("INSERT INTO bench_counts VALUES ('balance_identical',0)")
            db.execute("CREATE TRIGGER bench_balance_identical AFTER UPDATE ON local_balance_accounts "
                       "WHEN OLD.payload IS NEW.payload BEGIN "
                       "UPDATE bench_counts SET n=n+1 WHERE k='balance_identical'; END")

    def reconcile(self, expected, prepaid, counts, *, attempts=1):
        with contextlib.closing(self.db()) as db:
            n, ok = db.execute("SELECT count(*),coalesce(sum(status='completed' AND "
                "json_extract(payload,'$.routeTrace.routeAttemptCount')=? AND json_extract(payload,'$.accessKeyId')=?),0) "
                "FROM request_audits",(attempts, self.key_id)).fetchone()
            balance = json.loads(db.execute("SELECT payload FROM local_balance_accounts WHERE id=?",
                                            (self.key_id,)).fetchone()[0])
            pending = db.execute("SELECT coalesce(sum(pending),0) FROM local_balance_inflight").fetchone()[0]
            if pending:
                raise RuntimeError(f"unsettled reservations after drain: {pending}")
            if (n,ok) != (expected,expected) or balance["balanceMode"] != (
                    "message_prepaid" if prepaid else "unlimited") or (
                    prepaid and balance["remainingMessages"] != 100000-expected):
                raise RuntimeError(f"reconciliation failed: audits={n} matched={ok} expected={expected}")
            return {"completed":ok, "pending":pending, "balanceMode":balance["balanceMode"],
                    "remainingMessages":balance.get("remainingMessages"),"row_ops":
                    dict(db.execute("SELECT k,n FROM bench_counts")) if counts else None}


@contextlib.contextmanager
def instance(exe, up_port, timing, temp_parent, fault_port=None, *, desktop=True, prepare=None, tls=False,
             responses_transport=None):
    SCRATCH_ROOT.mkdir(exist_ok=True)
    temp_parent = Path(temp_parent).resolve(strict=True)
    if not temp_parent.is_relative_to(SCRATCH_ROOT):
        raise ValueError("temporary runtime must be under the local scratch directory")
    connection(up_port).close()
    if fault_port is not None:
        connection(fault_port).close()
    with tempfile.TemporaryDirectory(prefix="gateway-ingress-",dir=temp_parent) as tmp:
        root = Path(tmp).resolve()
        port, token = ephemeral(), secrets.token_hex(32)
        local = root/"local"
        local.mkdir()
        (local/"state").mkdir()
        (local/"state"/"outbound-proxy.json").write_text('{"mode":"off"}',encoding="utf-8")
        providers=[("nvidia-fixture",up_port,MODEL)]
        if fault_port:
            providers.append(("slow-fixture",fault_port,"fault-model"))
        scheme = "https" if tls else "http"
        (local/"routes.yaml").write_text("providers:\n"+"".join(
            f"  - id: {name}\n    base_url: {scheme}://{HOST}:{p}\n    api_key: fixture-only\n"
            f"    supported_models: [{model}]\n" for name,p,model in providers)+"model_routes: []\n", encoding="utf-8")
        env = {k:v for k,v in os.environ.items() if k.upper() in {
            "SYSTEMROOT","WINDIR","COMSPEC","SYSTEMDRIVE","NUMBER_OF_PROCESSORS"}}
        env.update({k:str(root) for k in ("TEMP","TMP","HOME","USERPROFILE","LOCALAPPDATA","APPDATA")})
        env.update(GATEWAY_DATA_DIR=str(root), GATEWAY_BIND_HOST=HOST, PORT=str(port),
            GATEWAY_STORAGE_MODE="local", GATEWAY_DESKTOP_MANAGED=str(int(desktop)), GATEWAY_MANAGEMENT_TOKEN=token,
            NO_PROXY="*", HTTP_PROXY="", HTTPS_PROXY="", ALL_PROXY="",
            GATEWAY_PROVIDER_CREDENTIAL_REFRESH_ENABLED="false",GATEWAY_CREDENTIAL_STOCK_MONITOR_ENABLED="false",
            GATEWAY_CREDENTIAL_POOL_AUTOMATION_ENABLED="false",GATEWAY_PERF_STAGE_TIMING=str(int(timing)))
        for key, value in (responses_transport or {}).items():
            if key not in {"GATEWAY_RESPONSES_WS_DELTA_TARGETS", "GATEWAY_RESPONSES_ZSTD_TARGETS",
                           "GATEWAY_RESPONSES_ZSTD_MIN_BYTES", "GATEWAY_MAX_BODY_RESPONSES",
                           "GATEWAY_MAX_REQUEST_BODY_BYTES", "GATEWAY_MAX_BODY_CHAT_COMPLETIONS",
                           "GATEWAY_UPSTREAM_TIMEOUT_SECS", "CODEX_CA_CERTIFICATE"}:
                raise ValueError("unexpected transport override")
            env[key] = str(value)
        gw = Instance(port, token, root)
        if prepare is not None:
            prepare(gw)
        with subprocess.Popen([str(exe)],cwd=root,env=env,stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL) as proc:
            gw.pid = proc.pid
            try:
                deadline = time.monotonic() + 15
                while time.monotonic() < deadline:
                    if proc.poll() is not None:
                        raise RuntimeError(f"gateway startup exit {proc.returncode}")
                    try:
                        gw.api("GET","/readyz")
                        break
                    except (OSError,RuntimeError):
                        time.sleep(.002 if prepare is not None else .1)
                else:
                    raise TimeoutError("gateway readiness")
                def drain():
                    gw.api("GET","/readyz")
                    reply=json.loads(gw.api("POST","/v1/internal/gateway/runtime/drain",{"reason":"perf_complete"}))
                    if not reply["draining"] or proc.wait(25) != 0:
                        raise RuntimeError("unclean drain")
                gw.drain=drain
                yield gw
                if proc.poll() is None:
                    drain()
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(20)
