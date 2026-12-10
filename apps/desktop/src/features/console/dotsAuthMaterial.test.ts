import { expect, it } from "vitest";
import { DOTS_AUTH_MAX_BYTES, parseDotsAuthImport } from "./dotsAuthMaterial";

it.each([
  { access_token: " fixture-token ", account_id: " fixture-account " },
  { tokens: { access_token: "fixture-token", account_id: "fixture-account" } },
  { tokens: { access: "fixture-token" }, account_id: "fixture-account" },
  { access_token: "fixture-token", access: "fixture-token", account_id: "fixture-account",
    tokens: { access_token: "fixture-token", account_id: "fixture-account" } },
])("extracts only explicit Dots access token and account identity: %j", (source) => {
  expect(parseDotsAuthImport(JSON.stringify(source))).toEqual({ accessToken: "fixture-token", accountId: "fixture-account" });
});

it("discards refresh/id tokens and other metadata without inferring an account from JWT claims", () => {
  const source = { tokens: { access_token: "fixture.jwt.token", refresh_token: "fixture-refresh", id_token: "fixture-id" },
    last_refresh: "2000-01-01", metadata: { accountId: "not-an-export-field" } };
  expect(parseDotsAuthImport(JSON.stringify(source))).toEqual({ accessToken: "fixture.jwt.token" });
});

it.each([
  [], null, 1, "token", { OPENAI_API_KEY: "fixture-key" }, { key: "fixture-key" },
  { tokens: { refresh_token: "fixture-refresh" } },
  { auth: { access_token: "nested-token" } }, { tokens: null, access_token: "fixture-token" },
  { tokens: [], access_token: "fixture-token" }, { tokens: {}, access_token: "fixture-token" },
  { access_token: null, access: "fixture-token" }, { access_token: 123 },
  { access_token: "one", access: "two" }, { access_token: "one", tokens: { access_token: "two" } },
  { account_id: "one", tokens: { access_token: "fixture-token", account_id: "two" } },
  { access_token: "fixture-token", account_id: ["wrong-type"] },
  { access_token: "fixture-token", account_id: "bad\r\nheader" },
  { access_token: "bad token" }, { access_token: "" }, { access_token: "x".repeat(32_769) },
])("rejects malformed, ambiguous or non-export auth shapes (#%#)", (source) => {
  expect(() => parseDotsAuthImport(JSON.stringify(source))).toThrow();
});

it.each([
  '{"access_token":"one","access_token":"two"}',
  '{"access_token":"one","access\\u005ftoken":"two"}',
  '{"tokens":{"access_token":"one","access_token":"one"}}',
  '{"tokens":{"access_token":"one"},"account_id":"one","account_id":"two"}',
  '{"access_token":"fixture-token","metadata":{"id":1,"id":2}}',
  '{"access_token":"fixture-token",}',
  '{"access_token":"fixture-token"} trailing',
  '{"access_token":"bad\\qescape"}',
])("rejects duplicate names and invalid JSON without echoing private input (#%#)", (source) => {
  expect(() => parseDotsAuthImport(source)).toThrow("Dots 认证材料格式无效");
  try { parseDotsAuthImport(source); } catch (error) { expect(String(error)).not.toContain(source); }
});

it("bounds both UTF-8 bytes and JSON complexity before projection", () => {
  expect(() => parseDotsAuthImport(JSON.stringify({ access_token: "ok", metadata: "中".repeat(50_000) }))).toThrow("128 KiB");
  expect(() => parseDotsAuthImport(" ".repeat(DOTS_AUTH_MAX_BYTES + 1))).toThrow("128 KiB");
  expect(() => parseDotsAuthImport(`{"access_token":"ok","metadata":${"[".repeat(18)}0${"]".repeat(18)}}`)).toThrow();
  expect(() => parseDotsAuthImport(JSON.stringify({ access_token: "ok", metadata: Array(2048).fill(null) }))).toThrow();
});

it("accepts a UTF-8 BOM within the original byte limit", () => {
  const json = '{"access_token":"fixture-token"}';
  const source = `\uFEFF${json}`.padEnd(DOTS_AUTH_MAX_BYTES - 2, " ");
  expect(parseDotsAuthImport(source)).toEqual({ accessToken: "fixture-token" });
  expect(() => parseDotsAuthImport(`${source} `)).toThrow("128 KiB");
});
