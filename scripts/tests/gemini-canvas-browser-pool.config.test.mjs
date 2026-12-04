import assert from "node:assert/strict";
import { createHash, createPrivateKey, X509Certificate } from "node:crypto";
import { once } from "node:events";
import fs from "node:fs";
import { createServer, get } from "node:https";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { importTestableScript } from "./gemini-canvas-browser-pool.fixtures.mjs";

const { loadOrCreateTlsCertificate, parseBoolean, resolveExecutablePath } = await importTestableScript();
const hash = (value) => createHash("sha256").update(value).digest("hex");

function temporaryRoot(t) {
  const base = fs.realpathSync(os.tmpdir());
  const root = fs.mkdtempSync(path.join(base, "gateway-browser-config-"));
  t.after(() => {
    const resolved = fs.realpathSync(root);
    assert.equal(path.dirname(resolved), base);
    assert.ok(path.basename(resolved).startsWith("gateway-browser-config-"));
    assert.equal(fs.lstatSync(root).isSymbolicLink(), false);
    fs.rmSync(resolved, { recursive: true });
  });
  return root;
}

function tlsRoot(t, root) {
  const previous = process.env.GEMINI_CANVAS_BROWSER_TLS_DIR;
  process.env.GEMINI_CANVAS_BROWSER_TLS_DIR = root;
  t.after(() => {
    if (previous === undefined) delete process.env.GEMINI_CANVAS_BROWSER_TLS_DIR;
    else process.env.GEMINI_CANVAS_BROWSER_TLS_DIR = previous;
  });
}

test("browser boolean configuration preserves accepted values and fallback identity", () => {
  const fallback = { unspecified: true };
  for (const value of ["1", "TRUE", " yes ", "on"]) assert.equal(parseBoolean(value, fallback), true);
  for (const value of ["0", "FALSE", " no ", "off"]) assert.equal(parseBoolean(value, fallback), false);
  for (const value of [undefined, null, true, 1, "", "maybe"]) assert.equal(parseBoolean(value, fallback), fallback);
});

test("browser executable override wins only when its normalized path exists", (t) => {
  const root = temporaryRoot(t), executable = path.join(root, "fixture-browser.exe");
  fs.writeFileSync(executable, "fixture; never executed\n");
  assert.equal(resolveExecutablePath(`  ${executable}  `), executable);
  const defaultPath = resolveExecutablePath(null);
  assert.equal(resolveExecutablePath(path.join(root, "absent.exe")), defaultPath);
  assert.equal(resolveExecutablePath("  "), defaultPath);
  if (defaultPath !== null) assert.equal(fs.existsSync(defaultPath), true);
});

test("TLS configuration generates a matching certificate and reuses persisted bytes", async (t) => {
  const root = temporaryRoot(t);
  tlsRoot(t, path.relative(process.cwd(), root));
  const first = await loadOrCreateTlsCertificate("localhost");
  assert.equal(first.generated, true);
  assert.equal(first.keyPath, path.join(root, "localhost.tls", "key.pem"));
  assert.equal(first.certPath, path.join(root, "localhost.tls", "cert.pem"));
  const certificate = new X509Certificate(first.cert);
  assert.equal(certificate.checkPrivateKey(createPrivateKey(first.key)), true);
  assert.equal(certificate.checkHost("localhost"), "localhost");
  assert.equal(certificate.checkIP("127.0.0.1"), "127.0.0.1");
  assert.equal(certificate.verify(certificate.publicKey), true);
  assert.equal(certificate.publicKey.asymmetricKeyType, "rsa");
  assert.equal(certificate.publicKey.asymmetricKeyDetails.modulusLength, 2048);
  assert.equal(Date.parse(certificate.validTo) - Date.parse(certificate.validFrom), 30 * 24 * 60 * 60 * 1000);
  const second = await loadOrCreateTlsCertificate("localhost");
  assert.equal(second.generated, false);
  assert.equal(hash(second.key), hash(first.key));
  assert.equal(hash(second.cert), hash(first.cert));
  assert.equal(hash(fs.readFileSync(first.keyPath)), hash(first.key));
  assert.equal(hash(fs.readFileSync(first.certPath)), hash(first.cert));
  const legacyKey = createPrivateKey(first.key).export({ type: "pkcs1", format: "pem" });
  const legacyRoot = temporaryRoot(t);
  tlsRoot(t, legacyRoot);
  fs.writeFileSync(path.join(legacyRoot, "localhost.key.pem"), legacyKey, "utf8");
  fs.writeFileSync(path.join(legacyRoot, "localhost.cert.pem"), first.cert, "utf8");
  const legacy = await loadOrCreateTlsCertificate("localhost");
  assert.equal(legacy.generated, false);
  assert.equal(legacy.key, legacyKey);
  assert.equal(legacy.cert, first.cert);
});

test("TLS configuration replaces incomplete pairs and retains numeric-host SANs", async (t) => {
  const root = temporaryRoot(t);
  tlsRoot(t, root);
  const keyPath = path.join(root, "127.0.0.2.key.pem");
  fs.writeFileSync(keyPath, "incomplete fixture pair\n");
  const bundle = await loadOrCreateTlsCertificate("127.0.0.2");
  assert.equal(bundle.generated, true);
  const certificate = new X509Certificate(bundle.cert);
  assert.equal(certificate.checkPrivateKey(createPrivateKey(bundle.key)), true);
  assert.equal(certificate.checkIP("127.0.0.2"), "127.0.0.2");
  assert.equal(certificate.checkIP("127.0.0.1"), "127.0.0.1");
  assert.equal(certificate.checkHost("localhost"), "localhost");
  assert.equal(hash(fs.readFileSync(bundle.keyPath)), hash(bundle.key));
  assert.equal(fs.readFileSync(keyPath, "utf8"), "incomplete fixture pair\n");
});

test("TLS configuration sanitizes reused asset names and propagates directory errors", async (t) => {
  const root = temporaryRoot(t);
  tlsRoot(t, root);
  const source = await loadOrCreateTlsCertificate("localhost");
  fs.writeFileSync(path.join(root, "a_b_host.key.pem"), source.key);
  fs.writeFileSync(path.join(root, "a_b_host.cert.pem"), source.cert);
  assert.equal((await loadOrCreateTlsCertificate("a/b:host")).generated, false);
  const blocked = path.join(root, "file-not-directory");
  fs.writeFileSync(blocked, "fixture\n");
  process.env.GEMINI_CANVAS_BROWSER_TLS_DIR = blocked;
  await assert.rejects(loadOrCreateTlsCertificate("localhost"), (error) => ["EEXIST", "ENOTDIR"].includes(error.code));
});

test("concurrent TLS creators return one complete persisted pair", async (t) => {
  const root = temporaryRoot(t);
  tlsRoot(t, root);
  const bundles = await Promise.all(Array.from({ length: 3 }, () => loadOrCreateTlsCertificate("localhost")));
  assert.equal(bundles.filter((bundle) => bundle.generated).length, 1);
  assert.deepEqual(fs.readdirSync(root), ["localhost.tls"]);
  for (const bundle of bundles) {
    assert.equal(bundle.key, bundles[0].key);
    assert.equal(bundle.cert, bundles[0].cert);
    assert.ok(new X509Certificate(bundle.cert).checkPrivateKey(createPrivateKey(bundle.key)));
  }
});

test("TLS configuration serves a hostname-verified HTTPS request", { timeout: 10000 }, async (t) => {
  const root = temporaryRoot(t);
  tlsRoot(t, root);
  const bundle = await loadOrCreateTlsCertificate("localhost");
  const server = createServer({ key: bundle.key, cert: bundle.cert }, (_, response) => {
    response.end("TLS ready");
  });
  t.after(() => new Promise((resolve) => server.close(resolve)));
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const body = await new Promise((resolve, reject) => {
    // Trust only this test's certificate; retain hostname and chain verification.
    const request = get({ host: "127.0.0.1", port: server.address().port, ca: bundle.cert, servername: "localhost", agent: false }, (response) => {
      assert.equal(response.statusCode, 200);
      assert.equal(response.socket.authorized, true);
      response.setEncoding("utf8");
      let body = "";
      response.on("data", (chunk) => { body += chunk; });
      response.on("end", () => resolve(body));
      response.on("error", reject);
    });
    request.on("error", reject);
    request.setTimeout(5000, () => request.destroy(new Error("TLS fixture request timed out")));
  });
  assert.equal(body, "TLS ready");
});
