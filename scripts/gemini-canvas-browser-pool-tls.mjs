import {
  closeSync, constants, fstatSync, lstatSync, mkdirSync, mkdtempSync, openSync,
  readSync, realpathSync, renameSync, rmdirSync, unlinkSync, writeFileSync,
} from "node:fs";
import { createPrivateKey, X509Certificate } from "node:crypto";
import { isIP } from "node:net";
import path from "node:path";
import selfsigned from "selfsigned";
import { normalizeString } from "./gemini-canvas-browser-pool-input.mjs";

function getTlsAssetRoot() {
  const explicit = normalizeString(process.env.GEMINI_CANVAS_BROWSER_TLS_DIR);
  if (explicit) {
    return path.isAbsolute(explicit) ? explicit : path.resolve(process.cwd(), explicit);
  }
  return path.resolve(process.cwd(), "gateway/.runtime/gemini-canvas-browser-pool-tls");
}

function normalizeTlsAssetSlug(value) {
  return String(value || "local").replace(/[^a-z0-9._-]+/gi, "_");
}

function readPem(filename) {
  try {
    const before = lstatSync(filename, { bigint: true });
    if (!before.isFile() || before.nlink !== 1n) throw new Error("TLS asset must be a regular file");
    const { O_RDONLY, O_NOFOLLOW = 0, O_NONBLOCK = 0 } = constants;
    const fd = openSync(filename, O_RDONLY | O_NOFOLLOW | O_NONBLOCK);
    try {
      const stat = fstatSync(fd, { bigint: true });
      if (!stat.isFile() || stat.nlink !== 1n || stat.dev !== before.dev || stat.ino !== before.ino ||
          stat.size > 65536n || !samePath(realpathSync(filename), filename)) {
        throw new Error("Invalid TLS asset identity or size");
      }
      const data = Buffer.alloc(Number(stat.size) + 1);
      let length = 0;
      while (length < data.length) {
        const n = readSync(fd, data, length, data.length - length, length);
        if (n === 0) break;
        length += n;
      }
      const after = fstatSync(fd, { bigint: true });
      if (BigInt(length) !== stat.size || after.mtimeNs !== stat.mtimeNs || after.ctimeNs !== stat.ctimeNs) {
        throw new Error("TLS asset changed while reading");
      }
      return data.toString("utf8", 0, length);
    } finally { closeSync(fd); }
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    return null;
  }
}

function samePath(a, b) {
  return process.platform === "win32" ? a.toLowerCase() === b.toLowerCase() : a === b;
}

function loadPair(keyPath, certPath) {
  const key = readPem(keyPath);
  const cert = readPem(certPath);
  if (key === null || cert === null) return null;
  if (!new X509Certificate(cert).checkPrivateKey(createPrivateKey(key))) {
    throw new Error("Persisted TLS certificate does not match the key");
  }
  return { key, cert, keyPath, certPath, generated: false };
}

export async function loadOrCreateTlsCertificate(host) {
  const tlsRoot = getTlsAssetRoot();
  mkdirSync(tlsRoot, { recursive: true, mode: 0o700 });
  if (!samePath(realpathSync(tlsRoot), tlsRoot)) throw new Error("TLS asset root cannot be a link");
  const slug = normalizeTlsAssetSlug(host);
  const pairDir = path.join(tlsRoot, `${slug}.tls`);
  const keyPath = path.join(pairDir, "key.pem");
  const certPath = path.join(pairDir, "cert.pem");

  const existing = loadPair(keyPath, certPath) ??
    loadPair(path.join(tlsRoot, `${slug}.key.pem`), path.join(tlsRoot, `${slug}.cert.pem`));
  if (existing) return existing;

  const attrs = [{ name: "commonName", value: host }];
  const altNames = [{ type: 2, value: "localhost" }];
  if (isIP(host)) {
    altNames.push({ type: 7, ip: host });
  } else {
    altNames.push({ type: 2, value: host });
  }
  altNames.push({ type: 7, ip: "127.0.0.1" });
  // selfsigned 5 uses native crypto asynchronously and no longer accepts `days`.
  const notBeforeDate = new Date();
  const generated = await selfsigned.generate(attrs, {
    algorithm: "sha256",
    notBeforeDate,
    notAfterDate: new Date(notBeforeDate.getTime() + 30 * 24 * 60 * 60 * 1000),
    keySize: 2048,
    extensions: [{ name: "subjectAltName", altNames }],
  });
  // Publish both files with one same-directory rename. A concurrent creator
  // can only see a complete pair and reuses the already published winner.
  const stage = mkdtempSync(path.join(tlsRoot, `.pair-${slug}-`));
  const stageKey = path.join(stage, "key.pem"), stageCert = path.join(stage, "cert.pem");
  let published = false;
  try {
    writeFileSync(stageKey, generated.private, { flag: "wx", mode: 0o600 });
    writeFileSync(stageCert, generated.cert, { flag: "wx", mode: 0o644 });
    try {
      renameSync(stage, pairDir);
      published = true;
    } catch (error) {
      if (!["EEXIST", "ENOTEMPTY", "EPERM", "EACCES"].includes(error.code)) throw error;
      const winner = loadPair(keyPath, certPath);
      if (!winner) throw error;
      return winner;
    }
  } finally {
    if (!published) {
      for (const file of [stageKey, stageCert]) {
        try { unlinkSync(file); } catch (error) { if (error.code !== "ENOENT") throw error; }
      }
      rmdirSync(stage);
    }
  }
  return {
    key: generated.private,
    cert: generated.cert,
    keyPath,
    certPath,
    generated: true,
  };
}
