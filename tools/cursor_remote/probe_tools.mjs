// Explicit one-Run native MCP experiment with a fixed in-memory echo, not a coding runtime.
import fs from "node:fs";
import path from "node:path";
import { randomUUID } from "node:crypto";
import { pathToFileURL } from "node:url";
import { savedArguments } from "./inspect_saved.mjs";
import { openSavedCredential } from "./saved_credential.mjs";
import { prepare } from "./runtime_worker.mjs";
import { ToolDecoderState } from "./tool_protocol.mjs";
import { toolRequest } from "./tool_wire.mjs";
import { endpoints, ProbeError, request } from "./transport.mjs";

export async function probeTools(argv) {
  const args = savedArguments(argv), nonce = randomUUID(), resultNonce = randomUUID();
  const tools = [{ name: "gateway_echo", description: "Return the supplied nonce. Use this tool exactly once.",
    parameters: { type: "object", properties: { nonce: { type: "string" } }, required: ["nonce"], additionalProperties: false } }];
  const decoder = new ToolDecoderState(tools), controller = new AbortController();
  const receipt = { at: new Date().toISOString(), revision: args.revision, provider: args.providerId,
    credential: args.credentialId, mode: "ASK", runs: 0, calls: 0, results: 0, completed: false,
    localCursorRuntime: false, hostToolExecution: false, fallback: false, freeAttribution: "not_proven_by_protocol" };
  const saved = openSavedCredential({ ...args, expectedEnabled: true });
  const timer = setTimeout(() => controller.abort(), 120000);
  try {
    await saved.use(async (token, emailHash) => {
      const prompt = `Call gateway_echo once with nonce "${nonce}", then reply exactly with its returned text. Do not use other tools.`;
      const { model, options, checked } = await prepare({ token, emailHash, proxyPort: args.proxyPort, prompt },
        { signal: controller.signal, call: (url, opts) => { saved.checkCurrent(); return request(url, opts); } });
      const response = await checked(endpoints.run, { ...options, timeoutMs: 60000, duplex: true,
        headers: { authorization: `Bearer ${token}`, "content-type": "application/connect+proto",
          accept: "application/connect+proto", "connect-protocol-version": "1", "connect-accept-encoding": "identity" },
        beforeSend: async () => saved.checkCurrent(), onSent: () => { receipt.runs++; },
        body: toolRequest(model, prompt, decoder.defs),
        onChunk: (chunk) => {
          decoder.push(chunk);
          const replies = decoder.takeReplies();
          for (const call of decoder.takeCalls()) {
            saved.checkCurrent();
            receipt.calls++;
            const args = JSON.parse(call.arguments);
            if (call.name !== "gateway_echo" || args.nonce !== nonce || Object.keys(args).length !== 1 || receipt.calls !== 1) {
              throw new ProbeError("probe_tool_mismatch");
            }
            receipt.preludeBytes = Buffer.byteLength(call.text);
            replies.push(decoder.complete(call.callId, `CURSOR NATIVE TOOL OK ${resultNonce}`));
            receipt.results++;
          }
          return replies;
        } });
      if (response.status !== 200) throw new ProbeError("inference_http_error", response.status);
      const result = decoder.finish();
      receipt.completed = true;
      receipt.replyMatched = result.text.trim() === `CURSOR NATIVE TOOL OK ${resultNonce}`;
    });
  } catch (error) {
    receipt.code = error instanceof ProbeError ? error.code : "probe_failed";
  } finally {
    Object.assign(receipt, { protocol: decoder.receipt() });
    decoder.close(); controller.abort(); clearTimeout(timer); saved.release();
    const root = path.resolve("target/provider-evidence"); fs.mkdirSync(root, { recursive: true });
    const file = path.join(root, `cursor-native-tools-${randomUUID()}.json`);
    fs.writeFileSync(file, JSON.stringify(receipt, null, 2) + "\n", { encoding: "utf8", flag: "wx" });
    console.log(JSON.stringify({ file, ...receipt }));
  }
  return receipt;
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  probeTools(process.argv.slice(2)).then((r) => { if (!r.completed || !r.replyMatched || r.results !== 1) process.exitCode = 1; })
    .catch((e) => { console.error(e instanceof ProbeError ? e.code : "probe_failed"); process.exitCode = 1; });
}
