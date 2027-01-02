"""Loopback-only mock origin, real Gateway process and staged Nginx/njs.

All payloads, keys and certificates are synthetic and live only in this test.
The optional Nginx log contains numeric byte counters, timing and status only.
"""
import asyncio
import contextlib
import json
from pathlib import Path
import runpy
import socket
import ssl
import subprocess
import time

from aiohttp import web, WSMsgType
import zstandard as zstd

from ingress_http import HOST, ephemeral
from ingress_instance import SCRATCH_ROOT, instance

MODEL = "gpt-fixture"
OTHER = "gpt-alternate"
CREATE = "/v1/responses"
COMPACT = CREATE + "/compact"
REPORT = "/v1/internal/gateway/analysis/traffic"
MIB = 1024 * 1024
ROOT = Path(__file__).resolve().parents[2]
NJS = ROOT / "deploy/nginx"


def dump(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode()


def body(items, *, ws=False, stream=True, **extra):
    return {**({"type": "response.create"} if ws else {}),
            "model": MODEL, "instructions": "Preserve exact context and tool results.",
            "include": ["reasoning.encrypted_content"], "store": False,
            "parallel_tool_calls": True, "stream": stream,
            "input": items, **extra}


def result(index, output):
    return {"id": f"resp_test_{index}", "object": "response", "model": MODEL,
            "status": "completed", "output": output,
            "usage": {"input_tokens": 23, "output_tokens": 4, "total_tokens": 27}}


def message(index):
    return {"type": "message", "id": f"msg_test_{index}", "role": "assistant", "status": "completed",
            "content": [{"type": "output_text", "text": f"ok {index}", "annotations": []}]}


def events(index, output):
    return [{"type": "response.created", "response": {"id": f"resp_test_{index}", "status": "in_progress"}},
            {"type": "response.output_text.delta", "delta": f"ok {index}"},
            {"type": "response.completed", "response": result(index, output)}]


def sse(event):
    return b"event: " + event["type"].encode() + b"\ndata: " + dump(event) + b"\n\n"


def providers(port, alternate=None):
    return [{"id": name, "base_url": f"http://{HOST}:{p}",
             "api_key": f"selected-{name}", "request_client_profile": "codex_cli",
             "call_flow": {"native_compact": True, "fingerprint_adapter": "codex_cli"},
             "supported_models": models}
            for name, p, models in ([("fixture", port, [MODEL, OTHER])] if not alternate else
                                    [("fixture", port, [MODEL]), ("alternate", alternate, [OTHER])])]


@contextlib.contextmanager
def gateway(args, port, *, enabled=True, alternate=None, failover=False, settings=None, secure=False,
            wait_seconds=None):
    def prepare(gw):
        routes = {"providers": providers(port, alternate), "model_routes": []}
        if secure:
            for provider in routes["providers"]:
                provider["base_url"] = provider["base_url"].replace("http://", "https://")
        if failover:
            routes["providers"][1]["supported_models"] = [MODEL]
            routes["model_routes"] = [{"pattern": MODEL, "provider_ids": ["fixture", "alternate"]}]
        if wait_seconds is not None:
            for provider in routes["providers"]:
                provider["request_wait"] = {"mode": "bounded", "total_timeout_seconds": wait_seconds}
        (gw.root / "local/routes.yaml").write_bytes(dump(routes))

    env = {"GATEWAY_MAX_BODY_RESPONSES": 128 * MIB, "GATEWAY_MAX_REQUEST_BODY_BYTES": 128 * MIB,
           "GATEWAY_MAX_BODY_CHAT_COMPLETIONS": 50 * MIB}
    if enabled:
        env.update(GATEWAY_RESPONSES_WS_DELTA_TARGETS="loopback",
                   GATEWAY_RESPONSES_ZSTD_TARGETS="loopback")
    env.update(settings or {})
    with instance(args.gateway, port, False, SCRATCH_ROOT, desktop=False, prepare=prepare,
                  responses_transport=env) as gw:
        yield gw


@contextlib.contextmanager
def edge(args, gateway_port, *, buffered=True):
    checks = runpy.run_path(str(NJS / "check-example.py"))
    options = checks["nginx_options"](args.nginx)
    module = checks["find_module"](args.njs_module, options)
    with checks["staged"](module, options) as (root, config, cert):
        site = root / "gateway-vps.conf"
        source = site.read_text("utf-8")
        port = ephemeral()
        assert HOST == "127.0.0.1"
        source = checks["loopback_example"](source, port, gateway_port)
        log = root / "counts.log"
        source = source.replace("access_log off;", f'access_log "{log}" counts;')
        if not buffered:
            source = source.replace("client_max_body_size 128m;",
                                    "client_max_body_size 128m;\n        proxy_request_buffering off;")
        site.write_text(source, encoding="utf-8")
        config.write_text(config.read_text("utf-8").replace("http {", """http {
    log_format counts '$status $request_length $bytes_sent $upstream_bytes_sent $upstream_bytes_received $request_time';"""
        ).replace("events {}", "events {worker_connections 2048;}"), encoding="utf-8")
        command = [args.nginx, "-p", str(root), "-c", str(config), "-e", "stderr"]
        tested = subprocess.run(command + ["-T"], check=True, capture_output=True)
        checks = runpy.run_path(str(NJS / "check-effective.py"))["inspect"](tested.stdout.decode())
        assert all(checks.values()), [key for key, passed in checks.items() if not passed]
        assert checks[CREATE + " requestBuffering"] == ("on" if buffered else "off")
        assert b"rate=2000r/m;" in tested.stdout and b"burst=333 nodelay;" in tested.stdout
        assert b"limit_conn gateway_vps_gateway_api_conn 200;" in tested.stdout
        tls = ssl.create_default_context(cafile=str(cert))
        tls.check_hostname = False  # Only this freshly generated certificate is trusted.
        with subprocess.Popen(command + ["-g", "daemon off; master_process off;"],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as proc:
            try:
                deadline = time.monotonic() + 8
                while True:
                    try:
                        with socket.create_connection((HOST, port), timeout=1):
                            break
                    except ConnectionRefusedError:
                        if proc.poll() is not None or time.monotonic() >= deadline:
                            raise
                        time.sleep(.025)
                yield f"https://{HOST}:{port}", tls, log, proc.pid
            finally:
                proc.terminate()
                try:
                    proc.wait(5)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(5)


@contextlib.contextmanager
def endpoint(args, gw, proxy, **options):
    if proxy:
        with edge(args, gw.port, **options) as staged:
            yield staged
    else:
        yield f"http://{HOST}:{gw.port}", True, None, None


class Origin:
    """Keep only one live request for equality checks. Never include it in reports."""
    def __init__(self):
        self.calls = self.connections = 0
        self.reset()

    def reset(self):
        self.availability_probes = 0
        self.scenario = "ok"
        self.output = None
        self.index = 0
        self.deflate = False
        self.hold = asyncio.Event()
        self.disconnected = asyncio.Event()
        self.wire = self.raw = self.download = b""
        self.headers = {}

    def capture(self, request, wire):
        self.calls += 1
        self.headers = request.headers.copy()
        self.path = request.path
        self.wire = wire
        encoding = request.headers.get("Content-Encoding", "identity")
        assert encoding in ("zstd", "identity")
        self.raw = zstd.ZstdDecompressor().decompress(wire, max_output_size=128*MIB) if encoding == "zstd" else wire
        self.document = json.loads(self.raw)
        self.download = b""
        return events(self.index, self.output if self.output is not None else [message(self.index)])

    async def stream(self, request):
        ws = web.WebSocketResponse(compress=self.deflate, max_msg_size=128 * MIB)
        await ws.prepare(request)
        self.connections += 1
        self.negotiated = bool(ws.compress)
        try:
            async for msg in ws:
                if msg.type != WSMsgType.TEXT:
                    break
                reply = self.capture(request, msg.data.encode())
                if self.scenario == "lost":
                    reply = [{"type": "error", "status": 400, "error": {
                        "code": "previous_response_not_found", "message": "State expired"}}]
                if self.scenario in {"failed", "incomplete", "cancelled"}:
                    reply[-1] = {"type": "response." + self.scenario, "response": {
                        "status": self.scenario, "id": "resp_invalid", "output": []}}
                if self.scenario == "different_id":
                    reply[-1]["response"]["id"] = "resp_conflict"
                if self.scenario == "no_id":
                    del reply[-1]["response"]["id"]
                for event in reply:
                    data = dump(event)
                    if self.scenario == "duplicate_id" and event["type"] == "response.completed":
                        data = data.replace(b'"id":', b'"id":"resp_conflict","id":', 1)
                    self.download += data
                    await ws.send_str(data.decode())
                    if self.scenario == "eof":
                        await ws.close()
                        return ws
                    if self.scenario == "hold":
                        await asyncio.wait_for(ws.receive(), 10)
                        return ws
                    if self.scenario == "quiet" and event["type"] == "response.created":
                        await asyncio.wait_for(self.hold.wait(), 415)
        finally:
            self.disconnected.set()
        return ws

    async def post(self, request):
        wire = await request.read()
        # Local runtime (only) probes its models after 8 s. These have a
        # fixed, independent input in pipeline/lifecycle.rs. Never let a probe
        # overwrite the pending turn, release a fixture hold or look like a replay.
        if len(wire) <= 4096 and "Content-Encoding" not in request.headers:
            doc = json.loads(wire)
            question = [{"role": "user", "content": [{"type": "input_text", "text": "法国的首都在哪里"}]}]
            if doc.get("input") == question and doc.get("model") in (MODEL, OTHER) and doc.get("stream") is True:
                self.availability_probes += 1
                reply = events(-1, [message(-1)])
                return web.Response(body=b"".join(map(sse, reply)), content_type="text/event-stream")
        reply = self.capture(request, wire)
        if self.scenario == "eof":
            request.transport.close()
            return web.Response()
        if self.scenario == "stall":
            await asyncio.wait_for(self.hold.wait(), 12)
        if self.scenario == "redirect":
            return web.Response(status=307, headers={"Location": CREATE})
        if self.scenario == "malformed_200":
            self.download = b'{"id":"resp_partial","output":'
            return web.Response(body=self.download, content_type="application/json")
        if self.scenario == "early_sse":
            self.download = sse({"type": "error", "error": {"code": "server_error", "message": "failed"}})
            return web.Response(body=self.download, content_type="text/event-stream")
        if self.scenario == "empty_sse":
            return web.Response(body=b"", content_type="text/event-stream")
        if self.scenario == "sse_conflict":
            failure = {"type": "response.failed", "response": {"status": "failed", "id": "resp_test_0"}}
            self.download = b"".join(map(sse, [*reply[:2], failure, reply[2]]))
            return web.Response(body=self.download, content_type="text/event-stream")
        if self.scenario in {"unsupported", "server_error", "limited"}:
            self.download = dump({"error": {"message": "fixture rejected"}})
            code = {"unsupported": 415, "server_error": 500, "limited": 429}[self.scenario]
            return web.Response(status=code, body=self.download, content_type="application/json")
        if request.path == COMPACT:
            self.download = dump({"object": "response.compaction", "output": [
                {"type": "compaction", "encrypted_content": "preserve-test-window"}]})
        elif not self.document.get("stream"):
            self.download = dump(reply[-1]["response"])
        else:
            response = web.StreamResponse(headers={"Content-Type": "text/event-stream",
                "X-Codex-Turn-State": "test-state", "Set-Cookie": "synthetic=blocked"})
            await response.prepare(request)
            if self.scenario == "failed":
                reply[-1] = {"type": "response.failed", "response": {"status": "failed", "output": []}}
            for i, event in enumerate(reply):
                if i == 2 and self.scenario in {"pause", "soak"}:
                    await asyncio.wait_for(self.hold.wait(), 415 if self.scenario == "soak" else 20)
                if i == 2 and self.scenario == "truncate":
                    request.transport.close()
                    return response
                self.download += sse(event)
                try:
                    await response.write(sse(event))
                except ConnectionResetError:
                    self.disconnected.set()
                    return response
            await response.write_eof()
            return response
        return web.Response(body=self.download, content_type="application/json")


@contextlib.asynccontextmanager
async def origin(tls=None, *, mock=None):
    mock = mock if mock is not None else Origin()
    app = web.Application(client_max_size=129*MIB)
    app.router.add_get(CREATE, mock.stream)
    app.router.add_post(CREATE, mock.post)
    app.router.add_post(COMPACT, mock.post)
    runner = web.AppRunner(app, auto_decompress=False, access_log=None, shutdown_timeout=2)
    await runner.setup()
    try:
        mock.port = ephemeral()
        await web.TCPSite(runner, HOST, mock.port, ssl_context=tls).start()
        yield mock
    finally:
        mock.hold.set()
        await runner.cleanup()
