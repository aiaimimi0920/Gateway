import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { createHash } from "node:crypto";
import { openSavedCredential } from "../../tools/cursor_remote/saved_credential.mjs";
import { inspectSaved, savedArguments } from "../../tools/cursor_remote/inspect_saved.mjs";
import { createProbeReporter } from "../../tools/cursor_remote/receipt.mjs";
import { endpoints, ProbeError } from "../../tools/cursor_remote/transport.mjs";
import { createScratch, scratchRoot } from "./test-scratch.mjs";

const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const json = (value) => ({ status: 200, contentType: "application/json", body: Buffer.from(JSON.stringify(value)) });
function savedScratchRoot() {
  if (process.platform !== "win32" || /^C:[\\/]/i.test(scratchRoot)) return scratchRoot;
  // Hosted Windows may put RUNNER_TEMP on D:. Exercise the real C:-only reader
  // with a synthetic archive on the runner account's local system drive.
  const local = process.env.LOCALAPPDATA ?? "";
  assert.match(local, /^C:[\\/]/i);
  return path.join(local, "Temp");
}

function fixture(t, change = () => {}) {
  const root = createScratch(t, "cursor-saved-test-", savedScratchRoot());
  const exp = Math.floor(Date.now() / 1000) + 600;
  const secret = `header.${Buffer.from(JSON.stringify({ sub: "github|fixture-user", exp })).toString("base64url")}.signature`;
  const credential = { id: "cursor-fixture", account_name: "owner@example.test", enabled: false,
    expires_at: new Date(exp * 1000).toISOString(), auth_token: secret };
  const provider = { id: "cursor-remote", auth_mode: "cursor_remote", credentials: [credential] };
  const document = { providers: [provider] };
  change({ document, provider, credential });
  const bytes = Buffer.from(JSON.stringify(document)), yaml = Buffer.from("fixture: true\n");
  const documentDigest = hash(bytes), revision = `r2-${documentDigest.slice(0, 12)}`;
  const state = path.join(root, "local", "state", "console");
  const archive = path.join(state, "revisions", revision);
  fs.mkdirSync(archive, { recursive: true });
  fs.writeFileSync(path.join(state, "local-active.json"), JSON.stringify(revision));
  fs.writeFileSync(path.join(archive, "document.json"), bytes);
  fs.writeFileSync(path.join(archive, "routes.yaml"), yaml);
  fs.writeFileSync(path.join(archive, "metadata.json"),
    JSON.stringify({ id: revision, sequence: 2, documentDigest, yamlDigest: hash(yaml) }));
  const selection = { dataRoot: root, revision, providerId: "cursor-remote", credentialId: "cursor-fixture" };
  const argv = ["--data-root", root, "--revision", revision, "--provider", selection.providerId,
    "--credential", selection.credentialId, "--proxy-port", "1"];
  return { root, archive, state, selection, argv, secret, bytes };
}

test("saved reader uses exact import record without modifying or exporting its archive", (t) => {
  const f = fixture(t), saved = openSavedCredential(f.selection);
  assert.equal(JSON.stringify(saved), "{}");
  saved.use((token, expected) => {
    assert.equal(token, f.secret);
    assert.equal(expected, hash("owner@example.test"));
  });
  saved.checkCurrent();
  assert.deepEqual(fs.readFileSync(path.join(f.archive, "document.json")), f.bytes);
  saved.release();
  assert.throws(() => saved.use(() => {}), { code: "saved_credential_released" });
});

test("saved reader refuses mismatched selection, enabled account, wrong mode and expiry", (t) => {
  for (const change of [
    ({ credential }) => { credential.enabled = true; },
    ({ provider }) => { provider.auth_mode = "openai"; },
    ({ credential }) => { credential.account_name = ""; },
    ({ provider }) => { provider.credentials.push({ ...provider.credentials[0] }); },
    ({ document }) => { document.providers.push({ ...document.providers[0] }); },
  ]) {
    const f = fixture(t, change);
    assert.throws(() => openSavedCredential(f.selection), { code: "saved_credential_not_import_only" });
  }
  const f = fixture(t, ({ credential }) => { credential.expires_at = "2020-01-01T00:00:00Z"; });
  assert.throws(() => openSavedCredential(f.selection), { code: "saved_expiry_mismatch" });
  assert.throws(() => openSavedCredential({ ...f.selection, revision: "../secret" }), { code: "invalid_saved_selection" });
  assert.throws(() => openSavedCredential({ ...f.selection, dataRoot: "relative" }), { code: "invalid_saved_selection" });
  if (process.platform === "win32") {
    assert.throws(() => openSavedCredential({ ...f.selection, dataRoot: "D:\\fixture" }), { code: "invalid_saved_selection" });
  }
});

test("saved reader verifies both archive digests and rejects unexpected files", (t) => {
  for (const filename of ["document.json", "routes.yaml"]) {
    const f = fixture(t);
    fs.appendFileSync(path.join(f.archive, filename), " ");
    assert.throws(() => openSavedCredential(f.selection), { code: "saved_archive_invalid" });
  }
  const f = fixture(t);
  fs.writeFileSync(path.join(f.archive, "extra"), "");
  assert.throws(() => openSavedCredential(f.selection), { code: "saved_archive_invalid" });
});

test("explicit enabled probe selection and larger shared route YAML remain hash-bound", (t) => {
  const f = fixture(t, ({ credential }) => { credential.enabled = true; });
  const yaml = Buffer.from("# expanded routes\n" + " ".repeat(600 * 1024));
  const metadataPath = path.join(f.archive, "metadata.json");
  const metadata = JSON.parse(fs.readFileSync(metadataPath, "utf8"));
  metadata.yamlDigest = hash(yaml);
  fs.writeFileSync(metadataPath, JSON.stringify(metadata));
  fs.writeFileSync(path.join(f.archive, "routes.yaml"), yaml);
  assert.throws(() => openSavedCredential(f.selection));
  const saved = openSavedCredential({ ...f.selection, expectedEnabled: true });
  saved.checkCurrent();
  saved.release();
});

test("saved reader rejects duplicate JSON keys, oversize files and hardlinks", (t) => {
  const f = fixture(t);
  fs.writeFileSync(path.join(f.archive, "metadata.json"), '{"id":"one","id":"two"}');
  assert.throws(() => openSavedCredential(f.selection), { code: "saved_credential_read_failed" });
  fs.writeFileSync(path.join(f.archive, "metadata.json"), "x".repeat(4097));
  assert.throws(() => openSavedCredential(f.selection), { code: "saved_file_invalid" });
  const g = fixture(t);
  fs.linkSync(path.join(g.archive, "document.json"), path.join(g.root, "alias.json"));
  assert.throws(() => openSavedCredential(g.selection), { code: "saved_file_invalid" });
});

test("saved reader rejects redirected root and fences active revision and in-place changes", (t) => {
  const f = fixture(t);
  const link = path.join(f.root, "redirect");
  fs.symlinkSync(f.state, link, "junction");
  assert.throws(() => openSavedCredential({ ...f.selection, dataRoot: link }), { code: "saved_path_redirected" });
  const saved = openSavedCredential(f.selection);
  fs.writeFileSync(path.join(f.state, "local-active.json"), '"r3-000000000000"');
  assert.throws(() => saved.checkCurrent(), { code: "saved_revision_changed" });
  saved.release();
  const g = fixture(t), current = openSavedCredential(g.selection);
  fs.appendFileSync(path.join(g.archive, "document.json"), " ");
  assert.throws(() => current.checkCurrent(), { code: "saved_file_changed" });
  current.release();
});

function runFixture(t, config = {}) {
  const f = fixture(t), calls = [], output = [];
  const values = {
    [endpoints.me]: { authId: config.mismatch ? "wrong" : "github|fixture-user", email: "owner@example.test" },
    [endpoints.usage]: { membershipType: "free", limitType: "user", individualUsage: {
      onDemand: { enabled: false, used: 0 }, plan: { totalPercentUsed: 0.5 } } },
    [endpoints.grants]: {}, [endpoints.teams]: {},
    [endpoints.stripe]: { membershipType: "free", customerBalance: 0 },
    [endpoints.hardLimit]: { noUsageBasedAllowed: true },
    [endpoints.models]: { models: [{ modelId: "default" }] },
    [endpoints.defaultModel]: { model: { modelId: "default" } },
    [endpoints.cliModels]: { models: [{ modelId: "default" }] },
    [endpoints.cliDefaultModel]: { model: { modelId: "default" } },
    [endpoints.parameterModels]: { models: [] },
    [endpoints.plan]: { planInfo: { planName: "free" } },
    [endpoints.currentPeriod]: { planUsage: { totalPercentUsed: 0.5 } },
    [endpoints.serverConfig]: { http2Config: "HTTP2_CONFIG_FORCE_BIDI_DISABLED",
      agentUrlConfig: { agentnUrl: "https://fixture-private.example/" }, privateSecret: f.secret },
  };
  let receiptFile, released = false, siblingSettled = false;
  const run = () => inspectSaved(f.argv, {
    reporter: (options) => {
      const reporter = createProbeReporter({ ...options, directory: f.root,
        emit: (line) => output.push(JSON.parse(line)) });
      receiptFile = reporter.file;
      return reporter;
    },
    open: (selection) => {
      const saved = openSavedCredential(selection);
      return { ...saved, release() {
        if (config.siblingDelay) assert.equal(siblingSettled, true);
        released = true; saved.release();
      } };
    },
    call: async (url, options) => {
      assert.equal(options.signal.aborted, false);
      calls.push(url);
      assert.ok(Object.hasOwn(values, url), "no login, refresh or Run permitted");
      if (url === endpoints.me) assert.equal(options.headers.authorization, `Bearer ${f.secret}`);
      if (config.revisionChange && url === endpoints.me) {
        fs.writeFileSync(path.join(f.state, "local-active.json"), '"r3-000000000000"');
      }
      if (config.configFailure && url === endpoints.serverConfig) throw new ProbeError("upstream_http_error", 403);
      if (config.billingFailure && url === endpoints.grants) throw new ProbeError("upstream_http_error", 503);
      if (config.siblingDelay && url === endpoints.defaultModel) {
        await new Promise((resolve) => setTimeout(resolve, 20));
        siblingSettled = true;
      }
      if (url === endpoints.parameterModels) return {
        status: 200, contentType: "application/proto", body: Buffer.alloc(0),
      };
      return json(values[url]);
    },
  });
  return { ...f, run, calls, output, released: () => released,
    read: () => {
      const content = fs.readFileSync(receiptFile, "utf8");
      const both = content + JSON.stringify(output);
      for (const secret of [f.secret, "owner@example.test", hash("owner@example.test"),
        "fixture-private.example", "privateSecret"]) assert.ok(!both.includes(secret));
      return content.trim().split("\n").map(JSON.parse);
    } };
}

test("saved diagnostic binds identity and reads account, models and config with zero Run or login", async (t) => {
  const f = runFixture(t);
  await f.run();
  const records = f.read(), summary = records.at(-1);
  assert.equal(f.calls[0], endpoints.me);
  assert.equal(summary.authReceived, true);
  assert.equal(summary.accountMatched, true);
  assert.equal(summary.credentialSource, "gateway_active_revision");
  assert.equal(summary.inferenceAttempts, 0);
  assert.equal(summary.inferenceStatus, "not_started");
  assert.equal(summary.freeAttribution, "not_proven");
  assert.equal(records.find((r) => r.kind === "server_config").bidiExplicitlyDisabled, true);
  assert.equal(records.find((r) => r.kind === "account").billing.readErrors, 0);
  assert.equal(records.find((r) => r.kind === "model_selection").sameDefaultSelector, true);
  assert.deepEqual(records.find((r) => r.kind === "inspection_completed").billingBlockers, []);
  assert.equal(records.some((r) => r.kind.startsWith("login_")), false);
  assert.equal(f.released(), true);
});

test("identity mismatch stops before account, catalog or server config and retains auth receipt", async (t) => {
  const f = runFixture(t, { mismatch: true });
  await assert.rejects(f.run(), { code: "account_identity_mismatch" });
  assert.deepEqual(f.calls, [endpoints.me]);
  const summary = f.read().at(-1);
  assert.equal(summary.authReceived, true);
  assert.equal(summary.accountMatched, false);
  assert.equal(f.released(), true);
});

test("saved diagnostic settles siblings and preserves identity on config failure", async (t) => {
  const f = runFixture(t, { configFailure: true, siblingDelay: true });
  await assert.rejects(f.run(), { code: "saved_inspection_incomplete" });
  const records = f.read();
  assert.equal(records.find((r) => r.kind === "inspection_read_failed").status, 403);
  assert.equal(records.at(-1).accountMatched, true);
  assert.equal(f.released(), true);
});

test("billing failure preserves its operation and safe error instead of masquerading as logged out", async (t) => {
  const f = runFixture(t, { billingFailure: true });
  await assert.rejects(f.run(), { code: "saved_inspection_incomplete" });
  const records = f.read(), failure = records.find((r) => r.kind === "inspection_read_failed");
  assert.equal(failure.operation, "credit_grants");
  assert.equal(failure.status, 503);
  assert.equal(failure.code, "upstream_http_error");
  assert.equal(records.at(-1).accountMatched, true);
  assert.equal(records.at(-1).inferenceAttempts, 0);
});

test("revision change prevents all subsequent remote reads, without creating a challenge", async (t) => {
  const f = runFixture(t, { revisionChange: true });
  await assert.rejects(f.run(), { code: "saved_revision_changed" });
  assert.deepEqual(f.calls, [endpoints.me]);
  assert.equal(f.read().at(-1).inferenceAttempts, 0);
  assert.equal(f.released(), true);
});

test("saved diagnostic has no once mode, token or arbitrary destination arguments", (t) => {
  const f = fixture(t);
  for (const extra of [["--mode", "once"], ["--token", "private"], ["--url", endpoints.run],
    ["--proxy-port", "2"], ["--unknown"]]) {
    assert.throws(() => savedArguments([...f.argv, ...extra]), { code: "invalid_arguments" });
  }
});

test("failed durable saved-credential receipt cancels before any authenticated request", async (t) => {
  const f = fixture(t);
  let calls = 0;
  await assert.rejects(inspectSaved(f.argv, {
    call: async () => { calls++; throw new Error("unexpected call"); },
    reporter: (options) => createProbeReporter({ ...options, directory: f.root, emit: () => {},
      io: { ...fs, writeSync(fd, bytes, ...rest) {
        if (bytes.includes('"kind":"saved_credential_loaded"')) throw new Error("disk-private");
        return fs.writeSync(fd, bytes, ...rest);
      } } }),
  }), { code: "cancelled" });
  assert.equal(calls, 0);
});
