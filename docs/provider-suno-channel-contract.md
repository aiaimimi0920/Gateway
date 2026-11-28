# Suno 音乐渠道合同：Web 会话、MP3 解码准入与官方 MCP 边界

更新时间：2026-11-28

本文冻结 Suno 在 Gateway 内的 `suno-web` 会话音乐链路、MP3 音频完整性解码准入、浏览器模型绑定与官方 OAuth/MCP 资格现状。

---

## 1. 渠道拆分与官方 OAuth / MCP 现状

- **认证与计费分离**：`suno-web`（Clerk `__session` Cookie 会话）与官方 OAuth/MCP（受保护资源 `https://api.suno.com/mcp`，授权服务 `https://studio-api-prod.suno.com/api/v2/external/oauth`）严格分池管理，不将第三方代理 Key 当作官方 API Key。官方帮助文档明确区分生成 credits 与按月限量的 download credits，网关**绝不发起**隐式付费下载或 WAV 转换调用。
- **官方 OAuth / MCP 资格受阻现状（`资格受阻`）**：网关已完成独立 public client 动态登记验证，但官方账号关联阶段返回明确限制 `Connecting AI apps to Suno isn't available for your account yet.`，尚未开放通用账号授权与工具目录获取，故暂不开放 `suno-oauth` 模板。

---

## 2. `suno-web` 浏览器绑定与 MP3 完整解码准入

- **原生模型绑定（`suno-bound-v1`）**：本地/远端受控浏览器 worker 通过专用 `/v1/internal/browser-executor/suno-bound-v1/execute` 接收路由解析后的模型 ID，在页面 Simple/TEXT 提交前校验基本操作与提示词、仅替换 `mv` 字段并回传 `wireModel` 供父进程核对（拒绝受 Service Worker 劫持的页面、续写/伴奏等未开放操作及二次重复提交，捕获队列单响应 ≤128 KiB、累计 JSON ≤1 MiB）。
- **完成态 MP3 帧级准入**：Music 收尾阶段对原任务全部已完成 clip 的公开 `audio_url` 执行无凭据公网 HTTPS 有界读取（禁代理/重定向，单首 ≤32 MiB、整请求 ≤64 MiB / 2 首、单首时长 ≤20 分钟），并通过固定 `Symphonia 0.5.5` 完整解码校验 MPEG Layer III 帧结构（拒绝缺历史帧静音修补与截断流；开源许可声明见 [`third-party/symphonia/NOTICE.md`](third-party/symphonia/NOTICE.md)）。任一音频未通过校验即整单判定失败，不重提生成、不换号。
- **显式单点音乐测试**：控制台 `suno-web` 账号测试支持 DirectHttp 与 BrowserBacked 绑定发送，每次必须确认费用且参数置空，仅在两首 MP3 全部解码通过后记为成功（详见 [凭据测试策略](credential-test-policies.md#suno-web-显式基本音乐单点测试)）。
