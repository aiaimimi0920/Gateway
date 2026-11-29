import { defineDeclarativeProvider } from "./declarativeProviderSpec";

// Separate provider IDs keep account edits and secret patches scoped to the product.
export const mimoProducts = [
  ["mimo-api", "MiMo · 按量 API Key", "MiMo · Pay as you go", "https://api.xiaomimimo.com/v1"],
  ["mimo-token-plan", "MiMo · Token Plan 订阅", "MiMo · Token Plan", "https://token-plan-cn.xiaomimimo.com/v1"],
].map(([id, labelZh, labelEn, defaultBaseUrl]) => {
  const bundle = defineDeclarativeProvider({
    id, preset: id, vendorKey: "xiaomi", vendorName: "Xiaomi MiMo", defaultBaseUrl,
    allowedOrigins: [defaultBaseUrl, new URL("/anthropic",defaultBaseUrl).href],
    descriptionZh: `${labelZh}；仅使用本产品的 Key 和模型。`,
    descriptionEn: `${labelEn}. Use a key and model from this product only.`,
  });
  return { ...bundle, template: { ...bundle.template, labelZh, labelEn } };
});
