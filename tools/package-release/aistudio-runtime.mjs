/** Opt-in native runtime payload: verify source bindings, license inventory and bytes before copying. */
import assert from "node:assert/strict";
import { constants } from "node:fs";
import { readFile, readdir, lstat, mkdir, open, realpath, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import path from "node:path";
import { pathToFileURL } from "node:url";
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const revision = "9b694a6b7c6439db1767a577994dfcc87a3cf588";

// Check the target ABI on the same bytes we hash and copy. A matching manifest
// alone also accepts a text stub, a DLL or an executable for another platform.
// This is not a loader, publisher verification or a test of the embedded engine.
function assertWindowsX64Executable(bytes) {
  const reason = "AI Studio native component must be a Windows x64 executable";
  assert.ok(bytes.length >= 64 && bytes.readUInt16LE(0) === 0x5a4d, reason);
  const pe = bytes.readUInt32LE(0x3c);
  assert.ok(pe >= 64 && pe + 24 <= bytes.length && bytes.readUInt32LE(pe) === 0x4550, reason);
  const sections = bytes.readUInt16LE(pe + 6);
  const optionalSize = bytes.readUInt16LE(pe + 20);
  const flags = bytes.readUInt16LE(pe + 22);
  assert.ok(bytes.readUInt16LE(pe + 4) === 0x8664 && (flags & 0x2002) === 0x0002, reason);
  const optional = pe + 24;
  const table = optional + optionalSize;
  assert.ok(sections > 0 && sections <= 96 && optionalSize >= 112 &&
    table + sections * 40 <= bytes.length && bytes.readUInt16LE(optional) === 0x20b, reason);
  const entry = bytes.readUInt32LE(optional + 16);
  let executableEntry = false;
  for (let i = 0; i < sections; i++) {
    const section = table + 40 * i;
    const rva = bytes.readUInt32LE(section + 12);
    const size = bytes.readUInt32LE(section + 16);
    const raw = bytes.readUInt32LE(section + 20);
    if (size === 0) continue;
    assert.ok(raw >= table + sections * 40 && raw + size <= bytes.length, reason);
    if (entry >= rva && entry < rva + size && (bytes.readUInt32LE(section + 36) & 0x20000000)) {
      executableEntry = true;
    }
  }
  assert.ok(entry !== 0 && executableEntry, reason);
}

async function readRuntimeFile(root, relative, limit, exactSize) {
  const pieces = relative.split("/");
  const file = path.join(root, ...pieces);
  const { O_RDONLY, O_NOFOLLOW = 0, O_NONBLOCK = 0 } = constants;
  const handle = await open(file, O_RDONLY | O_NOFOLLOW | O_NONBLOCK);
  try {
    const stat = await handle.stat({ bigint: true });
    const current = await lstat(file, { bigint: true });
    assert.ok(stat.isFile() && stat.nlink === 1n && current.isFile() && current.nlink === 1n,
      "Runtime links/nonfiles rejected");
    const resolved = await realpath(file);
    const samePath = process.platform === "win32" ? resolved.toLowerCase() === file.toLowerCase() : resolved === file;
    assert.ok(samePath && stat.dev === current.dev && stat.ino === current.ino, "Runtime file changed while opening");
    assert.ok(stat.size <= BigInt(limit) && (exactSize === undefined || stat.size === BigInt(exactSize)),
      "Runtime size mismatch");
    // Keep only verified bytes, not a path that must be reopened after verification.
    const bytes = Buffer.alloc(Number(stat.size) + 1);
    let length = 0;
    while (length < bytes.length) {
      const { bytesRead } = await handle.read(bytes, length, bytes.length - length, length);
      if (bytesRead === 0) break;
      length += bytesRead;
    }
    const after = await handle.stat({ bigint: true });
    assert.ok(BigInt(length) === stat.size && after.mtimeNs === stat.mtimeNs &&
      after.ctimeNs === stat.ctimeNs, "Runtime file changed while reading");
    return bytes.subarray(0, length);
  } finally {
    await handle.close();
  }
}

async function verifiedRuntime(scriptsRoot, source, buildKind) {
  assert.ok(typeof source === "string" && path.isAbsolute(source), "Runtime source must be absolute");
  if (process.platform === "win32") {
    assert.match(source, /^[A-Za-z]:[\\/]/, "Runtime source must use an absolute local drive path");
  }
  const sourceRoot = path.resolve(source);
  const encoded = await readRuntimeFile(sourceRoot, "runtime-manifest.json", 65536);
  const manifest = JSON.parse(encoded.toString("utf8"));
  assert.ok(manifest.schemaVersion === 1 && manifest.sourceRevision === revision && manifest.buildKind === buildKind, "Runtime provenance mismatch");
  const helperRoot = path.resolve(scriptsRoot, "../tools/aistudio-proof");
  const expected = (await readdir(helperRoot)).filter(name => name.endsWith(".go") || ["go.mod", "go.sum"].includes(name)).sort();
  assert.ok(Array.isArray(manifest.helperSourceFiles), "Helper source inventory missing");
  assert.deepEqual(manifest.helperSourceFiles.map(item => item.name).sort(), expected, "Helper source inventory mismatch");
  for (const item of manifest.helperSourceFiles) {
    assert.equal(hash(await readFile(path.join(helperRoot, item.name))), item.sha256.toLowerCase(), "Helper source changed; rebuild required");
  }
  assert.ok(Array.isArray(manifest.files) && manifest.files.length <= 32, "Runtime inventory invalid");
  const selected = [], paths = new Set(); let total = 0;
  for (const item of manifest.files) {
    assert.ok(typeof item.path === "string" && /^(?:aistudio-proof\.exe|licenses\/[A-Za-z0-9._-]+\.(?:txt|html|json))$/.test(item.path), "Unexpected runtime payload path");
    assert.ok(!paths.has(item.path), "Duplicate runtime payload"); paths.add(item.path);
    assert.ok(/^[a-f0-9]{64}$/i.test(item.sha256) && Number.isSafeInteger(item.bytes) && item.bytes > 0, "Runtime hash/size missing");
    total += item.bytes; assert.ok(total <= 128 * 1024 * 1024, "Runtime payload too large");
    const bytes = await readRuntimeFile(sourceRoot, item.path, item.bytes, item.bytes);
    assert.equal(hash(bytes), item.sha256.toLowerCase(), "Runtime checksum mismatch");
    if (item.path === "aistudio-proof.exe") assertWindowsX64Executable(bytes);
    selected.push({ path: item.path, bytes });
  }
  for (const required of ["aistudio-proof.exe", "licenses/NOTICE.txt", "licenses/AIStudio2API-LICENSE.txt", "licenses/MPL-2.0.txt"]) {
    assert.ok(paths.has(required), `Missing required runtime payload: ${required}`);
  }
  return [...selected, { path: "runtime-manifest.json", bytes: encoded }];
}

export async function copyAistudioRuntime(scriptsRoot, packageScripts, source, buildKind = "devtest") {
  const destination = path.join(packageScripts, "aistudio-http/runtime");
  // The generic script copy runs first. Do not silently publish an unverified
  // runtime from a developer's checkout when the opt-in source was omitted.
  if (source == null || source === "") {
    try {
      await lstat(destination);
    } catch (error) {
      if (error.code === "ENOENT") return { included: false };
      throw error;
    }
    throw new Error("Unverified AI Studio runtime in scripts tree; use GATEWAY_AISTUDIO_RUNTIME_DIR");
  }
  const selected = await verifiedRuntime(scriptsRoot, source, buildKind);
  await mkdir(path.dirname(destination), { recursive: true }); await mkdir(destination);
  for (const item of selected) {
    const file = path.join(destination, item.path); await mkdir(path.dirname(file), { recursive: true });
    await writeFile(file, item.bytes, { flag: "wx" });
  }
  return { included: true, files: selected.length, sourceRevision: revision };
}

// Run in a disposable verifier process. Loading the execution module checks
// its import graph; the JSON pipe entry itself would wait for stdin.
async function checkBundledWorker(runtime) {
  const root = path.resolve(runtime, "..");
  const worker = await lstat(path.join(root, "../aistudio-http-worker.mjs"));
  assert.ok(worker.isFile() && worker.size > 0, "AI Studio HTTP worker missing");
  // Exercise the same selection policy as the desktop, even on a host with
  // an existing standalone deployment. Never execute the candidate at build time.
  process.env.GATEWAY_DESKTOP_MANAGED = "1";
  process.env.AISTUDIO_WAA_HELPER_PATH = "forbidden-external-override";
  delete process.env.GATEWAY_AISTUDIO_WAA_API_KEY;
  const execution = await import(pathToFileURL(path.join(root, "execution.mjs")).href);
  const native = await import(pathToFileURL(path.join(root, "native.mjs")).href);
  assert.equal(typeof execution.runHttpRequest, "function");
  assert.equal(native.helperPath(), path.resolve(runtime, "aistudio-proof.exe"),
    "AI Studio worker did not resolve its bundled component");
  process.stdout.write("[gateway-package] AI Studio Web resolved inside Gateway (no execution)\n");
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  if (["--verify-devtest", "--verify-bundle"].includes(process.argv[2])) {
    await verifiedRuntime(process.argv[3], process.argv[4], "devtest");
    if (process.argv[2] === "--verify-bundle") await checkBundledWorker(process.argv[4]);
    process.stdout.write("[gateway-package] AI Studio native runtime verified (devtest files only)\n");
  } else {
    const result = await copyAistudioRuntime(process.argv[2], process.argv[3], process.env.GATEWAY_AISTUDIO_RUNTIME_DIR, process.argv[4]);
    process.stdout.write(`[gateway-package] AI Studio native runtime ${JSON.stringify(result)}\n`);
  }
}
