import { defineDeclarativeProvider } from "./declarativeProviderSpec";

export const together = defineDeclarativeProvider({
  id: "together-api",
  preset: "together-openai",
  vendorKey: "together",
  vendorName: "Together AI",
  category: "aggregator",
  defaultBaseUrl: "https://api.together.ai/v1",
  allowedOrigins: ["https://api.together.ai/v1", "https://api.together.xyz/v1"],
  modelsPath: "models",
  descriptionZh: "Together AI 官方 OpenAI-compatible 文本推理接口；从目录选择模型。",
  descriptionEn: "Together AI official OpenAI-compatible text inference API; select models from the directory.",
});

// Persisted directory snapshots may predate the canonical .ai endpoint.
export function isTogetherCatalogSource(source: string): boolean {
  return source === together.modelsCatalogUrl || source === "https://api.together.xyz/v1/models";
}

export function togetherCatalogCallableModels(catalog: { sourceUrl: string; models: string[]; supportedEndpoints?: Record<string, string[]> }): string[] {
  return catalog.models.filter((model) => !(catalog.sourceUrl === "https://api.together.xyz/v1/models"
    && catalog.supportedEndpoints?.[model]?.length === 1
    && catalog.supportedEndpoints[model][0] === "/embeddings"));
}
