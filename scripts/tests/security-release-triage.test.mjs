import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { symlinkSync, writeFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { matchesGraphInput, reviewedDependencyCount, reviewedSecretCount } from "../security-release-triage.mjs";
import { createScratch } from "./test-scratch.mjs";

const commit = "a".repeat(40);
const digestFile = "fixtures/digests.json";
const rule = "generic-api-key";
const finding = (sha = commit, file = digestFile, id = rule, line = 4) => ({
  ruleId: id, partialFingerprints: { commitSha: sha },
  locations: [{ physicalLocation: { artifactLocation: { uri: file }, region: { startLine: line } } }],
});
const secretReport = (...results) => ({ runs: [{ results }] });
const review = [{ commit, reason: "Synthetic evidence", locations: [[digestFile, rule, [4], 2]] }];

test("historical decisions match only the reviewed immutable location and multiplicity", () => {
  const report = secretReport(finding(), finding(), finding("b".repeat(40)), finding(commit, "other.json"),
    finding(commit, digestFile, "jwt"), finding(commit, digestFile, rule, 5));
  const complete = structuredClone(report);
  assert.equal(reviewedSecretCount(report, review), 2);
  assert.deepEqual(report, complete, "Do not remove findings from the complete report");
  assert.equal(reviewedSecretCount(secretReport(finding()), review), 0);
  assert.equal(reviewedSecretCount(secretReport(finding(), finding(), finding()), review), 0);
  const merged = finding();
  merged.locations.push(...finding().locations);
  assert.equal(reviewedSecretCount(secretReport(finding(), merged), review), 0);
  assert.throws(() => reviewedSecretCount(report, [...review, ...review]));
});

test("retired routes review does not permit a new commit or a new line", () => {
  const retired = "8c6fc1a0f5e2c848ba53e8425fa6535af3186c25";
  assert.equal(reviewedSecretCount(secretReport(finding(retired, "routes.yaml", rule, 21),
    finding(commit, "routes.yaml", rule, 21), finding(retired, "routes.yaml", rule, 22))), 1);
});

const root = path.resolve(".");
const sha256 = (value) => createHash("sha256").update(value).digest("hex");

test("reviewed graph inputs require an exact, bounded regular file", (t) => {
  const directory = createScratch(t, "gateway-graph-");
  const input = path.join(directory, "Cargo.lock");
  const hash = sha256("reviewed\n");
  assert.equal(matchesGraphInput(input, hash), false);
  writeFileSync(input, "reviewed\r\n");
  assert.equal(matchesGraphInput(input, hash), true);
  writeFileSync(input, "changed\n");
  assert.equal(matchesGraphInput(input, hash), false);
  const oversized = Buffer.alloc(2 * 1024 * 1024 + 1, 65);
  writeFileSync(input, oversized);
  assert.equal(matchesGraphInput(input, sha256(oversized)), false);
});

test("a link to identical reviewed bytes does not prove a graph input", (t) => {
  const directory = createScratch(t, "gateway-graph-link-");
  const file = path.join(directory, "actual");
  const link = path.join(directory, "Cargo.lock");
  writeFileSync(file, "reviewed");
  try {
    symlinkSync(file, link, "file");
  } catch (error) {
    if (process.platform === "win32" && error.code === "EPERM") return t.skip("Symlink privilege required");
    throw error;
  }
  assert.equal(matchesGraphInput(link, sha256("reviewed")), false);
});

const id = "RUSTSEC-2026-0543";
const when = Date.parse("2026-12-05T00:00:00Z");
function dependencyReport() {
  return { results: [{ source: { path: path.join(root, "apps/desktop/src-tauri/Cargo.lock") }, packages: [{
    package: { name: "chrono", ecosystem: "crates.io", version: "0.4.45" },
    groups: [{ ids: [id], aliases: [id], max_severity: "" }],
    vulnerabilities: [{ id, modified: "2026-11-17T10:15:02.344223779Z", affected: [{
      database_specific: { informational: "unmaintained", cvss: null },
      ranges: [{ events: [{ introduced: "0" }] }],
    }] }],
  }] }] };
}

test("only the unmodified informational advisory may qualify, and only with graph proof", () => {
  const check = (report, now = when, proof = () => true) => reviewedDependencyCount(report, root, now, proof);
  const report = dependencyReport();
  assert.equal(check(report), 1);
  assert.equal(check(report, when, () => false), 0);
  assert.equal(check(report, Date.parse("2027-01-05T00:00:00Z")), 0);
  assert.equal(reviewedDependencyCount(report, path.join(root, "wrong-scan-root"), when), 0);
  for (const change of [
    ({ source }) => { source.source.path = path.join(root, "Cargo.lock"); },
    ({ pkg }) => { pkg.package.version = "0.4.46"; },
    ({ vuln }) => { vuln.id = "RUSTSEC-OTHER"; },
    ({ vuln }) => { vuln.modified = "2026-12-05T00:00:00Z"; },
    ({ vuln }) => { vuln.severity = [{ score: "high" }]; },
    ({ vuln }) => { vuln.affected[0].database_specific.informational = "unsound"; },
    ({ vuln }) => { vuln.affected[0].ranges[0].events.push({ fixed: "0.4.46" }); },
    ({ pkg }) => { pkg.groups[0].aliases.push("GHSA-other"); },
    ({ pkg }) => { pkg.vulnerabilities.push({ id: "RUSTSEC-OTHER", affected: [] }); },
  ]) {
    const mutated = dependencyReport();
    const [source] = mutated.results;
    const [pkg] = source.packages;
    change({ source, pkg, vuln: pkg.vulnerabilities[0] });
    assert.equal(check(mutated), 0);
  }
});
