// This operator fixture intentionally has no Agent, model send or production route.
export const keyName = "Gateway personal SDK metadata check";
const ttlMs = 10 * 60_000;

export async function inspectAccount(Cursor, openBrowser, report, signal) {
  let phase = "login";
  try {
    const login = await Cursor.auth.login({
      apiKeyName: keyName, apiKeyTtlMs: ttlMs, store: null,
      // Suppress the SDK's fallback printing of a one-use URL.
      openBrowser, onLoginUrl() {}, signal,
    });
    const remaining = login.apiKeyExpiresAtMs - Date.now();
    if (!login.apiKey || !login.email || !(remaining > 0 && remaining <= ttlMs + 5000))
      return "credential_scope_unverified";
    phase = "identity";
    const me = await Cursor.me({ apiKey: login.apiKey });
    if (!(Number.isSafeInteger(me.userId) && me.userId > 0 &&
        me.apiKeyName === keyName && typeof me.userEmail === "string" &&
        me.userEmail.toLowerCase() === login.email.toLowerCase())) return "identity_mismatch";
    report("sdk_user_verified");
    phase = "catalog";
    const models = await Cursor.models.list({ apiKey: login.apiKey });
    if (!Array.isArray(models)) return "catalog_invalid";
    // Only an exact public id counts. An alias or another automatic model is not substituted.
    return models.some(m => m?.id === "auto") ? "auto_listed_billing_unverified" : "auto_not_listed";
  } catch (error) {
    // No raw error strings, endpoints, email, returned credentials or browser challenges.
    const status = [400, 401, 402, 403, 404, 429].includes(error?.status) ? error.status : "unknown";
    return `${phase}_failed_${status}`;
  }
}
