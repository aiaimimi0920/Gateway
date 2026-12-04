import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { validateGitleaks, validateOsv } from "./security-report.mjs";
import { reviewedDependencyCount, reviewedSecretCount } from "./security-release-triage.mjs";

export const lockfiles = ["Cargo.lock", "apps/desktop/src-tauri/Cargo.lock",
  "crates/gateway-local-data/Cargo.lock", "crates/gateway-copilot-runtime/Cargo.lock", "crates/cpa-claude-profile/Cargo.lock",
  "crates/cpa-http-transport/Cargo.lock", "crates/cpa-tls-profile/Cargo.lock",
  "crates/http2-go-compat/Cargo.lock", "apps/desktop/package-lock.json", "scripts/package-lock.json",
  "tools/aistudio-proof/go.mod"];

export function runCommand(command, args, cwd, invoke = spawnSync) {
  const result = invoke(command, args, { cwd, encoding: "utf8", windowsHide: true,
    maxBuffer: 64 * 1024 * 1024, timeout: 15 * 60 * 1000, env: { ...process.env, NO_COLOR: "1" } });
  assert.ok(!result.error && !result.signal && Number.isInteger(result.status), "Tool could not complete");
  return result;
}

function scannerCommand(binary, args, root, invoke) {
  const result = runCommand(binary, args, root, invoke);
  // Both tools run at error-only verbosity. OSV may return 1 before checking
  // its logger flag, so even a valid finding report cannot override diagnostics.
  assert.equal((result.stderr ?? "").trim(), "", "Scanner reported an execution error");
  return result;
}

export function summary(name, count, directory, reviewed) {
  assert.ok(Number.isSafeInteger(reviewed) && reviewed >= 0 && reviewed <= count);
  const report = { tool: name, findings: count, findings_free: count === 0,
    reviewed_findings: reviewed, blocking_findings: count - reviewed, release_ready: count === reviewed };
  writeFileSync(path.join(directory, "status.json"), `${JSON.stringify(report, null, 2)}\n`);
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `release_ready=${report.release_ready}\n`);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY,
    `### ${name}\n\nValidated report: **${count} finding occurrences**, ` +
    `${reviewed} reviewed and ${report.blocking_findings} blocking for release. ` +
    "See the complete uploaded report and repository security alerts.\n\n");
}

export function scan(kind, binary, directory, root = process.cwd(), invoke) {
  assert.ok(["osv", "gitleaks"].includes(kind), "Unknown scanner");
  const gitleaksRevision = process.env.GITLEAKS_SOURCE_SHA;
  if (kind === "gitleaks" && gitleaksRevision !== undefined) {
    assert.match(gitleaksRevision, /^[0-9a-f]{40}$/i, "Expected an immutable source SHA");
  }
  mkdirSync(directory, { recursive: false });
  const sarifPath = path.join(directory, "results.sarif");
  let count, reviewed;
  if (kind === "osv") {
    const jsonPath = path.join(directory, "results.json");
    const args = ["scan", "source", "--verbosity=error", "--all-packages", "--all-vulns", "--no-call-analysis=go",
      ...lockfiles.map((file) => `--lockfile=./${file}`)];
    const jsonRun = scannerCommand(binary, [...args, "--format=json", `--output-file=${jsonPath}`], root, invoke);
    const report = JSON.parse(readFileSync(jsonPath, "utf8"));
    // No reporter fallback: both scanner runs must complete and agree exactly.
    const sarifRun = scannerCommand(binary, [...args, "--format=sarif", `--output-file=${sarifPath}`], root, invoke);
    count = validateOsv(report, JSON.parse(readFileSync(sarifPath, "utf8")),
      jsonRun.status, sarifRun.status, lockfiles, root);
    reviewed = reviewedDependencyCount(report, root);
  } else {
    const result = scannerCommand(binary, ["git", "--redact=100", "--no-banner", "--exit-code=2",
      "--log-level=error", "--report-format=sarif", `--report-path=${sarifPath}`,
      `--log-opts=${gitleaksRevision ?? "HEAD"}`], root, invoke);
    const report = JSON.parse(readFileSync(sarifPath, "utf8"));
    count = validateGitleaks(report, result.status);
    reviewed = reviewedSecretCount(report);
    writeFileSync(sarifPath, `${JSON.stringify(report, null, 2)}\n`);
  }
  summary(kind, count, directory, reviewed);
  return count;
}

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url) {
  try {
    const [kind, binary, directory] = process.argv.slice(2);
    assert.ok(binary && directory);
    scan(kind, path.resolve(binary), path.resolve(directory));
  } catch {
    // Errors may embed scanner input or a secret; never print raw tool/assertion output.
    console.error("Security scan failed: execution, coverage, exit status or report validation error.");
    process.exitCode = 2;
  }
}
