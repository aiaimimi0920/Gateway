import { describe, expect, it } from "vitest";
import { parseChatgptWebMaterial, applyChatgptWebMaterial } from "./chatgptWebMaterial";
import { buildCredentialSecretPatches } from "./credentialDocument";
import { routeDocument } from "./credentialDocumentTestFixtures";

const sample = () => ({ authToken: "web-access-fixture", expiresAt: "2099-01-01T00:00:00+00:00",
  cookieHeader: "session=web-cookie-fixture", userAgent: "Browser/1", deviceId: "device", sessionId: "session",
  clientVersion: "v1", language: "zh-CN", debug: { token: "do-not-save" } });

describe("independent ChatGPT Web session import", () => {
  it("normalizes worker material and drops debug/raw fields", () => {
    const material = parseChatgptWebMaterial(JSON.stringify(sample()));
    expect(material.expiresAt).toBe("2099-01-01T00:00:00.000Z");
    expect(material.extraBody).toMatchObject({ deviceId: "device", clientVersion: "v1" });
    expect(material.sessionId).toBe("session");
    expect(JSON.stringify(material)).not.toContain("do-not-save");
  });

  it("uses token expiry rather than the longer browser session expiry", () => {
    const exp = 4070908800;
    const accessToken = `e30.${btoa(JSON.stringify({ exp })).replaceAll("=", "")}.sig`;
    const material = parseChatgptWebMaterial(JSON.stringify({ ...sample(), authToken: accessToken, expiresAt: "2099-01-01T00:00:00Z" }));
    expect(material.expiresAt).toBe(new Date(exp * 1000).toISOString());
  });

  it.each([
    { name: "OAuth material", input: { access_token: "codex-token", refresh_token: "codex-refresh" }, sentinels: ["codex-token", "codex-refresh"], reason: /OAuth/ },
    { name: "multiline Cookie", input: { ...sample(), cookieHeader: "x=cookie-fixture\r\nInjected: yes" }, sentinels: ["cookie-fixture", "Injected"], reason: /Cookie/ },
    { name: "invalid token expiry", input: { ...sample(), expiresAt: "not-a-date" }, sentinels: ["not-a-date"], reason: /到期时间无效/ },
    { name: "session expiry only", input: { ...sample(), expiresAt: undefined, expires: "2099-01-01T00:00:00Z" }, sentinels: ["2099-01-01T00:00:00Z"], reason: /缺少有效的 token 到期时间/ },
    { name: "missing User-Agent", input: { ...sample(), userAgent: "" }, sentinels: [], reason: /User-Agent/ },
    { name: "oversized import", input: { ...sample(), authToken: "oversized-fixture".repeat(8193) }, sentinels: ["oversized-fixture"], reason: /128 KiB/ },
  ])("rejects $name without echoing input", ({ input, sentinels, reason }) => {
    let failure: unknown;
    try { parseChatgptWebMaterial(JSON.stringify(input)); } catch (error) { failure = error; }
    expect(failure).toBeInstanceOf(Error);
    const diagnostic = String(failure);
    expect(diagnostic).toMatch(reason);
    for (const sentinel of [...sentinels, sample().authToken, "web-cookie-fixture"]) {
      expect(diagnostic).not.toContain(sentinel);
    }
  });

  it("keeps secrets out of the document and rebases secret patches by identity", () => {
    const document = routeDocument([{ id: "web", preset: "chatgpt-web-reverse", credentials: [{ id: "account", headers: { Accept: "text/event-stream" } }] }]);
    const result = applyChatgptWebMaterial(document, "web", "account", parseChatgptWebMaterial(JSON.stringify(sample())));
    const serialized = JSON.stringify(result.document);
    expect(serialized).not.toContain("web-access-fixture");
    expect(serialized).not.toContain("web-cookie-fixture");
    expect(serialized).toContain("text/event-stream");
    result.document.providers.unshift({ id: "other", credentials: [] });
    const patches = buildCredentialSecretPatches({ activeDocument: document, draftDocument: result.document,
      activeSecrets: [], credentialSecretEdits: result.secretEdits });
    expect(patches).toContainEqual({ path: "/providers/1/credentials/0/headers/Cookie", operation: "replace", value: "session=web-cookie-fixture" });
    expect(patches).toContainEqual({ path: "/providers/1/credentials/0/api_key", operation: "replace", value: "web-access-fixture" });
    expect(JSON.stringify(document)).not.toContain("Browser/1");
  });

  it("refuses to import Web materials into Codex OAuth", () => {
    const document = routeDocument([{ id: "codex", preset: "chatgpt-codex-oauth-official-api", credentials: [{ id: "account" }] }]);
    expect(() => applyChatgptWebMaterial(document, "codex", "account", parseChatgptWebMaterial(JSON.stringify(sample())))).toThrow();
  });

  it("clears the original lower-case path before replacing the canonical Cookie", () => {
    const document = routeDocument([{ id: "web", preset: "chatgpt-web-reverse", credentials: [{ id: "account", headers: {} }] }]);
    const result = applyChatgptWebMaterial(document, "web", "account", parseChatgptWebMaterial(JSON.stringify({ ...sample(), timezone: null })));
    const patches = buildCredentialSecretPatches({ activeDocument: document, draftDocument: result.document,
      activeSecrets: [{ path: "/providers/0/credentials/0/headers/cookie", configured: true }], credentialSecretEdits: result.secretEdits });
    expect(patches.filter((entry) => entry.path.toLowerCase().endsWith("/headers/cookie"))).toEqual([
      { path: "/providers/0/credentials/0/headers/cookie", operation: "clear" },
      { path: "/providers/0/credentials/0/headers/Cookie", operation: "replace", value: "session=web-cookie-fixture" },
    ]);
  });

  it("accepts a worker without sessionId and clears stale session material", () => {
    const document = routeDocument([{ id: "web", preset: "chatgpt-web-reverse", credentials: [{ id: "account" }] }]);
    const material = parseChatgptWebMaterial(JSON.stringify({ ...sample(), sessionId: null }));
    const result = applyChatgptWebMaterial(document, "web", "account", material);
    expect(result.secretEdits).toContainEqual({ providerId: "web", credentialId: "account", field: "extra_body/sessionId", operation: "clear" });
  });
});
