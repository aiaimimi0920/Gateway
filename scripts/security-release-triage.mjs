import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { closeSync, constants, fstatSync, lstatSync, openSync, readdirSync, readFileSync, readSync } from "node:fs";
import path from "node:path";

const reviewedHistory = JSON.parse(readFileSync(new URL("./security-reviewed-history.json", import.meta.url), "utf8"));
const locationKey = (commit, file, rule, line) => JSON.stringify([commit, file, rule, line]);

export function reviewedSecretCount(sarif, reviews = reviewedHistory) {
  const expected = new Map();
  for (const { commit, reason, locations } of reviews) {
    assert.match(commit, /^[a-f0-9]{40}$/);
    assert.ok(typeof reason === "string" && reason.trim());
    for (const [file, rule, lines, count = 1] of locations) {
      assert.match(file, /^[a-zA-Z0-9_.-]+(?:\/[a-zA-Z0-9_.-]+)*$/);
      assert.ok(!file.split("/").some((part) => part === "." || part === ".."));
      assert.match(rule, /^[a-z0-9-]+$/);
      assert.ok(lines.length > 0 && Number.isSafeInteger(count) && count > 0);
      for (const line of lines) {
        assert.ok(Number.isSafeInteger(line) && line > 0);
        const key = locationKey(commit, file, rule, line);
        assert.ok(!expected.has(key), "Duplicate historical finding decision");
        expected.set(key, count);
      }
    }
  }
  const observed = new Map();
  for (const { locations, partialFingerprints, ruleId } of sarif.runs[0].results) {
    // Do not infer identity for a merged or relocated result. Only the exact
    // validated, redacted location in an immutable commit is reviewed.
    if (locations.length !== 1) continue;
    const { artifactLocation, region } = locations[0].physicalLocation;
    const key = locationKey(partialFingerprints.commitSha, artifactLocation.uri, ruleId, region.startLine);
    if (expected.has(key)) observed.set(key, (observed.get(key) ?? 0) + 1);
  }
  return [...observed].reduce((sum, [key, count]) => sum + (count === expected.get(key) ? count : 0), 0);
}

const desktopLock = "apps/desktop/src-tauri/Cargo.lock";
const chronoId = "RUSTSEC-2026-0543";
const reviewExpires = Date.parse("2027-01-05T00:00:00Z");
// Inputs of the reviewed `cargo tree --locked --all-features --target all`
// result. Check the target as data; do not invoke Cargo on untrusted PRs.
const graphInputs = {
  ".cargo/config.toml": "e0d77d59abd51e0a09c6e6cca1a07ce10af4eed1049b4f03d1ab1adf6d693bfe",
  "apps/desktop/src-tauri/Cargo.toml": "703a4f5f3d55438ff460c7a545f422f3c2567622384c063ca3856ef2feb8c70c",
  [desktopLock]: "47c7bb2a637521ac0df559e911c234a2dd73de4f6a92e591c2cf83c459b8f3f7",
  "crates/gateway-local-data/Cargo.toml": "072be686e347ccbb224e386a4f0b9114f8e36251278400d94733b1b2ddf23d0c",
};
const configRoots = [".", "apps", "apps/desktop", "apps/desktop/src-tauri", "crates", "crates/gateway-local-data"];

export function matchesGraphInput(input, hash) {
  let fd;
  try {
    fd = openSync(input, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0) | (constants.O_NONBLOCK ?? 0));
    const stat = fstatSync(fd, { bigint: true });
    if (!stat.isFile() || stat.size > 2n * 1024n * 1024n) return false;
    // Windows has no O_NOFOLLOW. Reject links and mismatched file identities
    // after opening; never reopen the checked path to read its contents.
    const entry = lstatSync(input, { bigint: true });
    if (!entry.isFile() || entry.dev !== stat.dev || entry.ino !== stat.ino) return false;

    // Read one extra byte to reject growth without allocating past the bound.
    const bytes = Buffer.alloc(Number(stat.size) + 1);
    let used = 0;
    while (used < bytes.length) {
      const count = readSync(fd, bytes, used, bytes.length - used, null);
      if (!count) break;
      used += count;
    }
    return used === bytes.length - 1 &&
      createHash("sha256").update(bytes.toString("utf8", 0, used).replace(/\r\n/g, "\n")).digest("hex") === hash;
  } catch (error) {
    if (["ENOENT", "ENOTDIR", "ELOOP", "EISDIR"].includes(error.code)) return false;
    throw error;
  } finally {
    if (fd !== undefined) closeSync(fd);
  }
}

function graphMatches(root) {
  for (const base of configRoots) {
    const ancestor = path.join(root, base);
    if (!lstatSync(ancestor, { throwIfNoEntry: false })?.isDirectory()) return false;
    if (readdirSync(ancestor).some((entry) => entry.toLowerCase() === ".cargo" && entry !== ".cargo")) return false;
    const directory = path.join(ancestor, ".cargo");
    const stat = lstatSync(directory, { throwIfNoEntry: false });
    if (stat && !stat.isDirectory()) return false;
    for (const entry of stat ? readdirSync(directory) : []) {
      if (["config", "config.toml"].includes(entry.toLowerCase()) &&
          !(base === "." && entry === "config.toml")) return false;
    }
  }
  return Object.entries(graphInputs).every(([file, hash]) => matchesGraphInput(path.join(root, file), hash));
}

function informationalChrono({ package: pkg, vulnerabilities, groups }) {
  if (pkg.ecosystem !== "crates.io" || pkg.name !== "chrono" || pkg.version !== "0.4.45" ||
      vulnerabilities?.length !== 1 || groups?.length !== 1) return false;
  const [vuln] = vulnerabilities;
  const [group] = groups;
  const [affected] = vuln.affected;
  return vuln.id === chronoId && vuln.modified === "2026-11-17T10:15:02.344223779Z" &&
    vuln.affected.length === 1 && !vuln.aliases?.length &&
    !vuln.severity?.length && !affected.severity?.length && group.max_severity === "" &&
    group.ids.length === 1 && group.ids[0] === chronoId &&
    (group.aliases ?? []).every((id) => id === chronoId) &&
    affected.database_specific?.informational === "unmaintained" &&
    !affected.database_specific.cvss &&
    !affected.ranges?.some((range) => range.events?.some((event) => "fixed" in event));
}

export function reviewedDependencyCount(report, root, now = Date.now(), proveGraph = graphMatches) {
  if (!(now < reviewExpires)) return 0;
  const source = report.results.find((entry) => path.resolve(entry.source.path) === path.resolve(root, desktopLock));
  const eligible = source?.packages.filter(informationalChrono);
  return eligible?.length === 1 && proveGraph(root) ? 1 : 0;
}
