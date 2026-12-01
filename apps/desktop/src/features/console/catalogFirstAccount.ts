import type { ConsoleRouteDocument } from "../../api/contracts";
import { addExplicitCredential, type CredentialSecretEdit } from "./credentialDocument";
import type { ProviderCatalogDraft, ProviderCatalogTemplate } from "./providerCatalog";
import { isOpenCodePreset, isValidOpenCodeApiKey } from "./opencodeCatalog";
import { UNISOUND_TEMPLATE } from "./unisoundCatalog";

// Typed OAuth/session and vendor material bindings remain owned by their existing dialogs.
export function supportsCatalogApiKey(template: ProviderCatalogTemplate): boolean {
  if (template.preset === "mimo-api" || template.preset === "mimo-token-plan" || isOpenCodePreset(template.preset)) return true;
  return template.id === UNISOUND_TEMPLATE.id || Boolean(template.custom) || ["openai", "anthropic", "gemini-api", "groq-openai", "openrouter-openai", "together-openai", "zenmux-api", "amd-radeon-api", "nvidia-openai", "poe-openai", "cohere-chat", "vercel-ai-gateway"].includes(template.preset ?? "");
}
export function addCatalogFirstAccount(document: ConsoleRouteDocument, template: ProviderCatalogTemplate, draft: ProviderCatalogDraft): ConsoleRouteDocument {
  if (!draft.credentialId) return document;
  if (!supportsCatalogApiKey(template)) throw new Error("此服务商需要通过专用账号流程完成认证。");
  if (template.custom && draft.workflow?.specialAdapter && draft.workflow.specialAdapter !== "none") throw new Error("启用专用适配器时，请先添加服务商，再通过专用账号流程完成认证。");
  if (!draft.apiKey?.trim()) throw new Error("请填写首个账号的 API Key。");
  if ((template.preset === "mimo-api" && !/^sk-[!-~]+$/.test(draft.apiKey.trim())) ||
      (template.preset === "mimo-token-plan" && !/^t{1,2}p-[!-~]+$/.test(draft.apiKey.trim()))) {
    throw new Error("MiMo 按量账号使用 sk- Key；Token Plan 使用 tp- 或 ttp- Key。");
  }
  const uPlan = template.id === UNISOUND_TEMPLATE.id;
  if (uPlan && !draft.apiKey.trim().startsWith("tp-")) throw new Error("请输入 U Plan 套餐专属 Key，而非按量付费 Key。");
  if (template.preset === "amd-radeon-api" && !draft.apiKey.trim().startsWith("rc-")) {
    throw new Error("请输入 rc- 开头的 AMD Radeon Token Factory API Key。");
  }
  if (isOpenCodePreset(template.preset) && !isValidOpenCodeApiKey(draft.apiKey)) {
    throw new Error("请输入 oc_sk_ 或 sk- 开头的 OpenCode 官方 API Key（不支持 public 匿名令牌）。");
  }
  return addExplicitCredential(document, { providerId: draft.providerId, credential: {
    id: draft.credentialId.trim(), account_name: draft.accountName?.trim() || undefined,
    enabled: true, supported_models: draft.supportedModels.length ? draft.supportedModels : undefined,
    ...(uPlan ? { discovery_job: { id: crypto.randomUUID(), status: "pending" } } : {}),
  } });
}
export function catalogFirstAccountSecret(draft: ProviderCatalogDraft): CredentialSecretEdit | null {
  return draft.credentialId && draft.apiKey?.trim() ? {
    providerId: draft.providerId, credentialId: draft.credentialId.trim(), field: "api_key", operation: "replace", value: draft.apiKey.trim(),
  } : null;
}
