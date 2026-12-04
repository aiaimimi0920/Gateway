import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fixtureEvidence, readFixtureBytes } from "../../tools/cursor_remote/scenario_evidence.mjs";

test("evidence reads only bounded ordinary files from the fixture directory", (t) => {
  const parent = fs.realpathSync(os.tmpdir());
  const workspace = fs.mkdtempSync(path.join(parent, "gateway-cursor-evidence-"));
  t.after(() => {
    assert.equal(path.dirname(fs.realpathSync(workspace)), parent);
    fs.rmSync(workspace, { recursive: true, force: true });
  });
  const file = path.join(workspace, "receipt.txt");
  fs.writeFileSync(file, "fixture");
  assert.equal(readFixtureBytes(workspace, "receipt.txt", 7).toString(), "fixture");
  assert.equal(fixtureEvidence(workspace, { "receipt.txt": "fixture" }).exactFiles, true);
  assert.throws(() => readFixtureBytes(workspace, "receipt.txt", 6), /fixture_file_changed/);
  assert.throws(() => readFixtureBytes(workspace, "../receipt.txt", 8), /unsafe_fixture_name/);
  fs.linkSync(file, path.join(workspace, "alias.txt"));
  assert.throws(() => readFixtureBytes(workspace, "receipt.txt", 8), /fixture_file_changed/);
});
