// ASB is a separate private channel: explicit credentials only, no OAuth refresh or fake catalog.
import type { ProviderCatalogTemplate } from "./providerCatalog";
import type { CredentialDialogValue } from "./credentialDialogTypes";

export const DOTS_BASE_URL = "https://codex-cloud-backend.chatgpt.com";
export const DOTS_TEMPLATE = {
  id: "dots", providerId: "dots", labelZh: "Dots", labelEn: "Dots",
  descriptionZh: "实验性 Codex Cloud ASB 渠道；显式 Access Token，Chat / Responses 与工具续轮；不绑定网页 Dot 链接，尚未通过真实账号验收。",
  descriptionEn: "Experimental Codex Cloud ASB channel; explicit access token, Chat / Responses and tool continuation; no web Dot binding or live-account acceptance yet.",
  category: "mainstream", compatibility: "native", preset: "dots",
  protocolProfile: "dots", vendorKey: "openai-dots", vendorName: "OpenAI / Dots",
  baseUrl: DOTS_BASE_URL, supportedModels: [],
} as const satisfies ProviderCatalogTemplate;

export function writeDotsProvider(provider: Record<string, unknown>, template: ProviderCatalogTemplate) {
  if (template.id !== "dots") return;
  if (provider.base_url !== DOTS_BASE_URL) throw new Error("Dots 仅支持固定的 Codex Cloud ASB 地址。");
  provider.protocol_profile = "dots";
  provider.auth_mode = "dots_access_token";
  provider.call_flow = { call_adapter: "auto", fingerprint_adapter: "session", special_adapter: "dots" };
  delete provider.request_client_profile;
}

export function normalizeDotsAccountId(value: string): string {
  const accountId = value.trim();
  if (accountId && (accountId.length > 256 || !/^[A-Za-z0-9_-]+$/.test(accountId))) {
    throw new Error("ChatGPT Account ID 格式无效。");
  }
  return accountId;
}

export function normalizeDotsAccessToken(value: string): string {
  const token = value.trim();
  if (!token || token.length > 32_768 || /[^\x21-\x7e]/.test(token) || token.startsWith("{") || token.startsWith("[")) {
    throw new Error("请填写有效的 Access Token，不接受完整 auth.json 或 Refresh Token。");
  }
  return token;
}

export function normalizeDotsCredential(value: CredentialDialogValue): CredentialDialogValue {
  if (value.baseUrl && value.baseUrl !== DOTS_BASE_URL) throw new Error("Dots 凭据不能更换 ASB 地址。");
  const accountId = normalizeDotsAccountId(value.chatgptAccountId ?? "");
  const token = value.apiKeyOperation === "replace" ? normalizeDotsAccessToken(value.apiKeyValue) : value.apiKeyValue;
  if (value.discovery || value.modelCatalog || value.webSessionMaterial || value.sessionMaterial
    || value.bedrockMaterial || value.codexBasispointsEnabled || value.qwenEndpoint || value.dimCatalog
    || value.lobsteraiCatalog || value.freebuffBusiness) {
    throw new Error("Dots 不接受其他渠道的认证或协议发现材料。");
  }
  // Undefined means keep the stored header; an explicit empty field means remove it.
  return { ...value, apiKeyValue: token,
    chatgptAccountId: value.chatgptAccountId === undefined ? undefined : accountId };
}

export function dotsAccountFields(value: CredentialDialogValue): Record<string, unknown> {
  const normalized = normalizeDotsCredential(value);
  return {
    auth_mode: "dots_access_token",
    ...(normalized.apiKeyOperation !== "keep" ? { expires_at: undefined } : {}),
    ...(normalized.chatgptAccountId !== undefined ? {
      headers: normalized.chatgptAccountId ? { "ChatGPT-Account-ID": normalized.chatgptAccountId } : {},
    } : {}),
  };
}
