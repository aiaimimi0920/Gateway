"""Loopback checks for native retry ownership and post-handoff stream failure."""
import argparse
import contextlib
import http.client
import json
import threading
from pathlib import Path

from ingress_http import connection, upstream
from ingress_instance import binary, instance, SCRATCH_ROOT
from responses_fixture import Native, body, buffered_reply, usage


class Fault(Native):
    def do_POST(self):
        mock = self.server
        with mock.lock:
            first = mock.calls == 0
            if first:
                mock.calls += 1
        if not first:
            # A retry is checked byte-for-byte by the normal mock as well.
            return super().do_POST()
        if (self.path not in ("/v1/responses", "/responses")
                or int(self.headers["Content-Length"]) != len(mock.payload)
                or self.rfile.read(len(mock.payload)) != mock.payload):
            self.send_error(400, "wire mismatch")
            return
        if mock.buffered:
            self.send_response(429)
            self.send_header("Retry-After", "1")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Transfer-Encoding", "chunked")
        self.end_headers()
        self.chunk('event: response.created\ndata: {"type":"response.created",'
                   '"response":{"id":"resp_fixture","status":"in_progress"}}\n\n')
        self.chunk('event: response.output_text.delta\ndata: '
                   '{"type":"response.output_text.delta","delta":"ok"}\n\n')
        # Only disconnect after the public caller has actually read the delta.
        if not mock.visible.wait(10):
            raise TimeoutError("delta never became visible")
        self.chunk('event: response.completed\ndata: {"type":"response.compl')
        self.close_connection = True  # No final HTTP chunk or complete terminal frame.


def check(exe, buffered):
    size = 840000
    with upstream(Fault) as mock, instance(exe, mock.server_port, False, SCRATCH_ROOT, desktop=False) as gw:
        mock.buffered, mock.visible = buffered, threading.Event()
        mock.payload, mock.frames, mock.hold = body(size, buffered=buffered), 1, None
        key = gw.key(True)
        with contextlib.closing(connection(gw.port)) as conn:
            conn.request("POST", "/v1/responses", mock.payload, {
                "Content-Type": "application/json", "Authorization": "Bearer " + key})
            with conn.getresponse() as res:
                if res.status != 200:
                    raise RuntimeError(f"native fault: HTTP {res.status} attempts={mock.calls}")
                if buffered:
                    reply = json.loads(res.read())
                    if reply != buffered_reply(size, reply["fixture_arrival_ns"]):
                        raise RuntimeError("unexpected retry result")
                else:
                    try:
                        for line in res:
                            if b'"delta":"ok"' in line:
                                if mock.visible.is_set():
                                    raise RuntimeError("duplicate visible delta")
                                mock.visible.set()
                            if b'"type":"response.completed"' in line:
                                raise RuntimeError("invented terminal success")
                    except (http.client.IncompleteRead, ConnectionResetError):
                        pass
                    if not mock.visible.is_set():
                        raise RuntimeError("missing visible delta")
        gw.drain()
        with contextlib.closing(gw.db()) as db:
            rows = db.execute("SELECT status,json_extract(payload,'$.routeTrace.routeAttemptCount'),"
                              "json_extract(payload,'$.totalTokens'),json_extract(payload,'$.cacheReadInputTokens') "
                              "FROM request_audits WHERE json_extract(payload,'$.accessKeyId')=?", (gw.key_id,)).fetchall()
            count = db.execute("SELECT count(*) FROM request_audits").fetchone()[0]
            balance = db.execute("SELECT json_extract(payload,'$.remainingMessages') FROM local_balance_accounts "
                                 "WHERE id=?", (gw.key_id,)).fetchone()[0]
            pending = db.execute("SELECT coalesce(sum(pending),0) FROM local_balance_inflight").fetchone()[0]
        u = usage(size)
        expected = ("completed", 2, u["total_tokens"], u["input_tokens_details"]["cached_tokens"]) if buffered else (
            "failed", 1, None, None)
        if (count != 1 or rows != [expected] or mock.calls != expected[1]
                or balance != 100000 - int(buffered) or pending):
            raise RuntimeError(f"native reconciliation: {count=} {rows=} {mock.calls=} {balance=} {pending=}")
        return {"buffered": buffered, "attempts": mock.calls, "audit": rows[0], "remaining": balance,
                "pending": pending, "clean_drain": True}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    path, digest = binary(parser.parse_args().binary)
    for mode in (True, False):
        print(json.dumps({"sha256": digest, **check(path, mode)}), flush=True)
