"""Two independent access keys/accounts, controlled retry, slow SSE and cancellation."""
import concurrent.futures
import contextlib
import http.client
import json
import threading
import time

from ingress_http import connection, PATH, sample, upstream
from ingress_instance import instance


def check_rate_limit_scope(gw):
    # The mock signals before writing HTTP headers. Wait for the Gateway's own
    # circuit observation, not just the socket write, before sending healthy work.
    deadline = time.monotonic() + 5
    while True:
        report = json.loads(gw.api("GET", "/v1/internal/gateway/site-health"))
        if report["gateway_network"]["epoch"] != 0:
            raise RuntimeError("provider 429 started a process-wide egress incident")
        if any(row["key"]["provider"] == "slow-fixture" and row["status"] == "cooling"
               and row["retry_after_ms"] > 0 for row in report["model_circuits"]):
            return
        if time.monotonic() >= deadline:
            raise RuntimeError("provider 429 did not enter scoped cooldown")
        time.sleep(.01)


def verify(exe, parent, *, check_isolation=False, desktop=True):
    events={k:threading.Event() for k in ("release","streaming","rejected")}
    with upstream() as healthy, upstream() as disturbed, instance(
            exe,healthy.server_port,True,parent,disturbed.server_port,desktop=desktop) as gw:
        disturbed.fault=events
        good=gw.key(True)
        good_id=gw.key_id
        bad=gw.key(True,"fault-model")
        bad_id=gw.key_id
        def begin(conn,msg,stream):
            conn.request("POST",PATH,json.dumps({"model":"fault-model",
                "messages":[{"role":"user","content":msg}],"stream":stream}),
                {"Content-Type":"application/json","Authorization":"Bearer "+bad})
            return conn.getresponse()
        def retry():
            with contextlib.closing(connection(gw.port)) as conn:
                res=begin(conn,"retry",False)
                res.read()
                return res.status
        with concurrent.futures.ThreadPoolExecutor(1) as tasks, contextlib.closing(
                connection(gw.port)) as client, contextlib.closing(connection(gw.port)) as short:
            try:
                with begin(client,"slow",True) as active:
                    if active.status!=200 or not events["streaming"].wait(5):
                        raise RuntimeError("slow SSE was not admitted")
                    for line in active:
                        if line.startswith(b"data:") and any(
                                c.get("delta",{}).get("content")=="ok"
                                for c in json.loads(line[5:]).get("choices",[])):
                            break
                    pending=tasks.submit(retry)
                    if not events["rejected"].wait(7):
                        raise RuntimeError("did not observe controlled 429")
                    if check_isolation:
                        check_rate_limit_scope(gw)
                    # The upstream cannot finish the disturbed stream until we signal it.
                    short_times=[sample(short,good,False)[-1] for _ in range(4)]
                client.close()
                # Observe cancellation before allowing the mock to send EOF.
                for _ in range(100):
                    with contextlib.closing(gw.db()) as db:
                        cancelled=db.execute("SELECT count(*) FROM request_audits WHERE status='cancelled'").fetchone()[0]
                    if cancelled:
                        break
                    time.sleep(.025)
                if not cancelled:
                    raise RuntimeError("caller disconnect not observed")
            finally:
                events["release"].set()
            status=pending.result(timeout=30)
        if status not in (429,503):
            raise RuntimeError(f"unexpected terminal HTTP {status}")
        if check_isolation:
            report = json.loads(gw.api("GET", "/v1/internal/gateway/site-health"))
            if report["gateway_network"]["epoch"] != 0:
                raise RuntimeError("retry opened a process-wide egress incident")
        metrics=gw.api("GET","/metrics").decode().splitlines()
        active=[int(s.split()[-1]) for s in metrics if s.startswith("gateway_aimd_active_count{")]
        slots=[int(s.split()[-1]) for s in metrics if s.startswith("gateway_perf_recovery_slots ")]
        gw.drain()
        with contextlib.closing(gw.db()) as db:
            rows=db.execute("SELECT status,json_extract(payload,'$.accessKeyId'),"
                            "json_extract(payload,'$.routeTrace.routeAttemptCount') FROM request_audits").fetchall()
            balance=lambda key:json.loads(db.execute("SELECT payload FROM local_balance_accounts WHERE id=?",
                                                     (key,)).fetchone()[0])["remainingMessages"]
            errors=[(s,n) for s,k,n in rows if k==bad_id]
            if not (len(rows)==6 and rows.count(("completed",good_id,1))==4
                    and sorted(s for s,n in errors)==["cancelled","failed"]
                    and all(1<=n<=6 for _,n in errors) and sum(n for _,n in errors)==disturbed.calls
                    and healthy.calls==4 and balance(good_id)==99996):
                raise RuntimeError("fault-mix audit/budget/healthy billing mismatch")
            if balance(bad_id)!=100000:
                raise RuntimeError(f"disturbed remaining credit {balance(bad_id)}; terminal audits {errors}")
        if len(active)!=2 or any(active) or slots!=[0]:
            raise RuntimeError(f"admission capacity not released: active={active} slots={slots}")
        return {"healthy_ms":short_times,"healthy_calls":4,"disturbed_calls":disturbed.calls,
                "terminal_status":status,"fault_audits":errors,"healthy_remaining":99996,
                "disturbed_remaining":100000,"active":active,"recovery_slots":0,"clean_drain":True}
