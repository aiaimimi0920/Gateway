import assert from "node:assert/strict";
import { mkdtemp, readFile, realpath, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { createDiagnosticDirectory, writeDiagnosticJson } from "../gemini-canvas-diagnostic-output.mjs";

test("Canvas diagnostics create a fresh run and cannot overwrite earlier evidence", async (t) => {
  const scratch = await realpath(os.tmpdir());
  const root = await mkdtemp(path.join(scratch, "gateway-canvas-diagnostic-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const output = path.join(root, "new", "run");
  const file = path.join(output, "summary.json");
  await createDiagnosticDirectory(output);
  const value = { status: 200, note: 'fixture\n"quoted"' };
  await writeDiagnosticJson(file, value);
  await assert.rejects(createDiagnosticDirectory(output), { code: "EEXIST" });
  await assert.rejects(writeDiagnosticJson(file, { status: 500 }), { code: "EEXIST" });
  assert.deepEqual(JSON.parse(await readFile(file, "utf8")), value);
});
