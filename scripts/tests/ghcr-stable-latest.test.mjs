import assert from "node:assert/strict";
import { test } from "node:test";
import { newestStable, plan, promote } from "../ghcr-stable-latest.mjs";

const sha = "a".repeat(40);
const digest = `sha256:${"5".repeat(64)}`;
const tag = "V0.10.0";
const chosen = { tag, sha };
const release = (tag_name, overrides = {}) => ({
  tag_name, draft: false, prerelease: false, published_at: "2026-03-01T10:00:00Z", ...overrides,
});

test("numeric versions, not upload order, drafts or prereleases, determine stable latest", () => {
  assert.equal(newestStable([
    release("V0.9.9"), release("V0.10.0"), release("V9.0.0-rc.1"),
    release("V9.0.0", { draft: true }), release("V8.0.0", { prerelease: true }),
    release("V7.0.0", { published_at: null }), release("V01.0.0"),
  ]), tag);
});

function github({ run = {}, dockerStep = "success", releaseStep = "success" } = {}) {
  return async (endpoint) => {
    if (endpoint.startsWith("releases?")) return [release("V0.9.9"), release(tag)];
    if (endpoint === `commits/${tag}`) return { sha };
    if (endpoint.includes("workflows/")) {
      const isDocker = endpoint.includes("docker.yml");
      assert.ok(endpoint.includes(`branch=${tag}&event=`));
      assert.ok(endpoint.includes(`head_sha=${sha}&status=success`));
      return [{ id: isDocker ? 2 : 1, head_branch: tag, head_sha: sha, event: "push",
        status: "completed", conclusion: "success", ...(isDocker ? run : {}) }];
    }
    const isDocker = endpoint.startsWith("actions/runs/2/jobs?");
    return [{ conclusion: "success", steps: [{
      name: isDocker ? "Build and optionally publish Gateway image" : "Publish GitHub release",
      conclusion: isDocker ? dockerStep : releaseStep,
    }] }];
  };
}

test("requires the newest release plus exact successful publication steps, never falls back to older", async () => {
  assert.deepEqual(await plan(github()), chosen);
  for (const opts of [{ dockerStep: "skipped" }, { releaseStep: "skipped" },
    { run: { head_branch: "main" } }, { run: { head_sha: "b".repeat(40) } },
    { run: { conclusion: "failure" } }]) {
    assert.equal(await plan(github(opts)), null);
  }
});

test("a stale plan cannot overwrite latest, and only the verified digest is promoted", async () => {
  const calls = [];
  let visible = chosen;
  const deps = {
    lookup: async () => visible,
    inspect: async (name) => { calls.push(name); return digest; },
    revision: async () => sha,
    retag: async (id) => { calls.push(id); },
  };
  assert.equal(await promote(chosen, deps), digest);
  assert.deepEqual(calls, [tag, digest, "latest"]);
  calls.length = 0;
  visible = { tag: "V9.0.0", sha };
  assert.equal(await promote(chosen, deps), null);
  assert.deepEqual(calls, []);
  visible = chosen;
  assert.equal(await promote(chosen, {
    ...deps, revision: async () => { visible = { tag: "V9.0.0", sha }; return sha; },
  }), null);
  assert.deepEqual(calls, [tag]);
});

test("refuses a mismatched OCI revision and detects mismatched latest readback", async () => {
  let writes = 0;
  const deps = {
    lookup: async () => chosen,
    inspect: async (name) => name === "latest" ? `sha256:${"6".repeat(64)}` : digest,
    revision: async () => "b".repeat(40),
    retag: async () => { writes++; },
  };
  await assert.rejects(promote(chosen, deps), /provenance/);
  assert.equal(writes, 0);
  await assert.rejects(promote(chosen, { ...deps, revision: async () => sha }), /did not match/);
  assert.equal(writes, 1);
});
