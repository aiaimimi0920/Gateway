import { defineDeclarativeProvider, type DeclarativeProviderBundle } from "./declarativeProviderSpec";
import type { ProviderCatalogDraft, ProviderCatalogTemplate } from "./providerCatalog";

export type OpenCodeProductBundle = DeclarativeProviderBundle & {
  readonly catalogKind: "opencode" | "opencode-go";
  readonly protocolProfile: "opencode" | "opencode_go";
};

// Separate provider IDs keep account edits, secret patches, and Go subscription routing isolated.
export const opencodeConsole: OpenCodeProductBundle = (() => {
  const bundle = defineDeclarativeProvider({
    id: "opencode-api",
    preset: "opencode-api",
    vendorKey: "opencode",
    vendorName: "OpenCode",
    category: "aggregator",
    defaultBaseUrl: "https://opencode.ai/inference/openai/v1",
    descriptionZh:
      "OpenCode Console · 按量 API Key（oc_sk_ / sk-）；支持原生 Chat、Responses、Messages 与 Embeddings，自动携带 x-opencode-session 并过滤仅限官方客户端的免费聊天模型。",
    descriptionEn:
      "OpenCode Console · Pay-as-you-go API Key (oc_sk_ / sk-); supports native Chat, Responses, Messages, and Embeddings with x-opencode-session, filtering client-restricted free chat models.",
  });
  return {
    ...bundle,
    catalogKind: "opencode",
    protocolProfile: "opencode",
    modelsCatalogUrl: "https://opencode.ai/inference/v1/models",
    template: {
      ...bundle.template,
      labelZh: "OpenCode Console · 按量 API",
      labelEn: "OpenCode Console · Pay as you go",
      protocolProfile: "opencode",
    },
  };
})();

export const opencodeGo: OpenCodeProductBundle = (() => {
  const bundle = defineDeclarativeProvider({
    id: "opencode-go-api",
    preset: "opencode-go-api",
    vendorKey: "opencode",
    vendorName: "OpenCode Go",
    category: "aggregator",
    defaultBaseUrl: "https://opencode.ai/inference/go/openai/v1",
    descriptionZh:
      "OpenCode Go · 订阅套餐 API Key（oc_sk_ / sk-）；支持原生 Chat、Responses、Messages、Embeddings 与 /v1/usage 额度窗口查询，与按量池严格隔离。",
    descriptionEn:
      "OpenCode Go · Subscription API Key (oc_sk_ / sk-); supports native Chat, Responses, Messages, Embeddings, and /v1/usage meters, strictly isolated from pay-as-you-go.",
  });
  return {
    ...bundle,
    catalogKind: "opencode-go",
    protocolProfile: "opencode_go",
    modelsCatalogUrl: "https://opencode.ai/inference/go/v1/models",
    template: {
      ...bundle.template,
      labelZh: "OpenCode Go · 订阅 API",
      labelEn: "OpenCode Go · Subscription",
      protocolProfile: "opencode_go",
    },
  };
})();

export const opencodeProducts: readonly OpenCodeProductBundle[] = [opencodeConsole, opencodeGo];

export function isOpenCodePreset(preset: unknown): preset is "opencode-api" | "opencode-go-api" {
  return preset === "opencode-api" || preset === "opencode-go-api";
}

export function isValidOpenCodeApiKey(raw: string): boolean {
  const key = raw.trim();
  if (key.length < 6 || key.length > 16384 || !/^[!-~]+$/.test(key)) return false;
  if (/^(public|sk-your-zen-key)$/i.test(key) || key.endsWith("...")) return false;
  return /^(oc_sk_|sk-).+$/.test(key);
}

export function assertApprovedOpenCodeDraft(template: ProviderCatalogTemplate, draft: ProviderCatalogDraft): void {
  const match = opencodeProducts.find((product) => product.template.id === template.id);
  if (match && !match.isApprovedBaseUrl(draft.baseUrl)) {
    throw new Error("OpenCode Key 必须使用所选产品（Console 按量或 Go 订阅）的官方推理地址。");
  }
}
