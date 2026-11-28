import test from "node:test";
import assert from "node:assert/strict";
import { inspectServerConfig, safeClientVersion, serverConfigSummary } from "../../tools/cursor_remote/server_config.mjs";
import { projectReceipt } from "../../tools/cursor_remote/receipt.mjs";
import { endpoints, validateTarget } from "../../tools/cursor_remote/transport.mjs";

test("server config supports pinned enum forms and aliases without exposing response secrets", () => {
  const names = ["UNSPECIFIED", "FORCE_ALL_DISABLED", "FORCE_ALL_ENABLED",
    "FORCE_BIDI_DISABLED", "FORCE_BIDI_ENABLED"];
  for (const [index, name] of names.entries()) {
    for (const raw of [index, name, `HTTP2_CONFIG_${name}`]) {
      const result = serverConfigSummary({ http2_config: raw, config_version: "private-version",
        agent_url_config: { agent_url: "https://api2.cursor.sh/",
          agentn_url: "https://agentn.global.api5.cursor.sh", local_loop_inference_url: "" },
        googleWorkspaceMcpOAuthClient: { clientSecret: "private" } });
      assert.equal(result.http2Config, name);
      assert.equal(result.bidiExplicitlyDisabled, index === 1 || index === 3);
      assert.equal(result.agentRoute, "api_origin");
      assert.equal(result.agentnRoute, "current_run_origin");
      assert.equal(result.localLoopRoute, "absent");
      assert.equal(result.routeSelectionImplemented, false);
      assert.ok(!JSON.stringify(result).includes("private"));
      assert.deepEqual(projectReceipt("server_config", result), { kind: "server_config", ...result });
    }
  }
});

test("missing route config and enum stay non-authoritative, never allow arbitrary returned URLs", () => {
  const empty = serverConfigSummary({});
  assert.equal(empty.http2Config, "UNSPECIFIED");
  assert.equal(empty.agentUrlConfigPresent, false);
  assert.equal(empty.agentRoute, "absent");
  assert.equal(empty.clientVersionStatusPresent, false);
  assert.equal(empty.clientUpdateLevel, "UNSPECIFIED");
  assert.equal(empty.clientUpdateRequired, null);
  for (const url of ["http://127.0.0.1/", "https://api2.cursor.sh.evil.test/",
    "https://secret@api2.cursor.sh", "https://api2.cursor.sh/?token=secret",
    "https://api2.cursor.sh:444/", "https://agent.api5.cursor.sh"]) {
    const result = serverConfigSummary({ agentUrlConfig: { agentUrl: url } });
    assert.equal(result.agentRoute, "unapproved_origin");
    assert.ok(!JSON.stringify(result).includes(url));
  }
});

test("client version status preserves update level, not private version values or messages", () => {
  for (const [index, level] of ["UNSPECIFIED", "NONE", "RECOMMENDED", "REQUIRED"].entries()) {
    for (const raw of [index, level, `CLIENT_UPDATE_LEVEL_${level}`]) {
      for (const snake of [false, true]) {
        const key = (name) => snake ? name.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`) : name;
        const result = serverConfigSummary({ [key("clientVersionStatus")]: {
          [key("updateLevel")]: raw, [key("currentClientVersion")]: "private-client",
          [key("minSupportedClientVersion")]: "private-supported",
          [key("minAllowedClientVersion")]: "private-allowed",
          message: "private-message https://private.test/?token=private",
        } });
        assert.equal(result.clientVersionStatusPresent, true);
        assert.equal(result.clientUpdateLevel, level);
        assert.equal(result.clientUpdateRequired, index === 0 ? null : index === 3);
        for (const field of ["currentClientVersionPresent", "minSupportedClientVersionPresent",
          "minAllowedClientVersionPresent", "clientVersionMessagePresent"]) assert.equal(result[field], true);
        assert.ok(!JSON.stringify(result).includes("private"));
        assert.deepEqual(projectReceipt("server_config", result), { kind: "server_config", ...result });
      }
    }
  }
  assert.equal(serverConfigSummary({ clientVersionStatus: {} }).clientUpdateRequired, null);
});

test("invalid or ambiguous client version fields fail without copying upstream values", () => {
  for (const clientVersionStatus of [
    null, [], "private", { updateLevel: 4 }, { updateLevel: -1 }, { updateLevel: 1.5 },
    { updateLevel: "UNKNOWN" }, { updateLevel: null }, { updateLevel: 3, update_level: 3 },
    { currentClientVersion: null }, { currentClientVersion: "x".repeat(257) },
    { minSupportedClientVersion: 1 }, { minAllowedClientVersion: false },
    { currentClientVersion: "", current_client_version: "" },
    { minSupportedClientVersion: "", min_supported_client_version: "" },
    { minAllowedClientVersion: "", min_allowed_client_version: "" },
    { message: null }, { message: "x".repeat(4097) },
  ]) assert.throws(() => serverConfigSummary({ clientVersionStatus }), { code: "invalid_server_config" });
  assert.throws(() => serverConfigSummary({ clientVersionStatus: {}, client_version_status: {} }),
    { code: "invalid_server_config" });
});

test("only bounded numeric release versions can pass both config and receipt projection", () => {
  const result = serverConfigSummary({ clientVersionStatus: {
    updateLevel: "REQUIRED", currentClientVersion: "0.0.0",
    minSupportedClientVersion: "2.1.10", minAllowedClientVersion: "2.0.0",
  } });
  assert.equal(result.currentClientVersion, "0.0.0");
  assert.equal(result.minSupportedClientVersion, "2.1.10");
  assert.equal(result.minAllowedClientVersion, "2.0.0");
  assert.deepEqual(projectReceipt("server_config", result), { kind: "server_config", ...result });
  assert.equal(serverConfigSummary({}).currentClientVersion, null);
  for (const value of ["private", "cli-private", "2.1.0-private", "1.2.3\n", "01.2.3",
    "10000.1.1", "https://private.test", "owner@example.test", 1, false, {}, []]) {
    assert.equal(safeClientVersion(value), "unrecognized");
    assert.equal(projectReceipt("server_config", { currentClientVersion: value }).currentClientVersion,
      "unrecognized");
  }
});

test("ambiguous, unknown, null and malformed selected config fields fail closed", () => {
  for (const value of [
    null, [], { http2Config: 5 }, { http2Config: null }, { http2Config: "UNKNOWN" },
    { http2Config: 1.5 }, { http2Config: 1, http2_config: 1 },
    { agentUrlConfig: null }, { agentUrlConfig: [] },
    { agentUrlConfig: { agentUrl: "", agent_url: "" } },
    { configVersion: "", config_version: "" },
  ]) assert.throws(() => serverConfigSummary(value), { code: "invalid_server_config" });
});

test("server config read uses fixed endpoint, empty request and honest existing transport headers", async () => {
  let calls = 0;
  const result = await inspectServerConfig("fixture", { proxyPort: 1 }, async (url, options) => {
    calls++;
    assert.equal(url, endpoints.serverConfig);
    assert.equal(validateTarget(url).pathname, "/aiserver.v1.ServerConfigService/GetServerConfig");
    assert.equal(options.body, "{}");
    assert.equal(options.headers.authorization, "Bearer fixture");
    assert.equal(options.headers["user-agent"], undefined);
    return { status: 200, contentType: "application/json", body: Buffer.from("{}") };
  });
  assert.equal(calls, 1);
  assert.equal(result.routeSelectionImplemented, false);
});
