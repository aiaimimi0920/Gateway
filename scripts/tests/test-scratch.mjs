// Shared by cross-platform tests; Windows disposable fixtures stay on the designated local drive.
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const runnerTemp = process.env.GITHUB_ACTIONS === "true" ? process.env.RUNNER_TEMP : null;
export const scratchRoot = runnerTemp && path.isAbsolute(runnerTemp)
  ? runnerTemp
  : process.platform === "win32"
    ? fileURLToPath(new URL("../../.tmp", import.meta.url))
    : os.tmpdir();

if (process.platform === "win32" && scratchRoot !== runnerTemp) {
  fs.mkdirSync(scratchRoot, { recursive: true });
  assert.equal(fs.realpathSync(scratchRoot).toLowerCase(), scratchRoot.toLowerCase());
}

export function createScratch(t, prefix, root = scratchRoot) {
  const parent = fs.realpathSync(root);
  if (process.platform === "win32") {
    assert.equal(parent.toLowerCase(), path.resolve(root).toLowerCase());
  }
  const directory = fs.mkdtempSync(path.join(parent, prefix));
  t.after(() => {
    const resolved = fs.realpathSync(directory);
    assert.equal(resolved, directory);
    assert.equal(path.dirname(resolved), parent);
    assert.ok(path.basename(resolved).startsWith(prefix));
    fs.rmSync(directory, { recursive: true });
  });
  return directory;
}
