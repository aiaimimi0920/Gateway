import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { lockfiles as covered } from "../security-scan.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));
const read = (name) => readFileSync(new URL(`../../${name}`, import.meta.url), "utf8").replace(/\r\n/g, "\n");
const security = read(".github/workflows/security.yml");
const osv = read(".github/workflows/osv-scan.yml");
const runner = read("scripts/security-scan.mjs");
const codeql = read(".github/workflows/codeql.yml");
const dependabot = read(".github/dependabot.yml");

test("OSV covers every committed Cargo, npm and Go dependency pin with validated reports", () => {
  const manifestName = /(^|\/)(Cargo\.lock|package-lock\.json|go\.mod)$/;
  const tracked = execFileSync("git", ["ls-files"], { cwd: root, encoding: "utf8" }).split("\n")
    .filter((name) => manifestName.test(name) && !name.includes("node_modules/"));
  assert.deepEqual([...covered].sort(), tracked.sort());
  assert.ok(!covered.some((name) => name.startsWith("tools/aistudio-proof/")));
  assert.match(runner, /"--all-vulns", "--no-call-analysis=go"/);
  assert.ok(security.includes("uses: ./.github/workflows/osv-scan.yml"));
  assert.match(osv, /if: inputs.enforce_findings && steps.scan.outputs.release_ready != 'true'/);
  assert.match(osv, /wait-for-processing: true/);
  assert.doesNotMatch(osv, /continue-on-error|if: always|if:.*cancelled/);
  assert.doesNotMatch(security, /continue-on-error: true|allow-no-lockfiles|--offline/);
});

test("OSV executes scanner code from the workflow revision and only standalone Security publishes SARIF", () => {
  assert.match(osv, /ref: \$\{\{ inputs\.ref \}\}\n\s+path: scan-target/);
  assert.match(osv, /ref: \$\{\{ github\.workflow_sha \}\}\n\s+path: scanner-code/);
  assert.match(osv, /scripts\/security-release-triage\.mjs\n\s+scripts\/security-reviewed-history\.json/);
  assert.match(osv, /working-directory: scan-target\n\s+run: node \.\.\/scanner-code\/scripts\/security-scan\.mjs osv /);
  assert.ok(osv.includes(
    "PUBLISH_SARIF: ${{ startsWith(github.workflow_ref, format('{0}/.github/workflows/security.yml@', github.repository)) && inputs.ref == github.sha && !inputs.enforce_findings }}",
  ));
  assert.match(osv, /name: Upload complete SARIF\n\s+if: env\.PUBLISH_SARIF == 'true'\n\s+uses: github\/codeql-action\/upload-sarif@/);
  assert.match(osv, /name: Record processed analysis identity\n\s+if: env\.PUBLISH_SARIF == 'true'/);
  assert.match(osv, /checkout_path: \$\{\{ github\.workspace \}\}\/scan-target/);
  assert.match(osv, /name: Preserve validated reports\n\s+uses: actions\/upload-artifact@/);
});

test("Cargo locks do not restore withdrawn spin 0.9 patch releases", () => {
  const locks = ["Cargo.lock", "apps/desktop/src-tauri/Cargo.lock", "crates/gateway-local-data/Cargo.lock"];
  for (const lock of locks) {
    for (const entry of read(lock).split(/^\[\[package\]\]$/m)) {
      if (!/^name = "spin"$/m.test(entry)) continue;
      const version = entry.match(/^version = "([^"]+)"$/m)?.[1];
      assert.ok(version, `Missing spin version in ${lock}`);
      // 撤回状态不等同于漏洞公告；单独防止回退，不替代 OSV 的完整扫描。
      assert.doesNotMatch(version, /^0\.9\.[0-8]($|[-+])/, `${lock}: use spin 0.9.9 or a reviewed newer release`);
    }
  }
});

test("every locked serde_json clears the RawValue and map key advisories", () => {
  for (const lock of covered.filter((file) => file.endsWith("Cargo.lock"))) {
    for (const entry of read(lock).split(/^\[\[package\]\]$/m)) {
      if (!/^name = "serde_json"$/m.test(entry)) continue;
      const version = entry.match(/^version = "(\d+)\.(\d+)\.(\d+)"$/m);
      assert.ok(version, `Expected stable serde_json in ${lock}`);
      const [major, minor, patch] = version.slice(1).map(Number);
      assert.ok(major > 1 || (major === 1 && (minor > 0 || patch >= 157)),
        `${lock}: serde_json must be at least 1.0.157 (RUSTSEC-2026-0649, -0650, -0659)`);
    }
  }
});

test("browser TLS uses the async selfsigned API without node-forge in its lock graph", () => {
  const manifest = JSON.parse(read("scripts/package.json"));
  const lock = JSON.parse(read("scripts/package-lock.json"));
  assert.match(manifest.dependencies.selfsigned, /^5\./);
  assert.equal(lock.packages["node_modules/selfsigned"].version, manifest.dependencies.selfsigned);
  assert.equal(lock.packages[""].dependencies.selfsigned, manifest.dependencies.selfsigned);
  assert.equal(Object.keys(lock.packages).some((name) => /(^|\/)node_modules\/node-forge$/.test(name)), false);
});

test("desktop release pins one Tauri major/minor across Rust, npm API and npm CLI", () => {
  const cargo = read("apps/desktop/src-tauri/Cargo.toml");
  const tauri = cargo.match(/^tauri\s*=\s*\{\s*version\s*=\s*"=(\d+\.\d+\.\d+)"/m)?.[1];
  assert.ok(tauri, "Expected an exact Rust Tauri pin");
  const rustLock = read("apps/desktop/src-tauri/Cargo.lock");
  assert.equal(rustLock.match(/^\[\[package\]\]\nname = "tauri"\nversion = "([^"]+)"$/m)?.[1], tauri);

  const npm = JSON.parse(read("apps/desktop/package.json"));
  const npmLock = JSON.parse(read("apps/desktop/package-lock.json")).packages;
  for (const [section, name] of [["dependencies", "@tauri-apps/api"], ["devDependencies", "@tauri-apps/cli"]]) {
    const version = npm[section][name];
    assert.match(version, /^\d+\.\d+\.\d+$/, `${name} must be pinned`);
    assert.equal(version.split(".").slice(0, 2).join("."), tauri.split(".").slice(0, 2).join("."), name);
    assert.equal(npmLock[""][section][name], version);
    assert.equal(npmLock[`node_modules/${name}`].version, version);
  }
});

test("security actions use immutable pins and every normal trigger", () => {
  for (const source of [security, codeql]) {
    const references = [...source.matchAll(/uses: ([^\s#]+)/g)].map((match) => match[1]);
    assert.ok(references.length > 0);
    for (const reference of references) {
      if (reference === "./.github/workflows/osv-scan.yml") continue;
      assert.match(reference, /@[a-f0-9]{40}$/);
    }
    for (const event of ["pull_request:", "push:", "schedule:", "workflow_dispatch:"]) {
      assert.ok(source.includes(event), `Missing ${event}`);
    }
  }
});

test("CodeQL uses the immutable diff language plan and preserves query/report identity", () => {
  const plan = codeql.split("  plan:\n")[1].split("  analyze:\n")[0];
  assert.match(plan, /fetch-depth: 0/);
  assert.match(plan, /persist-credentials: false/);
  assert.match(plan, /run: python3 tools\/plan-gateway-codeql\.py/);
  assert.doesNotMatch(plan, /: write|continue-on-error/);
  assert.ok(codeql.includes("if: needs.plan.outputs.run_analysis == 'true'"));
  assert.ok(codeql.includes("matrix: ${{ fromJSON(needs.plan.outputs.matrix) }}"));
  assert.ok(codeql.includes("build-mode: ${{ matrix.build-mode }}"));
  assert.match(codeql, /queries: security-extended/);
  assert.ok(codeql.includes("category: /language:${{ matrix.language }}"));
});

test("CodeQL queues by language so Rust cannot hold up the other main analyses", () => {
  assert.doesNotMatch(codeql, /^concurrency:/m);
  assert.match(codeql, /^    concurrency:\n      group: gateway-codeql-\$\{\{ github\.event\.pull_request\.number \|\| github\.ref \}\}-\$\{\{ matrix\.language \}\}\n      cancel-in-progress: \$\{\{ github\.event_name == 'pull_request' \}\}$/m);
});

test("report writing is job-scoped and local jobs have bounded runtimes", () => {
  for (const source of [security, codeql]) {
    assert.match(source, /^permissions:\n  contents: read\n\njobs:/m);
    assert.doesNotMatch(source, /^  (actions|security-events|packages):/m);
  }
  const analyze = codeql.split("  analyze:\n")[1];
  assert.match(analyze, /timeout-minutes: \$\{\{ matrix\.language == 'rust' && 150 \|\| 30 \}\}/);
  assert.match(analyze, /permissions:\n      actions: read\n      contents: read\n      security-events: write/);
  const policy = security.split("  policy:\n")[1].split("  dependencies:\n")[0];
  assert.match(policy, /timeout-minutes: 10/);
  assert.doesNotMatch(policy, /: write/);
  const dependencies = security.split("  dependencies:\n")[1].split("  secrets:\n")[0];
  assert.match(dependencies, /permissions:\n      actions: read\n      contents: read\n      security-events: write/);
});

test("secret scanning remains redacted and read-only", () => {
  const secrets = security.split("  secrets:\n")[1];
  assert.ok(secrets);
  assert.match(secrets, /pull-requests: read/);
  assert.doesNotMatch(secrets, /: write/);
  assert.match(secrets, /fetch-depth: 0/);
  assert.match(secrets, /gitleaks_8\.24\.3_linux_x64\.tar\.gz/);
  assert.match(secrets, /sha256sum --check --strict/);
  assert.match(runner, /"--redact=100"/);
  assert.match(secrets, /if: inputs.enforce_findings && steps.scan.outputs.release_ready != 'true'/);
  assert.doesNotMatch(secrets, /GITHUB_TOKEN|ENABLE_COMMENTS/);
});

test("Dependabot covers all build roots with bounded update batches", () => {
  for (const ecosystem of ["cargo", "npm", "github-actions"]) {
    assert.ok(dependabot.includes(`package-ecosystem: ${ecosystem}`));
  }
  for (const directory of ["/", "/apps/desktop/src-tauri", "/crates/gateway-local-data", "/crates/gateway-sqlx", "/apps/desktop", "/scripts"]) {
    assert.ok(dependabot.includes(`"${directory}"`), `Missing ${directory}`);
  }
  assert.equal((dependabot.match(/open-pull-requests-limit: [1-4]\b/g) ?? []).length, 3);
  assert.equal((dependabot.match(/interval: weekly/g) ?? []).length, 3);
  assert.match(security, /node --test scripts\/tests\/security-ci-policy\.test\.mjs/);
});
