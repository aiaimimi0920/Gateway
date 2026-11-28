// Embedded by Rust. All first-party modules and the credential arrive over stdin,
// never argv, environment, a temporary file, or an independently configurable script.
import { registerHooks } from "node:module";
import { writeSync } from "node:fs";

const controller = new AbortController();
let buffer = Buffer.alloc(0), pending, initial = true, closed = false, limit = 4 * 1024 * 1024;
const emit = (value) => process.stdout.write(JSON.stringify(value) + "\n");
function fail() {
  closed = true;
  controller.abort();
  pending?.reject(new Error("ipc_closed"));
  pending = undefined;
}
const receive = (max = 128) => new Promise((resolve, reject) => {
  if (pending || closed) return reject(new Error("ipc_closed"));
  if (!initial) limit = max;
  pending = { resolve, reject };
});
const first = receive();
process.stdin.on("data", (chunk) => {
  if (closed) return;
  buffer = Buffer.concat([buffer, chunk]);
  if (buffer.length > limit) return fail();
  const end = buffer.indexOf(10);
  if (end < 0) return;
  // No unsolicited commands or pipelined grants may be queued.
  if (!pending || end !== buffer.length - 1) return fail();
  try {
    const message = JSON.parse(buffer.subarray(0, end).toString("utf8"));
    buffer = Buffer.alloc(0);
    const waiter = pending;
    pending = undefined;
    initial = false;
    waiter.resolve(message);
  } catch { fail(); }
});
process.stdin.on("end", fail);
process.stdin.on("error", fail);
process.stdout.on("error", fail);
const timer = setTimeout(fail, 120000);
let timerTool;
try {
  const { sources, request } = await first;
  if (request.tools?.length) {
    clearTimeout(timer);
    timerTool = setTimeout(fail, 300000);
  }
  const allowed = new Set(Object.keys(sources));
  registerHooks({
    resolve(specifier, context, next) {
      if (specifier.startsWith("node:")) return next(specifier, context);
      const name = specifier.replace(/^(\.\/|gateway:)/, "");
      if (!allowed.has(name)) throw new Error("module_not_embedded");
      return { url: `gateway:${name}`, shortCircuit: true };
    },
    load(url, context, next) {
      if (!url.startsWith("gateway:")) return next(url, context);
      return { format: "module", source: sources[url.slice(8)], shortCircuit: true };
    },
  });
  const { execute } = await import("gateway:runtime_worker.mjs");
  const result = await execute(request, {
    signal: controller.signal,
    authorize: async () => {
      const reply = receive();
      emit({ event: "authorize" });
      if ((await reply).command !== "send") throw new Error("send_denied");
      controller.signal.throwIfAborted();
    },
    // A tiny synchronous receipt cannot remain buffered in JS on parent cancellation.
    sent: () => writeSync(1, '{"event":"sent"}\n'),
    tool: async (call) => {
      const reply = receive(128 * 1024);
      emit({ event: "waiting_tool", ...call });
      return reply;
    },
    continued: () => writeSync(1, '{"event":"continued"}\n'),
  });
  emit({ event: "completed", text: result.text, thinking: result.thinking, requestedModel: result.requestedModel });
} catch (error) {
  // Never emit a native exception, credential, generated stack, or upstream message.
  const code = typeof error?.code === "string" && /^[a-z][a-z0-9_]{0,80}$/.test(error.code)
    ? error.code : "worker_failed";
  emit({ event: "failed", code });
} finally {
  clearTimeout(timer);
  clearTimeout(timerTool);
  fail();
  process.stdin.destroy();
}
