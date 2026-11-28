import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { createProbeReporter, projectReceipt } from "../../tools/cursor_remote/receipt.mjs";

const temporaryRoot = "C:/Users/Public/nas_home/AI/GameEditor/linshi";
function fixture(t, io = fs) {
  const directory = fs.mkdtempSync(path.join(temporaryRoot, "cursor-journal-test-"));
  t.after(() => {
    assert.ok(path.resolve(directory).startsWith(path.resolve(temporaryRoot) + path.sep));
    fs.rmSync(directory, { recursive: true });
  });
  const output = [], controller = new AbortController();
  const report = createProbeReporter({ mode: "once", directory, controller, io,
    emit: (line) => output.push(JSON.parse(line)) });
  return { directory, output, controller, report,
    read: () => fs.readFileSync(report.file, "utf8").trim().split("\n").map(JSON.parse) };
}

test("write failure suppresses an unusable public login link and cancels admission", (t) => {
  const f = fixture(t, { ...fs, writeSync(fd, buffer, ...args) {
    if (buffer.includes('"kind":"login_required"')) throw new Error("disk-private");
    return fs.writeSync(fd, buffer, ...args);
  } });
  f.report.log("login_required", { url: "https://fixture.invalid/challenge", expiresInSeconds: 600 });
  assert.equal(f.controller.signal.aborted, true);
  assert.equal(f.output.at(-1).url, undefined);
  assert.equal(f.report.finish(), false);
  assert.ok(!JSON.stringify(f.output).includes("disk-private"));
});

test("identity proved during run preflight is retained even after an earlier inspection failure", (t) => {
  const f = fixture(t);
  f.report.log("login_completed");
  f.report.log("session_operation_failed", { operation: "inspect", code: "request_timeout" });
  f.report.log("account_before_inference", { accountMatched: true });
  f.report.log("account_after", { accountMatched: false });
  f.report.log("probe_stopped");
  assert.equal(f.report.finish(), true);
  assert.equal(f.read().at(-1).accountMatched, true);
  assert.equal(f.read().at(-1).authReceived, true);
});

test("partial writes are completed before fsync and do not truncate JSON lines", (t) => {
  let writes = 0, syncs = 0;
  const f = fixture(t, { ...fs, writeSync(fd, buffer, offset, length) {
    writes++;
    return fs.writeSync(fd, buffer, offset, Math.min(length, 13));
  }, fsyncSync(fd) { syncs++; fs.fsyncSync(fd); } });
  f.report.log("login_completed");
  f.report.log("probe_stopped");
  assert.equal(f.report.finish(), true);
  assert.equal(f.read().length, 4);
  assert.equal(syncs, 4);
  assert.ok(writes > syncs);
});

test("close failure is separate from the already synced complete journal", (t) => {
  const f = fixture(t, { ...fs, closeSync(fd) {
    fs.closeSync(fd);
    throw new Error("close-private");
  } });
  f.report.log("probe_stopped");
  assert.equal(f.report.finish(), false);
  assert.equal(f.read().at(-1).receiptComplete, true);
  assert.equal(f.output.at(-1).receiptComplete, true);
  assert.equal(f.output.at(-1).receiptClosed, false);
  assert.equal(f.controller.signal.aborted, true);
});

test("unbounded command receipts cancel at the journal limit instead of growing indefinitely", (t) => {
  const f = fixture(t);
  for (let i = 0; i < 300; i++) f.report.log("session_command_rejected", { reason: "unknown_command" });
  assert.equal(f.report.finish(), false);
  assert.equal(f.controller.signal.aborted, true);
  assert.equal(f.read().length, 256);
  assert.ok(!f.read().some((row) => row.kind === "probe_summary"));
});

test("a failed fsync aborts startup and closes the owned file before any authorization", (t) => {
  let closed = 0;
  assert.throws(() => fixture(t, { ...fs, fsyncSync() { throw new Error("sync-private"); },
    closeSync(fd) { closed++; fs.closeSync(fd); } }), { code: "receipt_write_failed" });
  assert.equal(closed, 1);
});

test("each attempt has a different exclusive journal and leaves prior evidence intact", (t) => {
  const f = fixture(t);
  f.report.log("probe_stopped");
  f.report.finish();
  const before = fs.readFileSync(f.report.file);
  const other = createProbeReporter({ mode: "account", directory: f.directory,
    controller: new AbortController(), emit: () => {} });
  other.log("probe_stopped");
  other.finish();
  assert.notEqual(other.file, f.report.file);
  assert.deepEqual(fs.readFileSync(f.report.file), before);
});

test("a real child exit leaves synced authorization evidence without claiming completed cleanup", (t) => {
  const f = fixture(t);
  f.report.log("probe_stopped");
  f.report.finish();
  const script = `import { createProbeReporter } from './tools/cursor_remote/receipt.mjs';
    const report = createProbeReporter({mode:'once',directory:process.argv[1],
      controller:new AbortController()});
    report.log('login_completed');
    process.exit(9);`;
  const child = spawnSync(process.execPath, ["--input-type=module", "-e", script, f.directory], {
    cwd: new URL("../../", import.meta.url), encoding: "utf8", timeout: 5000, windowsHide: true,
  });
  assert.equal(child.status, 9, child.stderr);
  const opened = JSON.parse(child.stdout.trim().split("\n")[0]);
  const rows = fs.readFileSync(opened.path, "utf8").trim().split("\n").map(JSON.parse);
  assert.equal(rows.at(-1).kind, "login_completed");
  assert.ok(!rows.some((row) => row.kind === "probe_summary"));
});

test("durable error hints remain advisory and never replace successful authentication", (t) => {
  const f = fixture(t);
  f.report.log("login_completed");
  f.report.log("account", { accountMatched: true });
  f.report.log("inference_start", { wireRevision: 2, attemptLimit: 1, fallback: false });
  f.report.log("inference_failed", {
    code: "connect_remote_error", remoteCursorError: "GPT_4_VISION_PREVIEW_RATE_LIMIT",
    remoteCursorRetryable: true, remoteCursorAction: "login", remoteCursorHintsStatus: "recognized",
    replayAllowed: false, message: "secret-body",
  });
  f.report.log("probe_stopped");
  assert.equal(f.report.finish(), true);
  const summary = f.read().at(-1);
  assert.equal(summary.remoteCursorRetryable, true);
  assert.equal(summary.remoteCursorAction, "login");
  assert.equal(summary.authReceived, true);
  assert.equal(summary.accountMatched, true);
  assert.equal(summary.replayAllowed, false);
  assert.equal(summary.inferenceAttempts, 1);
  assert.ok(!JSON.stringify(f.read()).includes("secret"));
});

test("journal projection rejects non-boolean retry hints and arbitrary action labels", () => {
  for (const value of ["secret", 1, {}, ["login"]]) {
    const event = projectReceipt("inference_failed", {
      remoteCursorRetryable: value, remoteCursorAction: value,
      remoteCursorError: value, remoteConnectCode: value,
    });
    assert.equal(event.remoteCursorRetryable, null);
    assert.equal(event.remoteCursorAction, null);
    assert.equal(event.remoteCursorError, null);
    assert.equal(event.remoteConnectCode, null);
    assert.ok(!JSON.stringify(event).includes("secret"));
  }
});
