import test from "node:test";
import assert from "node:assert/strict";
import { TextSession } from "../../tools/cursor_remote/text_session.mjs";
import { field, fields, frame, TextDecoderState } from "../../tools/cursor_remote/protocol.mjs";
const concat = (...values) => Buffer.concat(values);
const message = (tag, value) => ({ tag, value });
const context = (id = 7) => message(2, concat(field(1, id), field(15, "fixture-exec"), field(10, Buffer.alloc(0))));
const set = (id, value) => message(4, concat(field(1, 2), field(3, concat(field(1, id), field(2, value)))));
const get = (id) => message(4, concat(field(1, 3), field(2, field(1, id))));
const unwrap = (reply) => fields(reply.subarray(5))[0];

test("context handshake echoes correlation and advertises no tools, files or web capabilities", () => {
  const session = new TextSession(), envelope = unwrap(session.reply(context()));
  assert.equal(envelope.tag, 2);
  const values = fields(envelope.value);
  assert.equal(values.find((v) => v.tag === 1).value, 7n);
  assert.equal(values.find((v) => v.tag === 15).value.toString(), "fixture-exec");
  const result = fields(values.find((v) => v.tag === 10).value)[0];
  assert.equal(result.tag, 1);
  const requestContext = fields(result.value)[0];
  assert.equal(requestContext.tag, 1);
  assert.deepEqual(fields(requestContext.value).map((v) => [v.tag, v.value]), [[17, 0n], [24, 0n]]);
  session.close();
});

test("KV roundtrip is request-local and bounded, and cleanup erases retained copies", () => {
  const session = new TextSession(), id = Buffer.alloc(32, 7), value = Buffer.from("fixture-blob");
  assert.equal(unwrap(session.reply(set(id, value))).tag, 3);
  const result = fields(unwrap(session.reply(get(id))).value).find((v) => v.tag === 2);
  assert.deepEqual(fields(result.value)[0].value, value);
  const retained = [...session.blobs.values()][0];
  session.close();
  assert.equal(session.blobs.size, 0);
  assert.equal(session.storedBytes, 0);
  assert.ok(retained.every((b) => b === 0));
  assert.throws(() => session.reply(context()), { code: "remote_client_action_required" });
});

test("shell, mixed exec actions, malformed correlation and unknown blobs stay rejected", () => {
  for (const input of [
    message(2, field(2, Buffer.alloc(0))),
    message(2, concat(field(10, Buffer.alloc(0)), field(11, Buffer.alloc(0)))),
    message(2, concat(field(10, Buffer.alloc(0)), field(1, 1), field(1, 2))),
    message(2, concat(field(10, Buffer.alloc(0)), field(15, Buffer.from([0xff])))),
    message(2, field(10, field(7, 2))), get(Buffer.alloc(31)), get(Buffer.alloc(32)),
    message(4, concat(field(2, Buffer.alloc(0)), field(3, Buffer.alloc(0)))),
    message(5, Buffer.alloc(0)),
  ]) assert.throws(() => new TextSession().reply(input), { code: "remote_client_action_required" });
});

test("context and blob caps do not silently overwrite or allocate unbounded state", () => {
  const session = new TextSession(), id = Buffer.alloc(32);
  for (let n = 0; n < 4; n++) session.reply(context(n));
  assert.throws(() => session.reply(context()), { code: "remote_client_action_required" });
  const blobs = new TextSession();
  blobs.reply(set(id, Buffer.alloc(256 * 1024)));
  assert.throws(() => blobs.reply(set(Buffer.alloc(32, 1), Buffer.from("x"))),
    { code: "remote_client_action_required" });
  assert.throws(() => blobs.reply(set(id, Buffer.from("different"))),
    { code: "remote_client_action_required" });
  blobs.reply(get(id));
  assert.throws(() => blobs.reply(get(id)), { code: "remote_client_action_required" });
  blobs.close();
});

test("only explicitly enabled decoder accepts control messages before successful text terminal", () => {
  const input = context(), raw = frame(field(input.tag, input.value));
  assert.throws(() => new TextDecoderState().push(raw), { code: "remote_client_action_required" });
  const decoder = new TextDecoderState({ allowSessionMessages: true });
  for (const byte of raw) decoder.push(Buffer.from([byte]));
  assert.equal(decoder.takeReplies().length, 1);
  assert.equal(decoder.takeReplies().length, 0);
  decoder.push(concat(frame(field(1, field(1, field(1, "fixture-result")))),
    frame(field(1, field(14, Buffer.alloc(0)))), frame(Buffer.from("{}"), 2)));
  assert.equal(decoder.finish().text, "fixture-result");
  decoder.close();
  assert.equal(decoder.session.closed, true);
});

test("terminal stream never permits sending queued replies or controls after turn end", () => {
  const c = context();
  const decoder = new TextDecoderState({ allowSessionMessages: true });
  decoder.push(concat(frame(field(2, c.value)), frame(Buffer.from("{}"), 2)));
  assert.throws(() => decoder.takeReplies(), { code: "remote_client_action_required" });
  const ended = new TextDecoderState({ allowSessionMessages: true });
  ended.push(frame(field(1, field(14, Buffer.alloc(0)))));
  assert.throws(() => ended.push(frame(field(2, c.value))), { code: "remote_client_action_required" });
});

test("current schema permits non-oneof timestamps, timing metadata and notice flags", () => {
  const decoder = new TextDecoderState();
  decoder.push(frame(concat(field(8, Buffer.alloc(0)), field(1, concat(field(25, 1234),
    field(1, concat(field(1, "fixture-answer"), field(2, 0))))))));
  assert.deepEqual(decoder.receipt().lastServerTags, [8, 1]);
  assert.deepEqual(decoder.receipt().lastUpdateTags, [25, 1]);
  assert.deepEqual(decoder.receipt().lastTextTags, [1, 2]);
  decoder.push(frame(field(8, Buffer.alloc(0))));
  decoder.push(concat(frame(field(1, field(14, Buffer.alloc(0)))), frame(Buffer.from("{}"), 2)));
  assert.equal(decoder.finish().text, "fixture-answer");
});

test("server notices are not model output and metadata does not hide conflicting actions", () => {
  const decoder = new TextDecoderState();
  decoder.push(concat(frame(field(1, field(1, concat(field(1, "private-notice"), field(2, 1))))),
    frame(field(1, field(14, Buffer.alloc(0)))), frame(Buffer.from("{}"), 2)));
  assert.equal(decoder.receipt().textBytes, 0);
  assert.throws(() => decoder.finish(), { code: "successful_terminal_not_confirmed" });
  for (const raw of [
    field(1, concat(field(1, field(1, "x")), field(13, Buffer.alloc(0)), field(25, 1))),
    field(1, concat(field(13, Buffer.alloc(0)), field(25, "bad"))),
    concat(field(8, Buffer.alloc(0)), field(8, Buffer.alloc(0))),
    field(1, field(1, concat(field(1, "x"), field(2, 2)))),
  ]) assert.throws(() => new TextDecoderState().push(frame(raw)));
});
