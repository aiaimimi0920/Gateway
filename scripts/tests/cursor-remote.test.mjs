import test from "node:test";
import assert from "node:assert/strict";
import net from "node:net";
import { once } from "node:events";
import { createHash } from "node:crypto";
import { challenge, login, tokenClaims } from "../../tools/cursor_remote/auth.mjs";
import { bindIdentity, emailHash, summarizeUsage } from "../../tools/cursor_remote/qualification.mjs";
import { catalogSummary, requireAccountModel } from "../../tools/cursor_remote/catalog_wire.mjs";
import { field, fields, frame, textRequest, TextDecoderState } from "../../tools/cursor_remote/protocol.mjs";
import { argumentsFor, safeCode } from "../../tools/cursor_remote/probe.mjs";
import { endpoints, parseJson, ProbeError, request, validateTarget } from "../../tools/cursor_remote/transport.mjs";

const token = () => ["header", Buffer.from(JSON.stringify({
  sub: "github|fixture-user", exp: Date.now() / 1000 + 600,
})).toString("base64url"), "signature"].join(".");
const json = (data, status = 200) => ({ status, contentType: "application/json", body: Buffer.from(JSON.stringify(data)) });
const update = (tag, bytes) => frame(field(1, field(tag, bytes)));
const ending = () => frame(Buffer.from("{}"), 2);
const text = () => update(1, field(1, "CURSOR REMOTE OK"));
const ended = () => update(14, Buffer.alloc(0));

test("PKCE challenge contains no verifier; exact official destination", () => {
  const auth = challenge(), url = new URL(auth.url);
  assert.equal(url.origin, "https://www.cursor.com");
  assert.equal(url.pathname, "/loginDeepControl");
  assert.equal(url.searchParams.get("challenge"),
    createHash("sha256").update(auth.verifier).digest("base64url"));
  assert.ok(!auth.url.includes(auth.verifier));
  assert.notEqual(challenge().verifier, auth.verifier);
});

test("poll waits only for 202/404 and returns no refresh material", async () => {
  const secret = token(), auth = challenge();
  let count = 0;
  let firstPollUrl;
  const result = await login(auth, {}, async (url, options) => {
    validateTarget(url);
    assert.equal(url, firstPollUrl ??= url);
    assert.equal(options.method, "GET");
    return ++count < 3 ? json({}, count === 1 ? 202 : 404)
      : json({ accessToken: secret, refreshToken: "do-not-persist" });
  }, async () => {});
  assert.equal(result, secret);
  assert.equal(count, 3);
  count = 0;
  await assert.rejects(login(auth, {}, async () => {
    count++; return json({ secret: "never-print" }, 403);
  }), { code: "login_poll_rejected" });
  assert.equal(count, 1);
});

test("identity requires authenticated full subject plus expected email", () => {
  const secret = token(), expected = emailHash("owner@example.test");
  assert.equal(bindIdentity(secret, { authId: "github|fixture-user",
    email: "owner@example.test" }, expected), "fixture-user");
  for (const me of [{ authId: "fixture-user", email: "owner@example.test" },
    { authId: "github|fixture-user", email: "other@example.test" }]) {
    assert.throws(() => bindIdentity(secret, me, expected), { code: "account_identity_mismatch" });
  }
  assert.throws(() => tokenClaims("invalid"), { code: "invalid_login_token" });
});

test("account conditions reject missing fields, paid, trial and team without claiming entitlement", () => {
  const valid = { membershipType: "free", limitType: "user",
    individualUsage: { onDemand: { enabled: false, used: 0 } } };
  assert.equal(summarizeUsage(valid).accountConditionsMet, true);
  assert.equal(summarizeUsage(valid).includedRemaining, null);
  assert.equal(summarizeUsage(valid).qualified, undefined);
  for (const bad of [{}, { ...valid, membershipType: "pro" },
    { ...valid, membershipType: "free trial" }, { ...valid, limitType: "team" },
    { ...valid, individualUsage: {} },
    { ...valid, individualUsage: { onDemand: { enabled: "false" } } },
    { ...valid, individualUsage: { onDemand: { enabled: true } } }]) {
    assert.equal(summarizeUsage(bad).accountConditionsMet, false);
  }
});

test("destinations and poll parameters are exact and redirects remain rejected", () => {
  validateTarget(endpoints.me);
  for (const target of ["https://api2.cursor.sh.evil.test/auth/poll",
    endpoints.me + "?token=x", endpoints.me + "#x",
    "https://user@api2.cursor.sh/aiserver.v1.DashboardService/GetMe",
    "http://api2.cursor.sh/auth/poll", "https://api2.cursor.sh/unknown"]) {
    assert.throws(() => validateTarget(target), ProbeError);
  }
  assert.throws(() => parseJson(json({ secret: "not shown" }, 302)),
    { code: "upstream_http_error", status: 302 });
  assert.equal(safeCode(new Error("Bearer very-secret")), "probe_failed");
});

test("single ASK request has explicit model and no tools", () => {
  const message = textRequest("fixture-model");
  assert.equal(message[0], 0);
  assert.equal(message.readUInt32BE(1), message.length - 5);
  const run = fields(fields(message.subarray(5))[0].value);
  assert.deepEqual(run.map((item) => item.tag), [1, 2, 4, 5, 9, 16, 25, 34]);
  assert.equal(fields(run.find((item) => item.tag === 9).value)[0].value.toString(), "fixture-model");
  const item = (tag) => run.find((entry) => entry.tag === tag);
  assert.equal(item(1).value.length, 0); // No fabricated history.
  assert.deepEqual(field(4, item(4).value), Buffer.from([0x22, 0x00])); // Empty tools message.
  assert.equal(item(34).wire, 0);
  assert.equal(item(34).value, 0n);
  assert.deepEqual(field(34, 0), Buffer.from([0x90, 0x02, 0x00])); // Optional zero is present.
  assert.match(item(25).value.toString(), /^[0-9a-f-]{36}$/);
  assert.notDeepEqual(item(25).value, item(5).value);
  const action = fields(fields(item(2).value)[0].value);
  assert.deepEqual(action.map((entry) => entry.tag), [1, 2]);
  const context = fields(action[1].value);
  assert.deepEqual(context.map(({ tag, wire, value }) => [tag, wire, value]), [[17, 0, 0n], [24, 0, 0n]]);
  const user = fields(action[0].value);
  assert.deepEqual(user.map((entry) => entry.tag), [1, 2, 4]);
  assert.equal(user.find((entry) => entry.tag === 4).value, 2n); // ASK, never agent.
  const nextRun = fields(fields(textRequest("fixture-model").subarray(5))[0].value);
  assert.notDeepEqual(item(25).value, nextRun.find((entry) => entry.tag === 25).value);
});

test("only an admitted account selector is used without rewriting opaque IDs", () => {
  for (const defaultModel of ["auto", "default", "missing", null]) {
    assert.throws(() => requireAccountModel({
      defaultListed: true, defaultModel,
    }), { code: "account_default_model_not_verified" });
  }
  for (const modelId of ["fixture-model", "default", "auto"]) {
    const catalog = catalogSummary({ models: [{ modelId }] }, { model: { modelId } });
    assert.equal(requireAccountModel(catalog), modelId);
  }
});

test("strict Connect success survives single-byte fragmentation", () => {
  const decoder = new TextDecoderState();
  for (const byte of Buffer.concat([text(), ended(), ending()])) decoder.push(Buffer.from([byte]));
  assert.equal(decoder.finish().text, "CURSOR REMOTE OK");
});

test("EOF and incomplete terminal never count as success", () => {
  for (const bytes of [text(), Buffer.concat([text(), ended()]),
    Buffer.concat([text(), ending()]), Buffer.concat([text(), ended(), ending(), Buffer.from([0])])]) {
    const decoder = new TextDecoderState();
    decoder.push(bytes);
    assert.throws(() => decoder.finish(), ProbeError);
  }
});

test("reject tools, client actions, errors, compression and bad protobuf", () => {
  for (const bytes of [frame(field(2, Buffer.alloc(0))), update(2, Buffer.alloc(0)),
    update(12, Buffer.alloc(0)), frame(Buffer.from('{"error":{"message":"secret"}}'), 2),
    frame(Buffer.from("bad"), 1), frame(Buffer.from([0xff]))]) {
    const decoder = new TextDecoderState();
    assert.throws(() => decoder.push(bytes), ProbeError);
  }
});

test("malformed terminal payloads never complete a valid text prefix", () => {
  for (const terminal of [update(14, Buffer.from([0xff])), update(14, field(1, "bad")),
    update(14, Buffer.concat([field(1, 1), field(1, 2)])),
    frame(Buffer.from('{"unexpected":true}'), 2),
    frame(Buffer.from('{"metadata":{"key":"not-array"}}'), 2)]) {
    const decoder = new TextDecoderState();
    decoder.push(text());
    assert.throws(() => decoder.push(terminal), ProbeError);
  }
  const decoder = new TextDecoderState();
  decoder.push(Buffer.concat([text(), update(14, field(1, 3)),
    frame(Buffer.from('{"metadata":{"key":["value"]}}'), 2)]));
  assert.equal(decoder.finish().turnEnded, true);
});

test("Connect terminal diagnostics retain only standard codes, never messages or metadata", () => {
  const codes = ["canceled", "unknown", "invalid_argument", "deadline_exceeded", "not_found",
    "already_exists", "permission_denied", "resource_exhausted", "failed_precondition",
    "aborted", "out_of_range", "unimplemented", "internal", "unavailable", "data_loss", "unauthenticated"];
  for (const code of codes) {
    const decoder = new TextDecoderState();
    decoder.push(update(13, Buffer.alloc(0))); // Heartbeat is not output or model execution proof.
    decoder.push(frame(Buffer.from(JSON.stringify({
      error: { code, message: "private-secret", details: [{ type: "private-type", value: "private-value" }] },
      metadata: { private: ["private-metadata"] },
    })), 2));
    assert.equal(decoder.receipt().remoteConnectCode, code);
    assert.equal(decoder.receipt().endStream, true);
    assert.equal(decoder.receipt().textBytes, 0);
    assert.equal(decoder.receipt().turnEnded, false);
    assert.ok(!JSON.stringify(decoder.receipt()).includes("private"));
    assert.throws(() => decoder.finish(), { code: "connect_remote_error" });
  }
  for (const json of ['{"error":null}', '{"error":{}}', '{"error":{"code":null}}',
    '{"error":{"code":"private-secret"}}', '{"error":{"code":"internal","message":null}}',
    '{"error":{"code":"internal","code":"unknown"}}', '{"error":{"code":"internal","details":[null]}}',
    '{"metadata":{},"metadata":{}}']) {
    const decoder = new TextDecoderState();
    assert.throws(() => decoder.push(frame(Buffer.from(json), 2)), { code: "invalid_end_stream" });
    assert.equal(decoder.receipt().remoteConnectCode, null);
    assert.equal(decoder.receipt().endStream, false);
    assert.ok(!JSON.stringify(decoder.receipt()).includes("private"));
  }
});

test("observed Connect error code cannot hide trailing data or a truncated ending", () => {
  const terminal = frame(Buffer.from('{"error":{"code":"internal"}}'), 2);
  const partial = new TextDecoderState();
  partial.push(Buffer.concat([terminal, Buffer.from([0])]));
  assert.equal(partial.receipt().remoteConnectCode, "internal");
  assert.throws(() => partial.finish(), { code: "connect_truncated" });
  const extra = new TextDecoderState();
  assert.throws(() => extra.push(Buffer.concat([terminal, ending()])), { code: "data_after_end_stream" });
});

test("frame and text bounds fail closed", () => {
  const huge = Buffer.alloc(5); huge.writeUInt32BE(256 * 1024 + 1, 1);
  assert.throws(() => new TextDecoderState().push(huge), { code: "connect_frame_too_large" });
  const decoder = new TextDecoderState();
  assert.throws(() => decoder.push(update(1, field(1, "x".repeat(65537)))), { code: "text_too_large" });
});

test("required explicit arguments cannot select arbitrary endpoints", () => {
  assert.equal(argumentsFor(["--mode", "network", "--proxy-port", "42344"]).mode, "network");
  assert.throws(() => argumentsFor(["--mode", "once", "--proxy-port", "42344"]));
  assert.equal(argumentsFor(["--mode", "once", "--proxy-port", "42344",
    "--expected-email-sha256", "0".repeat(64)]).mode, "once");
  assert.throws(() => argumentsFor(["--endpoint", "https://evil.test"]));
});

test("real CONNECT refusal strips secrets and cleans sockets", { timeout: 5000 }, async () => {
  let received = "", closed = false, socketClosed;
  const server = net.createServer((socket) => {
    socketClosed = new Promise((resolve) => socket.once("close", () => {
      closed = true; resolve();
    }));
    socket.once("data", (bytes) => {
      received = bytes.toString();
      socket.end("HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n");
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  try {
    await assert.rejects(request(endpoints.me, { proxyPort: server.address().port,
      headers: { authorization: "Bearer very-secret" } }), { code: "proxy_connect_rejected" });
    await socketClosed;
  } finally {
    const done = once(server, "close"); server.close(); await done;
  }
  assert.equal(closed, true);
  assert.equal(received, "CONNECT api2.cursor.sh:443 HTTP/1.1\r\nHost: api2.cursor.sh:443\r\n\r\n");
});

test("caller headers cannot override the validated HTTP target or client identity", async () => {
  for (const key of [":authority", ":path", ":method", ":scheme", "Host", "User-Agent"]) {
    await assert.rejects(request(endpoints.me, { proxyPort: 1, headers: { [key]: "other" } }),
      { code: "reserved_request_header" });
  }
});

test("real stalled proxy is bounded and cancelled without fallback", { timeout: 5000 }, async () => {
  let connections = 0;
  const server = net.createServer((socket) => { connections++; socket.resume(); });
  server.listen(0, "127.0.0.1"); await once(server, "listening");
  try {
    await assert.rejects(request(endpoints.me, {
      proxyPort: server.address().port, timeoutMs: 30,
    }), { code: "request_timeout" });
  } finally {
    const done = once(server, "close"); server.close(); await done;
  }
  assert.equal(connections, 1);
});
