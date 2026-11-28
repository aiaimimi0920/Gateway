import test from "node:test";
import assert from "node:assert/strict";
import { PassThrough } from "node:stream";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { inspectSession, sessionDuration, watchLoginInput } from "../../tools/cursor_remote/session.mjs";
import { ProbeError } from "../../tools/cursor_remote/transport.mjs";
import { argumentsFor } from "../../tools/cursor_remote/probe.mjs";

const tick = () => new Promise((resolve) => setImmediate(resolve));
function fixture(overrides = {}) {
  const state = { inspections: 0, runs: 0, logs: [] };
  const input = new PassThrough(), controller = new AbortController();
  const options = { input, controller, ttlMs: 2000,
    inspect: async () => { state.inspections++; },
    run: async () => { state.runs++; throw new ProbeError("free_inference_conditions_not_met"); },
    log: (kind, data) => state.logs.push({ kind, ...data }), ...overrides };
  return { state, input, controller, done: inspectSession(options) };
}

test("session CLI is explicit and duration cannot extend past five minutes or token safety margin", () => {
  assert.equal(argumentsFor(["--mode", "session", "--proxy-port", "42344",
    "--expected-email-sha256", "0".repeat(64)]).mode, "session");
  assert.equal(sessionDuration(2000, 1000000), 300000);
  assert.equal(sessionDuration(1100, 1000000), 40000);
  assert.throws(() => sessionDuration(1050, 1000000), { code: "session_token_expired" });
});

test("fixed commands bound reads and consume run once even if admission fails", async () => {
  const f = fixture();
  await tick();
  assert.equal(f.state.inspections, 1);
  f.input.write("inspect\r\n"); await tick();
  f.input.write("inspect\n"); await tick();
  f.input.write("inspect\n"); await tick();
  assert.equal(f.state.inspections, 3);
  f.input.write("run\n"); await tick();
  f.input.write("run\n"); await tick();
  assert.equal(f.state.runs, 1);
  assert.ok(f.state.logs.some((row) => row.reason === "inspection_limit"));
  assert.ok(f.state.logs.some((row) => row.reason === "run_already_requested"));
  f.input.write("quit\n");
  await f.done;
  assert.equal(f.controller.signal.aborted, true);
  assert.equal(f.input.listenerCount("data"), 0);
});

test("busy input is rejected without queuing and quit cancels the active operation", async () => {
  let signal, cancelled = false;
  const controller = new AbortController();
  signal = controller.signal;
  const f = fixture({ controller, inspect: () => new Promise((resolve) => {
    signal.addEventListener("abort", () => { cancelled = true; resolve(); }, { once: true });
  }) });
  await tick();
  f.input.write("run\ninspect\n");
  assert.equal(f.state.runs, 0);
  assert.equal(f.state.logs.filter((row) => row.reason === "busy").length, 2);
  f.input.write("quit\n");
  await f.done;
  assert.equal(cancelled, true);
});

test("EOF discards an unterminated run and expiry cancels rather than keeping credentials alive", async () => {
  const f = fixture();
  await tick();
  f.input.end("run");
  await f.done;
  assert.equal(f.state.runs, 0);
  assert.equal(f.state.logs.at(-1).reason, "input_closed");
  const expiring = fixture({ ttlMs: 20 });
  await expiring.done;
  assert.equal(expiring.state.logs.at(-1).reason, "session_expired");
  assert.equal(expiring.controller.signal.aborted, true);
});

test("mid-session close cancels the operation and waits for its cleanup", async () => {
  const controller = new AbortController();
  let release, cleaned = false, finished = false;
  const f = fixture({ controller, inspect: () => new Promise((resolve) => {
    release = () => { cleaned = true; resolve(); };
  }) });
  f.done.then(() => { finished = true; });
  await tick();
  f.input.destroy(); await tick();
  assert.equal(controller.signal.aborted, true);
  assert.equal(finished, false);
  release(); await f.done;
  assert.equal(cleaned, true);
  assert.equal(f.state.logs.at(-1).reason, "input_closed");
  assert.equal(f.input.listenerCount("close"), 0);
});

test("login pipe closure cancels before authentication and premature commands are not replayed", async () => {
  const input = new PassThrough(), controller = new AbortController();
  const detach = watchLoginInput(input, controller);
  input.write("run\n"); await tick();
  const f = fixture({ input, controller });
  detach(); await tick();
  assert.equal(f.state.runs, 0);
  input.end(); await f.done;
  assert.equal(controller.signal.aborted, true);
  assert.equal(input.listenerCount("close"), 0);
  const closed = new PassThrough(), cancelled = new AbortController();
  const cleanup = watchLoginInput(closed, cancelled);
  closed.destroy(); await tick();
  assert.equal(cancelled.signal.aborted, true);
  cleanup();
});

test("oversized, binary and arbitrary input cannot become commands or leak into receipts", async () => {
  for (const bytes of [Buffer.alloc(129, 65), Buffer.from([0]), Buffer.from("x".repeat(17))]) {
    const f = fixture();
    f.input.write(bytes);
    await f.done;
    assert.equal(f.state.runs, 0);
    assert.equal(f.state.inspections, 0);
  }
  const f = fixture();
  await tick();
  f.input.write("secret-input\n"); await tick();
  assert.ok(!JSON.stringify(f.state.logs).includes("secret-input"));
  f.input.end(); await f.done;
});

test("real child stdin stays interactive without a terminal and closes cleanly", { timeout: 5000 }, async () => {
  const script = `import { inspectSession } from './tools/cursor_remote/session.mjs';
    await inspectSession({ input: process.stdin, controller: new AbortController(), ttlMs: 2000,
      inspect: async()=>{}, run: async()=>{},
      log: (kind,data)=>console.log(JSON.stringify({kind,...data})) });`;
  const child = spawn(process.execPath, ["--input-type=module", "-e", script], {
    cwd: new URL("../../", import.meta.url), stdio: ["pipe", "pipe", "pipe"], windowsHide: true,
  });
  const closed = once(child, "close");
  let stdout = "", stderr = "", sent = false;
  child.stdout.on("data", (chunk) => {
    stdout += chunk.toString();
    if (!sent && stdout.includes('"session_waiting"')) {
      sent = true;
      child.stdin.write("run\nquit\n");
    }
  });
  child.stderr.on("data", (chunk) => { stderr += chunk.toString(); });
  try {
    const [code] = await closed;
    assert.equal(code, 0, stderr);
    assert.equal(sent, true);
    assert.match(stdout, /"reason":"operator_quit"/);
  } finally {
    if (child.exitCode === null) child.kill();
  }
});
