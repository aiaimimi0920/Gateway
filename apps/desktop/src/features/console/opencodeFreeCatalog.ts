import type { ProviderCatalogTemplate } from "./providerCatalog";

export const OPENCODE_FREE_ID = "opencode-free";
// Keep the runtime preset stable for existing manually configured anonymous routes.
export const OPENCODE_FREE_PRESET = "opencode-free-api";
export const OPENCODE_FREE_BASE = "https://opencode.ai/inference/openai/v1";
export const OPENCODE_FREE_MODEL = "big-pickle";

export const OPENCODE_FREE_TEMPLATE: ProviderCatalogTemplate = {
  id: OPENCODE_FREE_ID, providerId: OPENCODE_FREE_ID,
  labelZh: OPENCODE_FREE_ID, labelEn: OPENCODE_FREE_ID,
  descriptionZh: "OpenCode 匿名免费对话；无需账号或 API Key，仅支持流式请求，与按量及订阅账号池隔离。",
  descriptionEn: "Anonymous OpenCode free chat; no account or API key, streaming requests only, isolated from paid and subscription pools.",
  category: "aggregator", compatibility: "openai", preset: OPENCODE_FREE_PRESET,
  vendorKey: "opencode", vendorName: "OpenCode Free",
  baseUrl: OPENCODE_FREE_BASE, supportedModels: [OPENCODE_FREE_MODEL],
};
