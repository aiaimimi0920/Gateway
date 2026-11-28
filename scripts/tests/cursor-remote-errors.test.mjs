import test from "node:test";
import assert from "node:assert/strict";
import { field, frame, TextDecoderState } from "../../tools/cursor_remote/protocol.mjs";

const detail = (bytes) => ({ type: "aiserver.v1.ErrorDetails",
  value: bytes.toString("base64").replace(/=+$/, "") });
function decode(details, prefix = Buffer.alloc(0)) {
  const decoder = new TextDecoderState();
  decoder.push(Buffer.concat([prefix, frame(Buffer.from(JSON.stringify({
    error: { code: "failed_precondition", message: "secret-message", details },
    metadata: { private: ["secret-metadata"] },
  })), 2)]));
  assert.throws(() => decoder.finish(), { code: "connect_remote_error" });
  const receipt = decoder.receipt();
  assert.equal(receipt.remoteConnectCode, "failed_precondition");
  assert.equal(receipt.endStream, true);
  assert.ok(!JSON.stringify(receipt).includes("secret"));
  return receipt;
}

test("typed error projects only pinned enum labels, not arbitrary text or debug", () => {
  for (const [code, label] of [[5, "BAD_MODEL_NAME"], [9, "FREE_USER_USAGE_LIMIT"],
    [23, "PRO_USER_ONLY"], [36, "BAD_REQUEST"], [54, "SUSPICIOUS_USAGE_BLOCKED"],
    [58, "MODEL_BLOCKED"], [60, "MAX_MODE_REQUIRED"], [66, "TENANT_RESTRICTION_VIOLATION"]]) {
    const value = { ...detail(Buffer.concat([field(1, code), field(2, "secret-details"), field(3, 1)])),
      debug: { error: "secret-fake-code" } };
    const receipt = decode([{ type: "private-secret", value: "secret" }, value]);
    assert.equal(receipt.remoteCursorError, label);
    assert.equal(receipt.remoteCursorDetailStatus, "recognized");
  }
});

test("unknown, absent and URL-prefixed detail types do not invent a Cursor reason", () => {
  for (const details of [[], [{ ...detail(field(1, 5)), type: "type.googleapis.com/aiserver.v1.ErrorDetails" }],
    [{ type: "unknown", value: "anything", debug: { error: "BAD_MODEL_NAME" } }]]) {
    assert.equal(decode(details).remoteCursorDetailStatus, "absent");
  }
  for (const bytes of [Buffer.alloc(0), field(1, 0), field(1, 15), field(1, 999), field(2, "secret")]) {
    const receipt = decode([detail(bytes)]);
    assert.equal(receipt.remoteCursorError, null);
    assert.equal(receipt.remoteCursorDetailStatus, "unrecognized");
  }
});

test("ambiguous and malformed optional details preserve the standard error without attribution", () => {
  assert.equal(decode([detail(field(1, 5)), detail(field(1, 5))]).remoteCursorDetailStatus, "ambiguous");
  for (const bytes of [Buffer.concat([field(1, 5), field(1, 9)]), field(1, "wrong-wire"),
    Buffer.concat([field(1, 5), Buffer.from([0xff])]),
    Buffer.concat([field(1, 5), field(3, 2)]), Buffer.concat([field(1, 5), field(2, 1)])]) {
    const receipt = decode([detail(bytes)]);
    assert.equal(receipt.remoteCursorError, null);
    assert.equal(receipt.remoteCursorDetailStatus, "invalid");
  }
  for (const value of ["CAU=", "CAU\n", "CAV", "_A", "A", "secret!"]) {
    assert.equal(decode([{ type: "aiserver.v1.ErrorDetails", value }]).remoteCursorDetailStatus, "invalid");
  }
});

test("diagnostic work is bounded independently of the Connect frame limit", () => {
  assert.equal(decode(Array.from({ length: 33 }, () => detail(field(1, 5))))
    .remoteCursorDetailStatus, "too_large");
  assert.equal(decode([{ type: "aiserver.v1.ErrorDetails", value: "A".repeat(16385) }])
    .remoteCursorDetailStatus, "too_large");
});

test("malformed Connect detail envelopes remain invalid terminals, not typed-payload omissions", () => {
  for (const details of [null, {}, [null], [{}], [{ type: "aiserver.v1.ErrorDetails", value: 5 }]]) {
    const decoder = new TextDecoderState();
    assert.throws(() => decoder.push(frame(Buffer.from(JSON.stringify({
      error: { code: "invalid_argument", details },
    })), 2)), { code: "invalid_end_stream" });
    assert.equal(decoder.receipt().endStream, false);
    assert.equal(decoder.receipt().remoteConnectCode, null);
  }
});

test("typed errors cannot turn output or a complete-looking turn into success", () => {
  const prefix = Buffer.concat([
    frame(field(1, field(1, field(1, "secret-output")))),
    frame(field(1, field(14, Buffer.alloc(0)))),
  ]);
  const receipt = decode([detail(field(1, 5))], prefix);
  assert.equal(receipt.turnEnded, true);
  assert.equal(receipt.remoteCursorError, "BAD_MODEL_NAME");
});

const hints = (bytes, code = 28) => decode([detail(Buffer.concat([field(1, code), field(2, bytes)]))]);

test("explicit optional retry hints keep absence, false and true distinct without authorizing replay", () => {
  assert.equal(decode([detail(field(1, 28))]).remoteCursorRetryable, null);
  assert.equal(hints(Buffer.alloc(0)).remoteCursorRetryable, null);
  for (const value of [0, 1]) {
    const receipt = hints(field(4, value));
    assert.equal(receipt.remoteCursorRetryable, value === 1);
    assert.equal(receipt.remoteCursorAction, null);
    assert.equal(receipt.remoteCursorHintsStatus, "recognized");
    assert.equal(receipt.remoteCursorError, "GPT_4_VISION_PREVIEW_RATE_LIMIT");
  }
});

test("only explicit known actions are projected; error enums never invent an action", () => {
  for (const action of ["login", "upgrade", "payment", "config"]) {
    const receipt = hints(Buffer.concat([
      field(1, "secret-title"), field(2, "secret-body"), field(8, "secret-button"),
      field(10, field(1, action)),
    ]));
    assert.equal(receipt.remoteCursorAction, action);
    assert.equal(receipt.remoteCursorHintsStatus, "recognized");
  }
  for (const code of [2, 7, 9, 23, 28]) {
    assert.equal(decode([detail(field(1, code))]).remoteCursorAction, null);
  }
  for (const action of ["", "LOGIN", "\uFEFFlogin", "https://secret.test", "secret".repeat(100)]) {
    const receipt = hints(Buffer.concat([field(4, 0), field(10, field(1, action))]));
    assert.equal(receipt.remoteCursorAction, null);
    assert.equal(receipt.remoteCursorRetryable, false);
    assert.equal(receipt.remoteCursorHintsStatus, "unsupported_action");
  }
});

test("malformed hint fields never erase a valid remote error or leak their contents", () => {
  for (const bytes of [
    field(4, 2), field(4, "secret"), Buffer.concat([field(4, 0), field(4, 1)]),
    field(10, 1), Buffer.concat([field(10, Buffer.alloc(0)), field(10, Buffer.alloc(0))]),
    field(10, field(1, 1)), field(10, Buffer.concat([field(1, "login"), field(1, "payment")])),
    field(10, field(1, Buffer.from([0xff]))), Buffer.from([0xff]),
  ]) {
    const receipt = hints(bytes);
    assert.equal(receipt.remoteCursorError, "GPT_4_VISION_PREVIEW_RATE_LIMIT");
    assert.equal(receipt.remoteCursorDetailStatus, "recognized");
    assert.equal(receipt.remoteCursorHintsStatus, "invalid");
    assert.equal(receipt.remoteCursorRetryable, null);
    assert.equal(receipt.remoteCursorAction, null);
  }
});

test("unrecognized error schemas cannot supply apparently valid actionable hints", () => {
  const receipt = hints(Buffer.concat([field(4, 1), field(10, field(1, "login"))]), 999);
  assert.equal(receipt.remoteCursorError, null);
  assert.equal(receipt.remoteCursorRetryable, null);
  assert.equal(receipt.remoteCursorAction, null);
});
