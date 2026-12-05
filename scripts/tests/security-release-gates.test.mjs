import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

const readWorkflow = (name) => readFileSync(
  new URL(`../../.github/workflows/${name}`, import.meta.url), "utf8",
).replace(/\r\n/g, "\n");
const security = readWorkflow("security.yml");
const callers = [
  ["build-windows.yml", "build"],
  ["release-tag.yml", "release"],
  ["docker.yml", "docker"],
];
const windowsBuildGuard = "${{ needs.security.result == 'success' && " +
  "needs.security.outputs.release_ready == 'true' && " +
  "github.event_name == 'workflow_dispatch' && toJSON(inputs.scan_only) == 'false' }}";
const dockerBuildGuard = "${{ needs.security.result == 'success' && " +
  "(github.event_name == 'pull_request' || needs.security.outputs.release_ready == 'true') }}";

function job(source, name) {
  const marker = `  ${name}:\n`;
  const start = source.indexOf(marker, source.indexOf("\njobs:\n"));
  assert.notEqual(start, -1, `Missing ${name} job`);
  return source.slice(start + marker.length).split(/\n  [\w-]+:\n/, 1)[0];
}

function assertWindowsBuildGuard(build) {
  const guards = [...build.matchAll(/^    if: >-\n((?:      .+\n)+)/gm)];
  assert.equal(guards.length, 1, "Expected one explicit Windows build guard");
  assert.equal((build.match(/^    if:/gm) ?? []).length, 1);
  assert.equal(guards[0][1].trim().replace(/\s+/g, " "), windowsBuildGuard);
}

test("Security can be called with a ref and returns the checked commit", () => {
  assert.match(security, /  workflow_call:\n    inputs:\n      ref:/);
  assert.match(security, /outputs:\n      source_sha:/);
  assert.ok(security.includes("value: ${{ jobs.policy.outputs.source_sha }}"));
  const policy = job(security, "policy");
  assert.ok(policy.includes("source_sha: ${{ steps.revision.outputs.source_sha }}"));
  assert.ok(policy.includes("ref: ${{ inputs.ref || github.sha }}"));
  assert.ok(policy.includes("id: revision"));
  assert.ok(policy.includes('source_sha="$(git rev-parse --verify HEAD)"'));
  assert.ok(policy.includes('echo "source_sha=$source_sha" >> "$GITHUB_OUTPUT"'));
});

test("dependency and secret scans use the resolved commit, not a mutable ref", () => {
  const deps = job(security, "dependencies");
  const secrets = job(security, "secrets");
  assert.match(deps, /^    needs: policy$/m);
  assert.match(secrets, /^    needs: policy$/m);
  assert.ok(deps.includes("ref: ${{ needs.policy.outputs.source_sha }}"));
  assert.ok(deps.includes("enforce_findings: ${{ toJSON(inputs.enforce_findings) == 'true' }}"));
  assert.ok(secrets.includes("GITLEAKS_SOURCE_SHA: ${{ needs.policy.outputs.source_sha }}"));
  assert.doesNotMatch(secrets, /^\s+ref: /m, "Gitleaks must not load scanner scripts from the scanned revision");
  assert.match(secrets, /fetch-depth: 0/);
});

test("standalone and caller security runs cannot share a cancellation group", () => {
  assert.ok(security.includes("group: gateway-security-${{ github.workflow }}-"));
});

test("all external GitHub Actions use full commit SHAs", () => {
  for (const name of readdirSync(new URL("../../.github/workflows/", import.meta.url))) {
    if (!/\.ya?ml$/.test(name)) continue;
    for (const [, action] of readWorkflow(name).matchAll(/^\s*(?:-\s+)?uses:\s*["']?([^\s"'#]+)["']?/gm)) {
      if (action.startsWith("./") || action.startsWith("docker://")) continue;
      assert.match(action, /@[a-f0-9]{40}$/, `${name}: ${action} must use a full commit SHA`);
    }
  }
});

for (const [filename, publisher] of callers) {
  test(`${filename} waits for Security and builds exactly its checked commit`, () => {
    const workflow = readWorkflow(filename);
    const gate = job(workflow, "security");
    assert.ok(gate.includes("uses: ./.github/workflows/security.yml"));
    for (const permission of ["actions: read", "contents: read", "pull-requests: read", "security-events: write"]) {
      assert.ok(gate.includes(permission), `Missing ${permission}`);
    }
    assert.doesNotMatch(gate, /contents: write|packages: write|secrets: inherit/);
    const build = job(workflow, publisher);
    assert.match(build, filename === "release-tag.yml" ? /^    needs: \[verify_source, security\]$/m : /^    needs: security$/m);
    if (filename === "build-windows.yml") {
      assertWindowsBuildGuard(build);
      assert.match(build, /SCANNED_SHA: \$\{\{ needs\.security\.outputs\.source_sha \}\}/);
      assert.match(build, /\$env:SCANNED_SHA -cne \$env:GITHUB_SHA/);
      assert.match(build, /- name: Checkout\n\s+uses: actions\/checkout@[a-f0-9]{40}[^\n]*\n\s+with:\n\s+persist-credentials: false/);
      assert.doesNotMatch(build, /^\s+ref: /m);
      assert.ok(build.indexOf("$env:SCANNED_SHA -cne") < build.indexOf("- name: Checkout"));
    } else if (filename === "docker.yml") {
      assert.ok(build.includes("ref: ${{ needs.security.outputs.source_sha }}"));
      assert.ok(gate.includes("enforce_findings: ${{ github.event_name != 'pull_request' }}"));
      assert.equal(build.match(/^    if: (.+)$/m)?.[1], dockerBuildGuard);
    } else {
      assert.ok(gate.includes("enforce_findings: true"));
      assert.match(build, /^    if: \$\{\{ needs\.security\.result == 'success' && needs\.security\.outputs\.release_ready == 'true' \}\}$/m);
      assert.match(build, /SCANNED_SHA: \$\{\{ needs\.security\.outputs\.source_sha \}\}/);
      assert.match(build, /\$env:SCANNED_SHA -cne \$env:GITHUB_SHA/);
      assert.match(build, /- name: Checkout release event\n\s+uses: actions\/checkout@[a-f0-9]{40}[^\n]*\n\s+with:\n\s+persist-credentials: false/);
      assert.doesNotMatch(build, /^\s+ref: /m);
      assert.ok(build.indexOf("$env:SCANNED_SHA -cne") < build.indexOf("- name: Checkout release event"));
    }
  });
}

test("Windows candidate and tagged release run the full Rust suite with the CI test stack", () => {
  for (const [filename, buildJob] of [["build-windows.yml", "test"], ["release-tag.yml", "release"]]) {
    const build = job(readWorkflow(filename), buildJob);
    assert.match(build, /^      - name: Test Rust gateway\n        env:\n          RUST_MIN_STACK: "8388608"\n        run: cargo nextest run --locked --workspace --profile ci --no-tests=fail$/m, filename);
    assert.equal((build.match(/^\s+RUST_MIN_STACK:/gm) ?? []).length, 1, `${filename}: keep the override test-only`);
  }
});

test("Windows scans every main PR with the existing caller and no path filters", () => {
  const workflow = readWorkflow("build-windows.yml");
  const triggers = workflow.split("\non:\n")[1].split("\npermissions:\n")[0];
  assert.match(triggers, /^  pull_request:\n    branches:\n      - main\n/m);
  assert.doesNotMatch(triggers, /^  push:/m);
  assert.doesNotMatch(triggers, /paths(?:-ignore)?:|pull_request_target:|types:/);
  assert.match(triggers, /scan_only:\n        description: [^\n]+\n        type: boolean\n        required: false\n        default: true/);
  assert.deepEqual([...workflow.matchAll(/^  ([\w-]+):\n/gm)]
    .map((match) => match[1]), ["pull_request", "workflow_dispatch", "security", "build", "test", "package"]);
  assert.ok(job(workflow, "security").includes(
    "enforce_findings: ${{ github.event_name == 'workflow_dispatch' && toJSON(inputs.scan_only) == 'false' }}",
  ));
  assert.doesNotMatch(job(workflow, "security"), /^    if:/m);
  assert.doesNotMatch(job(workflow, "security"), /continue-on-error|secrets:/);
});

test("candidate packaging consumes exact tested same-attempt inputs, never a prior deliverable", () => {
  const workflow = readWorkflow("build-windows.yml");
  const build = job(workflow, "build");
  const tests = job(workflow, "test");
  const pack = job(workflow, "package");
  for (const preparation of [build, tests]) {
    assert.match(preparation, /^    needs: security$/m);
    assertWindowsBuildGuard(preparation);
    assert.doesNotMatch(preparation, /- name: Upload Windows candidate|package-gateway-release/);
  }
  assert.match(pack, /^    needs: \[security, build, test\]$/m);
  assert.match(pack, /needs\.build\.result == 'success' && needs\.test\.result == 'success'/);
  assert.match(pack, /needs\.security\.outputs\.release_ready == 'true'/);
  assert.match(pack, /toJSON\(inputs\.scan_only\) == 'false'/);
  assert.match(pack, /\$sha -cne \$env:GITHUB_SHA/);
  assert.match(pack, /\$env:BUILD_ATTEMPT -cne \$env:GITHUB_RUN_ATTEMPT -or \$env:TEST_ATTEMPT -cne \$env:GITHUB_RUN_ATTEMPT/);
  assert.match(pack, /artifact-ids: \$\{\{ needs\.build\.outputs\.artifact_id \}\}/);
  assert.match(pack, /Checkout[\s\S]+node-version: "22\.22\.0"[\s\S]+npm ci --prefix scripts --no-audit --no-fund[\s\S]+package-gateway-release\.ps1/);
  assert.doesNotMatch(pack, /path:.*node_modules|--prefix apps\/desktop/, "no raw dependency artifact or desktop reinstall");
  assert.match(pack, /-IntegrityOnly\n\s+if \(\$LASTEXITCODE -ne 0\) \{ exit \$LASTEXITCODE \}/);
  assert.match(pack, /package-gateway-release\.ps1[\s\S]+Verify packaged runtime integrity[\s\S]+Upload Windows candidate/);
  assert.doesNotMatch(pack, /continue-on-error|fixtures|workflow_run/);
});

test("Windows candidate upload preserves reviewed checksummed dotfiles only", () => {
  const pack = job(readWorkflow("build-windows.yml"), "package");
  const [before, upload] = pack.split("      - name: Upload Windows candidate\n");
  const reviewed = before.split("      - name: Require only reviewed dotfiles in the Windows upload\n")[1];
  assert.ok(reviewed, "the restricted upload must have a fail-closed dotfile gate");
  assert.match(reviewed, /Get-ChildItem -LiteralPath \$root -Force -Recurse/);
  assert.match(reviewed, /ReparsePoint/);
  assert.match(reviewed, /'\.env\.example',\n\s+'deploy\/\.env\.example'/);
  assert.match(reviewed, /-cnotin \$allowed\) \{\n\s+throw "Unreviewed dotfile/);
  const onlyWindows = upload.split("\n      - name: Upload Docker deploy bundle")[0];
  assert.match(onlyWindows, /^          path: release\/Gateway\/\$\{\{ env\.GATEWAY_VERSION \}\}$/m);
  assert.match(onlyWindows, /^          include-hidden-files: true$/m);
  assert.equal((pack.match(/include-hidden-files:/g) ?? []).length, 1);
});

test("Windows guard rejects bypasses and weakened input checks", () => {
  const build = job(readWorkflow("build-windows.yml"), "build");
  for (const unsafe of [
    build.replace("needs.security.result == 'success' &&", "always() &&"),
    build.replace("needs.security.result == 'success' &&", ""),
    build.replace("needs.security.outputs.release_ready == 'true' &&", ""),
    build.replace("github.event_name == 'workflow_dispatch'", "github.event_name == 'push'"),
    build.replace("github.event_name == 'workflow_dispatch' && ", ""),
    build.replace("toJSON(inputs.scan_only) == 'false'", "inputs.scan_only == false"),
    build.replace("toJSON(inputs.scan_only) == 'false'", "!inputs.scan_only"),
  ]) assert.throws(() => assertWindowsBuildGuard(unsafe));
});

test("Windows build guard permits only strictly scanned, explicit build dispatches", () => {
  const build = job(readWorkflow("build-windows.yml"), "build");
  assertWindowsBuildGuard(build);
  // Evaluate the actual expression after the exact allowlist check above. All
  // equality operands are strings, including toJSON's type-preserving output.
  const expression = build.match(/^    if: >-\n((?:      .+\n)+)/m)[1]
    .trim().slice(3, -2).trim().replace(/==/g, "===");
  const evaluate = new Function("needs", "github", "inputs", "toJSON", `return (${expression});`);
  for (const result of ["success", "failure", "cancelled", "skipped", ""]) {
    for (const release_ready of ["true", "false", "", null, undefined]) {
      for (const event_name of ["pull_request", "pull_request_target", "push", "workflow_dispatch", "schedule"]) {
        for (const ref of ["refs/heads/main", "refs/heads/topic", "refs/tags/V1.2.3", "refs/pull/19/merge"]) {
          for (const scan_only of [true, false, undefined, null, "false", "true", "", 0, 1]) {
            const expected = result === "success" && release_ready === "true" &&
              event_name === "workflow_dispatch" && scan_only === false;
            const inputs = scan_only === undefined ? {} : { scan_only };
            assert.equal(evaluate({ security: { result, outputs: { release_ready } } }, { event_name, ref }, inputs,
              (value) => JSON.stringify(value === undefined ? "" : value)), expected,
            JSON.stringify({ result, event_name, ref, inputs }));
          }
        }
      }
    }
  }
});

test("tag release scans only the verified event; publishing rechecks the tag", () => {
  const workflow = readWorkflow("release-tag.yml");
  assert.match(workflow, /^  workflow_dispatch:\n    inputs:\n      rehearsal:/m);
  assert.doesNotMatch(workflow, /inputs\.tag|pull_request(?:_target)?:/);
  assert.doesNotMatch(job(workflow, "verify_source"), /uses:|checkout@|contents: write/);
  const gate = job(workflow, "security");
  assert.match(gate, /^    needs: verify_source$/m);
  assert.doesNotMatch(gate, /^    if:/m);
  assert.ok(gate.includes("ref: ${{ github.sha }}"));
  const release = job(workflow, "release");
  const archives = job(workflow, "archive-verification");
  const publish = job(workflow, "publish");
  assert.ok(release.includes("persist-credentials: false"));
  assert.doesNotMatch(release, /contents: write|action-gh-release/);
  assert.doesNotMatch(archives, /contents: write|packages: write|action-gh-release/);
  assert.match(archives, /sha256sum -- "\$asset"/);
  assert.match(archives, /artifact-ids: \$\{\{ needs\.release\.outputs\.artifact_id \}\}/);
  assert.match(publish, /needs: \[verify_source, security, release, archive-verification\][\s\S]*contents: write/);
  assert.match(publish, /if: needs\.verify_source\.outputs\.mode == 'tag' && startsWith\(github\.ref, 'refs\/tags\/'\) && toJSON\(inputs\.rehearsal\) != 'true'/);
  assert.doesNotMatch(publish, /actions\/checkout/);
  assert.ok(release.includes("GATEWAY_TAG: ${{ needs.verify_source.outputs.version }}"));
  assert.ok(publish.includes("GATEWAY_TAG: ${{ github.ref_name }}"));
  assert.match(publish, /git\/ref\/tags\/\$GATEWAY_TAG/);
  assert.ok(publish.includes('[[ "$type" == commit && "$sha" == "$SCANNED_SHA" ]]'));
  assert.ok(publish.includes("target_commitish: ${{ needs.security.outputs.source_sha }}"));
  for (const filename of ["build-windows.yml", "docker.yml"]) {
    assert.ok(job(readWorkflow(filename), "security").includes("ref: ${{ github.sha }}"));
  }
});

const releaseTestBash = process.env.GATEWAY_TEST_BASH || (process.platform === "win32" ? "" : "bash");
test("archive gate accepts both producer receipt formats and rejects damaged assets", {
  skip: !releaseTestBash,
}, (t) => {
  const archives = job(readWorkflow("release-tag.yml"), "archive-verification");
  const body = archives.match(/working-directory: release\/Gateway\/packages\n\s+run: \|\n([\s\S]+)$/)?.[1]
    ?.replace(/^ {10}/gm, "");
  assert.ok(body);
  const target = new URL("../../target/", import.meta.url);
  mkdirSync(target, { recursive: true });
  const folder = mkdtempSync(fileURLToPath(new URL("ci-archive-policy-", target)));
  t.after(() => rmSync(folder, { recursive: true }));
  const version = "rehearsal-42-aaaaaaaa";
  const windows = `Gateway-${version}-windows-x64.zip`;
  const docker = `Gateway-${version}-docker-deploy.zip`;
  const run = () => {
    const result = spawnSync(releaseTestBash, ["--noprofile", "--norc", "-eo", "pipefail", "-s"], {
      cwd: folder, input: body, encoding: "utf8", timeout: 5000,
      env: { ...process.env, VERSION: version, MODE: "rehearsal", SCANNED_SHA: "a".repeat(40),
        GITHUB_STEP_SUMMARY: "summary.txt" },
    });
    assert.ifError(result.error);
    return result;
  };
  for (const [asset, marker, newline] of [[windows, " ", "\r\n"], [docker, "*", "\n"]]) {
    const bytes = Buffer.from(`archive bytes: ${asset}`);
    const hash = createHash("sha256").update(bytes).digest("hex");
    writeFileSync(`${folder}/${asset}`, bytes);
    writeFileSync(`${folder}/${asset}.sha256`, `${hash} ${marker}${asset}${newline}`);
  }
  const valid = run();
  assert.equal(valid.status, 0, valid.stderr);
  assert.match(readFileSync(`${folder}/summary.txt`, "utf8"), /No tag, release, or GHCR write/);
  writeFileSync(`${folder}/${docker}.sha256`, readFileSync(`${folder}/${docker}.sha256`, "utf8").replace(docker, windows));
  const wrongName = run();
  assert.equal(wrongName.status, 1);
  assert.ok(wrongName.stderr.includes(`SHA-256 receipt mismatch for ${docker}`));
  writeFileSync(`${folder}/${windows}`, "changed archive bytes");
  const corruptWindows = run();
  assert.equal(corruptWindows.status, 1);
  assert.ok(corruptWindows.stderr.includes(`SHA-256 receipt mismatch for ${windows}`));
});

test("release source gate rejects non-tags, unmerged commits and invalid API responses", {
  skip: !releaseTestBash,
}, (t) => {
  const verify = job(readWorkflow("release-tag.yml"), "verify_source");
  const body = verify.split("        run: |\n")[1]?.replace(/^ {10}/gm, "");
  assert.ok(body);
  const target = new URL("../../target/", import.meta.url);
  mkdirSync(target, { recursive: true });
  const folder = mkdtempSync(fileURLToPath(new URL("ci-release-policy-", target)));
  t.after(() => rmSync(folder, { recursive: true }));
  const sha = "a".repeat(40);
  const main = "b".repeat(40);
  const mock = `gh() {
    case "$*" in
      "api repos/test/gateway/git/ref/heads/main --jq .object.sha") printf '%s\\n' "$MOCK_MAIN" ;;
      "api repos/test/gateway/compare/$GITHUB_SHA...$MOCK_MAIN --jq .merge_base_commit.sha")
        [[ "$MOCK_MERGE_BASE" != error ]] || return 1
        printf '%s\\n' "$MOCK_MERGE_BASE"
        ;;
      *) return 99 ;;
    esac
  }\n`;
  for (const [label, ref, eventSha, head, mergeBase, expected, rehearsal = "false", event = "workflow_dispatch"] of [
    ["tag at main head", "refs/tags/V1.2.3", sha, sha, sha, 0],
    ["tag on older main commit", "refs/tags/V1.2.3", sha, main, sha, 0],
    ["branch dispatch", "refs/heads/main", sha, main, sha, 1],
    ["invalid tag", "refs/tags/V1.2.3-rc", sha, main, sha, 1],
    ["invalid event SHA", "refs/tags/V1.2.3", "HEAD", main, sha, 1],
    ["tag outside main", "refs/tags/V1.2.3", sha, main, main, 1],
    ["invalid main head", "refs/tags/V1.2.3", sha, "", sha, 1],
    ["compare request failure", "refs/tags/V1.2.3", sha, main, "error", 1],
    ["missing merge base", "refs/tags/V1.2.3", sha, main, "", 1],
    ["trusted branch rehearsal", "refs/heads/ci/compile-optimization-validation", sha, main, main, 0, "true"],
    ["main rehearsal", "refs/heads/main", sha, sha, sha, 0, "true"],
    ["divergent branch rehearsal", "refs/heads/ci/compile-optimization-validation", sha, main, sha, 1, "true"],
    ["untrusted branch rehearsal", "refs/heads/topic", sha, main, main, 1, "true"],
    ["rehearsal can never use a tag", "refs/tags/V1.2.3", sha, sha, sha, 1, "true"],
    ["pushed tag production path", "refs/tags/V1.2.3", sha, main, sha, 0, "false", "push"],
  ]) {
    const output = `${folder.replaceAll("\\", "/")}/${label.replaceAll(" ", "-")}.txt`;
    const result = spawnSync(releaseTestBash, ["--noprofile", "--norc", "-s"], {
      input: mock + body, encoding: "utf8", timeout: 5000,
      env: { ...process.env, GITHUB_REPOSITORY: "test/gateway", GITHUB_REF: ref,
        GITHUB_SHA: eventSha, MOCK_MAIN: head, MOCK_MERGE_BASE: mergeBase,
        GITHUB_EVENT_NAME: event, GITHUB_RUN_NUMBER: "42", GITHUB_REF_NAME: ref.split("/").at(-1),
        REHEARSAL: rehearsal, GITHUB_OUTPUT: output },
    });
    assert.ifError(result.error);
    assert.equal(result.status, expected, `${label}: ${result.stderr}`);
    if (expected === 0) assert.match(readFileSync(output, "utf8"), rehearsal === "true" ? /^mode=rehearsal/m : /^mode=tag/m);
  }
});

function assertDockerPolicy(workflow) {
  assert.ok(workflow.includes("PUBLISH_IMAGE: ${{ !inputs.promotion_rehearsal && (github.event_name == 'push' || github.event_name == 'workflow_dispatch') && (github.ref == 'refs/heads/main' || startsWith(github.ref, 'refs/tags/V')) }}"));
  assert.equal((workflow.match(/if: env.PUBLISH_IMAGE == 'true'/g) ?? []).length, 2);
  assert.equal((workflow.match(/push: true/g) ?? []).length, 1);
  assert.ok(job(workflow, "security").includes("enforce_findings: ${{ github.event_name != 'pull_request' }}"));
  assert.ok(workflow.includes("NPM_AUDIT_MODE: ${{ github.event_name == 'pull_request' && 'advisory' || 'strict' }}"));
  assert.ok(workflow.includes("GATEWAY_AUDIT_MODE=${{ env.NPM_AUDIT_MODE }}"));
  assert.equal(job(workflow, "docker").match(/^    if: (.+)$/m)?.[1], dockerBuildGuard);
  for (const root of ["scripts", "apps/desktop"]) {
    assert.ok(workflow.includes(`run: node scripts/npm-audit.mjs "$NPM_AUDIT_MODE" ${root} `));
  }
  const publishing = workflow.split("      - name: Build and optionally publish Gateway image")[1];
  assert.match(publishing, /^\n        if: env\.PUBLISH_IMAGE == 'true'\n/);
  assert.match(publishing, /GATEWAY_AUDIT_MODE=strict/);
  assert.doesNotMatch(publishing, /GATEWAY_AUDIT_MODE=\$|advisory/);
  assert.match(workflow, /- name: Log in to GitHub Container Registry\n        if: env\.PUBLISH_IMAGE == 'true'\n/);
  assert.match(workflow, /Require an isolated promotion rehearsal[\s\S]+?\[\[ "\$GITHUB_REF" == refs\/heads\/ci\/compile-optimization-validation \]\][\s\S]+?\[\[ "\$PUBLISH_IMAGE" == false && "\$NPM_AUDIT_MODE" == strict \]\]/);
  assert.match(workflow, /tags: \$\{\{ inputs\.promotion_rehearsal && '127\.0\.0\.1:5000\/gateway-rehearsal:candidate' \|\| format\(/);
  assert.match(workflow, /BUILD_DIGEST: \$\{\{ steps\.verification_image\.outputs\.digest \}\}/);
}

test("Docker main publication remains explicit and never enabled for pull requests", () => {
  const workflow = readWorkflow("docker.yml");
  assertDockerPolicy(workflow);
  const expression = workflow.match(/^  PUBLISH_IMAGE: \$\{\{ (.+) \}\}$/m)[1];
  const evaluate = new Function("inputs", "github", "startsWith", `return (${expression.replace(/==/g, "===")});`);
  const main = "refs/heads/main", tag = "refs/tags/V1.2.3", candidate = "refs/heads/ci/compile-optimization-validation";
  for (const [event_name, ref, promotion_rehearsal, publishes] of [
    ["push", main, undefined, true],
    ["push", tag, undefined, true],
    ["push", candidate, undefined, false],
    ["pull_request", main, undefined, false],
    ["workflow_dispatch", main, false, true],
    ["workflow_dispatch", tag, false, true],
    ["workflow_dispatch", candidate, false, false],
    ["workflow_dispatch", candidate, true, false],
    ["workflow_dispatch", main, true, false],
    ["workflow_dispatch", tag, true, false],
  ]) {
    assert.equal(evaluate({ promotion_rehearsal }, { event_name, ref }, (value, prefix) => value.startsWith(prefix)),
      publishes, `${event_name} ${ref} rehearsal=${promotion_rehearsal}`);
  }
});

test("Docker contract rejects missing audits, release bypasses and advisory publishing", () => {
  const workflow = readWorkflow("docker.yml");
  for (const changed of [
    workflow.replace('run: node scripts/npm-audit.mjs "$NPM_AUDIT_MODE" scripts ', "run: echo "),
    workflow.replace('run: node scripts/npm-audit.mjs "$NPM_AUDIT_MODE" apps/desktop ', "run: echo "),
    workflow.replace("GATEWAY_AUDIT_MODE=strict", "GATEWAY_AUDIT_MODE=advisory"),
    workflow.replace("needs.security.result == 'success' && ", ""),
    workflow.replace(" || needs.security.outputs.release_ready == 'true'", " || true"),
    workflow.replace("enforce_findings: ${{ github.event_name != 'pull_request' }}", "enforce_findings: false"),
    workflow.replace("if: env.PUBLISH_IMAGE == 'true'", "if: always()"),
    workflow.replace("!inputs.promotion_rehearsal && (github.event_name", "(github.event_name"),
    workflow.replace("127.0.0.1:5000/gateway-rehearsal:candidate", "ghcr.io/aiaimimi0920/gateway:latest"),
    workflow.replace("inputs.promotion_rehearsal && '127.0.0.1:5000/gateway-rehearsal:candidate'", "steps.registry.outputs.candidate"),
    workflow.replace('[[ "$PUBLISH_IMAGE" == false && "$NPM_AUDIT_MODE" == strict ]]', "true"),
  ]) assert.throws(() => assertDockerPolicy(changed));
});

test("Docker findings permit PR verification only; publishing events require a clean result", () => {
  const actual = job(readWorkflow("docker.yml"), "docker").match(/^    if: (.+)$/m)[1];
  assert.equal(actual, dockerBuildGuard);
  const evaluate = new Function("needs", "github", `return (${actual.slice(3, -2).replace(/==/g, "===")});`);
  for (const result of ["success", "failure", "cancelled", "skipped", ""]) {
    for (const event_name of ["pull_request", "pull_request_target", "push", "workflow_dispatch", "schedule"]) {
      for (const release_ready of ["true", "false", "", null, undefined]) {
        assert.equal(evaluate({ security: { result, outputs: { release_ready } } }, { event_name }),
          result === "success" && (event_name === "pull_request" || release_ready === "true"));
      }
    }
  }
});

test("the reusable policy job runs both coverage and publication contracts", () => {
  assert.ok(job(security, "policy").includes(
    "node --test scripts/tests/security-ci-policy.test.mjs scripts/tests/security-release-gates.test.mjs",
  ));
});
