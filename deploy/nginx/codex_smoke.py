"""Loopback-only TLS integration test for the actual staged Nginx/njs template."""
import base64
import hashlib
import http.client
import json
import os
import socket
import ssl
import subprocess
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


HEADERS = {
    "Authorization": "Bearer fixture",
    "session_id": "session-test",
    "X-Codex-Turn-State": "turn-test",
    "X-Codex-Routing-Hint": "hint-test",
    "X-Codex-Turn-Metadata": '{"reasoning_effort":"persistent"}',
    "X-Codex-Beta-Features": "fixture",
    "Cookie": "blocked=1",
    "X-Unreviewed": "blocked",
}
ERROR = b'{"type":"error","status":409,"error":{"code":"websocket_reconnect_required"}}'


class Fixture(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def reply(self, status, body, content_type="application/json"):
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("X-Codex-Turn-State", "turn-next")
        self.send_header("X-Codex-Routing-Hint", "hint-next")
        self.send_header("Set-Cookie", "blocked=1")
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        body = self.rfile.read(int(self.headers["Content-Length"]))
        self.server.requests.append((self.path, self.headers, body))
        if self.path.endswith("compact"):
            self.reply(200, b'{"object":"response.compaction"}')
        elif body == b'{}':
            self.reply(409, ERROR)
        else:
            self.reply(200, b'data: {"type":"response.completed","response":{"service_tier":"default"}}\n\n',
                       "text/event-stream")

    def do_GET(self):
        if not self.headers.get("Upgrade"):
            self.server.requests.append((self.path, self.headers, None))
            self.reply(200, b'{"models":[]}')
            return
        self.connection.settimeout(5)
        key = self.headers["Sec-WebSocket-Key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        accept = base64.b64encode(hashlib.sha1(key.encode()).digest()).decode()
        self.send_response(101)
        self.send_header("Connection", "Upgrade")
        self.send_header("Upgrade", "websocket")
        self.send_header("Sec-WebSocket-Accept", accept)
        self.end_headers()
        opcode, length = self.rfile.read(2)
        assert opcode == 0x81 and 128 <= length < 254
        mask = self.rfile.read(4)
        body = bytes(b ^ mask[i % 4] for i, b in enumerate(self.rfile.read(length - 128)))
        self.server.requests.append((self.path, self.headers, body))
        self.wfile.write(b"\x89\x00" + bytes([0x81, len(ERROR)]) + ERROR)
        self.close_connection = True


def check_request(server, path, body):
    actual_path, headers, received = server.requests[-1]
    assert (actual_path, received) == (path, body)
    assert headers["Authorization"] == HEADERS["Authorization"]
    assert "Cookie" not in headers and "X-Unreviewed" not in headers
    if body is not None:
        assert headers.get_all("session-id") == ["session-test"]
        for name, value in HEADERS.items():
            if name.startswith("X-Codex-"):
                assert headers[name] == value, name


def exercise(server, port, context):
    def request(path, body=None, status=200, headers=HEADERS):
        conn = http.client.HTTPSConnection("127.0.0.1", port, context=context, timeout=5)
        try:
            conn.request("GET" if body is None else "POST", path, body, headers)
            reply = conn.getresponse()
            data = reply.read()
            assert reply.status == status, (path, reply.status, data)
            if status != 400:
                check_request(server, path, body)
                assert reply.getheader("X-Codex-Turn-State") == "turn-next"
                assert reply.getheader("X-Codex-Routing-Hint") == "hint-next"
                assert reply.getheader("Set-Cookie") is None
            return data
        finally:
            conn.close()

    for version in ["0.155.1", "0.180.0-alpha.5.1"]:
        assert json.loads(request("/v1/models?client_version=" + version)) == {"models": []}
    for speed in ["fast", "priority", "ultrafast"]:
        body = json.dumps({"service_tier": speed, "reasoning": {"effort": "persistent"},
                           "previous_response_id": "resp_test", "stream": True}).encode()
        assert b'"service_tier":"default"' in request("/v1/responses", body)
    request("/v1/responses/compact", b'{"service_tier":"fast","input":[]}')
    assert request("/v1/responses", b'{}', 409) == ERROR
    request("/v1/responses", b'{}', 400, {**HEADERS, "session-id": "conflict"})
    assert len(server.requests) == 7

    with (socket.create_connection(("127.0.0.1", port), timeout=5) as raw,
          context.wrap_socket(raw, server_hostname="gateway.example.com") as ws,
          ws.makefile("rb") as stream):
        headers = {**HEADERS, "Host": "gateway.example.com", "Connection": "Upgrade", "Upgrade": "websocket",
                   "Sec-WebSocket-Version": "13", "Sec-WebSocket-Key": base64.b64encode(os.urandom(16)).decode()}
        lines = ["GET /v1/responses HTTP/1.1", *(f"{k}: {v}" for k, v in headers.items()), "", ""]
        ws.sendall("\r\n".join(lines).encode())
        assert stream.readline().startswith(b"HTTP/1.1 101 ")
        assert http.client.parse_headers(stream).get("Sec-WebSocket-Accept")
        body = b'{"type":"response.create","service_tier":"ultrafast","previous_response_id":"resp_test"}'
        mask = os.urandom(4)
        ws.sendall(bytes([0x81, 128 + len(body)]) + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(body)))
        assert stream.read(4) == bytes([0x89, 0, 0x81, len(ERROR)])
        assert stream.read(len(ERROR)) == ERROR
        check_request(server, "/v1/responses", body)
        assert len(server.requests) == 8


def run(nginx, root, config, cert):
    if not __debug__:
        raise ValueError("Smoke assertions require Python without -O")
    with ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server:
        server.requests = []
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        path = root / "gateway-vps.conf"
        text = path.read_text(encoding="utf-8")
        assert text.count("listen 443 ssl;") == 1 and "127.0.0.1:4200" in text
        text = text.replace("listen 443 ssl;", f"listen 127.0.0.1:{port} ssl;")
        path.write_text(text.replace("127.0.0.1:4200", f"127.0.0.1:{server.server_port}"), encoding="utf-8")
        # Simulate a site-wide error page. Our locations must preserve the JSON instead.
        config.write_text(config.read_text(encoding="utf-8").replace("http {", "http {\n    proxy_intercept_errors on;\n    error_page 409 = /intercepted;"), encoding="utf-8")
        context = ssl.create_default_context(cafile=str(cert))
        context.check_hostname = False  # Trust only this generated fixture certificate on loopback.
        with subprocess.Popen([nginx, "-p", str(root), "-c", str(config), "-e", "stderr", "-g", "daemon off;"]) as proc:
            worker = threading.Thread(target=server.serve_forever, daemon=True)
            worker.start()
            try:
                deadline = time.monotonic() + 5
                while True:
                    try:
                        with socket.create_connection(("127.0.0.1", port), timeout=1):
                            break
                    except ConnectionRefusedError:
                        if proc.poll() is not None or time.monotonic() >= deadline:
                            raise
                        time.sleep(0.05)
                exercise(server, port, context)
                print("Codex TLS proxy: models, tiers, SSE, compact, 409, session conflict, WS ping/error passed")
            finally:
                proc.terminate()
                server.shutdown()
                worker.join(5)
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
