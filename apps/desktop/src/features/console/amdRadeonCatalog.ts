import { defineDeclarativeProvider } from "./declarativeProviderSpec";

export const amdRadeon = defineDeclarativeProvider({
  id: "amd-radeon-api",
  preset: "amd-radeon-api",
  vendorKey: "amd-radeon",
  vendorName: "AMD Radeon Cloud",
  category: "mainstream",
  defaultBaseUrl: "https://developer.amd.com.cn/radeon/api/v1",
  modelsPath: "models",
  descriptionZh:
    "AMD Radeon Cloud Token Factory（rc- Key）；支持 /v1/chat/completions（JSON/SSE/工具）、无状态 /v1/responses 桥接与原生 /v1/messages，自动过滤非聊天模型。",
  descriptionEn:
    "AMD Radeon Cloud Token Factory (rc- key); supports /v1/chat/completions (JSON/SSE/tools), stateless /v1/responses bridge, and native /v1/messages, filtering non-chat models.",
});
