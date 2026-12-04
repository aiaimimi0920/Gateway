function responseHeadersToObject(response) {
  const headers = {};
  response.headers.forEach((value, name) => {
    headers[name] = value;
  });
  return headers;
}

function getSetCookieValues(response) {
  if (typeof response.headers.getSetCookie === "function") {
    return response.headers.getSetCookie();
  }
  const single = response.headers.get("set-cookie");
  return single ? [single] : [];
}

async function collectTextResponse(response) {
  const text = await response.text();
  return {
    status: response.status,
    ok: response.ok,
    finalUrl: response.url,
    headers: responseHeadersToObject(response),
    setCookie: getSetCookieValues(response),
    text,
  };
}

// Diagnostics parse response text but never need to hold an unbounded decoded body.
async function readDiagnosticText(response, maxBytes = 32 * 1024 * 1024) {
  if (!response.body) return "";
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  const parts = [];
  let bytes = 0;
  let complete = false;
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) {
        complete = true;
        return parts.join("") + decoder.decode();
      }
      bytes += value.byteLength;
      if (bytes > maxBytes) throw new RangeError("Gemini diagnostic response exceeds the byte limit");
      parts.push(decoder.decode(value, { stream: true }));
    }
  } finally {
    if (!complete) await reader.cancel().catch(() => {});
    reader.releaseLock();
  }
}

async function collectBytesResponse(response) {
  const bytes = Buffer.from(await response.arrayBuffer());
  return {
    status: response.status,
    ok: response.ok,
    finalUrl: response.url,
    headers: responseHeadersToObject(response),
    setCookie: getSetCookieValues(response),
    bytes,
  };
}

function tryParseJson(text) {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

function textPreview(value, max = 800) {
  const text = String(value ?? "");
  return text.length > max ? `${text.slice(0, max)}...[truncated]` : text;
}

function redactHeaders(headers) {
  const cloned = { ...(headers || {}) };
  for (const key of Object.keys(cloned)) {
    const lowered = key.toLowerCase();
    if (["cookie", "set-cookie", "authorization", "proxy-authorization", "x-goog-api-key", "location"].includes(lowered)) {
      cloned[key] = "<redacted>";
    }
  }
  return cloned;
}

function diagnosticUrl(value) {
  if (!value) return null;
  try {
    const url = new URL(value);
    if (!["http:", "https:", "ws:", "wss:"].includes(url.protocol)) return null;
    return url.origin + (url.pathname === "/" ? "" : url.pathname);
  } catch {
    return null;
  }
}

export {
  responseHeadersToObject,
  getSetCookieValues,
  collectTextResponse,
  readDiagnosticText,
  collectBytesResponse,
  tryParseJson,
  textPreview,
  redactHeaders,
  diagnosticUrl,
};
