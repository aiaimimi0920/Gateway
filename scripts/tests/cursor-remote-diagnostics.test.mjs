import test from "node:test";
import assert from "node:assert/strict";
import { dashboardSummary, inspectDashboard, responseShape } from "../../tools/cursor_remote/diagnostics.mjs";
import { inspectBilling, inferenceReasons } from "../../tools/cursor_remote/billing.mjs";
import { endpoints, ProbeError } from "../../tools/cursor_remote/transport.mjs";
import { inspectRemote } from "../../tools/cursor_remote/probe.mjs";
import { emailHash } from "../../tools/cursor_remote/qualification.mjs";

const json = (value, status = 200) => ({ status, contentType: "application/json", body: Buffer.from(JSON.stringify(value)) });

test("diagnostic projection normalizes the known HardLimit schema, not arbitrary strings", () => {
  const empty = dashboardSummary({}, {}, {});
  assert.equal(empty.plan.name, "unconfirmed");
  assert.equal(empty.limits.noUsageBasedAllowed, false);
  assert.equal(empty.limits.hardLimit, 0);
  assert.equal(empty.period.includedPercentUsed, null);
  const projected = dashboardSummary({
    planInfo: { planName: "PRIVATE-SECRET", price: "secret", planOwner: "private-account" },
  }, { no_usage_based_allowed: true, hard_limit: 0 }, {
    planUsage: { totalPercentUsed: 0.5, remaining: 0 },
    spendLimitUsage: { individualUsed: 0, limitType: "user" },
  });
  assert.equal(projected.plan.owner, null);
  assert.equal(projected.limits.noUsageBasedAllowed, true);
  assert.equal(projected.period.includedPercentUsed, 0.5);
  assert.ok(!JSON.stringify(projected).toLowerCase().includes("secret"));
  assert.ok(!JSON.stringify(projected).includes("private-account"));
});

test("shape logging only reveals fixed requested fields, never arbitrary keys or values", () => {
  assert.deepEqual(responseShape({ hasCreditGrants: null, privateToken: "secret" },
    ["hasCreditGrants", "totalCents"]), {
    fieldCount: 2, fields: { hasCreditGrants: "null", totalCents: "missing" },
  });
});

test("read-only dashboard probes use explicit personal scope and expose named failures", async () => {
  const calls = [];
  const result = await inspectDashboard("private-token", {}, async (url, options) => {
    calls.push(url);
    assert.equal(options.body, url === endpoints.plan ? "{}" : '{"personalScope":true}');
    assert.equal(options.headers.authorization, "Bearer private-token");
    if (url === endpoints.hardLimit) return json({ error: "private-token" }, 403);
    return json({});
  });
  assert.deepEqual(calls.sort(), [endpoints.plan, endpoints.hardLimit, endpoints.currentPeriod].sort());
  assert.deepEqual(result.errors, [{ operation: "hard_limit", code: "upstream_http_error", status: 403 }]);
  assert.ok(!JSON.stringify(result).includes("private-token"));
  const controller = new AbortController(); controller.abort();
  await assert.rejects(inspectDashboard("token", { signal: controller.signal },
    async () => { throw new ProbeError("cancelled"); }), { code: "cancelled" });
});

test("schema-default empty grants cannot mask a team 403 or qualify the account", async () => {
  const billing = await inspectBilling("token", "private-cookie", {}, async (url) => {
    if (url === endpoints.grants) return json({});
    if (url === endpoints.teams) return json({ error: "private-cookie" }, 403);
    return json({ membershipType: "free", customerBalance: 0 });
  });
  assert.deepEqual(billing.responseShapes.credit_grants, { fieldCount: 0, presentFields: [] });
  assert.equal(billing.teamCount, null);
  assert.equal(billing.hasCreditGrants, false);
  assert.ok(!JSON.stringify(billing).includes("private-cookie"));
  const reasons = inferenceReasons({ accountMatched: true, accountConditionsMet: true,
    onDemandUsed: 0, includedPercentUsed: 0.5, billing,
    dashboard: { limits: { noUsageBasedAllowed: true, hardLimit: 0 } } });
  assert.ok(!reasons.includes("absence_of_credit_grants_not_confirmed"));
  assert.ok(reasons.includes("absence_of_team_billing_not_confirmed"));
  assert.ok(reasons.includes("billing_read_failed"));
});

test("cancelled parallel billing and dashboard reads wait for every sibling to settle", async () => {
  for (const operation of [
    (options, call) => inspectBilling("token", "cookie", options, call),
    (options, call) => inspectDashboard("token", options, call),
  ]) {
    const controller = new AbortController(); controller.abort();
    let release, calls = 0, finished = false;
    const pending = operation({ signal: controller.signal }, async () => {
      if (++calls === 1) throw new ProbeError("cancelled");
      if (calls === 2) await new Promise((resolve) => { release = resolve; });
      return json({});
    });
    const rejection = assert.rejects(pending, { code: "cancelled" }).then(() => { finished = true; });
    await new Promise((resolve) => setImmediate(resolve));
    assert.equal(finished, false);
    release(); await rejection;
    assert.ok(calls === 3 || calls === 4);
  }
});

test("catalog failure does not hide successful dashboard diagnostics or release sibling work early", async () => {
  const token = ["header", Buffer.from(JSON.stringify({
    sub: "github|fixture-user", exp: Date.now() / 1000 + 600,
  })).toString("base64url"), "signature"].join(".");
  const logs = [];
  let release, finished = false;
  const pending = inspectRemote(token, emailHash("owner@example.test"), {},
    (kind, data) => logs.push({ kind, ...data }), async (url) => {
      if (url === endpoints.me) return json({ authId: "github|fixture-user", email: "owner@example.test" });
      if (url === endpoints.models) throw new ProbeError("invalid_model_catalog");
      if (url === endpoints.plan) await new Promise((resolve) => { release = resolve; });
      return json({});
    }).then(() => { finished = true; });
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(finished, false);
  release(); await pending;
  assert.ok(logs.some((row) => row.kind === "dashboard_diagnostics"));
  assert.ok(logs.some((row) => row.kind === "inspection_read_failed" && row.operation === "models"));
  assert.equal(logs.at(-1).modelSelectorKind, "unavailable");
  assert.equal(logs.at(-1).inferenceAttempts, 0);
});
