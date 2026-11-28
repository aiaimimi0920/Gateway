# Cursor 远端协议、工具续轮与实测收口边界

更新时间：2026-11-28

本文定义 Gateway 中 `cursor-remote`（`auth_mode: cursor_remote`）的现行纯 Rust 架构、已部署验收范围、多协议支持矩阵与明确拒绝边界。凭据授权与导入流程见 [Cursor 账号凭据导入](cursor-account-import.md)。

---

## 1. 当前交付与部署状态（`已部署并复验`）

- **部署基线**：产品提交 `0da2d0f1b5873db8462fc2e755dc9d23da5bb7a7` 构建的 desktop devtest 包 `../release/Gateway/gateway-devtest-cursor-closure-20261128-0045` 已于 2026-11-28 切换至本机 `127.0.0.1:4200` 运行实例（沿用 `.ng-devtest-4300` 数据根）。
- **编码可用实测闭环**：固定 `codex-cli 0.155.1 → 127.0.0.1:4200 → cursor-remote` 在隔离工作区完成三次 `exec_command`（「读文件 → 改代码 → 跑测试 → 最终回复」）及扩展多轮/双文件修复场景；全部阶段命中同一指定 Cursor 账号、`HTTP 200`、`routeAttemptCount = 1`、`cursorRemoteDeliveryUnknown = false`、零跨服务商 fallback，只读 `runtime.sqlite3` 独立对账通过（回执位于 `target/deploy-evidence/gateway-devtest-cursor-closure-20261128-0045/`）。
- **收口决定与诚实边界**：
  - 用户已确认接受「生成输出 token 上限缺少可信原生映射」的客观限制，本阶段在已验编码与协议范围内正式收口，**不再重做或无限扩张**；
  - `Anthropic Messages` 与 `Legacy Completions` 保持明确零发送 `400` 拒绝（`allProtocolsImplemented = false`）；
  - 本实现为本人已导入令牌的实验性协议适配，**不构成** Cursor 官方第三方独立推理授权、底层真实模型身份证明或请求级 Free 套餐扣额承诺。Cursor 官方公开的 Cloud Agents API（`api.cursor.com`）属于托管 Agent 工作流接口，不等同于此处的模型/工具中继。

---

## 2. 纯 Rust 进程内架构与运行边界

- **零外部进程依赖**：远端认证、HTTP CONNECT 代理隧道、Rustls `h2` 双向流、Connect/Protobuf 编解码及 MCP 工具停放续轮全部位于 `src/protocol/cursor_remote/` 进程内实现，**不依赖**本机安装或运行 Cursor IDE、CLI、Node.js、SDK Bridge 或 Docker。
- **固定主机与代理要求**：出站仅连接三个固定官方主机，统一复用网关出站代理策略（可选 `GATEWAY_CURSOR_REMOTE_PROXY_PORT` 显式覆盖回环代理端口），强制完整根证书与 `h2` ALPN 校验；代理不可用或握手失败时返回 `503 cursor_remote_verified_http2_required`，绝不降级直连或静默回退付费渠道。
- **本机 CLI 路由关闭**：由于官方 CLI 在 Windows 上缺少文件系统读写隔离（`windows_sandbox_no_filesystem`），保留名 `cursor-local/auto` 与历史废弃的 `cursor_acp` 保持关闭拒发。

---

## 3. 协议支持与拒绝矩阵

| 入站协议 / 能力 | 当前状态 | 支持范围与严格边界 |
| --- | --- | --- |
| **HTTP `/v1/responses`（JSON / SSE）** | **已部署并复验** | 支持文本、内联 PNG/JPEG（`input_image` data URL）、`function` 与 `custom`（纯文本 `{"type":"text"}`）工具多轮往返、`tool_choice: "none"`（仅新 Run）及远端 `reasoning_text` 映射；兼容 Codex CLI 省略 `reasoning.status` 与 `encrypted_content: null` 回显 |
| **Responses WebSocket** | **已部署并复验** | 支持串行 `response.create`、完整历史续轮，以及同连接活 Run 工具暂停阶段的 `previous_response_id` + 单条工具结果增量投递；跨连接/跨 HTTP 不可认领，断连即回收暂停槽 |
| **HTTP `/v1/chat/completions`（JSON / SSE）** | **已部署并复验** | 支持文本、内联 PNG/JPEG（`image_url` data URL）、`function` 与 `custom` 工具完整历史串行往返、`tool_choice: "none"` 及 `reasoning_content` 扩展字段；拒绝 `max_tokens`/`max_completion_tokens`、`n > 1` 与采样控制 |
| **`Gemini GenerateContent`（JSON / SSE）** | **真实请求通过** | 支持文本、`systemInstruction`、末条 user 内联 PNG/JPEG、两轮 `function` 往返与 `NONE`；工具结果须为 JSON 对象，不发布 thinking 或伪造 usage |
| **`Cohere Chat v2`（JSON / SSE）** | **真实请求通过** | 支持文本、`function` 工具往返与显式 `"NONE"`（拒绝 `"AUTO"` / `"REQUIRED"`、`tool_plan` 与图片） |
| **`Bedrock Converse` & `DashScope text/multimodal`** | **已部署并复验** | 支持文本与末条 user PNG/JPEG 计量子集（JSON、带 CRC32 的 AWS EventStream、DashScope SSE）；基于原生 `TurnEndedUpdate` / `model_call_completed` 校验真实正数 `input/output/total` 用量（缺 usage 返回 `cursor_remote_token_usage_unavailable`），不支持工具与生成控制参数 |
| **`Anthropic Messages` & `Legacy Completions`** | **明确不支持** | 因必填 `max_tokens` / 默认生成上限无可信原生映射，在发包前固定返回 `400` 零发送拒绝，绝不忽略参数伪装兼容 |
| **状态存储、压缩与高阶控制** | **明确不支持** | `store: true`、通用 `previous_response_id`、`/v1/responses/compact`（`cursor_remote_compact_unsupported`）、grammar/strict/required 工具、远程图片 URL、音视频、reasoning effort 控制与结构化输出 schema 均在发包前 `400` 拒绝 |

---

## 4. 工具续轮、内联识图与计量不变量

- **单槽活 Run 停放**：Gateway 不执行任何用户工具；原生 MCP 调用转为客户端 `function_call` / `custom_tool_call` 后停放原 HTTP/2 Run（单实例 1 槽、总 TTL 300 秒不因续轮重置、最多 64 次串行工具调用）。续轮严格核验同一 Local Key、精确凭据、路由修订、入口协议 scope、工具声明、图片字节 SHA-256 摘要、thinking 摘要与完整历史前缀；不匹配请求不消费有效槽位，未完整消费响应体或断连立即回收槽位。
- **缓冲式流输出**：所有流式入口在每次原生工具交接或合法 `TurnEnded + EndStream` 校验完成后按阶段缓冲输出，不宣称逐 token 实时流。
- **内联图片门禁**：仅最后一条 `user` 消息可携带规范 base64 的 `image/png` 或 `image/jpeg` data URL（最多 4 张、单张解码 ≤1 MiB、合计 ≤2 MiB、单边 ≤4096、像素 ≤4,194,304，拒绝动画/损坏图片与远程 URL）。
- **诚实用量口径**：纯文本/无工具的计量协议仅在原生终态返回完整计数时写入审计（不伪造 `cached_tokens: 0`）；经过工具交接的多阶段 Run 因原生 `model_call` 与客户端 HTTP 阶段无一一映射关系，保持阶段用量未知以避免重复计账。

---

## 5. 定向回归与隔离复验入口

```powershell
# 源码级无网络快速回归
cargo nextest run --locked --offline --lib --no-default-features --features runtime-defaults -E "test(cursor)"

# 需显式授权的真实编码与协议对账工具（默认不进入 CI）
# 管理令牌仅通过环境变量 CURSOR_ACCEPTANCE_MANAGEMENT_TOKEN 传入
node tools/verify-cursor-coding.mjs --allow-development-run --base http://127.0.0.1:4200 --provider <id> --credential <id> --codex <codex-exe>
node tools/verify-cursor-scenarios.mjs --allow-remote-matrix --base http://127.0.0.1:4200 --provider <id> --credential <id> --codex <codex-exe> --audit-database <runtime.sqlite3>
node tools/verify-cursor-protocols.mjs --allow-remote-protocols --base http://127.0.0.1:4200 --provider <id> --credential <id> --audit-database <runtime.sqlite3>
```
