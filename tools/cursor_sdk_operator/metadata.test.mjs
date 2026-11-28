import assert from "node:assert/strict";
import { test } from "node:test";
import { inspectAccount, keyName } from "./metadata.mjs";

function fixture(t, overrides = {}) {
  const calls = [], events = [];
  const key = "synthetic";
  const auth = { apiKey: key, apiKeyExpiresAtMs: Date.now() + 300000, email: "user@example.invalid" };
  const me = { userId: 1, apiKeyName: keyName, userEmail: auth.email };
  const signal = new AbortController().signal;
  const sdk = {
    Agent: { create: () => assert.fail("no inference from metadata") },
    auth: { async login(options) {
      calls.push("login");
      assert.equal(options.store, null);
      assert.equal(options.signal, signal);
      assert.equal(options.apiKeyName, keyName);
      assert.equal(options.apiKeyTtlMs, 600000);
      assert.equal(typeof options.onLoginUrl, "function");
      return { ...auth, ...overrides.auth };
    } },
    async me(options) {
      calls.push("identity");
      assert.deepEqual(options, { apiKey: key });
      return { ...me, ...overrides.user };
    },
    models: { async list(options) {
      calls.push("catalog");
      assert.deepEqual(options, { apiKey: key });
      if (overrides.error) throw overrides.error;
      return overrides.catalog ?? [{ id: "auto" }];
    } },
  };
  t.after(() => assert.ok(!JSON.stringify(events).includes(key) && !JSON.stringify(events).includes("@")));
  return { run: () => inspectAccount(sdk, () => {}, e => events.push(e), signal), calls };
}

for (const [name, overrides, end, stages] of [
  ["catalog is not billing proof", {}, "auto_listed_billing_unverified", 3],
  ["no substitution", { catalog: [{ id: "auto-smart", aliases: ["auto"] }] }, "auto_not_listed", 3],
  ["invalid catalog", { catalog: {} }, "catalog_invalid", 3],
  ["no remote status invention", { error: new Error("raw-private") }, "catalog_failed_unknown", 3],
  ["preserve real SDK status", { error: { status: 403 } }, "catalog_failed_403", 3],
  ["service account rejected", { user: { userId: undefined } }, "identity_mismatch", 2],
  ["different principal rejected", { user: { userEmail: "other@example.invalid" } }, "identity_mismatch", 2],
  ["wrong key rejected", { user: { apiKeyName: "other" } }, "identity_mismatch", 2],
  ["overlong lifetime rejected", { auth: { apiKeyExpiresAtMs: Date.now() + 86400000 } }, "credential_scope_unverified", 1],
]) test(name, async t => {
  const f = fixture(t, overrides);
  assert.equal(await f.run(), end);
  assert.equal(f.calls.length, stages);
});
