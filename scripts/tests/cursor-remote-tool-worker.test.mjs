import test from "node:test";
import assert from "node:assert/strict";
import { PassThrough } from "node:stream";
import { executeTools } from "../../tools/cursor_remote/tool_worker.mjs";
import { duplexWriter } from "../../tools/cursor_remote/duplex_writer.mjs";
import { field, fields, frame } from "../../tools/cursor_remote/protobuf_wire.mjs";

const tools = [{ name: "echo", description: "", parameters: { type: "object" } }];
const call = (id) => frame(field(2, Buffer.concat([
  field(1, id), field(15, `exec_${id}`), field(11, Buffer.concat([
    field(1, "mcp_gateway_echo"), field(3, `call_${id}`), field(4, "gateway"), field(5, "echo"),
  ])),
])));
const terminal = Buffer.concat([frame(field(1, field(1, field(1, "done")))),
  frame(field(1, field(14, Buffer.alloc(0)))), frame(Buffer.from("{}"), 2)]);
const turn = () => new Promise((resolve) => setImmediate(resolve));
const thinking = (s) => frame(field(1, field(4, field(1, s))));
function deferred() { let resolve; const promise = new Promise((r) => { resolve = r; }); return { promise, resolve }; }

test("image Run result backpressure permits next native call but publishes continued first", { timeout: 6000 }, async () => {
  const log = [], phases = [], finished = deferred(), write = deferred();
  let options, sends = 0, runs = 0;
  const checked = async (_url, o) => {
    runs++; options = o;
    o.onWritable(async (reply) => {
      assert.equal(fields(reply.subarray(5))[0].tag, 2); // Exec result, never a second Run/image
      sends++;
      if (sends === 1) {
        o.onChunk(Buffer.concat([thinking("B2"), call(2), thinking("C")]));
        await write.promise;
      }
    });
    o.onChunk(Buffer.concat([thinking("A"), call(1), thinking("B1")]));
    await finished.promise;
    o.onChunk(terminal);
    return { status: 200 };
  };
  const data = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
  const work = executeTools({ tools, prompt: "fixture", images: [{ mime: "image/png", data }] }, { model: "default", checked }, {
    signal: new AbortController().signal,
    tool: async (c) => {
      phases.push(c.thinking); log.push(c.callId);
      return { command: "continue", callId: c.callId, output: "result" };
    },
    continued: () => { log.push("continued"); if (sends === 2) finished.resolve(); },
  });
  await turn();
  assert.deepEqual(log, ["call_1"]);
  assert.equal(options.signal.aborted, false);
  write.resolve();
  const result = await work;
  assert.equal(result.text, "done");
  assert.equal(result.thinking, "C");
  assert.deepEqual(phases, ["A", "B1B2"]);
  assert.deepEqual(log, ["call_1", "continued", "call_2", "continued"]);
  assert.equal(runs, 1);
  let bytes = options.body.subarray(5);
  for (const tag of [1, 2, 1, 1, 3, 1, 8]) {
    const matches = fields(bytes).filter((v) => v.tag === tag);
    assert.equal(matches.length, 1); assert.equal(matches[0].wire, 2);
    bytes = matches[0].value;
  }
  assert.deepEqual(bytes, Buffer.from(data, "base64"));
});

test("remote EOF during caller wait fails immediately, without a late receipt", async () => {
  const reply = deferred(), events = [], entered = deferred();
  const checked = async (_url, o) => {
    o.onWritable(async () => { events.push("send"); });
    o.onChunk(call(1));
    await entered.promise;
    return { status: 200 };
  };
  const work = executeTools({ tools, prompt: "fixture" }, { model: "default", checked }, {
    signal: new AbortController().signal,
    tool: async () => { entered.resolve(); return reply.promise; },
    continued: () => events.push("continued"),
  });
  await assert.rejects(work, (e) => e.code === "remote_end_during_tool_wait");
  reply.resolve({ command: "continue", callId: "call_1", output: "late" });
  await turn();
  assert.deepEqual(events, []);
});

test("EOF while first write is blocked suppresses queued call and late continued", async () => {
  const write = deferred(), written = deferred(), log = [];
  const checked = async (_url, o) => {
    o.onWritable(async () => { o.onChunk(call(2)); written.resolve(); await write.promise; });
    o.onChunk(call(1)); await written.promise;
    return { status: 200 };
  };
  const work = executeTools({ tools, prompt: "fixture" }, { model: "default", checked }, {
    signal: new AbortController().signal,
    tool: async (c) => { log.push(c.callId); return { command: "continue", callId: c.callId, output: "x" }; },
    continued: () => log.push("continued"),
  });
  await assert.rejects(work, (e) => e.code === "remote_end_during_tool_wait");
  write.resolve(); await turn();
  assert.deepEqual(log, ["call_1"]);
});

test("writer close wakes an existing drain waiter without external abort", async () => {
  const stream = new PassThrough({ highWaterMark: 1 });
  const writer = duplexWriter(stream, new AbortController().signal, () => {});
  const waiting = writer.send(Buffer.from("blocked"));
  const rejected = assert.rejects(waiting);
  await turn(); writer.close(); await rejected; stream.destroy();
});
