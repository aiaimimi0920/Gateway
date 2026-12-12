import assert from "node:assert/strict";
import { test } from "node:test";
import { mkdtemp, mkdir, writeFile, readFile, rm, access, link } from "node:fs/promises";
import { createHash } from "node:crypto";
import os from "node:os";
import path from "node:path";
import { copyAistudioRuntime } from "../../tools/package-release/aistudio-runtime.mjs";
import { nativeImageFixture } from "./aistudio-native-fixture.mjs";
const hash = data => createHash("sha256").update(data).digest("hex");

async function fixture() {
  const root = await mkdtemp(path.join(os.tmpdir(), "aistudio-package-test-"));
  const source = path.join(root, "source"), scripts = path.join(root, "repo/scripts"), destination = path.join(root, "package/scripts");
  await mkdir(path.join(source, "licenses"), { recursive: true });
  await mkdir(path.join(root, "repo/tools/aistudio-proof"), { recursive: true });
  await mkdir(scripts); await mkdir(destination, { recursive: true });
  await writeFile(path.join(root, "repo/tools/aistudio-proof/main.go"), "fixture-source");
  const files = [];
  for (const name of ["aistudio-proof.exe", "licenses/NOTICE.txt", "licenses/AIStudio2API-LICENSE.txt", "licenses/MPL-2.0.txt"]) {
    const bytes = name.endsWith(".exe") ? nativeImageFixture() : Buffer.from(`fixture-${name}`);
    await writeFile(path.join(source, name), bytes);
    files.push({ path: name, sha256: hash(bytes), bytes: bytes.length });
  }
  const manifest = { schemaVersion: 1, buildKind: "devtest", sourceRevision: "9b694a6b7c6439db1767a577994dfcc87a3cf588",
    helperSourceFiles: [{ name: "main.go", sha256: hash("fixture-source") }], files };
  const save = () => writeFile(path.join(source, "runtime-manifest.json"), JSON.stringify(manifest)); await save();
  return { root, source, scripts, destination, manifest, save };
}

test("package copies only hash-verified proof runtime with matching helper sources and licenses", async () => {
  const f = await fixture();
  try {
    assert.deepEqual(await copyAistudioRuntime(f.scripts, f.destination, undefined), { included: false });
    const result = await copyAistudioRuntime(f.scripts, f.destination, f.source);
    assert.equal(result.included, true);
    assert.equal(result.files, 5);
    assert.deepEqual(await readFile(path.join(f.destination, "aistudio-http/runtime/aistudio-proof.exe")), nativeImageFixture());
  } finally { await rm(f.root, { recursive: true }); }
});

test("native image format is mandatory even with matching size and SHA-256", async () => {
  const f = await fixture();
  try {
    const invalid = [Buffer.from("not-an-executable"), Buffer.from("MZ"), nativeImageFixture().subarray(0, 410)];
    for (const [offset, value] of [
      [0x3c, 0xffffffff], [128, 0], [132, 0xaa64], [134, 0], [148, 32], [150, 0x2002],
      [152, 0x10b], [168, 0], [392 + 20, 800], [392 + 36, 0],
    ]) {
      const image = nativeImageFixture();
      if (value > 0xffff || offset >= 168) image.writeUInt32LE(value, offset);
      else image.writeUInt16LE(value, offset);
      invalid.push(image);
    }
    const record = f.manifest.files[0];
    for (const image of invalid) {
      await writeFile(path.join(f.source, record.path), image);
      Object.assign(record, { sha256: hash(image), bytes: image.length });
      await f.save();
      await assert.rejects(copyAistudioRuntime(f.scripts, f.destination, f.source), /Windows x64 executable/);
      await assert.rejects(access(path.join(f.destination, "aistudio-http/runtime")));
    }
  } finally { await rm(f.root, { recursive: true }); }
});

test("generic scripts copy cannot smuggle an unverified native runtime into the package", async () => {
  const f = await fixture();
  try {
    const root = path.join(f.destination, "aistudio-http/runtime");
    await mkdir(root, { recursive: true });
    await writeFile(path.join(root, "aistudio-proof.exe"), "not-from-the-manifest");
    await assert.rejects(copyAistudioRuntime(f.scripts, f.destination, undefined), /Unverified AI Studio runtime/);
    await assert.rejects(copyAistudioRuntime(f.scripts, f.destination, f.source), { code: "EEXIST" });
    assert.equal(await readFile(path.join(root, "aistudio-proof.exe"), "utf8"), "not-from-the-manifest");
  } finally { await rm(f.root, { recursive: true }); }
});

test("runtime rejects drift, missing notices, traversal and a mismatched build kind before copying", async () => {
  for (const mode of ["hash", "sources", "notice", "traversal", "kind"]) {
    const f = await fixture();
    try {
      if (mode === "hash") f.manifest.files[0].sha256 = "0".repeat(64);
      if (mode === "sources") f.manifest.helperSourceFiles[0].sha256 = "0".repeat(64);
      if (mode === "notice") f.manifest.files.pop();
      if (mode === "traversal") f.manifest.files[0].path = "../secret.json";
      if (mode === "kind") f.manifest.buildKind = "release";
      await f.save();
      await assert.rejects(copyAistudioRuntime(f.scripts, f.destination, f.source));
      await assert.rejects(access(path.join(f.destination, "aistudio-http/runtime")));
    } finally { await rm(f.root, { recursive: true }); }
  }
});

test("runtime rejects linked payloads and an oversized manifest before copying", async () => {
  const f = await fixture();
  try {
    const payload = path.join(f.source, "aistudio-proof.exe");
    const alias = path.join(f.root, "payload-alias");
    await link(payload, alias);
    await assert.rejects(copyAistudioRuntime(f.scripts, f.destination, f.source), /links\/nonfiles rejected/);
    await writeFile(path.join(f.source, "runtime-manifest.json"), Buffer.alloc(65537));
    await assert.rejects(copyAistudioRuntime(f.scripts, f.destination, f.source), /Runtime size mismatch/);
    await assert.rejects(access(path.join(f.destination, "aistudio-http/runtime")));
  } finally { await rm(f.root, { recursive: true }); }
});
