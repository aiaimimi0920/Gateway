import assert from "node:assert/strict";
import { test } from "node:test";
import { copyFile, link, mkdir, symlink, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { runtimeExecutable } from "../aistudio-http/runtime-path.mjs";
import { createScratch } from "./test-scratch.mjs";

test("bundled AI Studio proof resolves independently of the current directory", async (t) => {
  const root = createScratch(t, "aistudio-runtime-test-");
  await writeFile(path.join(root, "aistudio-proof.exe"), "fixture");
  assert.equal(runtimeExecutable("aistudio-proof.exe", undefined, "missing", { root }), path.join(root, "aistudio-proof.exe"));
  assert.throws(() => runtimeExecutable("aistudio-proof.exe", "relative.exe", "missing", { root }), /missing/);
  assert.throws(() => runtimeExecutable("aistudio-proof.exe", path.join(root, "absent.exe"), "missing", { root }), /missing/);
});

test("desktop native selection ignores external overrides and rejects linked payloads", async (t) => {
  const root = createScratch(t, "aistudio-managed-");
  const name = "aistudio-proof.exe";
  const external = path.join(root, "external");
  await mkdir(external);
  await writeFile(path.join(external, name), "external");
  for (const mode of ["missing", "bundled", "junction", "hardlink"]) {
    const dir = path.join(root, mode);
    const runtime = path.join(dir, "runtime");
    const target = path.join(runtime, name);
    await mkdir(dir);
    for (const module of ["runtime-path.mjs", "native.mjs"]) {
      await copyFile(new URL(`../aistudio-http/${module}`, import.meta.url), path.join(dir, module));
    }
    if (mode === "junction") await symlink(external, runtime, process.platform === "win32" ? "junction" : "dir");
    else await mkdir(runtime);
    if (mode === "bundled") await writeFile(target, "inside");
    if (mode === "hardlink") await link(path.join(external, name), target);
    const run = managed => spawnSync(process.execPath, ["--input-type=module", "-e", `
      import { helperPath } from "./native.mjs";
      try { console.log(helperPath()); } catch (error) { console.log(error.message); }
    `], { cwd: dir, encoding: "utf8", timeout: 10000, env: {
      AISTUDIO_WAA_HELPER_PATH: path.join(external, name), GATEWAY_DESKTOP_MANAGED: managed,
    } });
    const desktop = run("1");
    assert.equal(desktop.status, 0, desktop.stderr);
    assert.equal(desktop.stdout.trim(), mode === "bundled" ? target : "aistudio_http_waa_helper_missing");
    if (mode === "missing") assert.equal(run("0").stdout.trim(), path.join(external, name));
  }
});

test("ffmpeg discovery uses absolute trusted PATH entries, never cwd or directories", async (t) => {
  const root = createScratch(t, "aistudio-encoder-test-");
  const host = path.join(root, "host"); await mkdir(host);
  await writeFile(path.join(host, "ffmpeg.exe"), "fixture");
  const options = { root, searchPath: `relative${path.delimiter}${host}` };
  assert.equal(runtimeExecutable("ffmpeg.exe", undefined, "missing", options), path.join(host, "ffmpeg.exe"));
  assert.throws(() => runtimeExecutable("ffmpeg.exe", "", "missing", options), /missing/);
  assert.throws(() => runtimeExecutable("ffmpeg.exe", host, "missing", options), /missing/);
});

test("the Studio pipe uses only deployment authorization and removes it before execution", async (t) => {
  const root = createScratch(t, "aistudio-deployment-");
  const modules = path.join(root, "aistudio-http");
  await mkdir(modules);
  const entry = path.join(root, "worker.mjs");
  await copyFile(new URL("../aistudio-http-worker.mjs", import.meta.url), entry);
  await writeFile(path.join(modules, "parts.mjs"), "export const PIPE_INPUT_LIMIT = 1024;");
  // Substitute only the transport module. No network, native component or real account.
  await writeFile(path.join(modules, "execution.mjs"), `
    export function runHttpRequest(input, dependencies) {
      return {
        scoped: dependencies.waaKey === "deployment-fixture",
        absent: dependencies.waaKey === undefined,
        inherited: "GATEWAY_AISTUDIO_WAA_API_KEY" in process.env
      };
    }
  `);
  for (const enabled of [false, true]) {
    const env = enabled ? { GATEWAY_AISTUDIO_WAA_API_KEY: "deployment-fixture" } : {};
    const result = spawnSync(process.execPath, [entry], {
      env, encoding: "utf8", input: JSON.stringify({ waaKey: "from-request" }), timeout: 10000,
    });
    assert.equal(result.status, 0);
    assert.deepEqual(JSON.parse(result.stdout), {
      ok: true, response: { scoped: enabled, absent: !enabled, inherited: false },
    });
    assert.doesNotMatch(result.stdout + result.stderr, /deployment-fixture|from-request/);
  }
});
