# Web 会话材料导入与逆向/会话渠道边界

本文统一规定网关所有基于浏览器会话或站点专属材料的标准模板录入规范、JSON 格式校验与各逆向/会话渠道的当前能力边界。独立文件锁定的 Google AI Studio Web 与 Perplexity Web 细则另见 [AI Studio Web](aistudio-web-http.md) 与 [Perplexity Web](provider-perplexity-web.md)。

> **场景立项原则**：根据 [场景驱动开发模式](development-mode.md)，官网私有网页会话默认不新增扩展；本文所列渠道均为既有已入库模板的安全与协议边界存档。

---

## 1. 通用录入安全与保存链

所有 Web/Session 模板均创建独立空凭据池（无默认账号、无自动测试），添加账号按已保存 `preset` 切换专属导入控件，经管理认证、`x-secret-grant`、`SecretPatch` 与路由修订 CAS 保存：

- 输入材料不在 `localStorage`、普通路由草稿或错误响应中留存；关闭弹窗、切换服务商或授权失效即清空内存明文。
- JSON 解析成功仅代表本地格式、域名作用域与大小符合约束，**不等于**上游会话有效或具备模型额度。
- 暂存秘密绑定精确 `preset`、固定官方 HTTPS origin、认证结构与最早有效期（`expiresAt`）；修改目标地址、模式或移除产品标记时拒绝复用旧秘密。

---

## 2. Google Web 系列会话导入与渠道边界

管理入口复用 `POST /v1/internal/gateway/console/gemini-auth-sessions`（离线 `webSessionJson` ≤64 KiB、1–64 条 Cookie；本地 Windows 宿主另支持无调试端口的两阶段专用浏览器登录后提取最小 scoped Cookie）。Canvas / AI Studio / Flow / Stitch 的 Cookie 存入受保护对象存储，路由配置仅保留 `runtime_state_object_key`。

| 模板 (`preset`) | 必填 Cookie 与域名作用域 | 当前运行方式与能力边界 |
| --- | --- | --- |
| `gemini-web` | `.google.com` / `gemini.google.com` 的 `__Secure-1PSID`（可选补 `__Secure-1PSIDTS`），`path="/"`，`authUser: "0"` | Direct HTTP 会话引导与文本对话，已登记模板实测回执 |
| `gemini-canvas` | 匹配 `https://gemini.google.com/` 的 `SAPISID` / `__Secure-1PAPISID` / `__Secure-3PAPISID` | **调用阶段纯 Rust Direct HTTP**（`q4uTj` / `RouteLlmRequest`，不启动浏览器）；已验文本、buffered SSE、生图/改图、TTS WAV、图文/音视频/PDF 理解；音乐与视频生成未开放（返回 `gemini_canvas_host_media_contract_unavailable`） |
| `aistudio-web` | `SAPISID` + `__Secure-1PAPISID` + `__Secure-3PAPISID` 三项齐全，匹配 `aistudio.google.com` | Node HTTP worker + 子进程 `aistudio-proof.exe` WAA proof（不启动浏览器），支持多模态对话、生图/改图、ASR 与 TTS；详见 [AI Studio Web](aistudio-web-http.md) |
| `stitch-web` | `.withgoogle.com` / `stitch.withgoogle.com` 有效会话 Cookie（如 `OSID`），`authUser: "0"` | 纯 Rust HTTPS 调用 Nemo `batchexecute`，操作别名 `stitch-design` 返回项目与 HTML screen 清单（单次最长 180s，不支持工具/附件/逐 token 流） |
| `flow-web` | `.google.com` / `flow.google.com` 的 `__Secure-1PSID`，`authUser: "0"` | **已暂停（未完成）**：仅保留只读额度 RPC（`nzlxg`），图片/视频生成因维持严格 HTTP-only（不引入浏览器或第三方 reCAPTCHA 打码）在发包前固定返回 `503 flow_web_fresh_proof_unavailable` |

JSON 结构示例（以 `gemini-web` 为例，其余替换 `provider` 与对应 Cookie）：

```json
{
  "schemaVersion": 1,
  "provider": "gemini-web",
  "authUser": "0",
  "cookies": [
    {
      "name": "__Secure-1PSID",
      "value": "REPLACE_WITH_YOUR_OWN_VALUE",
      "domain": ".google.com",
      "path": "/",
      "expires": -1,
      "secure": true,
      "httpOnly": true,
      "sameSite": "Lax"
    }
  ]
}
```

---

## 3. FlowMusic Web 音乐会话渠道（`flowmusic-web`）

- **入口与能力**：对应 `https://www.flowmusic.app/`，复用 `producer_compatible` Direct HTTP 音乐链路，仅开放 `POST /v1/music/generations`（默认 wire 模型 `producer:standard`、`Lyria 3.5`），禁用浏览器视频分支。
- **录入与刷新**：支持两阶段专用浏览器登录提取，或导入专属 JSON（`{"schemaVersion": 1, "provider": "flowmusic-web", "accessToken": "...", "refreshToken": "..."}`，≤24 KiB）。运行时不启动浏览器，临近过期通过 Supabase HTTP 单飞刷新并持久化新令牌。

---

## 4. 产品绑定 Session JSON 系列（八类模板）

账号弹窗粘贴或选择 ≤128 KiB JSON（`{"product": "<模板ID>", "token": "...", ...}`）：

| `product` | `token` 与补充字段要求 | 当前实现与严格限制 |
| --- | --- | --- |
| `grok-web` | `sso` Cookie 值（或从 `cookieHeader` 提取） | 独立于 xAI API 与 Grok Build OAuth。采用固定 `https://grok.com` 身份 GET `/api/auth/session` + WebSocket `/ws/mgw/?uid=<uuid>` 单轮纯文本子链（`grok-chat-fast/auto/expert/heavy`），支持真增量 SSE 与 120s 预算；多轮、工具、附件明确拒绝（协议字段参考 `chenyme/grok2api@e2fd7ab4`，MIT License，Copyright (c) 2026 Chenyme，自有 Rust 独立实现） |
| `qwen-web` | `chat.qwen.ai` Bearer token 必填（可选 `cookieHeader`、`userAgent`） | 独立于百炼 DashScope API。固定 `https://chat.qwen.ai/api/v2/chats/new` + `/api/v2/chat/completions` 单轮纯文本子链（≤64 KiB 输入、120s 预算、增量 SSE 正文提取，不混入 think 文本）；多轮、工具、自动登录恢复未开放 |
| `chataibot-web` | `token` Cookie 值（或从完整 Cookie 提取） | 图像生成、单图编辑与 2–4 图合成专用执行器，每次管理探测须显式确认费用 |
| `lumalabs-web` | `wos-session` Cookie 值 + 必填 `realmId` | App board Web 渠道（含 Cookie 轮换写回与 `402` 额度分类），与 Agents REST / MCP / Inference 严格分池；详见 [Luma 渠道合同](provider-luma-channel-contract.md) |
| `suno-web` | 必填含 `__session` 的完整 `cookieHeader` | Clerk 会话音乐生成与 Symphonia MP3 完整帧解码准入；详见 [Suno 渠道合同](provider-suno-channel-contract.md) |
| `udio-web` | `sb-ssr-production-auth-token`（分片时传完整 `.0/.1/...` `cookieHeader`） | 官方帮助页已确认**无公开 API 且已停用音视频/stems 下载**；仅保留既有受控浏览器 worker 的路由模型绑定与本地元数据/图片解码安全边界，严禁开发绕过下载限制逻辑，整体暂缓 |
| `freebuff-web` | FreeBuff `authToken` + 必填 `agentId` | 会话与签名业务线见 [FreeBuff 合同](provider-freebuff-business-wire.md) |
| `perplexity-web` | 原会话 `userAgent` + 未分片 session token / `storageState` | 单轮 `turbo` 问答、实时可替换快照与 `gateway_sources`；详见 [Perplexity Web](provider-perplexity-web.md) |
