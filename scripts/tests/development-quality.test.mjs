import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { formattingReport, validateLines } from "../development-quality.mjs";
import { evaluateRows, summarizeRows } from "../effective-code-lines.mjs";

const read = (name) => readFileSync(new URL(`../../${name}`, import.meta.url), "utf8").replace(/\r\n/g, "\n");
test("product validation is independent of advisory checks and preserves functional failures", () => {
  const workflow = read(".github/workflows/ci.yml");
  // Coverage aggregation has functional dependencies; product jobs must not depend on advisory jobs.
  const jobBody = (job) => {
    const suffix = workflow.split(`\n  ${job}:\n`)[1];
    assert.ok(suffix, `missing product job: ${job}`);
    return suffix.split(/\n  [\w-]+:\n/)[0];
  };
  for (const os of ["windows", "linux"]) {
    const product = jobBody(os);
    for (const command of ["cargo check --locked --examples", "cargo nextest run --locked --profile ci",
      "npm run build:web", "cargo check --locked --manifest-path apps/desktop/src-tauri/Cargo.toml"]) {
      assert.ok(product.includes(command), `${os}: ${command}`);
    }
    assert.match(product, /if: steps\.tier\.outputs\.tier == 'slim' && steps\.tier\.outputs\.ui_targets != 'true'\s+run: cargo check --locked --bins --examples/);
    assert.match(product, /if: steps\.tier\.outputs\.tier == 'full' \|\| \(steps\.tier\.outputs\.tier == 'slim' && steps\.tier\.outputs\.ui_targets == 'true'\)\s+run: cargo check --locked --examples/);
    const smokeTarget = os === "windows" ? "'--test', 'smoke'" : "--test smoke";
    assert.ok(product.includes(smokeTarget), `${os}: select the smoke integration target`);
  }
  const frontend = jobBody("frontend-and-workers");
  assert.doesNotMatch(["windows", "linux", "frontend-and-workers"].map(jobBody).join("\n"),
    /needs:|continue-on-error|cargo fmt|run audit:prod|run check:effective-lines/);
  for (const command of ["npm run typecheck", "npm test -- --run", "node --test scripts/tests/*.test.mjs"]) {
    assert.ok(frontend.includes(command), command);
  }
  assert.match(jobBody("line-coverage"), /test "\$FRONTEND_RESULT" = success/);
  assert.match(workflow, /check: \[npm-scripts, npm-desktop, format, lines\]/);
  assert.match(workflow, /fail-fast: false/);
  assert.match(workflow.split("name: Setup formatter")[1], /uses: dtolnay\/rust-toolchain@[a-f0-9]{40}/);
  assert.match(workflow, /if-no-files-found: error/);
  assert.doesNotMatch(workflow, /continue-on-error/);
});

test("release paths keep npm audits and formatting gates strict", () => {
  for (const file of ["build-windows.yml", "release-tag.yml"]) {
    const workflow = read(`.github/workflows/${file}`);
    assert.match(workflow, /run: npm run audit:prod --prefix scripts/);
    assert.match(workflow, /run: npm run audit:prod --prefix apps\/desktop/);
    assert.doesNotMatch(workflow, /continue-on-error|development-quality/);
  }
  const release = read(".github/workflows/release-tag.yml");
  assert.match(release, /cargo fmt --all -- --check/);
  assert.match(release, /cargo fmt --manifest-path apps\/desktop\/src-tauri\/Cargo.toml -- --check/);
  const docker = read("Dockerfile");
  assert.equal((docker.match(/ARG GATEWAY_AUDIT_MODE="strict"/g) ?? []).length, 2);
  assert.equal((docker.match(/node \/tmp\/gateway-audit\/npm-audit.mjs "\$GATEWAY_AUDIT_MODE"/g) ?? []).length, 2);
});

test("format differences require successful formatters and a valid diff; parse errors stay failures", () => {
  const invoke = (command) => ({ status: 0, stderr: "", stdout: command === "git" ? "2\t3\tsrc/file.rs\0" : "" });
  assert.deepEqual(formattingReport(invoke, process.cwd()), [{ file: "src/file.rs", added: 2, removed: 3 }]);
  assert.deepEqual(formattingReport(() => ({ status: 0, stdout: "" }), process.cwd()), []);
  for (const status of [1, 2, 127, null]) {
    assert.throws(() => formattingReport(() => ({ status, stdout: "" }), process.cwd()));
  }
  assert.throws(() => formattingReport((command) => ({ status: 0, stdout: command === "git" ? "invalid" : "" }), process.cwd()));
});

test("line audit requires a complete report agreeing with an independent source scan", () => {
  const scan = { diagnostics: [], rows: [{ path: "src/file.rs", effectiveLines: 800, physicalLines: 810, sourceSha256: "x" }] };
  const baseline = { files: [], sourceKind: "working-tree-adoption", sourceCommit: "a".repeat(40), sourceTree: "b".repeat(40) };
  const policy = { thresholds: { target: 150, acceptable: 500, soft: 700, hard: 1500 } };
  const exceptions = new Map();
  const report = { schemaVersion: 1, checkerVersion: 2, mode: "ratchet", thresholds: policy.thresholds,
    baseline: { ...baseline, files: 0 }, summary: summarizeRows(scan.rows), sourceSummary: summarizeRows(scan.rows),
    runtimeArtifacts: [], files: scan.rows, ...evaluateRows(scan.rows, baseline, exceptions, "ratchet") };
  const check = (value, status = 1, source = scan) => validateLines(value, status, source, baseline, policy, exceptions);
  assert.equal(check(report), 1);
  assert.throws(() => check(report, 2));
  assert.throws(() => check(report, 0));
  assert.throws(() => check(report, 1, { ...scan, diagnostics: ["incomplete scan"] }));
  for (const field of ["files", "summary", "sourceSummary", "runtimeArtifacts", "baseline", "thresholds", "violations", "warnings"]) {
    const corrupt = structuredClone(report); delete corrupt[field]; assert.throws(() => check(corrupt));
  }
  for (const field of ["files", "violations"]) {
    const corrupt = structuredClone(report); corrupt[field] = []; assert.throws(() => check(corrupt));
  }
});

test("advisory scanners upload evidence before evaluating strict release findings", () => {
  const assertBeforeEnforcement = (job, upload) => {
    const uploadIndex = job.indexOf(upload);
    const enforceIndex = job.indexOf("- name: Enforce findings for release callers");
    assert.ok(uploadIndex >= 0 && enforceIndex > uploadIndex, `missing or misplaced ${upload}`);
  };
  for (const [file, jobName] of [["security.yml", "secrets"], ["osv-scan.yml", "osv-scan"]]) {
    const workflow = read(`.github/workflows/${file}`);
    const job = workflow.split(`\n  ${jobName}:\n`)[1]?.split(/\n  \S/)[0] ?? "";
    assertBeforeEnforcement(job, "uses: actions/upload-artifact@");
    if (jobName === "osv-scan") assertBeforeEnforcement(job, "uses: github/codeql-action/upload-sarif@");
    assert.match(workflow, /enforce_findings:[\s\S]*type: boolean\n        default: true/);
    assert.doesNotMatch(workflow, /continue-on-error/);
  }
  const osv = read(".github/workflows/osv-scan.yml");
  assert.match(osv, /wait-for-processing: true/);
  assert.match(osv, /test -n "\$CODEQL_ACTION_ANALYSIS_KEY"/);
  for (const match of osv.matchAll(/uses: (\S+)/g)) assert.match(match[1], /@[a-f0-9]{40}$/);
});
