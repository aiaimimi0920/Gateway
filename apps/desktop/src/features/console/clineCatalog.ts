import type { ProviderCatalogTemplate } from "./providerCatalog";

export const CLINE_TEMPLATE = {
  id: "cline-api", providerId: "cline-api", labelZh: "Cline API", labelEn: "Cline API",
  descriptionZh: "使用 Cline API Key 直连官方 Chat Completions。免费模型会轮换，按账号选择模型。",
  descriptionEn: "Direct Cline Chat Completions with a Cline API key. Select models per account; free models rotate.",
  vendorKey: "cline", vendorName: "Cline", category: "aggregator", compatibility: "openai",
  preset: "openai", baseUrl: "https://api.cline.bot/api/v1", supportedModels: [],
} as const satisfies ProviderCatalogTemplate;

export function writeClineWire(provider: Record<string, unknown>) {
  if (provider.base_url !== CLINE_TEMPLATE.baseUrl) throw new Error("Cline API 仅支持官方 API 地址。");
  // Cline's default buffered response is a legacy envelope; streaming remains standard SSE.
  provider.headers = { "X-Response-Format": "openai" };
  provider.chat_completions_path = "/chat/completions";
}
