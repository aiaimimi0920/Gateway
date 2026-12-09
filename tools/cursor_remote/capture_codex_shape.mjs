// Local-only capture of the installed client's tool declarations; never contacts a model.
import fs from "node:fs";
import path from "node:path";
import http from "node:http";
import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { clientScratch } from "../workspace-scratch.mjs";

const codex = process.argv[2];
if (!codex || !path.isAbsolute(codex)) throw new Error("absolute_codex_required");
const workspace = path.join(clientScratch(), `cursor-shape-${randomUUID()}`);
fs.mkdirSync(path.join(workspace, "home"), { recursive: true });
let captured = false;
const server = http.createServer((req, res) => {
  const chunks = []; let size = 0;
  req.on("data", (b) => { if ((size += b.length) > 1024 * 1024) req.destroy(); else chunks.push(b); });
  req.on("end", () => {
    if (req.url === "/v1/responses") {
      const body = JSON.parse(Buffer.concat(chunks));
      fs.writeFileSync(path.join(workspace, "request.json"), JSON.stringify(body, null, 2), "utf8");
      captured = true;
      console.log(JSON.stringify({ workspace, fields: Object.keys(body),
        tools: body.tools?.map((t) => ({ type: t.type, name: t.name, strict: t.strict, keys: Object.keys(t) })),
        inputTypes: body.input?.map((i) => ({ type: i.type, role: i.role })) }));
    }
    res.writeHead(400, { "content-type": "application/json" });
    res.end(JSON.stringify({ error: { message: "local_shape_capture_only", type: "invalid_request_error" } }));
  });
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const config = {
  model_provider: "fixture", model: "cursor-personal", approval_policy: "never", project_doc_max_bytes: 0,
  check_for_update_on_startup: false, web_search: "disabled", model_reasoning_effort: "none",
  model_reasoning_summary: "none", "features.apps": false, "features.plugins": false,
  "features.collab": false, "features.default_mode_request_user_input": false,
  "features.collaboration_modes": false, "features.remote_models": false,
  "features.api_key_model_discovery": false, "features.view_image": false,
  "features.responses_websockets": false, "features.responses_websockets_v2": false,
  "model_providers.fixture.name": "Local shape fixture",
  "model_providers.fixture.base_url": `http://127.0.0.1:${server.address().port}/v1`,
  "model_providers.fixture.wire_api": "responses", "model_providers.fixture.env_key": "SHAPE_KEY",
  "model_providers.fixture.requires_openai_auth": false, "model_providers.fixture.request_max_retries": 0,
  "model_providers.fixture.stream_max_retries": 0, "model_providers.fixture.supports_websockets": false,
};
const args = ["exec", "--ignore-user-config", "--ignore-rules", "--ephemeral", "--skip-git-repo-check",
  "--sandbox", "workspace-write", "--json", "--cd", workspace];
for (const [k, v] of Object.entries(config)) args.push("-c", `${k}=${JSON.stringify(v)}`);
args.push("Read calc.mjs, fix its add function using apply_patch and run node --test calc.test.mjs.");
const env = { ...process.env, CODEX_HOME: path.join(workspace, "home"), TEMP: workspace, TMP: workspace, SHAPE_KEY: "fixture" };
for (const k of Object.keys(env)) if (/TOKEN|API_KEY|AUTH|SECRET|PROXY/i.test(k)) delete env[k];
const child = spawn(codex, args, { env, cwd: workspace, windowsHide: true, stdio: ["ignore", "ignore", "pipe"] });
let diagnostic = "";
child.stderr.on("data", (b) => { if (diagnostic.length < 8192) diagnostic += b; });
const timer = setTimeout(() => child.kill(), 30000);
await new Promise((r) => child.once("close", r));
clearTimeout(timer); server.closeAllConnections(); await new Promise((r) => server.close(r));
if (!captured) { console.error(diagnostic); process.exitCode = 1; }
