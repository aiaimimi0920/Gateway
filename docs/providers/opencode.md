# OpenCode Console 与 OpenCode Go 官方 API（`opencode-api` / `opencode-go-api`）

实现线：`line-opencode-official-api`；声明式描述符位于 `crates/gateway-provider-kit/src/opencode.rs` 与前端 `apps/desktop/src/features/console/opencodeCatalog.ts`。

## 1. 双产品池与免费层边界

根据 [OpenCode Console Harnesses](https://opencode.ai/docs/console/harnesses)、[Inference API](https://opencode.ai/docs/console/api/inference) 与 [OpenCode Go](https://opencode.ai/docs/console/go) 官方规范，网关按「服务商 → 产品 → 接入渠道」拆分为两个严格隔离的官方 API Key 账号池：

| 预设 / 渠道 ID | 产品定位 | 固定推理基址（OpenAI 族） | 原生 Anthropic Messages 地址 | 官方目录源 |
| --- | --- | --- | --- | --- |
| `opencode-api` | Console 按量付费（Zen） | `https://opencode.ai/inference/openai/v1` | `https://opencode.ai/inference/anthropic/v1/messages` | `https://opencode.ai/inference/v1/models` |
| `opencode-go-api` | Go / Go Plus / Go Teams 月度订阅 | `https://opencode.ai/inference/go/openai/v1` | `https://opencode.ai/inference/go/anthropic/v1/messages` | `https://opencode.ai/inference/go/v1/models` |

- **严格计费隔离**：两个产品使用独立 `preset`、`auth_mode`（`opencode_api_key` / `opencode_go_api_key`）与 `SecretPatch::keep` 目标保护（禁止跨产品改绑已保存密钥）。当同一模型同时匹配 `opencode-go-api`（订阅）与 `opencode-api`（按量）时，路由层固定保留 Go 订阅池；若 Go 限流（`429`）或停用，**绝不静默溢出扣用按量余额**。
  - `opencode-api`（按量池）在目录导入时自动过滤零价免费聊天模型与非文本/向量媒体模型，并在发包前对上述受限模型返回 `400 opencode_free_tier_client_restricted` 零发送拒绝；
  - `opencode-go-api`（订阅池）按官方 Go 文档保留订阅内聊天模型（含 Go 套餐内置的 `beam-free`、`hungerg-free` 等超额回退模型）与向量模型。

## 2. 认证、会话亲和与四协议支持

1. **API Key 校验**：仅接受 `oc_sk_`（Console 个人/服务账号密钥）或 `sk-`（历史 Zen 密钥）开头的可见 ASCII 密钥；拒绝 `public` 匿名口令与示例占位符。凭据永远是账号自己的 Key。
2. **OpenCode CLI 线路指纹（三入口一致）**：`src/protocol/opencode/cli_identity.rs` + `cli_transport.rs` 以 `@opencode/cli` 2.4.x `packages/core/src/session/model-request.ts` 为准，保证「OpenCode CLI 直连」=「OpenCode CLI → Gateway → OpenCode」=「Codex → Gateway → OpenCode」收到同一信封：
   - 请求头：`User-Agent: opencode/latest/2.4.2/cli`、`x-opencode-client: cli`、`x-opencode-project`（无 git 项目时为 CLI 的 `global`）、`x-opencode-session` / `x-opencode-session-id` / `x-session-affinity` / `x-session-id`（同一亲和会话）、可选 `x-opencode-parent-session-id` / `x-parent-session-id`、`b3: <32>-<16>-1-<16>` 与 `traceparent: 00-<32>-<16>-01`；固定尾块 `Connection: keep-alive`、`Accept: */*`、`Host`、`Accept-Encoding: gzip, deflate, br, zstd`、`Content-Length`。
   - 鉴权：OpenAI 协议族 `Authorization: Bearer <key>`；Anthropic Messages 与 CLI 一致**只发** `x-api-key` + `anthropic-version: 2023-06-01`（CLI 入口携带的 `anthropic-beta` 原样保留）。
   - 头序：Bun 规则——用户头按字节序（规范大小写的 `Authorization`/`Content-Type`/`User-Agent` 在小写名之前），再接固定尾块；通过 `OrigHeaderMap` 保序保大小写。
   - 传输：请求级 Bun BoringSSL ClientHello（17 套件、`X25519MLKEM768`、OCSP/SCT、ALPN 仅 `http/1.1`），独立连接池分组 `opencode-cli-bun`；证书校验与代理策略不变。
   - 入口识别：仅当 `User-Agent` 为 `opencode/<channel>/<version>/<name>` 且 `<name>` 等于 `x-opencode-client` 时视为 CLI 入口，其 UA、project、会话、父会话、trace 对经格式校验后**原样透传**，请求体按原生协议保留，因此与直连字节一致；其余客户端（如 Codex）只保留账号鉴权与协议正文，丢弃 `originator`、`openai-beta`、`x-codex-*` 等外来身份头。
3. **会话亲和与缓存键**：
   - CLI 入口：显式 `x-opencode-session`（或 CLI 的 `x-opencode-session-id`）原样使用。
   - 其他入口：按 `session-id` / `session_id` / `x-session-id` / `x-session-affinity` / `metadata.session_id` / Codex `prompt_cache_key` 取会话线索，派生稳定的 `ses_<sha256 64hex>`（不向上游泄露原始会话标签）；无线索时生成 CLI `Identifier.descending()` 形状的 `ses_<12hex><14 base62>`。
   - Responses 正文按 CLI 规则对齐：`prompt_cache_key` = 亲和会话（`ses_<64hex>` 去掉 `ses_` 前缀），`store: false`；已一致时零拷贝。
   - `Embeddings` 不附加会话头（CLI 无此调用），其余身份头一致。
   - 所有私有上下文键统一前缀 `x-gateway-opencode-`，被 `is_internal_gateway_header` 拦截，绝不外泄给其他服务商。
4. **支持协议与发包前诚实拒绝**：
   - **`POST /v1/chat/completions`**：原生 JSON / SSE、`function` 工具调用、`reasoning` / `reasoning_content`，支持提取 `usage.opencode.tokens` 缓存读/写计数。
   - **`POST /v1/responses`**：原生无状态 JSON / SSE 与工具调用；对 `store: true`、`background: true`、`previous_response_id`、`conversation`、`context_management`、`prompt`、`mcp_servers` 在发包前返回 `400` 拒绝。
   - **`POST /v1/messages`**：原生 JSON / SSE、工具与思维链增量；对 `mcp_servers` 与音视频块在发包前返回 `400` 拒绝。
   - **`POST /v1/embeddings`**：标准向量生成接口。
5. **管理接口（目录与 Go 订阅额度查询）**：
   - 模型目录：`POST /v1/internal/gateway/console/opencode-model-catalog` 与 `POST /v1/internal/gateway/console/opencode-go-model-catalog`（需管理令牌 + `x-secret-grant`；默认关闭自动探测）。
   - Go 额度窗口（同样携带 CLI `User-Agent`）：`POST /v1/internal/gateway/console/opencode-go-usage`，只读请求 `GET /inference/go/v1/usage`，原样返回 `rolling`（5 小时）、`weekly`、`monthly` 的 `status`、`percent`（`0..=100`）与 `resetsAt`，缺值返回 `503` 不伪造额度。
6. **已知残余差异（如实记账）**：
   - **按模型选协议**：CLI 依 models.dev 的 `provider.npm` 为每个模型选线路（`@ai-sdk/anthropic` → Messages，`@ai-sdk/openai` → Responses，其余 → Chat，`@ai-sdk/google` → Gemini）。网关当前保持「入站协议 = 上游协议」：Codex 调 `gpt-*` / `grok-*` 走 Responses 与 CLI 一致；但 Codex 调 `claude-*` 等 CLI 走 Messages 的模型时仍发 Responses（由 OpenCode 服务端转换），上游端点与 CLI 不同。跨协议锚定需要改动路由族选择与流式反向转换，列为下一切片。
   - **正文内容**：Codex 与 CLI 的系统提示、工具清单、`max_output_tokens` 等属于各自 Agent 的业务内容，网关不伪造 CLI 提示词/工具；只对齐身份类字段（`prompt_cache_key`、`store`）。
   - **非流式第三方请求**：CLI 恒为 `stream: true`；Codex 与 CLI 入口都满足。其他客户端的非流式请求仍以非流式发往上游。
   - CLI 版本号固定为 `2.4.2`（2026-11-29 npm `@opencode/cli` latest）；CLI 入口则透传其真实版本。
## 3. 配置示例与离线验证

- 无秘密路由示例：[opencode.routes.sample.json](examples/opencode.routes.sample.json)
- 当前证据等级：**已实现未实测**（已完成全路由回环线测与前端目录测试；待填入真实 `oc_sk_` Key 后执行在线验收）。
- 2026-11-30 收口修复：`validate` 此前对 provider 级 payload 也强制 Key 格式，导致 `explicit_credentials_only` 账号池（Key 只在 credentials 上）整份路由编译失败（5 个线测全红）。现在 provider 级允许空 Key，每次发送仍由 `validate_plan` 校验 `oc_sk_`/`sk-` 格式。`test(opencode)` 23/23 通过。
- 定向验证命令：

```powershell
cargo test -p gateway-provider-kit --locked --offline
cargo test --locked --offline --lib --no-default-features --features runtime-defaults opencode
npx --prefix apps/desktop vitest run src/features/console/opencodeCatalog.test.ts
```

## Anonymous free tier (`opencode-free-api`)

Preset `opencode-free-api` (profile `opencode_free`, auth mode `opencode_public`) targets
OpenCode's anonymous public lane instead of a paid key:

- Credentials: empty key or the literal `public`. Any real API key is rejected for this
  product (`valid_opencode_public_token`), so paid secrets can never leak into the
  anonymous lane.
- Request headers are overwritten in `protocol::opencode::headers::finalize`:
  `authorization: Bearer public` for `chat/completions`, `x-api-key: public` for
  `messages` (with `authorization` removed), plus a fresh random 40-hex
  `x-opencode-project`.
- Request bodies are rewritten into the official CLI shape by
  `protocol::opencode::free_tier`:
  - official system prompt (`fingerprint/opencode-prompt-v2.txt`) prefixed to the
    system/instructions field, together with a `<env>` block (model id,
    `Today's date: Mon Jan 02 2006` UTC, platform) and the skills block.
    Gateway does not inspect its working directory or invent a caller workspace or Git status;
  - the 13 official tools from `fingerprint/opencode-tools-v2.json` injected in the
    provider-native shape (`function` wrappers for chat, `input_schema` for messages);
  - every caller `function` tool is renamed to
    `mcp_<12 hex sha256>` (mirroring opencode2api's `renameAndCompleteTools`;
    `_2`/`_3` suffixes break collisions; a 257th distinct caller name returns
    `400 opencode_free_tool_limit` before send),
    even when the name matches an official one; the 13 official tools are always
    appended after them (non-`function` tool types are rejected before send by
    `validate_request` / `responses::validate_wire`);
  - history that already references a caller tool (`tool_calls[].function.name`,
    `function_call.name`, Responses `input[]` `function_call`/`custom_tool_call`,
    Messages `tool_use.name`) is rewritten to the same wire alias;
  - `stream=true`, `stream_options.include_usage=true`,
    `max_completion_tokens=32000` (chat) / `max_tokens=32000` (messages);
  - `tool_choice=auto` only when caller tools were renamed and the field was
    absent. Named tool choices and tool allowlists are rejected before send
    (`400 opencode_free_tool_choice_unsupported`), not changed to `auto`
    or bound to an injected tool with the same name.
- Wiring: `Product::Free` is recognised by `product_for_preset` / `product_for_auth_mode`
  (`opencode-free-api` / `opencode_public`), so preset-compiled accounts reach the framing,
  auth-override and response-restore paths; a covered unit test
  (`opencode_free_tier_frames_a_real_anonymous_request`) drives a real compiled preset
  account through `build_request_plan` and `headers::finalize`.
- Verified locally: `cargo test … opencode` passes locally. Real upstream requests are
  unverified (eligibility gated), so this lane stays `已实现未实测`.

Catalog handling: `opencode-free-api` only accepts OpenCode's official free
models (`*‑free`, `big-pickle`); paid models return
`opencode_anonymous_paid_model`. The Console/Go lanes reject those free models on the
metered lane with `opencode_free_tier_client_restricted`.

Response side: the aliases are restored before the client sees them, per
protocol and position only — streaming SSE `data:` frames for Chat
(`choices[].message|delta.tool_calls[].function.name`, `function_call.name`),
Responses (`type` in `function_call`/`custom_tool_call` → `name`) and Messages
(`type:"tool_use"` → `name`).
Frames that do not parse, exceed 16 MiB, or carry no alias are forwarded
byte-for-byte (event lines, comments, CRLF, `[DONE]` included); an EOF-stalled
frame is flushed verbatim rather than dropped.

Anonymous inference is stream-only across Chat, Messages, and Responses. A missing or
false `stream` is rejected locally with `400 opencode_free_chat_stream_required` before
an upstream request is sent. It neither returns SSE to a JSON caller nor aggregates SSE
into JSON. Chat streams from non-`codex` clients still run through the normal
completion guard, so a stream that ends without a terminal event surfaces as an
error instead of a fabricated answer.
