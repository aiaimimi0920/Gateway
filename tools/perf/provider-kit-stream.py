"""Windows loopback fixture. Usage: python tools/perf/provider-kit-stream.py PROBE.exe"""
import ctypes
from ctypes import wintypes
import http.server
import json
import socket
import statistics
import subprocess
import sys
import threading


BODY = b"data: " + b"x" * 65536 + b"\n\ndata: [DONE]\n\n"


class Fixture(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def setup(self):
        super().setup()
        self.connection.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)

    def do_GET(self):
        assert self.path == "/fixture"
        self.send_response(200)
        self.send_header("Content-Length", str(len(BODY)))
        self.end_headers()
        self.wfile.write(BODY)

    def log_message(self, *_):
        pass


class Counters(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
        (key, ctypes.c_size_t) for key in
        ("peak_ws", "ws", "peak_paged", "paged", "peak_nonpaged", "nonpaged", "page", "peak_page")
    ]


def measure(exe, port):
    with subprocess.Popen([exe, str(port)], stdout=subprocess.PIPE, text=True) as proc:
        handle = wintypes.HANDLE(int(proc._handle))
        rows, rss = [], []
        mem = Counters()
        mem.cb = ctypes.sizeof(mem)
        for line in proc.stdout:
            i, first, end = map(int, line.split())
            assert i == len(rows)
            rows.append((i, first, end))
            if ctypes.windll.psapi.GetProcessMemoryInfo(handle, ctypes.byref(mem), mem.cb):
                rss.append((i, mem.ws, mem.peak_ws))
        assert proc.wait(timeout=10) == 0 and len(rows) == 96
        times = [ctypes.c_ulonglong() for _ in range(4)]
        if not ctypes.windll.kernel32.GetProcessTimes(handle, *(ctypes.byref(t) for t in times)):
            raise ctypes.WinError()
        return dict(rows_ns=rows, cpu_ms=sum(t.value for t in times[2:]) / 10000,
                    peak_ws=max(x[2] for x in rss),
                    tail_ws=statistics.median(ws for i, ws, _ in rss if i >= 72))


if __name__ == "__main__":
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            print(json.dumps([measure(sys.argv[1], server.server_port) for _ in range(5)]))
        finally:
            server.shutdown()
