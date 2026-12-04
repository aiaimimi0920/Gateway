import { isHttpsAtDomain, isUnderHost, tryWebUrl } from "./browser-provider-url.mjs";
export { hasHttpsOrigin, isUnderHost, tryWebUrl } from "./browser-provider-url.mjs";

export function isGoogleCredentialUrl(url) {
  return url.protocol === "https:" && !url.port && !url.username && !url.password &&
    (isUnderHost(url.hostname, "google.com") || isUnderHost(url.hostname, "googleapis.com"));
}

export function isGeminiApiKeyUrl(url) {
  return isGoogleCredentialUrl(url) && (url.hostname === "generativelanguage.googleapis.com" ||
    isUnderHost(url.hostname, "clients6.google.com"));
}

export function requireGeminiSessionUrl(value) {
  const url = tryWebUrl(value);
  if (!url || (!isGeminiApiKeyUrl(url) && url.origin !== "https://gemini.google.com")) {
    throw new Error("Gemini session requests require an approved Google HTTPS endpoint");
  }
  return url;
}

// Browser cookies and captured RPC bodies in the diagnostics belong to this origin only.
export function requireGeminiCanvasOrigin(value) {
  const url = tryWebUrl(value);
  if (!url || url.origin !== "https://gemini.google.com") {
    throw new Error("Gemini Canvas replay requires the Gemini HTTPS origin");
  }
  return url;
}

export function fetchGeminiCanvasReplay(value, options, fetchImpl = globalThis.fetch) {
  const url = requireGeminiCanvasOrigin(value);
  return fetchImpl(url, { signal: AbortSignal.timeout(60_000), ...options, redirect: "error" });
}

export function isGeminiPublicMediaUrl(value) {
  return isHttpsAtDomain(value, "googleusercontent.com");
}

export function isGeminiMediaHostUrl(value) {
  const url = tryWebUrl(value);
  return url?.protocol === "https:" && !url.port &&
    (["googleusercontent.com", "googlevideo.com", "gvt1.com"].some((host) => isUnderHost(url.hostname, host)) ||
     url.hostname === "contribution.usercontent.google.com");
}

export function isCanvasCaptureUrl(value, { includeMediaHosts = false } = {}) {
  if (typeof value !== "string") return false;
  const url = tryWebUrl(value.replace(/^wss:/i, "https:"));
  if (url?.protocol !== "https:" || url.port) return false;
  return url.hostname === "gemini.google.com" || isUnderHost(url.hostname, "clients6.google.com") ||
    ["googleapis.com", "googleusercontent.com", "gstatic.com"].some((host) => isUnderHost(url.hostname, host)) ||
    (includeMediaHosts && isGeminiMediaHostUrl(url.href));
}

export function isGoogleSignInUrl(value) {
  const url = tryWebUrl(value);
  if (url?.protocol !== "https:" || url.port) return false;
  return url.hostname === "accounts.google.com" ||
    (url.hostname === "gemini.google.com" && /(?:^|\/)(?:signin|servicelogin)(?:\/|$)/i.test(url.pathname));
}
