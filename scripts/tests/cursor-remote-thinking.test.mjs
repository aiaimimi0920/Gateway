import test from "node:test";
import assert from "node:assert/strict";
import { TextDecoderState } from "../../tools/cursor_remote/protocol.mjs";
import { ToolDecoderState } from "../../tools/cursor_remote/tool_protocol.mjs";
import { field, frame } from "../../tools/cursor_remote/protobuf_wire.mjs";

const update = (tag, bytes) => frame(field(1, field(tag, bytes)));
const thinking = (text) => update(4, field(1, text));
const text = (text) => update(1, field(1, text));
const end = Buffer.concat([update(14, Buffer.alloc(0)), frame(Buffer.from("{}"), 2)]);
const call = (id) => frame(field(2, Buffer.concat([field(15, `exec_${id}`),
  field(11, Buffer.concat([field(1, "mcp_gateway_echo"), field(3, id),
    field(4, "gateway"), field(5, "echo")]))])));
const tools = [{ name: "echo", description: "", parameters: { type: "object" } }];

test("public thinking survives UTF-8 transport fragmentation but excludes notes and workflow summary", () => {
  const d = new TextDecoderState();
  const wire = Buffer.concat([thinking(" \r\n公开🤖<&amp;>\t"),
    update(5, field(1, 100)), update(28, field(1, "not public")), update(9, field(1, "not reasoning")),
    text("answer"), end]);
  for (const byte of wire) d.push(Buffer.from([byte]));
  assert.equal(d.finish().thinking, " \r\n公开🤖<&amp;>\t");
  assert.equal(d.finish().text, "answer");
  assert.ok(!JSON.stringify(d.receipt()).includes("公开"));
});

test("same chunk handoff snapshots prelude and thinking before later phase frames", () => {
  const d = new ToolDecoderState(tools);
  d.push(Buffer.concat([thinking("A"), text("text A"), call("a"), thinking("B"), text("text B")]));
  assert.deepEqual(d.takeCalls(), [{ callId: "a", name: "echo", arguments: "{}",
    text: "text A", thinking: "A" }]);
  d.complete("a", "ok");
  d.push(Buffer.concat([call("b"), thinking("C"), text("text C")]));
  assert.deepEqual(d.takeCalls(), [{ callId: "b", name: "echo", arguments: "{}",
    text: "text B", thinking: "B" }]);
  d.complete("b", "ok");
  d.push(end);
  assert.equal(d.finish().text, "text C");
  assert.equal(d.finish().thinking, "C");
  d.close();
});

test("thinking validates schema, UTF-8, phase and lifetime budgets without truncation", () => {
  for (const bytes of [
    field(1, 1), field(2, "wrong wire"), field(3, "unknown"),
    Buffer.concat([field(1, "a"), field(1, "b")]), field(1, Buffer.from([0xff])),
  ]) assert.throws(() => new TextDecoderState().push(update(4, bytes)));
  const boundary = new TextDecoderState();
  boundary.push(thinking("中".repeat(5461) + "a"));
  assert.equal(Buffer.byteLength(boundary.thinking), 16 * 1024);
  assert.throws(() => boundary.push(thinking("a")), (e) => e.code === "thinking_too_large");
  const run = new ToolDecoderState(tools);
  for (let i = 0; i < 4; i++) {
    run.push(Buffer.concat([thinking("x".repeat(16 * 1024)), call(`call_${i}`)]));
    assert.equal(run.takeCalls()[0].thinking.length, 16 * 1024);
    run.complete(`call_${i}`, "ok");
  }
  assert.throws(() => run.push(thinking("x")), (e) => e.code === "thinking_too_large");
});

test("thinking is not final answer evidence and cannot arrive after TurnEnded", () => {
  const empty = new TextDecoderState();
  empty.push(Buffer.concat([thinking("only thinking"), end]));
  assert.throws(() => empty.finish(), (e) => e.code === "successful_terminal_not_confirmed");
  const late = new TextDecoderState();
  late.push(Buffer.concat([text("answer"), update(14, Buffer.alloc(0))]));
  assert.throws(() => late.push(thinking("late")), (e) => e.code === "thinking_after_turn_end");
});

test("a leading Unicode BOM is content in each text delta, not an encoding marker", () => {
  const d = new TextDecoderState();
  d.push(Buffer.concat([thinking("\uFEFFfirst"), thinking("\uFEFFsecond"), text("\uFEFFanswer"), end]));
  assert.equal(d.finish().thinking, "\uFEFFfirst\uFEFFsecond");
  assert.equal(d.finish().text, "\uFEFFanswer");
  const boundary = new TextDecoderState();
  boundary.push(thinking("x".repeat(16 * 1024 - 3)));
  boundary.push(thinking("\uFEFF"));
  assert.equal(boundary.thinkingBytes, 16 * 1024);
  assert.throws(() => boundary.push(thinking("x")), (e) => e.code === "thinking_too_large");
});
