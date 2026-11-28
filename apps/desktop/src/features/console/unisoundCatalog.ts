import type { ProviderCatalogTemplate } from "./providerCatalog";

// No vendor preset: the generic adapter supports credential-bound native protocol discovery.
export const UNISOUND_TEMPLATE = {
  id: "unisound-u-plan-api", providerId: "unisound-u-plan-api",
  labelZh: "云知声 U Plan", labelEn: "Unisound U Plan",
  descriptionZh: "使用 U Plan 套餐专属 Key，按账号识别原生 Responses 协议。与按量付费分开。",
  descriptionEn: "Use a U Plan key with account-scoped native Responses discovery, separate from pay-as-you-go.",
  category: "mainstream", compatibility: "openai", preset: null, adapter: "openai_compatible",
  protocolProfile: "openai_responses", vendorKey: "unisound", vendorName: "Unisound",
  baseUrl: "https://maas-api.unisound.com/v1", supportedModels: ["u2-flash"],
} as const satisfies ProviderCatalogTemplate;
