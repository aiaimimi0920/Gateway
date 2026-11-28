// Protocol fixtures only: full image decoding belongs to the Rust admission tests.
import test from "node:test";
import assert from "node:assert/strict";
import { textRequest } from "../../tools/cursor_remote/protocol.mjs";
import { definitions, toolRequest } from "../../tools/cursor_remote/tool_wire.mjs";
import { fields } from "../../tools/cursor_remote/protobuf_wire.mjs";
import { validateImages } from "../../tools/cursor_remote/user_message.mjs";
import { prepare } from "../../tools/cursor_remote/runtime_worker.mjs";

const png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
const images = [{ mime: "image/png", data: png }];
const pick = (bytes, tag) => {
  const found = fields(bytes).filter((v) => v.tag === tag);
  assert.equal(found.length, 1);
  assert.equal(found[0].wire, 2);
  return found[0].value;
};
function user(wire) {
  assert.equal(wire[0], 0);
  assert.equal(wire.readUInt32BE(1), wire.length - 5);
  // Independent pinned path: AgentClientMessage #1 / AgentRunRequest #2 /
  // ConversationAction #1 / UserMessageAction #1.
  return pick(pick(pick(pick(wire.subarray(5), 1), 2), 1), 1);
}
function readImages(wire, expected) {
  const raw = user(wire);
  const mode = fields(raw).find((v) => v.tag === 4);
  assert.deepEqual([mode.wire, mode.value], [0, 2n]); // never enable AGENT to add images
  assert.equal(pick(raw, 1).toString(), "fixture");
  const selected = fields(pick(raw, 3));
  assert.equal(selected.length, expected.length);
  const ids = new Set();
  selected.forEach((item, index) => {
    assert.deepEqual([item.tag, item.wire], [1, 2]);
    assert.deepEqual(fields(item.value).map((v) => v.tag), [2, 7, 8]);
    const id = pick(item.value, 2).toString();
    assert.match(id, /^[0-9a-f]{8}-[0-9a-f-]{27}$/);
    assert.ok(!ids.has(id)); ids.add(id);
    assert.equal(pick(item.value, 7).toString(), expected[index].mime);
    assert.deepEqual(pick(item.value, 8), Buffer.from(expected[index].data, "base64"));
  });
}
test("text and tools encode the same ordered native inline image tree", () => {
  const defs = definitions([{ name: "echo", description: "", parameters: { type: "object" } }]);
  // JPEG signature-only fixture exercises IPC/wire; Rust tests use fully encoded JPEG.
  const ordered = [...images, { mime: "image/jpeg", data: Buffer.from([255, 216, 255, 217]).toString("base64") }];
  readImages(textRequest("default", "fixture", 1024, ordered), ordered);
  readImages(toolRequest("default", "fixture", defs, 2, ordered), ordered);
  for (const wire of [textRequest("default", "fixture"), toolRequest("default", "fixture", defs)]) {
    assert.deepEqual(fields(user(wire)).map((v) => v.tag), [1, 2, 4]);
  }
});
test("IPC rejects bad MIME, URL, controls, noncanonical base64, count and byte budgets", () => {
  for (const value of [null, {}, [...images, ...images, ...images, ...images, ...images],
    [{ ...images[0], mime: "image/webp" }], [{ ...images[0], detail: "high" }],
    [{ ...images[0], data: png + "\n" }], [{ ...images[0], data: png.replace(/=$/, "") }],
    [{ mime: "image/png", data: "https://example.test/x.png" }],
    [{ mime: "image/jpeg", data: png }]]) {
    assert.throws(() => validateImages(value), (e) => e.code === "invalid_inline_image");
  }
  const large = Buffer.alloc(1024 * 1024);
  Buffer.from(png, "base64").subarray(0, 8).copy(large);
  const item = { mime: "image/png", data: large.toString("base64") };
  assert.equal(validateImages([item, item]).length, 2);
  assert.throws(() => validateImages([item, item, item]));
  assert.throws(() => validateImages([{ ...item, data: Buffer.concat([large, Buffer.from([0])]).toString("base64") }]));
});
test("private image validation precedes account network reads", async () => {
  let calls = 0;
  await assert.rejects(prepare({ prompt: "fixture", emailHash: "a".repeat(64), images: [{ mime: "image/png", data: "bad" }] }, {
    signal: new AbortController().signal, call: async () => { calls++; throw new Error("network not expected"); },
  }), (e) => e.code === "invalid_inline_image");
  assert.equal(calls, 0);
});
