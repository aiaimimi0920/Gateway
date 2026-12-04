// Provider boundaries compare parsed components, not untrusted URL text.
export function isUnderHost(hostname, domain) {
  return hostname === domain || hostname.endsWith(`.${domain}`);
}

export function tryWebUrl(value) {
  if (typeof value !== "string") return null;
  try {
    const url = new URL(value);
    if ((url.protocol === "https:" || url.protocol === "http:") && !url.username && !url.password) return url;
  } catch {
    // Missing or malformed values are not candidates.
  }
  return null;
}

export function hasHttpsOrigin(value, origin) {
  const url = tryWebUrl(value);
  return url !== null && url.protocol === "https:" && url.origin === origin;
}

export function isHttpsAtDomain(value, domain) {
  const url = tryWebUrl(value);
  return url?.protocol === "https:" && !url.port && isUnderHost(url.hostname, domain);
}
