// Owns one capture lifetime and at most one compatibility generation; never logs credentials.
import {
  buildLegacyValidationRequest, isLegacyBootstrapSource,
  isProcessSessionValidationRequest, legacyResponseContainsParis, VALIDATION_BODY_LIMIT,
} from "./gemini-web-capture-compat.mjs";

async function validateLegacy(context, source, options) {
  const request = buildLegacyValidationRequest({
    url: source.url(), postData: source.postData(), headers: await source.allHeaders(),
  }, options.prompt);
  const cookies = await context.cookies([options.targetUrl, request.url]);
  const runtime = options.extractRuntime({
    requestUrl: request.url, postData: new URLSearchParams(request.form).toString(),
    headers: request.headers, cookies, currentUrl: request.headers.referer || options.targetUrl,
  });
  let response;
  try {
    // Playwright applies the current browser jar to this exact URL, including Path and expiry.
    response = await context.request.post(request.url, {
      headers: request.headers, form: request.form,
      timeout: 60_000, maxRedirects: 0, maxRetries: 0,
    });
    const body = await response.body();
    if (body.length > VALIDATION_BODY_LIMIT
      || !legacyResponseContainsParis(response.status(), body.toString("utf8"))) {
      throw new Error(`Gemini Web HTTP validation did not return a Paris assistant answer (HTTP ${response.status()}).`);
    }
    return { ...runtime, responseStatus: response.status(), responseContainsParis: true,
      captureMode: "legacy_http_validation" };
  } catch (error) {
    if (error.message.startsWith("Gemini Web HTTP validation")) throw error;
    // Playwright errors may contain query/session data; do not propagate their request log.
    const reason = /timeout|timed out/i.test(error.message) ? "timeout"
      : /closed|disposed/i.test(error.message) ? "closed" : "transport";
    throw new Error(`Gemini Web HTTP compatibility validation failed (${reason}); refresh the saved login session.`);
  } finally { await response?.dispose(); }
}

export function waitForGeminiWebRuntime(context, options) {
  return new Promise((resolve, reject) => {
    let settled = false;
    let validationStarted = false;
    let validationRequested = Boolean(options.resumeValidation);
    let latestSource = null;
    const finish = (error, runtime) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      context.off("response", onResponse);
      context.off("close", onClose);
      if (error) reject(error); else resolve(runtime);
    };
    const validate = async () => {
      if (!validationRequested || !latestSource || validationStarted || settled) return;
      validationStarted = true;
      try { finish(null, await validateLegacy(context, latestSource, options)); }
      catch (error) { finish(error); }
    };
    const onClose = () => finish(new Error("Gemini Web login window closed before HTTP validation completed."));
    const onResponse = async (response) => {
      const request = response.request();
      const url = new URL(request.url());
      if (url.origin === "https://accounts.google.com" && request.isNavigationRequest()
        && /\/signin\/(?:v\d+\/)?(?:rejected|deniedsigninrejected)\/?$/i.test(url.pathname)
        && response.status() >= 200 && response.status() < 300) {
        // A rejection document is terminal, not a failed validation prompt or an expired credential.
        // Ignore embedded frames. Do not read the login body, query string or account details.
        let frame;
        try { frame = request.frame(); } catch { return; }
        if (!frame.parentFrame()) finish(new Error("Google 已拒绝在此专用浏览器登录。本次未导入账号。"));
        return;
      }
      if (url.origin !== "https://gemini.google.com" && url.origin !== "https://geminiweb-pa.clients6.google.com") return;
      const postData = request.postData();
      if (response.status() === 200 && isLegacyBootstrapSource(url.href, postData)) {
        latestSource = request;
        // The bootstrap and validation response can arrive in either order.
        void validate();
      }
      if (isProcessSessionValidationRequest(url.href, postData, options.prompt)) {
        validationRequested = true;
        void validate();
        return;
      }
      if (!options.isLegacyRequest(url.href) || !options.containsPrompt(postData)) return;
      if (validationStarted || settled) return;
      validationStarted = true;
      try {
        const [headers, cookies, body] = await Promise.all([
          request.allHeaders(), context.cookies([options.targetUrl, request.url()]), response.body(),
        ]);
        if (body.length > VALIDATION_BODY_LIMIT) throw new Error("Gemini Web validation response exceeded its limit.");
        const runtime = options.extractRuntime({ requestUrl: url.href, postData,
          headers, cookies, currentUrl: response.frame()?.url() || options.targetUrl });
        finish(null, { ...runtime, responseStatus: response.status(),
          responseContainsParis: legacyResponseContainsParis(response.status(), body.toString("utf8")) });
      } catch { finish(new Error("Gemini Web validation capture failed; no credentials were imported.")); }
    };
    const timeout = setTimeout(() => finish(new Error(validationRequested && !latestSource
      ? "Gemini Web validation timed out: no authenticated legacy bootstrap was captured. Retry or use Web session JSON."
      : "Timed out waiting for Gemini Web login and a validated HTTP reply; no credentials were imported."
    )), options.timeoutMs);
    context.on("response", onResponse);
    context.on("close", onClose);
  });
}
