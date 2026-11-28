import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { spawn } from "node:child_process";
import { PassThrough } from "node:stream";
import { duplexWriter } from "../../tools/cursor_remote/duplex_writer.mjs";

const bootstrap = fs.readFileSync(new URL("../../tools/cursor_remote/runtime_bootstrap.mjs", import.meta.url), "utf8");
const worker = `export async function execute(input,{authorize,sent,tool,continued}) {
  await authorize();sent();const result=await tool({callId:"one",name:"echo",arguments:"{}",text:"",requestedModel:"default"});
  if(result.command!=="continue"||result.callId!=="one")throw new Error("wrong result");
  continued();return {text:result.output,requestedModel:"default"}; }`;
async function fixture(reply) {
  const child = spawn(process.execPath, ["--input-type=module", "--eval", bootstrap],
    { windowsHide: true, env: { SystemRoot: process.env.SystemRoot ?? "" }, stdio: ["pipe", "pipe", "pipe"] });
  const events = []; let buffer = "", stderr = "";
  child.stderr.on("data", (b) => { stderr += b; });
  const timer = setTimeout(() => child.kill(), 5000);
  child.stdout.on("data", (b) => {
    buffer += b;
    let end;
    while ((end = buffer.indexOf("\n")) >= 0) {
      const event = JSON.parse(buffer.slice(0, end)); buffer = buffer.slice(end + 1); events.push(event);
      if (event.event === "authorize") child.stdin.write('{"command":"send"}\n');
      if (event.event === "waiting_tool") {
        if (reply === null) child.stdin.end();
        else setTimeout(() => child.stdin.write(JSON.stringify(reply) + "\n"), 20);
      }
    }
  });
  child.stdin.write(JSON.stringify({ sources: { "runtime_worker.mjs": worker }, request: { tools: [{}] } }) + "\n");
  const exit = await new Promise((r) => child.once("close", r));
  clearTimeout(timer);
  assert.equal(stderr, ""); assert.equal(exit, 0);
  return events;
}
test("embedded worker pauses before receiving one result, emits continued then verified terminal", async () => {
  const events = await fixture({ command: "continue", callId: "one", output: "caller output" });
  assert.deepEqual(events.map((v) => v.event), ["authorize", "sent", "waiting_tool", "continued", "completed"]);
  assert.equal(events.at(-1).text, "caller output");
});
test("wrong result and closed parent pipe never publish completed or leak output", async () => {
  for (const reply of [null, { command: "continue", callId: "wrong", output: "private data" }]) {
    const events = await fixture(reply);
    assert.ok(!events.some((e) => e.event === "completed" || e.event === "continued"));
    assert.ok(!JSON.stringify(events).includes("private data"));
  }
});
test("writer respects backpressure and abort rejects queued work without another write", async () => {
  const stream = new PassThrough({ highWaterMark: 1 }), controller = new AbortController(), errors = [];
  const writer = duplexWriter(stream, controller.signal, (e) => errors.push(e));
  const first = writer.send(Buffer.from("one"));
  const second = writer.send(Buffer.from("two"));
  const settled = Promise.allSettled([first, second]);
  await new Promise((r) => setImmediate(r));
  assert.equal(stream.readableLength, 3);
  controller.abort();
  assert.ok((await settled).every((r) => r.status === "rejected"));
  assert.throws(() => writer.send(Buffer.from("three")));
  assert.ok(errors.length >= 1); stream.destroy();
});
