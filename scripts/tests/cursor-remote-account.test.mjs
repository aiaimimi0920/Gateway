import test from "node:test";
import assert from "node:assert/strict";
import { account, emailHash, models } from "../../tools/cursor_remote/qualification.mjs";
import { billingSummary, inferenceReasons, integerAmount } from "../../tools/cursor_remote/billing.mjs";
import { inferOnce, runWithFreshCatalog } from "../../tools/cursor_remote/inference.mjs";
import { expectedReply, field, frame } from "../../tools/cursor_remote/protocol.mjs";
import { endpoints, ProbeError } from "../../tools/cursor_remote/transport.mjs";
import { catalogSummary } from "../../tools/cursor_remote/catalog_wire.mjs";

const expected = emailHash("owner@example.test");
const token = () => ["header", Buffer.from(JSON.stringify({
  sub: "github|fixture-user", exp: Date.now() / 1000 + 600,
})).toString("base64url"), "signature"].join(".");
const json = (value, status = 200) => ({ status, contentType: "application/json", body: Buffer.from(JSON.stringify(value)) });
const catalog = catalogSummary({ models: [{ modelId: "fixture-model" }] }, { model: { modelId: "fixture-model" } });
const usage = () => ({ membershipType: "free", limitType: "user",
  individualUsage: { onDemand: { enabled: false, used: 0 },
    plan: { used: 0, remaining: 0, totalPercentUsed: 1 } } });
const responses = () => ({
  [endpoints.me]: { authId: "github|fixture-user", email: "owner@example.test" },
  [endpoints.usage]: usage(),
  [endpoints.grants]: { hasCreditGrants: false, totalCents: 0, usedCents: 0 },
  [endpoints.stripe]: { membershipType: "free", customerBalance: "0" },
  [endpoints.teams]: { teams: [] },
  [endpoints.hardLimit]: { noUsageBasedAllowed: true },
});
function caller(values, run) {
  return async (url, options) => {
    if (url === endpoints.run) return run(options);
    assert.ok(Object.hasOwn(values, url), "unexpected endpoint");
    return json(values[url]);
  };
}
function success(options, text = expectedReply) {
  options.onChunk(Buffer.concat([
    frame(field(1, field(1, field(1, text)))),
    frame(field(1, field(14, Buffer.alloc(0)))), frame(Buffer.from("{}"), 2),
  ]));
  return { status: 200, body: Buffer.alloc(0) };
}

test("model scan handles more than 256 entries and never exposes credential variants",
  async () => {
    const items = Array.from({ length: 700 }, (_, index) => ({
      modelId: `fixture-${index}`,
      apiKeyCredentials: { apiKey: "must-not-escape" },
    }));
    const result = await models(token(), {}, async (url) => json(
      url === endpoints.models ? { models: items }
        : { model: { modelId: "fixture-0", apiKeyCredentials: { apiKey: "secret" } } }));
    assert.deepEqual(result, { entryCount: 700, uniqueModelCount: 700,
      defaultModel: "fixture-0", defaultListed: true, selectorSafe: false, selectorRisks: ["byok_credentials"] });
    assert.ok(!JSON.stringify(result).includes("secret"));
    assert.ok(!JSON.stringify(result).includes("must-not-escape"));
    assert.equal((await models(token(), {}, async () => json({}))).selectorSafe, false);
  });

test("billing projection distinguishes explicit empty/zero from missing, null and negative credits", () => {
  for (const value of [undefined, null, "", " ", "0.5", true, Number.MAX_VALUE]) {
    assert.equal(integerAmount(value), null);
  }
  assert.equal(integerAmount("-250"), -250);
  assert.equal(integerAmount("0"), 0);
  assert.deepEqual(billingSummary({}, {}, {}), {
    hasCreditGrants: null, creditBalanceCents: null, creditGrantTotalCents: null, creditGrantUsedCents: null,
    stripeFree: null, customerBalance: null, teamCount: null,
    personalNoUsageBasedAllowed: null, alternateLimitSource: null,
  });
  assert.equal(billingSummary({}, {}, []).teamCount, null);
});

test("real identity binding precedes every read of billing sources", async () => {
  let calls = 0;
  await assert.rejects(account(token(), expected, {}, async () => {
    calls++; return json({ authId: "github|someone-else", email: "owner@example.test" });
  }), { code: "account_identity_mismatch" });
  assert.equal(calls, 1);
});

test("session Run cannot read a fresh catalog before binding the same identity", async () => {
  const calls = [];
  await assert.rejects(runWithFreshCatalog(token(), expected, {}, () => {}, async (url) => {
    calls.push(url);
    return json({ authId: "github|someone-else", email: "owner@example.test" });
  }), { code: "account_identity_mismatch" });
  assert.deepEqual(calls, [endpoints.me]);
});

test("Free percentage is not replaced by the zero-cent balance", async () => {
  const a = await account(token(), expected, {}, caller(responses()));
  assert.equal(a.includedRemaining, 0);
  assert.equal(a.includedPercentUsed, 1);
  assert.deepEqual(inferenceReasons(a), []);
  for (const includedPercentUsed of [null, undefined, -1, 100, 101, NaN]) {
    assert.ok(inferenceReasons({ ...a, includedPercentUsed })
      .includes("included_allowance_not_confirmed"));
  }
});

test("alternate billing sources, malformed responses and failed reads keep Run closed", async () => {
  for (const [endpoint, value] of [
    [endpoints.grants, { hasCreditGrants: true }],
    [endpoints.grants, { creditBalanceCents: 1 }],
    [endpoints.grants, { hasCreditGrants: false, totalCents: 0, usedCents: null }],
    [endpoints.grants, { hasCreditGrants: false, totalCents: null, usedCents: 0 }],
    [endpoints.grants, { hasCreditGrants: false, totalCents: 100, usedCents: 0 }],
    [endpoints.grants, { hasCreditGrants: false, totalCents: 0, usedCents: 100 }],
    [endpoints.grants, { hasCreditGrants: false, totalCents: -100, usedCents: 0 }],
    [endpoints.stripe, { membershipType: "free", customerBalance: "-100" }],
    [endpoints.stripe, { membershipType: "pro", customerBalance: 0 }],
    [endpoints.teams, { teams: [{ id: 1 }] }],
    [endpoints.hardLimit, {}], [endpoints.hardLimit, { noUsageBasedAllowed: false }],
    [endpoints.hardLimit, { noUsageBasedAllowed: true, isSetupPromoActive: true }],
    [endpoints.hardLimit, { noUsageBasedAllowed: true, perUserFirstPartyModelsAdditionalBudgetDollars: 1 }],
    [endpoints.usage, { ...usage(), individualUsage: {} }],
  ]) {
    const data = responses(); data[endpoint] = value;
    let runs = 0;
    await assert.rejects(inferOnce(token(), expected, catalog, {}, () => {},
      caller(data, () => { runs++; return {}; })), { code: "free_inference_conditions_not_met" });
    assert.equal(runs, 0);
  }
  const a = await account(token(), expected, {}, async (url, options) => {
    if (url === endpoints.teams) throw new ProbeError("upstream_http_error", 403);
    return caller(responses())(url, options);
  });
  assert.equal(a.billing.teamCount, null);
  assert.deepEqual(a.billing.errors,
    [{ operation: "teams", code: "upstream_http_error", status: 403 }]);
  assert.ok(inferenceReasons(a).includes("billing_read_failed"));
});

test("successful schema-default account checks admit opaque selector once, not Free attribution", async () => {
  const data = responses();
  data[endpoints.grants] = {};
  data[endpoints.teams] = {};
  const selector = catalogSummary({ models: [{ modelId: "default" }] }, { model: { modelId: "default" } });
  let runs = 0;
  const result = await inferOnce(token(), expected, selector, {}, () => {},
    caller(data, (options) => { runs++; return success(options); }));
  assert.equal(runs, 1);
  assert.equal(result.requestedModel, "default");
  assert.equal(result.actualModel, null);
  assert.equal(result.freeAttribution, "not_proven_by_protocol");
});

test("single admitted Run has no retry and keeps requested model separate from actual model", async () => {
  let runs = 0;
  const logs = [];
  const result = await inferOnce(token(), expected, catalog, {}, (kind, data) => logs.push({ kind, data }),
    caller(responses(), (options) => { runs++; return success(options); }));
  assert.equal(runs, 1);
  assert.equal(result.requestedModel, "fixture-model");
  assert.equal(result.actualModel, null);
  assert.equal(result.freeAttribution, "not_proven_by_protocol");
  assert.equal(logs.find((row) => row.kind === "inference_result").data.replyMatchesExpected, true);
  assert.ok(!JSON.stringify(logs).includes("signature"));
});

test("untrusted generated output stays out of safe receipts", async () => {
  const logs = [];
  const text = "arbitrary output must-not-escape";
  const result = await inferOnce(token(), expected, catalog, {}, (kind, data) => logs.push({ kind, data }),
    caller(responses(), (options) => success(options, text)));
  assert.equal(result.text, text);
  const receipt = logs.find((row) => row.kind === "inference_result").data;
  assert.equal(receipt.replyMatchesExpected, false);
  assert.equal(receipt.textBytes, Buffer.byteLength(text));
  assert.equal(Object.hasOwn(receipt, "text"), false);
  assert.ok(!JSON.stringify(logs).includes(text));
});

test("authentication, timeout and truncated-run failures never refresh, replay or fallback", async () => {
  for (const failure of [() => ({ status: 401 }), () => { throw new ProbeError("request_timeout"); },
    () => ({ status: 200 })]) {
    let runs = 0;
    await assert.rejects(inferOnce(token(), expected, catalog, {}, () => {},
      caller(responses(), () => { runs++; return failure(); })), ProbeError);
    assert.equal(runs, 1);
  }
});

test("terminal error and unknown delivery have distinct safe receipts but neither permits replay", async () => {
  for (const terminalError of [false, true]) {
    const logs = [];
    let runs = 0;
    await assert.rejects(inferOnce(token(), expected, catalog, {}, (kind, data) => logs.push({ kind, ...data }),
      caller(responses(), (options) => {
        runs++;
        if (terminalError) options.onChunk(frame(Buffer.from(JSON.stringify({
          error: { code: "failed_precondition", message: "must-not-escape",
            details: [{ type: "aiserver.v1.ErrorDetails", value: "CAU" }] },
        })), 2));
        if (terminalError) return { status: 200 };
        throw new ProbeError("request_timeout");
      })), ProbeError);
    assert.equal(runs, 1);
    const failure = logs.find((row) => row.kind === "inference_failed");
    assert.equal(failure.deliveryState, terminalError ? "remote_terminal_error" : "delivery_unknown");
    assert.equal(failure.remoteConnectCode, terminalError ? "failed_precondition" : null);
    assert.equal(failure.remoteCursorError, terminalError ? "BAD_MODEL_NAME" : null);
    assert.equal(failure.replayAllowed, false);
    assert.ok(!JSON.stringify(logs).includes("must-not-escape"));
  }
});

test("error frame followed by transport failure or malformed trailer remains unknown delivery", async () => {
  for (const reset of [true, false]) {
    const logs = [];
    let runs = 0;
    await assert.rejects(inferOnce(token(), expected, catalog, {}, (kind, data) => logs.push({ kind, ...data }),
      caller(responses(), (options) => {
        runs++;
        options.onChunk(frame(Buffer.from('{"error":{"code":"internal"}}'), 2));
        if (reset) throw new ProbeError("http2_reset");
        options.onChunk(Buffer.from([0]));
        return { status: 200 };
      })), ProbeError);
    assert.equal(runs, 1);
    const failure = logs.find((row) => row.kind === "inference_failed");
    assert.equal(failure.deliveryState, "delivery_unknown");
    assert.equal(failure.remoteConnectCode, "internal");
    assert.equal(failure.replayAllowed, false);
  }
});
