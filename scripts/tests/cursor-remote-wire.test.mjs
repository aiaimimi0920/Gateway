import test from "node:test";
import assert from "node:assert/strict";
import { creditGrants, hardLimit, teamsSummary, alternateLimitSource } from "../../tools/cursor_remote/account_wire.mjs";
import { catalogSummary, requireAccountModel } from "../../tools/cursor_remote/catalog_wire.mjs";
import { inspectBilling } from "../../tools/cursor_remote/billing.mjs";
import { endpoints, parseJson, ProbeError } from "../../tools/cursor_remote/transport.mjs";

const json = (value) => ({ status: 200, contentType: "application/json", body: Buffer.from(JSON.stringify(value)) });
const raw = (text) => ({ ...json({}), body: Buffer.from(text) });
const catalog = (model, listed = model) => catalogSummary({ models: [listed] }, { model });

test("only admitted JSON can reach scalar defaults; failures never become empty successes", () => {
  const zero = { hasCreditGrants: false, creditBalanceCents: 0, totalCents: 0, usedCents: 0 };
  assert.deepEqual(creditGrants(parseJson(json({}))), zero);
  assert.deepEqual(creditGrants(parseJson(json(zero))), zero);
  assert.deepEqual(creditGrants(parseJson(json({ has_credit_grants: false, total_cents: "0" }))), zero);
  assert.deepEqual(teamsSummary(parseJson(json({}))), { teamCount: 0 });
  for (const response of [
    { ...json({}), status: 403 }, { ...json({}), contentType: undefined },
    { ...json({}), contentType: "text/html" }, raw("[]"), raw("null"),
    { ...json({}), body: Buffer.from([0xff]) },
  ]) assert.throws(() => creditGrants(parseJson(response)), ProbeError);
});

test("reject duplicate keys recursively, escaped aliases, unsafe and lossy integer numbers", () => {
  for (const text of [
    '{"usedCents":1,"usedCents":0}', '{"a":{"x":1,"x":2}}', '{"a":[{"x":1,"x":2}]}',
    '{"usedCents":1,"used\\u0043ents":0}', '{"usedCents":9007199254740993}',
    '{"usedCents":0.000000000000000000000001e-999}', '{"usedCents":1e999}',
    '{"usedCents":1.0000000000000000000001}', '{"a":1,}', '{"a":01}',
    '{"a":' + "[".repeat(66) + "0" + "]".repeat(66) + "}",
  ]) assert.throws(() => parseJson(raw(text)), { code: "invalid_json_response" });
  assert.deepEqual(parseJson(raw('{"a":0.5,"b":"a\\\\b\\\"c","nested":[{},[]]}')),
    { a: 0.5, b: 'a\\b"c', nested: [{}, []] });
});

test("JSON rejection reports only local reason labels, never response bytes or native messages", () => {
  for (const [text, jsonReason] of [
    ['{"private":1,"private":2}', "json_duplicate_key"],
    ['{"private":1.0}', "json_integer_form"],
    ['{"private":1e999}', "json_nonfinite_number"],
    ["[]", "json_object_required"], ["private-token", "json_syntax_or_encoding"],
  ]) {
    assert.throws(() => parseJson(raw(text)), (error) => {
      assert.equal(error.code, "invalid_json_response");
      assert.equal(error.jsonReason, jsonReason);
      assert.ok(!JSON.stringify(error).includes("private"));
      return true;
    });
  }
});

test("ProtoJSON schema rejects wrappers, aliases together, null, unsafe int64 and wrong types", () => {
  for (const value of [
    { data: {} }, { result: {} }, { creditGrants: {} }, { unknown: 0 },
    { hasCreditGrants: false, has_credit_grants: false }, { totalCents: 0, total_cents: "0" },
    { hasCreditGrants: null }, { hasCreditGrants: 0 }, { totalCents: null },
    { totalCents: true }, { totalCents: "0.0" }, { totalCents: "0e0" },
    { totalCents: 0.5 }, { totalCents: "9007199254740993" },
    { totalCents: "-9223372036854775809" }, { totalCents: "9223372036854775808" },
  ]) assert.throws(() => creditGrants(value), ProbeError);
  assert.equal(creditGrants({ totalCents: "-1" }).totalCents, -1);
  for (const value of [{ teams: null }, { teams: {} }, { teams: [null] }, { data: { teams: [] } }]) {
    assert.throws(() => teamsSummary(value), ProbeError);
  }
  assert.equal(teamsSummary({ teams: [{ role: "FREE_OWNER" }] }).teamCount, 1);
});

test("HardLimit implicit off is never usage-based prohibition; optional amounts retain presence", () => {
  const empty = hardLimit({});
  assert.equal(empty.noUsageBasedAllowed, false);
  assert.equal(empty.isSetupPromoActive, false);
  assert.equal(empty.perUserFirstPartyModelsAdditionalBudgetDollars, null);
  assert.equal(empty.perUserFirstPartyModelsAdditionalBudgetUnlimited, null);
  assert.equal(alternateLimitSource(empty), false);
  assert.equal(hardLimit({ no_usage_based_allowed: true }).noUsageBasedAllowed, true);
  for (const value of [
    { noUsageBasedAllowed: null }, { noUsageBasedAllowed: "true" },
    { noUsageBasedAllowed: true, no_usage_based_allowed: true }, { hardLimit: 2147483648 },
    { perUserFirstPartyModelsAdditionalBudgetUnlimited: 0 }, { data: {} },
  ]) assert.throws(() => hardLimit(value), ProbeError);
  for (const value of [
    { isSetupPromoActive: true }, { hasPendingSetupOnboardingCreditClaim: true },
    { perUserFirstPartyModelsAdditionalBudgetDollars: 1 },
    { perUserFirstPartyModelsAdditionalBudgetUnlimited: true }, { hardLimitPerUser: 1 },
  ]) assert.equal(alternateLimitSource(hardLimit(value)), true);
});

test("billing queries express personal scope and never send browser cookies to DashboardService", async () => {
  const seen = [];
  const summary = await inspectBilling("synthetic-token", "synthetic-cookie", {}, async (url, options) => {
    seen.push(url);
    if (url === endpoints.stripe) {
      assert.equal(options.method, "GET");
      assert.equal(options.headers.cookie, "synthetic-cookie");
      return json({ membershipType: "free", customerBalance: 0 });
    }
    assert.equal(options.headers.cookie, undefined);
    assert.equal(options.headers.authorization, "Bearer synthetic-token");
    assert.equal(options.method, "POST");
    const bodies = {
      [endpoints.grants]: { includeAllProducts: true, includePersonalTeam: true },
      [endpoints.teams]: { activeOnly: false }, [endpoints.hardLimit]: { personalScope: true },
    };
    assert.deepEqual(JSON.parse(options.body), bodies[url]);
    return json(url === endpoints.hardLimit ? { noUsageBasedAllowed: true } : {});
  });
  assert.equal(seen.length, 4);
  assert.equal(summary.creditBalanceCents, 0);
  assert.equal(summary.teamCount, 0);
  assert.equal(summary.personalNoUsageBasedAllowed, true);
  assert.deepEqual(summary.errors, []);
});

test("selector checks default and matching entry before dropping credential or variant data", () => {
  const base = { modelId: "default", maxMode: false };
  for (const mutation of [
    { apiKeyCredentials: { apiKey: "must-not-escape" } }, { azureCredentials: {} },
    { bedrockCredentials: {} }, { thinkingDetails: {} }, { maxMode: true },
  ]) {
    for (const pair of [[{ ...base, ...mutation }, base], [base, { ...base, ...mutation }]]) {
      const result = catalog(...pair);
      assert.equal(result.selectorSafe, false);
      assert.throws(() => requireAccountModel(result), { code: "account_default_model_not_verified" });
      assert.ok(!JSON.stringify(result).includes("must-not-escape"));
    }
  }
  assert.equal(requireAccountModel(catalog(base)), "default");
  assert.equal(requireAccountModel(catalog({ model_id: "default", max_mode: false })), "default");
});

test("unknown structure and credential aliases cannot silently qualify an account model", () => {
  for (const value of [
    { modelId: "default", credentials: {} }, { modelId: "default", futureVariant: false },
    { modelId: "default", model_id: "default" }, { modelId: "default", api_key_credentials: null },
    { modelId: "default", maxMode: null }, { modelId: "default", maxMode: "false" },
    { modelId: "default", aliases: [1] }, "default",
  ]) assert.throws(() => catalog(value), ProbeError);
  assert.throws(() => catalogSummary({ models: [], data: {} }, {}), ProbeError);
  assert.throws(() => catalogSummary({}, { model: { modelId: "default" }, data: {} }), ProbeError);
  const duplicate = catalogSummary({ models: [{ modelId: "default" }, { modelId: "default" }] },
    { model: { modelId: "default" } });
  assert.equal(duplicate.selectorSafe, false);
  assert.deepEqual(duplicate.selectorRisks, ["ambiguous_model_id"]);
  assert.equal(catalogSummary({}, {}).selectorSafe, false);
  assert.equal(catalogSummary({ models: [{ modelId: "other" }] },
    { model: { modelId: "default" } }).selectorSafe, false);
});
