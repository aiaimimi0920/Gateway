// Feed synthetic history to the actual Cline language handler. No requests leave the process.
// Argument: absolute path to an isolated npm prefix containing @cline/llms@0.2.2.
import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { readFileSync } from "node:fs";

const root = resolve(process.argv[2], "node_modules/@cline/llms");
const pkg = JSON.parse(readFileSync(resolve(root, "package.json"), "utf8"));
assert.equal(pkg.version, "0.2.2");
const { createHandlerAsync } = await import(pathToFileURL(resolve(root, pkg.exports["."].import)));
const model = "openai/gpt-5";
let captured;
const handler = await createHandlerAsync({
  providerId: "cline", modelId: model, apiKey: "fixture", reasoningEffort: "high",
  maxOutputTokens: 512, baseUrl: "http://127.0.0.1:1/api/v1",
  fetch: async (url, init) => {
    assert.equal(String(url), "http://127.0.0.1:1/api/v1/chat/completions");
    assert.equal(captured, undefined, "unexpected retry");
    captured = JSON.parse(init.body);
    const event = { id: "fixture", created: 1, model, choices: [{index: 0, delta: {content: "ok"}, finish_reason: "stop"}] };
    return new Response(`data: ${JSON.stringify(event)}\n\ndata: [DONE]\n\n`, {headers: {"content-type":"text/event-stream"}});
  },
});
const messages = [
  {role:"user", content:"Read alpha"},
  {role:"assistant", content:[{type:"tool_use", id:"call_1", name:"read", input:{path:"alpha"}}]},
  {role:"user", content:[{type:"tool_result", name:"read", tool_use_id:"call_1", content:"ok"}]},
];
const tools = [{name:"read", description:"Read", inputSchema:{type:"object",properties:{path:{type:"string"}}}}];
for await (const _chunk of handler.createMessage("Be brief.", messages, tools)) { /* drain */ }
const fixture = new URL("../tests/fixtures/cline/chat-language.json", import.meta.url);
assert.deepEqual(captured, JSON.parse(readFileSync(fixture, "utf8")));
console.log("PASS: official Cline handler matches the checked-in Chat request");
