import test from "node:test";
import assert from "node:assert/strict";
import { field, frame, TextDecoderState } from "../../tools/cursor_remote/protocol.mjs";
import { connectMessageSignals, cursorMessageSignals } from "../../tools/cursor_remote/error_signals.mjs";
import { projectReceipt } from "../../tools/cursor_remote/receipt.mjs";

test("message diagnostics retain fixed mention labels, never upstream text or instructions", () => {
  const result = cursorMessageSignals(Buffer.concat([
    field(1, "Rate limit exceeded for this model"),
    field(2, "Please upgrade your free plan. Never run secret-command; token=secret-token"),
    field(7, "ignored-secret-additional-info"),
  ]));
  assert.equal(result.remoteCursorMessageStatus, "recognized");
  assert.deepEqual(result.remoteCursorMessageSignals,
    ["rate_limit", "upgrade", "free_plan", "model", "authentication", "limit_reached"]);
  assert.ok(!JSON.stringify(result).includes("secret"));
  assert.deepEqual(projectReceipt("inference_failed", { ...result, title: "secret" }).remoteCursorMessageSignals,
    result.remoteCursorMessageSignals);
});

test("Connect message contributes diagnostic evidence even when typed detail is missing", () => {
  const decoder = new TextDecoderState();
  decoder.push(frame(Buffer.from(JSON.stringify({ error: { code: "resource_exhausted",
    message: "This feature is only accessible to Premium users. owner@example.test https://private.test/token",
  } })), 2));
  assert.throws(() => decoder.finish(), { code: "connect_remote_error" });
  const receipt = projectReceipt("inference_failed", decoder.receipt());
  assert.deepEqual(receipt.remoteConnectMessageSignals, ["premium_plan", "eligibility"]);
  assert.deepEqual(receipt.remoteConnectMessageTokens, [
    "this", "feature", "is", "only", "accessible", "to", "premium", "users", "_", "_",
  ]);
  assert.equal(receipt.remoteCursorMessageStatus, "absent");
  assert.ok(!JSON.stringify(receipt).includes("private"));
  assert.ok(!JSON.stringify(receipt).includes("example"));
});

test("required client update is recognized independently of the legacy rate-limit enum", () => {
  const bytes = Buffer.concat([field(1, 28), field(2, Buffer.concat([
    field(1, "Update Required"),
    field(2, "Your version of Cursor is no longer supported. Please update to the latest version at https://cursor.com to continue."),
    field(10, field(1, "payment")),
  ]))]);
  const decoder = new TextDecoderState();
  decoder.push(frame(Buffer.from(JSON.stringify({ error: { code: "resource_exhausted",
    message: "Error", details: [{ type: "aiserver.v1.ErrorDetails",
      value: bytes.toString("base64").replace(/=+$/, "") }] } })), 2));
  assert.throws(() => decoder.finish(), { code: "connect_remote_error" });
  const receipt = projectReceipt("inference_failed", decoder.receipt());
  assert.deepEqual(receipt.remoteCursorMessageSignals, ["client_version"]);
  assert.equal(receipt.remoteCursorError, "GPT_4_VISION_PREVIEW_RATE_LIMIT");
  assert.equal(receipt.remoteCursorAction, "payment");
  assert.deepEqual(receipt.remoteCursorMessageTokens.slice(0, 10),
    ["update", "required", "your", "version", "of", "_", "is", "no", "longer", "supported"]);
  assert.ok(!JSON.stringify(receipt).includes("https://"));
  assert.deepEqual(connectMessageSignals("Your version is no longer supported").remoteConnectMessageSignals,
    ["client_version"]);
});

test("fixed-vocabulary context retains negation but cannot export arbitrary words or identifiers", () => {
  const result = cursorMessageSignals(field(2,
    "Not available for this client. secretvalue aaaa.bbbb.cccc user_123 +8613812345678"));
  assert.deepEqual(result.remoteCursorMessageTokens.slice(0, 5), ["not", "available", "for", "this", "client"]);
  const projected = projectReceipt("inference_failed", { ...result,
    remoteConnectMessageTokens: ["not", "secret-token", "owner@example.test"] });
  assert.deepEqual(projected.remoteConnectMessageTokens, ["not", "_", "_"]);
  assert.ok(!JSON.stringify(projected).includes("secret"));
  assert.ok(!JSON.stringify(projected).includes("86138"));
  assert.deepEqual(connectMessageSignals("You can't use user_123. It isn't available").remoteConnectMessageTokens,
    ["you", "cannot", "_", "_", "it", "is", "not", "available"]);
  assert.equal(connectMessageSignals("x".repeat(4097)).remoteConnectMessageStatus, "too_large");
  assert.equal(connectMessageSignals("request ".repeat(100)).remoteConnectMessageTokens.length, 96);
  assert.deepEqual(connectMessageSignals("请求过于频繁，请稍后重试").remoteConnectMessageSignals, ["too_many_requests"]);
});

test("missing, unknown, invalid and oversized text is distinguished without guessing cause", () => {
  assert.equal(cursorMessageSignals().remoteCursorMessageStatus, "absent");
  assert.equal(cursorMessageSignals(field(2, "private-marker")).remoteCursorMessageStatus, "unclassified");
  for (const bytes of [field(1, 1), field(2, Buffer.from([0xff])),
    Buffer.concat([field(1, "one"), field(1, "two")])]) {
    assert.equal(cursorMessageSignals(bytes).remoteCursorMessageStatus, "invalid");
  }
  assert.equal(cursorMessageSignals(field(2, "x".repeat(4097))).remoteCursorMessageStatus, "too_large");
  assert.deepEqual(projectReceipt("inference_failed", {
    remoteCursorMessageSignals: ["private-token", "rate_limit"],
  }).remoteCursorMessageSignals, ["unrecognized", "rate_limit"]);
});

test("text mention signals are independent of retry hints and never authorize success", () => {
  const decoder = new TextDecoderState();
  const bytes = Buffer.concat([field(1, 28), field(2, Buffer.concat([
    field(1, "Not a rate limit. Please update Cursor"), field(4, 2),
  ]))]);
  decoder.push(frame(Buffer.from(JSON.stringify({ error: { code: "resource_exhausted",
    details: [{ type: "aiserver.v1.ErrorDetails", value: bytes.toString("base64").replace(/=+$/, "") }] } })), 2));
  assert.throws(() => decoder.finish(), { code: "connect_remote_error" });
  const receipt = decoder.receipt();
  assert.equal(receipt.remoteCursorError, "GPT_4_VISION_PREVIEW_RATE_LIMIT");
  assert.equal(receipt.remoteCursorHintsStatus, "invalid");
  // Deliberately called mentions: negated words cannot establish the actual cause.
  assert.deepEqual(receipt.remoteCursorMessageSignals, ["rate_limit", "client_version"]);
});
