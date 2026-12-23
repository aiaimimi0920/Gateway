"""Loopback HTTP/1.1 fixture and load generator. Never follows redirects."""
import concurrent.futures
import contextlib
import http.client
import json
import math
import socket
import statistics
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


HOST = "127.0.0.1"
MODEL = "nvidia-test"
PATH = "/v1/chat/completions"
USAGE = dict(prompt_tokens=2, completion_tokens=3, total_tokens=5)


def connection(port):
    if not 0 < port < 65536 or port == 4200:
        raise ValueError("unsafe port")
    return http.client.HTTPConnection(HOST, port, timeout=20)


def ephemeral():
    with socket.socket() as sock:
        sock.bind((HOST, 0))
        port = sock.getsockname()[1]
    return port if port != 4200 else ephemeral()


def request(conn, method, path, body=None, headers=None):
    conn.request(method, path, json.dumps(body) if body is not None else None,
                 {"Content-Type": "application/json", **(headers or {})})
    res = conn.getresponse()
    if not 200 <= res.status < 300:
        try:
            err = json.loads(res.read(8192)).get("error", {})
            code = err.get("code") if isinstance(err,dict) else None
        except ValueError:
            code = None
        raise RuntimeError(f"{method} {path}: HTTP {res.status} ({code})")
    return res


class Fixture(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def do_POST(self):
        if self.path not in (PATH, "/chat/completions"):
            self.send_error(404)
            return
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        with self.server.lock:
            self.server.calls += 1
        self.connection.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        obj = {"id": "chatcmpl-fixture", "model": MODEL, "object": "chat.completion"}
        fault=getattr(self.server,"fault",None)
        if fault and data["messages"][-1]["content"]=="retry":
            fault["rejected"].set()
            self.send_response(429)
            self.send_header("Retry-After","1")
            self.send_header("Content-Type","application/json")
            payload=b'{"error":{"message":"fixture busy","type":"rate_limit_error"}}'
            self.send_header("Content-Length",str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)
            return
        self.send_response(200)
        if not data.get("stream"):
            payload = json.dumps({**obj, "choices": [{"index": 0, "message": {
                "role": "assistant", "content": "ok"}, "finish_reason": "stop"}], "usage": USAGE}).encode()
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)
            return
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Transfer-Encoding", "chunked")
        self.end_headers()
        obj["object"] += ".chunk"
        for i, delta in enumerate([{"role": "assistant"}, {"content": "ok"}, {}]):
            if i == 1:
                time.sleep(.008)
            event = {**obj, "choices": [{"index": 0, "delta": delta,
                                          "finish_reason": "stop" if i == 2 else None}]}
            if i == 2:
                event["usage"] = USAGE
            self.chunk("data: " + json.dumps(event) + "\n\n")
            if i==1 and fault and data["messages"][-1]["content"]=="slow":
                fault["streaming"].set()
                if not fault["release"].wait(20):
                    raise TimeoutError("slow fixture never released")
        self.chunk("data: [DONE]\n\n")
        self.wfile.write(b"0\r\n\r\n")

    def chunk(self, data):
        buf = data.encode()
        self.wfile.write(f"{len(buf):x}\r\n".encode() + buf + b"\r\n")
        self.wfile.flush()


@contextlib.contextmanager
def upstream(handler=Fixture):
    class Server(ThreadingHTTPServer):
        request_queue_size = 64
        def handle_error(self, req, client_address):
            # Normal when the slow caller closes its socket before the fixture sends FIN.
            if not isinstance(sys.exc_info()[1], (BrokenPipeError,ConnectionResetError,ConnectionAbortedError)):
                super().handle_error(req,client_address)
    with Server((HOST, 0), handler) as server:
        if server.server_port == 4200:
            raise RuntimeError("reserved port")
        server.lock, server.calls = threading.Lock(), 0
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield server
        finally:
            server.shutdown()
            thread.join()


def sample(conn, key, stream, due=None):
    start = due if due is not None else time.perf_counter()
    res = request(conn, "POST", PATH, {"model": MODEL, "messages": [
        {"role": "user", "content": "hello"}], "stream": stream},
        {"Authorization": f"Bearer {key}"})
    header = time.perf_counter()
    if stream:
        content, done = None, False
        for line in res:
            if line.strip() == b"data: [DONE]":
                done = True
            elif line.startswith(b"data:"):
                event = json.loads(line[5:])
                for choice in event.get("choices", []):
                    if choice.get("delta", {}).get("content") == "ok" and content is None:
                        content = time.perf_counter()
        if not done or content is None:
            raise RuntimeError("invalid SSE completion")
    else:
        if json.load(res)["choices"][0]["message"]["content"] != "ok":
            raise RuntimeError("invalid JSON completion")
        content = time.perf_counter()
    return [(v-start)*1000 for v in (header, content, time.perf_counter())]


def load(port, key, stream, workers, n, rate=0):
    local, conns = threading.local(), []
    def run(due):
        if not hasattr(local, "conn"):
            local.conn = connection(port)
            conns.append(local.conn)
        return sample(local.conn, key, stream, due)
    try:
        with concurrent.futures.ThreadPoolExecutor(workers) as pool:
            barrier = threading.Barrier(workers,timeout=25)
            def warm():
                barrier.wait()
                return run(None)
            cold = [job.result() for job in [pool.submit(warm) for _ in range(workers)]]
            start = time.perf_counter()
            jobs = []
            for i in range(n):
                due = start+i/rate if rate else None
                if due is not None:
                    time.sleep(max(0, due-time.perf_counter()))
                jobs.append(pool.submit(run, due))
            samples = [j.result() for j in jobs]
            elapsed = time.perf_counter()-start
        summary = {}
        for name, values in zip(("header","content","total"), zip(*samples)):
            summary[name+"_ms"] = {"p50": statistics.median(values),
                                   "p95": sorted(values)[math.ceil(.95*n)-1]}
        return {**summary, "requests": n, "cold_requests":workers,
                "cold_total_ms": [row[-1] for row in cold], "rps": n/elapsed}
    finally:
        for conn in conns:
            conn.close()
