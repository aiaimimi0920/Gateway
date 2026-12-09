// Capture both CLI ingress shapes on loopback, not live inference or transport parity.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync } from "node:fs";
import http from "node:http";
import path from "node:path";
import { clientScratch } from "./workspace-scratch.mjs";
const [cline, codex] = process.argv.slice(2);
assert.ok(cline && codex && path.isAbsolute(cline) && path.isAbsolute(codex), "two absolute CLI paths required");
const work = mkdtempSync(path.join(clientScratch(), "cline-cli-wire-"));
const at = (name) => path.join(work, name);
for (const name of ["empty","config","data","codex","home"]) mkdirSync(at(name));
const env = { ...process.env };
for (const key of Object.keys(env)) if (/TOKEN|API_KEY|AUTH|SECRET|PROXY|CLINE|CODEX/i.test(key)) delete env[key];
Object.assign(env, { HOME:at("home"), USERPROFILE:at("home"), CODEX_HOME:at("codex"),
  HTTP_PROXY:"http://127.0.0.1:1", HTTPS_PROXY:"http://127.0.0.1:1", NO_PROXY:"127.0.0.1,localhost",
  DO_NOT_TRACK:"1", FIXTURE_KEY:"fixture" });
const captures = new Map();
const server = http.createServer((req, res) => {
  const chunks = []; let size = 0;
  req.on("data", b => { if ((size += b.length) > 4*1024*1024) req.destroy(); else chunks.push(b); });
  req.on("end", () => {
    const name = req.url === "/v1/responses" ? "codex" : req.url === "/v1/chat/completions" ? "cline"
      : req.url === "/api/v1/chat/completions" ? "cline-native" : null;
    if (name && req.method === "POST" && !captures.has(name)) {
      const body = JSON.parse(Buffer.concat(chunks));
      captures.set(name, body);
      if (name === "cline-native") {
        // Report header names, but never print credentials, identifiers or per-task metadata.
        const stable = Object.fromEntries(Object.entries(req.headers).filter(([k]) =>
          ["user-agent","http-referer","x-client-type","x-client-version","x-core-version","x-platform","x-platform-version","x-title","accept"].includes(k)));
        const task = req.headers["x-task-id"];
        const taskShape = task == null ? "missing" : /^\d{13}_[0-9a-z]{5}$/.test(task) ? "millis_base36x5" : "other";
        console.log(JSON.stringify({nativeHeaderNames:Object.keys(req.headers), stable, taskShape}));
      }
      writeFileSync(at(`${name}.json`), JSON.stringify(body));
    }
    res.writeHead(400, {"content-type":"application/json"});
    res.end('{"error":{"message":"local capture only","type":"invalid_request_error"}}');
  });
});
await new Promise(r => server.listen(0,"127.0.0.1",r));
const base = `http://127.0.0.1:${server.address().port}/v1`;
async function run(exe, args) {
  const child = spawn(exe, args, { env, cwd:at("empty"), windowsHide:true, stdio:["ignore","pipe","pipe"] });
  let diagnostic = "";
  for (const stream of [child.stdout, child.stderr]) stream.on("data", b => { diagnostic = (diagnostic + b).slice(-2048); });
  const timer = setTimeout(() => child.kill(), 30000);
  try { await new Promise((r,j) => { child.once("close",r); child.once("error",j); }); }
  finally { clearTimeout(timer); }
  return diagnostic;
}
const prompt = "Reply with ALPHA only. Do not use tools.";
const flags = ["--config",at("config"),"--data-dir",at("data")];
try {
  const nativeBase = `${base.slice(0,-3)}/api/v1`;
  const nativeData = at("native-data");
  mkdirSync(path.join(nativeData,"settings"),{recursive:true});
  writeFileSync(path.join(nativeData,"settings","providers.json"),JSON.stringify({
    version:1,lastUsedProvider:"cline",modes:{},providers:{cline:{settings:{provider:"cline",apiKey:"fixture",
      model:"openai/gpt-5",baseUrl:nativeBase},tokenSource:"manual",updatedAt:new Date().toISOString()}}
  }));
  env.CLINE_API_BASE_URL = base.slice(0,-3);
  const direct = await run(cline, ["--config",at("config"),"--data-dir",nativeData,"-P","cline","-m","openai/gpt-5",
    "--auto-approve","false","--retries","1","-t","12","-c",at("empty"),"--json",prompt]);
  delete env.CLINE_API_BASE_URL;
  // Cline CLI rejects --baseurl for its builtin "cline" login; use its supported
  // compatible-provider ingress for the Gateway leg. The native baseline is a separate check.
  const provider = "openai-compatible";
  const auth = await run(cline, ["auth",provider,"-k","fixture","-m","openai/gpt-5","-b",base,...flags]);
  assert.ok(!auth.includes("error:"), auth);
  const native = await run(cline, [...flags,"-P",provider,"-m","openai/gpt-5","--auto-approve","false",
    "--retries","1","-t","12","-c",at("empty"),"--json",prompt]);
  const config = {model_provider:"fixture",model:"openai/gpt-5",approval_policy:"never",
    check_for_update_on_startup:false,web_search:"disabled","model_providers.fixture.name":"Fixture",
    "model_providers.fixture.base_url":base,"model_providers.fixture.wire_api":"responses",
    "model_providers.fixture.env_key":"FIXTURE_KEY","model_providers.fixture.requires_openai_auth":false,
    "model_providers.fixture.supports_websockets":false,"model_providers.fixture.request_max_retries":0};
  const other = await run(codex, ["exec","--ignore-user-config","--ignore-rules","--ephemeral","--skip-git-repo-check",
    "--sandbox","read-only","--json",...Object.entries(config).flatMap(([k,v])=>["-c",`${k}=${JSON.stringify(v)}`]),prompt]);
  for (const [name, diag] of [["cline-native",direct],["cline",auth + native],["codex",other]]) {
    const body = captures.get(name);
    if (!body) { console.error(`${name}: no local request\n${diag}`); process.exitCode = 1; continue; }
    console.log(`${name}: ${body.model}; tools=${body.tools?.length ?? 0}; user prompt present=${JSON.stringify(body).includes(prompt)}`);
  }
  console.log(`Synthetic captures: ${work}`);
} finally { server.closeAllConnections(); await new Promise(r=>server.close(r)); }
