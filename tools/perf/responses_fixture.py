"""Native Responses loopback fixture. Synthetic inputs only; never store bodies in results."""
import concurrent.futures
import contextlib
import json
import math
import socket
import threading
import time

from ingress_http import Fixture, MODEL, connection


def body(size, trigger=False):
    # Include caller-owned defaults and noncanonical spacing: a re-encode is observable.
    doc = {"model": MODEL, "stream": True, "store": False, "parallel_tool_calls": True,
           "include": ["reasoning.encrypted_content"], "instructions": "",
           "prompt_cache_key": "synthetic-prefix", "input": [
               {"role": "user", "content": [{"type": "input_text", "text": ""}]}]}
    if trigger:
        doc["input"].append({"type": "compaction_trigger"})
    prefix, suffix = json.dumps(doc).encode().split(b'"text": ""')
    prefix += b'"text": "'
    suffix = b'"' + suffix
    length = size - len(prefix) - len(suffix)
    if length < 0:
        raise ValueError("fixture too small")
    return prefix + (b"abcd 1234 xyz! " * (length // 15 + 1))[:length] + suffix


def usage(size):
    tokens = size // 4
    return {"input_tokens": tokens, "output_tokens": 3, "total_tokens": tokens + 3,
            "input_tokens_details": {"cached_tokens": tokens // 2}}


class Native(Fixture):
    def do_POST(self):
        if self.path not in ("/v1/responses", "/responses"):
            return super().do_POST()
        mock = self.server
        length = int(self.headers["Content-Length"])
        if length != len(mock.payload) or self.rfile.read(length) != mock.payload:
            self.send_error(400, "wire mismatch")
            return
        arrived = time.perf_counter_ns()
        with mock.lock:
            mock.calls += 1
            mock.ports.add(self.client_address[1])
        if mock.hold:
            mock.hold.wait()
        self.connection.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Transfer-Encoding", "chunked")
        self.send_header("X-Fixture", "loopback")
        self.end_headers()
        def emit(kind, **fields):
            event = json.dumps({"type": kind, **fields})
            self.chunk(f"event: {kind}\ndata: {event}\n\n")
        emit("response.created", response={"id": "resp_fixture", "status": "in_progress"})
        for _ in range(mock.frames):
            emit("response.output_text.delta", delta="ok")
        emit("response.completed", response={"id": "resp_fixture", "status": "completed",
            "usage": usage(length), "output": []}, fixture_arrival_ns=arrived)
        self.wfile.write(b"0\r\n\r\n")


def percentiles(values):
    ordered = sorted(values)
    return {f"p{p}": round(ordered[math.ceil(len(ordered)*p/100)-1], 3) for p in (50, 95, 99)}


def wave(gw, mock, key, workers, count, rate=0, slow=False):
    with mock.lock:
        mock.ports.clear()
    local = threading.local()
    conns = []
    gate = threading.Barrier(workers, timeout=20)
    def one(due=None):
        if not hasattr(local, "conn"):
            local.conn = connection(gw.port)
            conns.append(local.conn)
            gate.wait()
        start = time.perf_counter_ns()
        local.conn.request("POST", "/v1/responses", mock.payload, {
            "Content-Type": "application/json", "Authorization": "Bearer " + key})
        res = local.conn.getresponse()
        if res.status != 200:
            raise RuntimeError(f"Responses HTTP {res.status}")
        header = time.perf_counter_ns()
        content = arrival = None
        frames = 0
        for line in res:
            if not line.startswith(b"data:"):
                continue
            event = json.loads(line[5:])
            if event["type"] == "response.output_text.delta":
                if event["delta"] != "ok":
                    raise ValueError("invalid delta")
                content = content or time.perf_counter_ns()
                frames += 1
                if slow and frames % 32 == 0:
                    time.sleep(.005)
            elif event["type"] == "response.completed":
                if arrival or event["response"]["usage"] != usage(len(mock.payload)):
                    raise ValueError("invalid usage or duplicate terminal")
                arrival = event["fixture_arrival_ns"]
        if not arrival or not content or frames != mock.frames:
            raise ValueError("incomplete Responses SSE")
        return [(t-(due or start))/1e6 for t in (start, arrival, header, content, time.perf_counter_ns())]

    with contextlib.ExitStack() as cleanup:
        cleanup.callback(lambda: [c.close() for c in conns])
        with concurrent.futures.ThreadPoolExecutor(workers) as pool:
            cold = [f.result() for f in [pool.submit(one) for _ in range(workers)]]
            mock.hold = None
            cold_connections = len(mock.ports)
            start = time.perf_counter_ns()
            jobs = []
            peak_pending = 0
            pending = set()
            for i in range(count):
                due = start + i*1_000_000_000//rate if rate else None
                if due:
                    time.sleep(max(0, (due-time.perf_counter_ns())/1e9))
                    pending = {job for job in pending if not job.done()}
                    peak_pending = max(peak_pending, len(pending))
                jobs.append(pool.submit(one, due))
                if rate:
                    pending.add(jobs[-1])
            rows = [j.result() for j in jobs]
            elapsed = (time.perf_counter_ns()-start)/1e9
    fields = ["dispatch_lag", "mock_received", "header", "content", "eof"]
    def summary(samples):
        return {k: percentiles(v) for k, v in zip(fields, zip(*samples))}
    return {"cold_ms": summary(cold), "warm_ms": summary(rows), "ok": len(rows),
            "good_rps": count/elapsed, "peak_previous_pending": peak_pending if rate else None,
            "cold_upstream_connections": cold_connections,
            "new_warm_connections": len(mock.ports)-cold_connections}
