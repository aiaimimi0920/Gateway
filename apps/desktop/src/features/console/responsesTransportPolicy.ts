import { isRecord } from "./routeDocument";

export const RESPONSE_FEATURES = ["responses_zstd", "responses_ws_delta"] as const;
export type TransportFeature = typeof RESPONSE_FEATURES[number];
export type TransportTarget = "openai" | "codex";
export type TransportSetting = TransportTarget | "inherit" | "off";
export type TransportEdit = { feature: TransportFeature; value: TransportSetting };
export type TransportPolicy = Record<TransportFeature, TransportSetting> & { target?: TransportTarget };

function setting(value: unknown): TransportSetting | undefined {
  if (value == null) return "inherit";
  if (value === "openai" || value === "codex" || value === "off") return value;
  return undefined;
}

function compatible(value: unknown, options: string[]) {
  return value == null || (typeof value === "string" && options.includes(value));
}

// Only suggest the two native, standard API routes. The server independently
// checks the final credential-specific URL, headers, route and process policy.
function candidate(provider: Record<string, unknown>, flow: Record<string, unknown> | undefined): TransportTarget | undefined {
  const preset = provider.preset;
  if (!compatible(preset, ["chatgpt-codex-oauth-official-api", "codex", "openai"])
    || !compatible(provider.adapter, ["openai_compatible"])
    || !compatible(flow?.special_adapter, ["none", "auto"])
    || !compatible(flow?.call_adapter, ["openai", "auto"])
    || !compatible(flow ? flow.fingerprint_adapter : provider.requestClientProfile ?? provider.request_client_profile,
      ["auto", "codex_cli"])
    || provider.codex_basispoints_enabled || provider.codexBasispointsEnabled) return;
  const expected = preset === "openai" ? "openai" : preset ? "codex" : undefined;
  const base = provider.base_url ?? provider.baseUrl;
  if (base == null) return expected;
  if (typeof base !== "string") return;
  // Avoid endpoint normalization surprises, userinfo, prefixes and aliases.
  const url = base.endsWith("/") ? base.slice(0, -1) : base;
  if (url === "https://api.openai.com/v1" && expected !== "codex") return "openai";
  if (url === "https://chatgpt.com/backend-api/codex" && expected !== "openai") return "codex";
}

function details(provider: Record<string, unknown>) {
  for (const [a, b] of [["call_flow", "callFlow"], ["request_client_profile", "requestClientProfile"],
    ["base_url", "baseUrl"]]) {
    if (Object.hasOwn(provider, a) && Object.hasOwn(provider, b)) return;
  }
  const key = Object.hasOwn(provider, "callFlow") ? "callFlow" : "call_flow";
  const flow = provider[key] ?? undefined;
  if (flow !== undefined && !isRecord(flow)) return;
  const responses_zstd = setting(flow?.responses_zstd);
  const responses_ws_delta = setting(flow?.responses_ws_delta);
  if (!responses_zstd || !responses_ws_delta) return;
  const target = candidate(provider, flow);
  // An endpoint can change after opt-in. Let the operator disable or remove
  // old flags on that route, without offering a new incompatible opt-in.
  if (!target && responses_zstd === "inherit" && responses_ws_delta === "inherit") return;
  return { key, flow, policy: { target, responses_zstd, responses_ws_delta } };
}

export function readTransportPolicy(provider: Record<string, unknown>): TransportPolicy | undefined {
  return details(provider)?.policy;
}

export function writeTransportSetting(provider: Record<string, unknown>, edit: TransportEdit): boolean {
  const current = details(provider);
  if (!current || !RESPONSE_FEATURES.includes(edit.feature)) return false;
  if (edit.value !== "inherit" && edit.value !== "off" &&
      (!current.policy.target || edit.value !== current.policy.target)) return false;
  if (current.policy[edit.feature] === edit.value) return true;
  const update: Record<string, unknown> = { ...current.flow };
  if (!current.flow) {
    // Creating a flow must not replace the legacy provider fingerprint.
    const profile = provider.request_client_profile ?? provider.requestClientProfile;
    if (profile === "codex_cli") update.fingerprint_adapter = profile;
  }
  if (edit.value === "inherit") delete update[edit.feature];
  else update[edit.feature] = edit.value;
  if (Object.keys(update).length) provider[current.key] = update;
  else delete provider[current.key];
  return true;
}
