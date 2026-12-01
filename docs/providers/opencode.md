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
- provider 级允许空 Key，以支持 `explicit_credentials_only` 账号池；每次付费发送仍由 `validate_plan` 校验 `oc_sk_`/`sk-` 格式。
- 定向验证命令：

```powershell
cargo test -p gateway-provider-kit --locked --offline
npm run test:rust:fast --prefix scripts -- "test(opencode)"
npx --prefix apps/desktop vitest run src/features/console/opencodeCatalog.test.ts
```

## 4. 匿名免费层（`opencode-free-api`）

控制台模板 **`opencode-free`** 无需添加账号或填写 API Key，默认配置 `big-pickle` 路由。模板沿用预设 `opencode-free-api`（profile `opencode_free`、auth mode `opencode_public`），以 `explicit_credentials_only: false`、空 `credentials` 使用匿名公开线路，不写入密钥；最小账号池为 `0`，默认关闭自动测试，固定官方推理地址。真实调用结论为**上游调用链路已验证，资源受限（429）**：2026-12-01 新手测包已收到真实上游 `Free usage limit reached` 响应，推理因免费用量限制未完成。五档证据按 `HTTP 200` 推理回执判定，推理验收暂记**已实现未实测**；该 `429` 本身不作为「资格受阻」的判据。

- **凭据与模型边界**：只接受空 Key 或字面量 `public`，拒绝真实 API Key；只允许 `*-free`、`big-pickle` 模型，付费模型返回 `opencode_anonymous_paid_model`。模板创建默认模型路由，其他免费模型仍需手动配置；不注册控制台模型目录探测，模型准入由 `ensure_model_callable` 负责。Console 按量池继续以 `opencode_free_tier_client_restricted` 拒绝免费聊天模型，Go 订阅的免费回退模型规则不变。
- **请求头**：`headers::finalize` 为 OpenAI 族使用 `authorization: Bearer public`，Messages 只用 `x-api-key: public`（移除 `authorization`），并生成每请求独立的 40 位十六进制 `x-opencode-project`。
- **协议执行归属**：`protocol::opencode::runtime` 持有单次免费对话的改写计划和工具授权表，发送后包装响应流；通用 `Pending` 不存储 OpenCode 工具别名状态。发送继续经过共享配额边界，Embeddings 不进入免费对话的流式执行分支。

### 请求改写契约

`protocol::opencode::free_tier` 沿用已有免费层 CLI 信封：前置静态系统提示、`<env>`（模型、UTC 日期、平台）与 skills，不探查工作目录或编造调用方项目/Git 状态。Chat 保留原 `developer` / `system` 角色、多条系统消息和结构化 `content` 数组；Messages 的 `system` 数组在头部新增文本块，保留原分块及各块 `cache_control` 等属性。canonical 策略已修改的消息优先于原始 wire 副本。

三端点工具定义分别生成，禁止复用同一 OpenAI 形状：

| 端点 | 调用方工具与注入工具的结构 |
| --- | --- |
| Chat Completions | `{"type":"function","function":{"name":"…","parameters":{…}}}` |
| Responses | `{"type":"function","name":"…","parameters":{…}}`，无嵌套 `function` |
| Messages | `{"name":"…","input_schema":{…}}`，工具定义不接受 `type` 字段 |

准入共用 `opencode::tools::validate`。Responses 的 `web_search`、`custom`、嵌套 Chat 函数定义，以及其他非函数工具均在发送前拒绝；Messages 也拒绝额外工具类型及非 Anthropic 函数工具；不存在下游伪支持分支。调用方函数改名为 `mcp_<12 hex sha256>`，碰撞追加 `_2` / `_3`；第 257 个不同函数名返回 `400 opencode_free_tool_limit`。13 个静态工具始终追加在调用方工具后，但不授予调用方额外执行权限。历史中 Chat `tool_calls[].function.name` / `function_call.name`、Responses `input[].function_call.name`、Messages `tool_use.name` 同步使用别名，工具参数内的同形字段不参与改写。

三端点均仅在调用方未给出预算时默认 `32000`：Chat 保留 `max_completion_tokens`；仅有旧 `max_tokens` 时迁移其值并移除旧字段；两者都有时以前者为准。Messages 保留 `max_tokens`，Responses 保留 `max_output_tokens`。Chat 同时设置 `stream_options.include_usage=true`。

有调用方工具且未给出 `tool_choice` 时默认 `auto`（Messages 为 `{"type":"auto"}`）；没有调用方工具时强制 `none`（Messages 为 `{"type":"none"}`）。命名选择器与工具 allowlist 在发送前返回 `400 opencode_free_tool_choice_unsupported`，避免绑定到同名注入工具。

### 响应授权与流式边界

空工具表也启用授权校验。只还原协议规定的位置：Chat `choices[].message|delta.tool_calls[].function.name` / `function_call.name`、Responses `function_call.name`、Messages `tool_use.name`。模型若调用注入的静态工具、其他未声明名称或托管/自定义工具，流以协议错误终止，丢弃后续事件，不发成功终态，不重放请求；不得原样泄漏未知调用或伪造正常 `stop`。

Chat 可接受 ID 前导和跨事件名称片段，但在完整别名获授权前有界暂存事件；参数续帧须归属合法调用，Responses 参数事件须引用已登记的函数条目。授权等待缓冲和单个 SSE 帧各限 16 MiB。无效/重复键 JSON、超限帧和 EOF 残帧均报错终止。工具参数仅作为用户数据保留，不递归扫描其内部字段。

无需修改的合法帧保留原始字节，包括 `event`、注释、CRLF 和 `[DONE]`。重写多行 `data:` 事件时合并为一行 JSON，跳过已吸收的数据行，同时保留其他 SSE 字段。传输字节分片不会提前暴露未校验内容。所有三端点仍经过原有完成性 guard；没有成功终态的流不能被当作完整回复。

### 本地验收范围

免费 Chat、Messages、Responses 都是 **stream-only**。`stream` 缺省或为 `false` 时，Router 在发送前返回 `400 opencode_free_chat_stream_required`；不向 JSON 调用方返回 SSE，也不聚合成 JSON。`free_wire_tests` 使用 `build_router` 与本地 HTTP `MockPeer`，覆盖 `normalize → stage_route → stage_send → stream_preflight → guard_stream`：三种完整合法工具流、全部注入工具 Schema、预算与系统块保真、未知/注入工具的失败终止，以及非流式/不支持工具的零发送拒绝。付费 Console/Go 的既有原生 JSON/SSE 回环继续保留。

### 真实调用与运行状态

2026-12-01 已通过管理接口将无账号 `opencode-free` 与精确 `big-pickle` 路由添加至日常实例 `127.0.0.1:4200`（`r620-1f010c9e9f2c`）；其余配置和既有秘密描述符/指纹保持不变。该实例仍运行 `gateway-release-search-learning-20261130-182121`，真实流式请求返回 `401 Invalid credential`。未切换日常运行包。

隔离启动已生成的 desktop **devtest** 包 `gateway-devtest-opencode-free-20261201-124743`，经 Gateway 的免费层运行链路向真实上游发起同类流式请求，返回 `429`，正文为 `Free usage limit reached. Free models work in OpenCode …`。因此已确认新包的上游调用链路，当前生成受资源限制，不能由该响应推断限制范围、恢复时间或网关接入资格。两次只读 SQLite 审计均归属 `opencode-free`、`routeAttemptCount = 1`，无成功推理或 SSE 终态；用量均为 `null`，不计为零。两枚临时访问密钥均已撤销，隔离进程已停止。原始脱敏回执位于 `target/provider-evidence/opencode-free-live-20261201-132150.json`（日常实例）与 `opencode-free-live-20261201-132508.json`（新包隔离实测）。按 `HTTP 200` 推理成功标准，尚未达到「真实请求通过」或「已部署并复验」，也未验收编码工具闭环。
