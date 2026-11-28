import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { spawn } from "node:child_process";

const bootstrap = fs.readFileSync(new URL("../../tools/cursor_remote/runtime_bootstrap.mjs", import.meta.url), "utf8");
const worker = `export async function execute(input,{authorize,sent,tool,continued}) {
  await authorize();sent();
  if(input.tools?.length){await tool({callId:"one"});continued();}
  return {text:"ok",requestedModel:"default"};
}`;
function child(initial, reply) {
  return new Promise((resolve, reject) => {
    const proc = spawn(process.execPath, ["--input-type=module", "--eval", bootstrap], {
      windowsHide: true, env: { SystemRoot: process.env.SystemRoot ?? "" }, stdio: ["pipe", "pipe", "pipe"],
    });
    let buffer = "", stderr = "";
    const events = [];
    const timer = setTimeout(() => { proc.kill(); reject(new Error("IPC fixture timeout")); }, 6000);
    proc.on("error", reject);
    proc.stdin.on("error", () => {}); // a deliberate oversize line can close stdin early
    proc.stderr.on("data", (chunk) => { stderr += chunk; });
    proc.stdout.on("data", (chunk) => {
      buffer += chunk;
      let end;
      while ((end = buffer.indexOf("\n")) >= 0) {
        const event = JSON.parse(buffer.slice(0, end)); buffer = buffer.slice(end + 1);
        events.push(event.event);
        const command = reply?.(event);
        if (command !== undefined) proc.stdin.write(JSON.stringify(command) + "\n");
      }
    });
    proc.on("close", (code) => {
      clearTimeout(timer);
      resolve({ code, events, stderr });
    });
    proc.stdin.write(initial);
  });
}
const envelope = (request) => JSON.stringify({ sources: { "runtime_worker.mjs": worker }, request }) + "\n";
test("initial IPC permits bounded image-sized lines, not more than 4 MiB including LF", async () => {
  const reply = (event) => event.event === "authorize" ? { command: "send" } : undefined;
  const fixed = Buffer.byteLength(envelope({ payload: "" }));
  const valid = envelope({ payload: "x".repeat(4 * 1024 * 1024 - fixed) });
  const result = await child(valid, reply);
  assert.equal(result.code, 0, result.stderr);
  assert.deepEqual(result.events, ["authorize", "sent", "completed"]);
  assert.deepEqual((await child(valid.trimEnd() + " \n", reply)).events, ["failed"]);
});
test("larger initial IPC never raises the grant or continuation limits", async () => {
  const grant = await child(envelope({}), (event) => event.event === "authorize"
    ? { command: "send", padding: "x".repeat(128) } : undefined);
  assert.deepEqual(grant.events, ["authorize", "failed"]);
  const continuation = await child(envelope({ tools: [{}] }), (event) => {
    if (event.event === "authorize") return { command: "send" };
    if (event.event === "waiting_tool") return { command: "continue", output: "\0".repeat(22000) };
  });
  assert.deepEqual(continuation.events, ["authorize", "sent", "waiting_tool", "failed"]);
});
