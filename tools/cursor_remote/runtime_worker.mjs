// Gateway-owned execution core. No credential files, login, refresh, retry or tool execution.
import { randomUUID } from "node:crypto";
import { account, models, verifyIdentity } from "./qualification.mjs";
import { requireAccountModel } from "./catalog_wire.mjs";
import { inferenceReasons } from "./billing.mjs";
import { inspectServerConfig } from "./server_config.mjs";
import { inspectModelSelection } from "./model_selection.mjs";
import { TextDecoderState, textRequest } from "./protocol.mjs";
import { endpoints, ProbeError, request, settledRequests } from "./transport.mjs";
import { executeTools } from "./tool_worker.mjs";
import { validateImages } from "./user_message.mjs";

const reads = new Set(["me", "usage", "grants", "stripe", "teams", "hardLimit", "models",
  "defaultModel", "serverConfig", "cliModels", "cliDefaultModel", "parameterModels"].map((k) => endpoints[k]));

export async function prepare(input, { signal, call = request }) {
  // Validate private IPC before any account reads or authorization side effects.
  validateImages(input.images);
  if (typeof input.prompt !== "string" || !input.prompt.trim() ||
      Buffer.byteLength(input.prompt) > 64 * 1024 || !/^[a-f0-9]{64}$/.test(input.emailHash)) {
    throw new ProbeError("invalid_runtime_input");
  }
  const options = { proxyPort: input.proxyPort, signal };
  let attempted = false;
  const checked = async (url, opts) => {
    if (!reads.has(url) && url !== endpoints.run) throw new ProbeError("operation_not_allowed");
    signal.throwIfAborted();
    if (url === endpoints.run) {
      if (attempted) throw new ProbeError("run_already_attempted");
      attempted = true;
    }
    return call(url, { ...opts, headers: { ...opts.headers,
      "x-ghost-mode": "true", "x-request-id": randomUUID(),
      // Protocol compatibility only; the User-Agent still identifies Gateway.
      "x-cursor-client-type": "cli", "x-cursor-client-version": "cli-2026.11.22-e9042b2" } });
  };
  const token = input.token;
  await verifyIdentity(token, input.emailHash, options, checked);
  const [catalog, config] = await settledRequests([
    models(token, options, checked), inspectServerConfig(token, options, checked),
  ]);
  // The numeric editor-version REQUIRED field is not a CLI version contract.
  // Route disagreement and HTTP/2 disable remain hard blockers.
  if (config.bidiExplicitlyDisabled || !config.agentUrlConfigPresent ||
      [config.agentRoute, config.agentnRoute, config.localLoopRoute].some((r) => r !== "current_run_origin")) {
    throw new ProbeError("route_unconfirmed");
  }
  const selection = await inspectModelSelection(token, catalog, options, checked);
  if (!selection.cliSelectorSafe || !selection.sameDefaultSelector || selection.defaultNeedsMapping ||
      selection.defaultNameMatches !== 1 || selection.defaultParameterDefinitions !== 0 ||
      selection.defaultVariants !== 1 || selection.defaultVariantParameterValues !== 0 ||
      selection.defaultVariantMaxMode !== false || selection.defaultSupportsAgent === false ||
      selection.defaultRequiresDataRetention === true) throw new ProbeError("selection_unconfirmed");
  const model = requireAccountModel(catalog);
  if (inferenceReasons(await account(token, input.emailHash, options, checked)).length) {
    throw new ProbeError("free_conditions_not_met");
  }
  return { token, model, options, checked };
}
export async function execute(input, { signal, authorize, sent, tool, continued, call = request }) {
  const prepared = await prepare(input, { signal, call });
  if (input.tools?.length) return executeTools(input, prepared, { signal, authorize, sent, tool, continued });
  const { token, model, options, checked } = prepared;
  const decoder = new TextDecoderState({ allowSessionMessages: true });
  try {
    const response = await checked(endpoints.run, {
      ...options, timeoutMs: 60000, duplex: true,
      headers: { authorization: `Bearer ${token}`, "content-type": "application/connect+proto",
        accept: "application/connect+proto", "connect-protocol-version": "1",
        "connect-accept-encoding": "identity" },
      body: textRequest(model, input.prompt, 64 * 1024, input.images),
      // Authorization is rechecked after TLS/H2 preparation, immediately before headers.
      beforeSend: authorize, onSent: sent,
      onChunk: (chunk) => { decoder.push(chunk); return decoder.takeReplies(); },
    });
    if (response.status !== 200) throw new ProbeError("inference_http_error", response.status);
    return { ...decoder.finish(), requestedModel: model };
  } finally {
    decoder.close();
  }
}
