import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { runSavedOnce, cliCompatibilityExperiment } from "../../tools/cursor_remote/run_saved_once.mjs";
import { createProbeReporter } from "../../tools/cursor_remote/receipt.mjs";
import { emailHash } from "../../tools/cursor_remote/qualification.mjs";
import { endpoints, ProbeError } from "../../tools/cursor_remote/transport.mjs";
import { expectedReply, field, frame } from "../../tools/cursor_remote/protocol.mjs";

const temporaryRoot = "C:/Users/Public/nas_home/AI/GameEditor/linshi";
const json = (value) => ({ status: 200, contentType: "application/json", body: Buffer.from(JSON.stringify(value)) });
function fixture(t, change = {}) {
  const dir = fs.mkdtempSync(path.join(temporaryRoot, "cursor-saved-once-test-"));
  t.after(() => {
    assert.ok(path.resolve(dir).startsWith(path.resolve(temporaryRoot) + path.sep));
    fs.rmSync(dir, { recursive: true });
  });
  const token = `header.${Buffer.from(JSON.stringify({
    sub: "github|fixture-user", exp: Math.floor(Date.now() / 1000) + 600,
  })).toString("base64url")}.signature`;
  const route = "https://agentn.global.api5.cursor.sh";
  const values = {
    [endpoints.me]: { authId: change.mismatch ? "wrong" : "github|fixture-user", email: "owner@example.test" },
    [endpoints.usage]: { membershipType: "free", limitType: "user", individualUsage: {
      onDemand: { enabled: false, used: change.paid ? 1 : 0 }, plan: { totalPercentUsed: 0.5 } } },
    [endpoints.grants]: {}, [endpoints.teams]: {},
    [endpoints.stripe]: { membershipType: "free", customerBalance: 0 },
    [endpoints.hardLimit]: { noUsageBasedAllowed: true },
    [endpoints.models]: { models: [{ modelId: "default" }] },
    [endpoints.defaultModel]: { model: { modelId: "default" } },
    [endpoints.cliModels]: { models: [{ modelId: "default" }] },
    [endpoints.cliDefaultModel]: { model: { modelId: change.model ? "other" : "default" } },
    [endpoints.parameterModels]: null, // The dedicated branch below emits unary protobuf.
    [endpoints.serverConfig]: { http2Config: change.http1 ? "FORCE_BIDI_DISABLED" : "UNSPECIFIED",
      clientVersionStatus: change.update ? { updateLevel: "CLIENT_UPDATE_LEVEL_REQUIRED" } : undefined,
      agentUrlConfig: { agentUrl: route, agentnUrl: change.route ? "https://other.test" : route,
        localLoopInferenceUrl: route } },
  };
  let file, released = false, changed = false, siblingSettled = false;
  const calls = [], output = [];
  const run = () => runSavedOnce(["--data-root", dir, "--revision", "r2-000000000000",
    "--provider", "cursor-remote", "--credential", "cursor-fixture", "--proxy-port", "1"], {
    compatibilityExperiment: change.compatibility,
    open: (selection) => {
      assert.equal(selection.credentialId, "cursor-fixture");
      return {
        checkCurrent: () => { if (changed) throw new ProbeError("saved_revision_changed"); },
        use: (callback) => callback(token, emailHash("owner@example.test")),
        release: () => {
          if (change.sibling) assert.equal(siblingSettled, true);
          released = true;
        },
      };
    },
    reporter: (options) => {
      const reporter = createProbeReporter({ ...options, directory: dir, emit: (line) => output.push(JSON.parse(line)),
        io: { ...fs, writeSync(fd, bytes, ...rest) {
          if (change.disk && bytes.includes('"kind":"inference_start"')) throw new Error("private-disk-error");
          return fs.writeSync(fd, bytes, ...rest);
        } } });
      file = reporter.file;
      return reporter;
    },
    call: async (url, options) => {
      calls.push(url);
      assert.equal(options.signal.aborted, false);
      assert.equal(options.headers["x-ghost-mode"], "true");
      assert.match(options.headers["x-request-id"], /^[0-9a-f-]{36}$/);
      assert.equal(options.headers["x-cursor-client-version"],
        change.compatibility ? "cli-2026.11.22-e9042b2" : undefined);
      assert.equal(options.headers["x-cursor-client-type"], change.compatibility ? "cli" : undefined);
      if (change.revision && url === endpoints.me) changed = true;
      if (change.sibling && url === endpoints.serverConfig) throw new ProbeError("upstream_http_error", 503);
      if (change.sibling && url === endpoints.models) {
        await new Promise((resolve) => setTimeout(resolve, 20));
        siblingSettled = true;
      }
      if (url !== endpoints.run) {
        assert.ok(Object.hasOwn(values, url), "login/refresh/arbitrary URLs forbidden");
        if (url === endpoints.parameterModels) return { status: 200, contentType: "application/proto",
          body: field(2, Buffer.concat([field(1, "default"), field(5, change.noAgent ? 0 : 1),
            field(46, change.retention ? 1 : 0), field(30, Buffer.concat([
              field(3, change.max ? 1 : 0),
              ...(change.params ? [field(1, Buffer.concat([field(1, "private"), field(2, "private")]))] : []),
            ]))])) };
        return json(values[url]);
      }
      if (change.timeout) throw new ProbeError("request_timeout");
      if (change.cancel) { process.emit("SIGINT"); throw new ProbeError("cancelled"); }
      assert.equal(options.duplex, true);
      assert.equal(options.headers.authorization, `Bearer ${token}`);
      if (change.limited) {
        const bytes = Buffer.concat([field(1, 28), field(2, Buffer.concat([
          field(1, "Upgrade your free plan: private-text"), field(4, 1), field(10, field(1, "login")),
        ]))]);
        options.onChunk(frame(Buffer.from(JSON.stringify({ error: { code: "resource_exhausted",
          details: [{ type: "aiserver.v1.ErrorDetails", value: bytes.toString("base64").replace(/=+$/, "") }] } })), 2));
      } else options.onChunk(Buffer.concat([
        frame(field(1, field(1, field(1, expectedReply)))),
        frame(field(1, field(14, Buffer.alloc(0)))), frame(Buffer.from("{}"), 2),
      ]));
      return { status: 200 };
    },
  });
  return { run, calls, output, released: () => released, records: () => {
    const bytes = fs.readFileSync(file, "utf8");
    for (const secret of [token, "owner@example.test", expectedReply, "private-text", "other.test"]) {
      assert.ok(!(bytes + JSON.stringify(output)).includes(secret));
    }
    return bytes.trim().split("\n").map(JSON.parse);
  } };
}

test("saved once binds identity, route and selector before one ASK; no login or secret export", async (t) => {
  const f = fixture(t);
  assert.equal((await f.run()).text, expectedReply);
  assert.equal(f.calls[0], endpoints.me);
  assert.equal(f.calls.filter((url) => url === endpoints.run).length, 1);
  const records = f.records(), summary = records.at(-1);
  const start = records.find((r) => r.kind === "inference_start");
  assert.equal(start.wireRevision, 4);
  assert.equal(start.ghostMode, true);
  assert.equal(start.webCapabilities, false);
  assert.equal(summary.credentialSource, "gateway_active_revision");
  assert.equal(summary.authReceived, true);
  assert.equal(summary.accountMatched, true);
  assert.equal(summary.inferenceAttempts, 1);
  assert.equal(summary.inferenceStatus, "succeeded");
  assert.equal(summary.freeAttribution, "not_proven");
  assert.equal(f.released(), true);
});

test("identity, account, revision, route, transport and model gates each deny Run", async (t) => {
  for (const [option, code] of [
    ["mismatch", "account_identity_mismatch"], ["paid", "free_inference_conditions_not_met"],
    ["revision", "saved_revision_changed"], ["route", "saved_run_route_unconfirmed"],
    ["http1", "saved_run_route_unconfirmed"], ["model", "saved_run_selection_unconfirmed"],
    ["params", "saved_run_selection_unconfirmed"], ["max", "saved_run_selection_unconfirmed"],
    ["noAgent", "saved_run_selection_unconfirmed"], ["retention", "saved_run_selection_unconfirmed"],
    ["update", "saved_run_client_update_required"],
  ]) {
    const f = fixture(t, { [option]: true });
    await assert.rejects(f.run(), { code });
    assert.equal(f.calls.includes(endpoints.run), false);
    assert.equal(f.records().at(-1).inferenceAttempts, 0);
    if (option === "update") {
      assert.equal(f.records().at(-1).errorCode, code);
      assert.equal(f.calls.includes(endpoints.cliModels), false);
      assert.equal(f.calls.includes(endpoints.parameterModels), false);
    }
    assert.equal(f.released(), true);
  }
});

test("saved once never retries terminal errors or delivery-unknown; account remains authenticated", async (t) => {
  for (const [option, code] of [["limited", "connect_remote_error"], ["timeout", "request_timeout"]]) {
    const f = fixture(t, { [option]: true });
    await assert.rejects(f.run(), { code });
    const summary = f.records().at(-1);
    assert.equal(summary.accountMatched, true);
    assert.equal(summary.replayAllowed, false);
    assert.equal(summary.inferenceAttempts, 1);
    assert.equal(f.calls.filter((url) => url === endpoints.run).length, 1);
    assert.equal(f.records().some((r) => r.kind === "account_after"), true);
    if (option === "limited") {
      assert.equal(summary.remoteCursorRetryable, true);
      assert.deepEqual(summary.remoteCursorMessageSignals, ["upgrade", "free_plan"]);
    }
    assert.equal(f.released(), true);
  }
});

test("receipt admission failure prevents Run and does not misreport an attempt", async (t) => {
  const f = fixture(t, { disk: true });
  await assert.rejects(f.run(), { code: "cancelled" });
  assert.equal(f.calls.includes(endpoints.run), false);
  assert.equal(f.output.at(-1).inferenceAttempts, 0);
  assert.equal(f.output.at(-1).receiptComplete, false);
  assert.equal(f.released(), true);
});

test("cancel during Run prevents postflight, releases material and does not replay", async (t) => {
  const f = fixture(t, { cancel: true });
  await assert.rejects(f.run(), { code: "cancelled" });
  assert.equal(f.calls.at(-1), endpoints.run);
  assert.equal(f.calls.filter((url) => url === endpoints.run).length, 1);
  assert.equal(f.released(), true);
});

test("failed preflight settles parallel reads before releasing saved material", async (t) => {
  const f = fixture(t, { sibling: true });
  await assert.rejects(f.run(), { code: "upstream_http_error" });
  assert.equal(f.calls.includes(endpoints.run), false);
  assert.equal(f.released(), true);
});

test("pinned compatibility experiment retains REQUIRED evidence rather than fabricating NONE", async (t) => {
  const f = fixture(t, { update: true, compatibility: cliCompatibilityExperiment });
  assert.equal((await f.run()).text, expectedReply);
  assert.equal(f.calls.filter((url) => url === endpoints.run).length, 1);
  const rows = f.records();
  assert.equal(rows.find((r) => r.kind === "server_config").clientUpdateRequired, true);
  const experiment = rows.find((r) => r.kind === "client_compatibility_experiment");
  assert.equal(experiment.configVersionGate, "diagnostic_only");
  assert.equal(experiment.actualCliExecuted, false);
  assert.equal(experiment.fallback, false);
});

test("compatibility experiment cannot relax account, route, model or non-replay gates", async (t) => {
  for (const [option, code, runs] of [
    ["paid", "free_inference_conditions_not_met", 0], ["mismatch", "account_identity_mismatch", 0],
    ["route", "saved_run_route_unconfirmed", 0], ["http1", "saved_run_route_unconfirmed", 0],
    ["model", "saved_run_selection_unconfirmed", 0], ["revision", "saved_revision_changed", 0],
    ["limited", "connect_remote_error", 1], ["timeout", "request_timeout", 1],
  ]) {
    const f = fixture(t, { [option]: true, update: true, compatibility: cliCompatibilityExperiment });
    await assert.rejects(f.run(), { code });
    assert.equal(f.calls.filter((url) => url === endpoints.run).length, runs);
    assert.equal(f.records().at(-1).replayAllowed, false);
    assert.equal(f.released(), true);
  }
});

test("unknown compatibility labels reject before credentials or network", async () => {
  for (const compatibilityExperiment of ["cli", "999.0.0", true, null, {}]) {
    await assert.rejects(runSavedOnce([], { compatibilityExperiment,
      open: () => assert.fail("opened credential"), call: () => assert.fail("network") }),
    { code: "invalid_client_compatibility_experiment" });
  }
});
