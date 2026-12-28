"""Real Codex client, Gateway fixture catalog, synthetic loopback Responses only."""
from datetime import datetime, timezone
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import threading
import time

from codex_model_list_probe import probe


def observe(body):
    metadata = json.loads(body["client_metadata"]["x-codex-turn-metadata"])
    deadlines = []
    tool_result = False
    for item in body["input"]:
        if item.get("type") == "function_call_output" and item.get("call_id") == "test":
            tool_result = True
        tags = item.get("internal_chat_message_metadata_passthrough") or {}
        if item.get("role") != "developer" or "persistent_mode.turn_budget" not in tags.get("content_item_kinds", []):
            continue
        text = "".join(part.get("text", "") for part in item["content"])
        stamp = re.search(r"\b\d{4}-\d\d-\d\d \d\d:\d\d:\d\d UTC\b", text)
        assert stamp, "expected a rendered UTC deadline"
        deadline = datetime.strptime(stamp[0], "%Y-%m-%d %H:%M:%S UTC")
        deadlines.append(deadline.replace(tzinfo=timezone.utc).timestamp())
    return metadata["reasoning_effort"], body["reasoning"]["effort"], deadlines, tool_result


def sse(index):
    response_id = f"resp_{index}"
    if index == 1:
        # Unknown on purpose: this exercises a second request without executing a tool.
        item = {"id": "fc_mock", "type": "function_call", "call_id": "test",
                "name": "nonexistent_fixture", "arguments": "{}"}
    else:
        item = {"id": f"msg_{index}", "type": "message", "role": "assistant", "phase": "final_answer",
                "content": [{"type": "output_text", "text": "fixture complete"}]}
    events = [
        {"type": "response.created", "response": {"id": response_id}},
        {"type": "response.output_item.added", "output_index": 0, "item": item},
        {"type": "response.output_item.done", "output_index": 0, "item": item},
        {"type": "response.completed", "response": {"id": response_id, "status": "completed", "output": [item]}},
    ]
    return "".join(f"event: {e['type']}\ndata: {json.dumps(e)}\n\n" for e in events).encode()


class Handler(BaseHTTPRequestHandler):
    timeout = 5

    def log_message(self, *args):
        pass

    def do_POST(self):
        records = self.server.records
        if (self.path != "/v1/responses" or len(records) >= 3
                or self.headers.get("Authorization") != "Bearer " + os.environ["GATEWAY_FIXTURE_KEY"]):
            self.send_error(403)
            return
        size = int(self.headers.get("Content-Length", "0"))
        if not 0 < size <= 4 * 1024 * 1024 or self.headers.get("Content-Encoding"):
            self.send_error(400)
            return
        records.append(observe(json.loads(self.rfile.read(size))))
        if len(records) == 1:
            # Deadlines have second precision. Cross a second boundary so that
            # accidentally resetting the budget per request cannot pass.
            time.sleep(1.05)
        data = sse(len(records))
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


class MockResponses(HTTPServer):
    def __init__(self):
        self.records = []
        super().__init__(("127.0.0.1", 0), Handler)

    def check_turns(self, home, call, pending):
        work = home / "work"
        work.mkdir()
        start = time.time()
        for index, effort in enumerate(("persistent", "high")):
            # Separate threads: a continued thread can replay the old budget as history.
            thread = call(3 + index * 2, "thread/start", {
                "cwd": str(work), "sandbox": "read-only", "approvalPolicy": "never",
                "ephemeral": True, "model": "gpt-6.3-astra",
            })["thread"]
            turn = call(4 + index * 2, "turn/start", {
                "threadId": thread["id"], "effort": effort,
                "input": [{"type": "text", "text": "Fixture only.", "text_elements": []}],
            })["turn"]
            until = time.monotonic() + 20
            while time.monotonic() < until:
                event = pending.get(timeout=max(.1, until - time.monotonic()))
                if event is None or event.get("method") == "error":
                    raise RuntimeError("app-server failed the synthetic turn")
                if event.get("method") == "turn/completed" and event["params"]["turn"]["id"] == turn["id"]:
                    assert event["params"]["turn"]["status"] == "completed"
                    break
            else:
                raise TimeoutError("turn/completed")
        first, followup, fixed = self.records
        deadline, = first[2]
        assert start - 2 <= deadline - 86400 <= time.time() + 2, "expected 24 hours from turn start"
        assert first == ("persistent", "disabled", [deadline], False)
        assert followup == ("persistent", "disabled", [deadline], True)
        assert fixed == ("high", "high", [], False)
        print("Persistent: 24-hour UTC deadline retained after tool response; high: no budget")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="gateway-turn-") as folder, MockResponses() as server:
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            probe(sys.argv[1], Path(folder), mock=server)
        finally:
            server.shutdown()
            worker.join(timeout=5)
