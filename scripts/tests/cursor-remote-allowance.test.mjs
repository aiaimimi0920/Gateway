import test from "node:test";
import assert from "node:assert/strict";
import { allowanceSummary, inspectAllowance } from "../../tools/cursor_remote/allowance.mjs";
import { projectReceipt } from "../../tools/cursor_remote/receipt.mjs";
import { endpoints, ProbeError } from "../../tools/cursor_remote/transport.mjs";

test("optional Auto/API bucket percentages remain separate from total usage and request entitlement", () => {
  const result = allowanceSummary({ planInfo: { planName: "Free", standing: "STANDING_UNSPECIFIED" } },
    { enabled: true, planUsage: { totalPercentUsed: 0.5, autoPercentUsed: 0.5, apiPercentUsed: 100 },
      autoBucketModels: ["default", "private-model"], displayMessage: "private-text" }, "default");
  assert.equal(result.planFree, true);
  assert.equal(result.totalPercentUsed, 0.5);
  assert.equal(result.autoBucketExhausted, false);
  assert.equal(result.apiBucketExhausted, true);
  assert.equal(result.autoLimitCents, null);
  assert.equal(result.autoBucketModelCount, 2);
  assert.equal(result.defaultInAutoBucket, true);
  assert.equal(result.entitlementVerified, false);
  assert.ok(!JSON.stringify(projectReceipt("allowance", result)).includes("private"));
});

test("missing and zero limits never become proof of exhausted allowance or API eligibility", () => {
  const missing = allowanceSummary({}, {}, "default");
  assert.equal(missing.planInfoPresent, false);
  assert.equal(missing.planFree, null);
  assert.equal(missing.planUsagePresent, false);
  assert.equal(missing.apiBucketExhausted, null);
  const zero = allowanceSummary({ plan_info: { plan_name: "free" } },
    { plan_usage: { auto_spend: 0, auto_limit: 0 }, billing_cycle_end: "1234" }, "default");
  assert.equal(zero.autoUsedCents, 0);
  assert.equal(zero.autoBucketExhausted, null);
  assert.equal(zero.billingCycleEndRaw, 1234);
  assert.equal(zero.includedResetRaw, null);
});

test("malformed allowance responses cannot silently produce positive diagnostics", () => {
  for (const plan of [{ planInfo: null }, { planInfo: { standing: "secret" } },
    { planInfo: { planName: "free", plan_name: "free" } }]) {
    assert.throws(() => allowanceSummary(plan, {}, "default"), ProbeError);
  }
  for (const period of [{ planUsage: { apiPercentUsed: "0" } },
    { planUsage: { autoSpend: -1 } }, { planUsage: { apiLimit: 0.5 } },
    { planUsage: { apiLimit: "9007199254740993" } }, { autoBucketModels: [null] },
    { enabled: "true" }, { planUsage: null }, { data: {} }]) {
    assert.throws(() => allowanceSummary({}, period, "default"), ProbeError);
  }
});

test("allowance inspection uses only two fixed reads with personal scope and settles siblings", async () => {
  const calls = [];
  const result = await inspectAllowance("fixture", "default", {}, async (url, options) => {
    calls.push(url);
    assert.equal(options.headers.authorization, "Bearer fixture");
    assert.equal(options.body, url === endpoints.plan ? "{}" : '{"personalScope":true}');
    return { status: 200, contentType: "application/json", body: Buffer.from("{}") };
  });
  assert.deepEqual(calls, [endpoints.plan, endpoints.currentPeriod]);
  assert.equal(result.entitlementVerified, false);
  let settled = false;
  await assert.rejects(inspectAllowance("fixture", "default", {}, async (url) => {
    if (url === endpoints.plan) throw new ProbeError("upstream_http_error", 403);
    await new Promise((resolve) => setTimeout(resolve, 15));
    settled = true;
    return { status: 200, contentType: "application/json", body: Buffer.from("{}") };
  }), { code: "upstream_http_error", status: 403 });
  assert.equal(settled, true);
});
