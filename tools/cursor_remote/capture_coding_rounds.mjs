// No model calls. Inspect the installed CLI's exact two-round function protocol.
import fs from "node:fs";
import path from "node:path";
import http from "node:http";
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { codingClient } from "./coding_client.mjs";
import { clientScratch } from "../workspace-scratch.mjs";

const thinking = { type: "reasoning", id: "rs_cursor_fixture", summary: [], status: "completed",
  content: [{ type: "reasoning_text", text: " \r\n公开🤖<&amp;>\t" }] };
const finalText = "Local shape complete.";
const workspace = path.join(clientScratch(), `cursor-coding-shape-${randomUUID()}`);
fs.mkdirSync(workspace, { recursive: true });
let count = 0;
const bodies = [];
const server = http.createServer((req, res) => {
  const chunks = []; let size = 0;
  req.on("data", (b) => { if ((size += b.length) > 512 * 1024) req.destroy(); else chunks.push(b); });
  req.on("end", () => {
    if (req.url !== "/v1/responses" || count >= 2) { res.writeHead(400); res.end(); return; }
    const body = JSON.parse(Buffer.concat(chunks));
    bodies.push(body); count++;
    fs.writeFileSync(path.join(workspace, `request-${count}.json`), JSON.stringify(body, null, 2), "utf8");
    const item = count === 1 ? { type: "function_call", id: "fc_fixture", call_id: "call_fixture",
      name: "exec_command", arguments: JSON.stringify({
        cmd: "if (Test-Path Env:CURSOR_ACCEPTANCE_LOCAL_KEY) { throw 'fixture_key_leaked' }; Write-Output CURSOR_SHAPE_OK", login: false,
        yield_time_ms: 30000 }),
      status: "completed" }
      : { type: "message", id: "msg_fixture", role: "assistant", status: "completed",
        content: [{ type: "output_text", text: finalText, annotations: [] }] };
    const output = count === 1 ? [thinking, { type: "message", id: "msg_prelude", role: "assistant",
      status: "completed", phase: "commentary", content: [{ type: "output_text", text: "Checking shell.", annotations: [] }] }, item] : [item];
    const response = { id: `resp_fixture_${count}`, object: "response", model: "cursor-personal",
      status: "completed", output };
    const events = [
      { type: "response.created", response: { ...response, status: "in_progress", output: [] } },
      ...output.flatMap((i, index) => [
        { type: "response.output_item.added", output_index: index, item: { ...i, status: "in_progress" } },
        { type: "response.output_item.done", output_index: index, item: i }]),
      { type: "response.completed", response },
    ];
    res.writeHead(200, { "content-type": "text/event-stream" });
    res.end(events.map((e) => `event: ${e.type}\ndata: ${JSON.stringify(e)}\n\n`).join(""));
  });
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
try {
  const result = await codingClient({ codex: process.argv[2], base: `http://127.0.0.1:${server.address().port}`,
    workspace, token: "local_fixture", timeoutMs: 45000, prompt: "Print CURSOR_SHAPE_OK using the local shell. Do not read or modify any file." });
  const echo = bodies[1]?.input?.filter((i) => i.type === "reasoning");
  const returned = bodies[1]?.input?.filter((i) => i.type === "function_call_output");
  let exactHistory = false;
  try {
    assert.deepEqual(echo, [{ type: "reasoning", id: thinking.id, summary: [],
      content: thinking.content, encrypted_content: null }]);
    assert.equal(returned.length, 1);
    assert.equal(returned[0].call_id, "call_fixture");
    assert.match(returned[0].output, /^Process exited with code 0$/m);
    assert.match(returned[0].output, /^CURSOR_SHAPE_OK\r?$/m);
    exactHistory = true;
  } catch { /* Report the exact-wire failure without pretending CLI exit is proof. */ }
  const finalReply = result.events.some((e) => e.type === "item.completed" &&
    e.item?.type === "agent_message" && e.item.text === finalText);
  const passed = count === 2 && result.exitCode === 0 && !result.bounded && !result.sawReconnect &&
    exactHistory && finalReply && result.events.filter((e) => e.type === "turn.completed").length === 1 &&
    !result.events.some((e) => e.type === "error" || e.type === "turn.failed");
  const summary = { workspace, count, ...result, exactHistory, finalReply, passed,
    requestShapes: bodies.map((b) => ({ tools: b.tools?.map((t) => ({ type: t.type, name: t.name, strict: t.strict })),
      items: b.input?.map((i) => ({ type: i.type, role: i.role, keys: Object.keys(i),
        ...(i.type === "function_call_output" ? { output: i.output } : {}) })) })) };
  fs.writeFileSync(path.join(workspace, "result.json"), JSON.stringify(summary, null, 2), "utf8");
  console.log(JSON.stringify(summary));
  if (!passed) process.exitCode = 1;
} finally { server.closeAllConnections(); await new Promise((r) => server.close(r)); }
