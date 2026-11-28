import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { PassThrough } from "node:stream";
import { main } from "../../tools/cursor_remote/probe.mjs";
import { createProbeReporter, projectReceipt } from "../../tools/cursor_remote/receipt.mjs";
import { emailHash } from "../../tools/cursor_remote/qualification.mjs";
import { endpoints, ProbeError } from "../../tools/cursor_remote/transport.mjs";
import { expectedReply, field, frame } from "../../tools/cursor_remote/protocol.mjs";

// Only disposable artifacts go here; no cleanup outside the explicitly disposable C: root.
const temporaryRoot = "C:/Users/Public/nas_home/AI/GameEditor/linshi";
function directory(t) {
  const result = fs.mkdtempSync(path.join(temporaryRoot, "cursor-receipt-test-"));
  t.after(() => {
    assert.ok(path.resolve(result).startsWith(path.resolve(temporaryRoot) + path.sep));
    fs.rmSync(result, { recursive: true });
  });
  return result;
}
const json = (value) => ({ status: 200, contentType: "application/json", body: Buffer.from(JSON.stringify(value)) });
function fixture(t, { limited = false, hints = false, denied = false,
  mismatch = false, loginDenied = false, reporterIo } = {}) {
  const dir = directory(t), output = [], calls = [];
  const secret = ["header", Buffer.from(JSON.stringify({
    sub: "github|fixture-user", exp: Date.now() / 1000 + 600,
  })).toString("base64url"), "signature"].join(".");
  const expected = emailHash("owner@example.test");
  const values = {
    [endpoints.me]: { authId: mismatch ? "wrong" : "github|fixture-user", email: "owner@example.test" },
    [endpoints.usage]: { membershipType: "free", limitType: "user", individualUsage: {
      onDemand: { enabled: false, used: denied ? 1 : 0 }, plan: { totalPercentUsed: 0.5 } } },
    [endpoints.grants]: {}, [endpoints.teams]: {},
    [endpoints.stripe]: { membershipType: "free", customerBalance: 0 },
    [endpoints.hardLimit]: { noUsageBasedAllowed: true },
    [endpoints.models]: { models: [{ modelId: "default" }] },
    [endpoints.defaultModel]: { model: { modelId: "default" } },
  };
  const input = new PassThrough();
  input.destroy(); // once must not depend on a terminal, an open pipe, or a chat acknowledgement.
  let receiptFile;
  const run = (mode = "once") => main(["--mode", mode, "--proxy-port", "1", "--expected-email-sha256", expected], {
    input,
    reporter: (options) => {
      const report = createProbeReporter({ ...options, directory: dir,
        emit: (line) => output.push(JSON.parse(line)), ...(reporterIo ? { io: reporterIo } : {}) });
      receiptFile = report.file;
      return report;
    },
    call: async (url, options) => {
      if (options.signal.aborted) throw new ProbeError("cancelled");
      calls.push(url);
      if (url.startsWith(endpoints.poll + "?")) return loginDenied
        ? { status: 403 } : json({ accessToken: secret, refreshToken: "fixture-refresh-secret" });
      if (url !== endpoints.run) {
        assert.ok(Object.hasOwn(values, url));
        return json(values[url]);
      }
      if (limited) {
        const detail = Buffer.concat([field(1, 28), ...(hints
          ? [field(2, Buffer.concat([field(4, 1), field(10, field(1, "login"))]))] : [])]);
        options.onChunk(frame(Buffer.from(JSON.stringify({ error: { code: "resource_exhausted",
          message: "fixture-private-message", details: [{ type: "aiserver.v1.ErrorDetails",
            value: detail.toString("base64").replace(/=+$/, "") }] } })), 2));
      } else {
        options.onChunk(Buffer.concat([
          frame(field(1, field(1, field(1, expectedReply)))),
          frame(field(1, field(14, Buffer.alloc(0)))), frame(Buffer.from("{}"), 2),
        ]));
      }
      return { status: 200 };
    },
  });
  return { run, calls, output, secret, expected, read: () => {
    const text = fs.readFileSync(receiptFile, "utf8");
    for (const privateValue of [secret, expected, "owner@example.test", "fixture-refresh-secret",
      "fixture-private-message", "loginDeepControl", expectedReply]) assert.ok(!text.includes(privateValue));
    return text.trim().split("\n").map(JSON.parse);
  } };
}

test("once automatically uses one login for one Run with closed stdin and saves evidence", async (t) => {
  const f = fixture(t);
  await f.run();
  const records = f.read(), summary = records.at(-1);
  assert.equal(records.filter((row) => row.kind === "login_required").length, 1);
  assert.equal(f.calls.filter((url) => url.startsWith(endpoints.poll + "?")).length, 1);
  assert.equal(f.calls.filter((url) => url === endpoints.run).length, 1);
  assert.equal(summary.authReceived, true);
  assert.equal(summary.accountMatched, true);
  assert.equal(summary.inferenceStatus, "succeeded");
  assert.equal(summary.inferenceAttempts, 1);
  assert.equal(summary.credentialRetention, "not_retained_by_probe");
  assert.equal(summary.receiptComplete, true);
  assert.equal(summary.freeAttribution, "not_proven");
  assert.equal(summary.actualModel, null);
  assert.ok(f.output.find((row) => row.kind === "login_required").url);
  assert.ok(records[0].sourceSha256["tools/cursor_remote/probe.mjs"]);
  assert.ok(records.every((row) => row.attemptId === summary.attemptId && row.observedAt));
});

test("upstream rate limit preserves received auth and identity, without reauthorization or replay", async (t) => {
  const f = fixture(t, { limited: true });
  await assert.rejects(f.run(), { code: "connect_remote_error" });
  const summary = f.read().at(-1);
  assert.equal(summary.authReceived, true);
  assert.equal(summary.accountMatched, true);
  assert.equal(summary.failureStage, "inference");
  assert.equal(summary.inferenceStatus, "failed");
  assert.equal(summary.remoteConnectCode, "resource_exhausted");
  assert.equal(summary.remoteCursorError, "GPT_4_VISION_PREVIEW_RATE_LIMIT");
  assert.equal(summary.replayAllowed, false);
  assert.equal(f.calls.filter((url) => url === endpoints.run).length, 1);
  assert.equal(f.calls.filter((url) => url.startsWith(endpoints.poll + "?")).length, 1);
});

test("explicit retryable and login hints never trigger a second login or Run", async (t) => {
  const f = fixture(t, { limited: true, hints: true });
  await assert.rejects(f.run(), { code: "connect_remote_error" });
  const summary = f.read().at(-1);
  assert.equal(summary.remoteCursorRetryable, true);
  assert.equal(summary.remoteCursorAction, "login");
  assert.equal(summary.remoteCursorHintsStatus, "recognized");
  assert.equal(summary.authReceived, true);
  assert.equal(summary.accountMatched, true);
  assert.equal(summary.replayAllowed, false);
  assert.equal(f.calls.filter((url) => url === endpoints.run).length, 1);
  assert.equal(f.calls.filter((url) => url.startsWith(endpoints.poll + "?")).length, 1);
});

test("login, identity and free-preflight failures stay distinct, with no Run", async (t) => {
  for (const [option, code, received, stage] of [
    ["loginDenied", "login_poll_rejected", false, "authorization"],
    ["mismatch", "account_identity_mismatch", true, "account"],
    ["denied", "free_inference_conditions_not_met", true, "preflight"],
  ]) {
    const f = fixture(t, { [option]: true });
    await assert.rejects(f.run(), { code });
    const summary = f.read().at(-1);
    assert.equal(summary.authReceived, received);
    assert.equal(summary.failureStage, stage);
    assert.equal(summary.inferenceAttempts, 0);
    assert.ok(!f.calls.includes(endpoints.run));
  }
});

test("account-only mode remains read-only, not an implicit once", async (t) => {
  const f = fixture(t);
  await f.run("account");
  assert.ok(!f.calls.includes(endpoints.run));
  assert.equal(f.read().at(-1).inferenceStatus, "not_started");
});

test("expired authenticated session preserves past authorization instead of reporting not logged in", (t) => {
  const report = createProbeReporter({ mode: "session", controller: new AbortController(),
    directory: directory(t), emit: () => {} });
  report.log("login_completed");
  report.log("account", { accountMatched: true });
  report.log("session_closed", { reason: "session_expired", runRequested: false });
  report.log("probe_stopped");
  assert.equal(report.finish(), true);
  const rows = fs.readFileSync(report.file, "utf8").trim().split("\n").map(JSON.parse);
  assert.equal(rows.at(-1).authReceived, true);
  assert.equal(rows.at(-1).accountMatched, true);
  assert.equal(rows.at(-1).stopReason, "session_expired");
  assert.equal(rows.at(-1).inferenceAttempts, 0);
});

test("journal projection omits arbitrary objects, identities, URLs, model strings and secret fields", () => {
  const untrusted = { url: "private", email: "private", token: "private", expected: "private",
    raw: { token: "private" }, defaultModel: "private", requestedModel: "private", message: "private",
    code: "private", remoteCursorError: "private", remoteConnectCode: "private",
    selectorRisks: ["private"], reasons: ["private"], membership: "private",
    accountMatched: true, billing: { token: "private", creditBalanceCents: 0, errors: [] } };
  for (const kind of ["login_required", "account", "models", "inference_failed", "error"]) {
    assert.ok(!JSON.stringify(projectReceipt(kind, untrusted)).includes("private"));
  }
  assert.throws(() => projectReceipt("unknown", untrusted), { code: "unknown_receipt_event" });
});

test("receipt startup failure occurs before creating any authorization challenge", async (t) => {
  const f = fixture(t, { reporterIo: { ...fs, openSync() { throw new Error("disk-private"); } } });
  await assert.rejects(f.run(), { code: "receipt_open_failed" });
  assert.equal(f.calls.length, 0);
  assert.equal(f.output.length, 0);
});

test("journal failure at Run admission cancels without a request or new challenge", async (t) => {
  const f = fixture(t, { reporterIo: { ...fs, writeSync(fd, buffer, ...args) {
    if (buffer.includes('"kind":"inference_start"')) throw new Error("disk-private");
    return fs.writeSync(fd, buffer, ...args);
  } } });
  await assert.rejects(f.run(), { code: "cancelled" });
  assert.ok(!f.calls.includes(endpoints.run));
  const summary = f.output.at(-1);
  assert.equal(summary.authReceived, true);
  assert.equal(summary.inferenceAttempts, 0);
  assert.equal(summary.receiptComplete, false);
  assert.equal(summary.receiptError, "receipt_write_failed");
  assert.ok(!f.read().some((row) => row.kind === "probe_summary"));
});

test("journal failure after an upstream terminal error never replaces that error or repeats Run", async (t) => {
  const f = fixture(t, { limited: true, reporterIo: { ...fs, writeSync(fd, buffer, ...args) {
    if (buffer.includes('"kind":"inference_failed"')) throw new Error("disk-private");
    return fs.writeSync(fd, buffer, ...args);
  } } });
  await assert.rejects(f.run(), { code: "connect_remote_error" });
  const summary = f.output.at(-1);
  assert.equal(summary.remoteConnectCode, "resource_exhausted");
  assert.equal(summary.credentialRetention, "not_retained_by_probe");
  assert.equal(summary.receiptComplete, false);
  assert.equal(f.calls.filter((url) => url === endpoints.run).length, 1);
});
