import test from "node:test";
import assert from "node:assert/strict";
import { ToolDecoderState } from "../../tools/cursor_remote/tool_protocol.mjs";
import { definitions, decodeValue, toolRequest, wireName } from "../../tools/cursor_remote/tool_wire.mjs";
import { field, fields, frame } from "../../tools/cursor_remote/protobuf_wire.mjs";
import { uniqueJson } from "../../tools/cursor_remote/json_wire.mjs";

const tools = [{ name: "echo", description: "Echo", parameters: {
  type: "object", properties: { value: { type: "string" } }, required: ["value"], additionalProperties: false } }];
const exec = (name = "echo", call = "call_fixture", arg = "value") => frame(field(2, Buffer.concat([
  field(1, 4), field(15, "exec_fixture"), field(11, Buffer.concat([
    field(1, wireName(name)), field(2, Buffer.concat([field(1, arg), field(2, field(3, "hello"))])),
    field(3, call), field(4, "gateway"), field(5, name)]))])));
const terminal = Buffer.concat([frame(field(1, field(1, field(1, "answer")))),
  frame(field(1, field(14, Buffer.alloc(0)))), frame(Buffer.from("{}"), 2)]);
test("native MCP schema and request carry full definitions, not a prompt tool convention", () => {
  const defs = definitions(tools), parsed = fields(defs[0]);
  assert.deepEqual(JSON.parse(JSON.stringify(decodeValue(parsed.find((f) => f.tag === 3).value))), tools[0].parameters);
  assert.equal(parsed.find((f) => f.tag === 6).value.toString(), JSON.stringify(tools[0].parameters));
  const req = toolRequest("default", "hello", defs);
  assert.equal(fields(fields(req.subarray(5))[0].value).filter((f) => f.tag === 4).length, 1);
});
test("MCP call and exact exec identity round trip; text cannot synthesize tool calls", () => {
  const d = new ToolDecoderState(tools);
  d.push(exec());
  const [call] = d.takeCalls();
  assert.deepEqual(call, { callId: "call_fixture", name: "echo", arguments: '{"value":"hello"}',
    text: "", thinking: "" });
  const reply = fields(fields(d.complete(call.callId, "tool output").subarray(5))[0].value);
  assert.equal(reply.find((f) => f.tag === 1).value, 4n);
  assert.equal(reply.find((f) => f.tag === 15).value.toString(), "exec_fixture");
  assert.equal(reply.find((f) => f.tag === 11).wire, 2);
  d.push(terminal);
  assert.equal(d.finish().text, "answer");
  assert.equal(d.takeCalls().length, 0);
  d.close();
});
test("unknown, concurrent, duplicate and mismatched tool execution fail closed", () => {
  assert.throws(() => new ToolDecoderState(tools).push(exec("unknown")));
  const d = new ToolDecoderState(tools);
  d.push(exec());
  assert.throws(() => d.complete("wrong", "result"));
  assert.throws(() => d.push(exec("echo", "another")));
  d.complete("call_fixture", "result");
  assert.throws(() => d.complete("call_fixture", "result"));
  assert.throws(() => d.push(exec()));
  const pending = new ToolDecoderState(tools);
  pending.push(exec());
  assert.throws(() => pending.push(terminal));
});
test("native shell is not a declared MCP tool; result and schema sizes stay bounded", () => {
  const d = new ToolDecoderState(tools);
  assert.throws(() => d.push(frame(field(2, Buffer.concat([field(1, 1), field(2, Buffer.alloc(0))])))));
  d.push(exec());
  assert.throws(() => d.complete("call_fixture", "x".repeat(65537)));
  assert.throws(() => definitions([...tools, ...tools]));
  assert.throws(() => decodeValue(field(4, 2)));
});
test("local route decimal compatibility never relaxes remote numeric admission", () => {
  assert.throws(() => uniqueJson(Buffer.from('{"weight":1.0}')));
  assert.deepEqual(uniqueJson(Buffer.from('{"weight":1.0}'), { allowIntegerDecimals: true }), { weight: 1 });
  for (const value of ["1.00000000000000001", "9007199254740992.0", "1e0"]) {
    assert.throws(() => uniqueJson(Buffer.from(value), { allowIntegerDecimals: true }));
  }
});

test("MCP state echoes only this declared server and tools; refresh is bounded", () => {
  const state = (server, refresh) => frame(field(2, Buffer.concat([field(15, "state_exec"),
    field(36, Buffer.concat([field(1, server), field(3, refresh)]))])));
  const d = new ToolDecoderState(tools);
  d.push(state("gateway", 2));
  const replies = d.takeReplies();
  assert.equal(replies.length, 1);
  const exec = fields(fields(replies[0].subarray(5))[0].value);
  assert.equal(exec.find((v) => v.tag === 15).value.toString(), "state_exec");
  assert.ok(exec.some((v) => v.tag === 36));
  assert.throws(() => new ToolDecoderState(tools).push(state("other", 0)));
  assert.throws(() => new ToolDecoderState(tools).push(state("gateway", 3)));
});
test("composite native tool identity accepts non-conflicting alias and rejects collisions", () => {
  const input = (alias, server = "gateway", approval = 0) => frame(field(2, Buffer.concat([
    field(15, "alias_exec"), field(11, Buffer.concat([field(1, alias), field(3, "alias_call"),
      field(4, "gateway"), field(5, "echo"), field(7, approval), field(9, server)])),
  ])));
  const d = new ToolDecoderState([...tools, { ...tools[0], name: "other" }]);
  d.push(input("unregistered_native_alias"));
  assert.equal(d.takeCalls()[0].name, "echo");
  const fresh = () => new ToolDecoderState([...tools, { ...tools[0], name: "other" }]);
  assert.throws(() => fresh().push(input(wireName("other"))));
  assert.throws(() => fresh().push(input(wireName("echo"), "other")));
  assert.throws(() => fresh().push(input(wireName("echo"), "gateway", 1)));
});
test("exec correlation cannot be reused with a new business call id", () => {
  const d = new ToolDecoderState(tools);
  d.push(exec());
  d.complete("call_fixture", "result");
  assert.throws(() => d.push(exec("echo", "fresh_call_id")));
});
