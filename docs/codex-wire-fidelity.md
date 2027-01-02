# ChatGPT / Codex OAuth 登录与网络保真

本文统一规定标准 `chatgpt` 服务商的 OAuth PKCE 登录、Access Token 手工导入、后台自动续期以及 `/v1/responses` 原生 Codex 网络传输保真规则。可选 Basispoints 公网通道见 [Basispoints 与站点健康](basispoints-and-site-health.md)。

---

## 1. ChatGPT OAuth 登录、令牌导入与自动续期

### OAuth 登录（本机与远程控制台）
1. 在已保存的 `chatgpt` 凭据池下选择订阅分组，点击「通过 ChatGPT 登录」创建短期 PKCE 会话（需管理认证与 `x-secret-grant`）。
2. 在当前设备系统浏览器打开 `https://auth.openai.com/oauth/authorize` 完成登录；本机 Gateway 自动接收回调，连接远程 Gateway 时可复制完整 `http://localhost:1455/auth/callback?...` 粘贴至面板点击「完成授权」，确认无误后点击「保存到凭证池」。
3. 桌面端 WebView 无额外原生 IPC 权限，外部授权窗口白名单严格限定 `https://auth.openai.com/oauth/authorize`，通过独立 argv 启动系统浏览器（无 shell 拼接）。

### 现有 Access Token 导入与目录刷新
- 新增账号可切换为「现有 Access Token」，填写唯一账号 ID、`ChatGPT Account ID` 与 Access Token；保存前经 `POST /v1/internal/gateway/console/chatgpt-model-catalog` 校验并拉取公开可用模型目录（隐藏或 `supported_in_api=false` 条目不自动加入）。手工导入仅含短期 Access Token，无自动续期；已有账号可在编辑弹窗仅凭 `credentialId` 安全刷新目录。
- **目录拉取例外**：每次拉取先无凭据查询 `https://registry.npmjs.org/@openai/codex/latest` 中官方包的最新稳定版本，动态用于目录请求的 `client_version` 与专用 UA，并在回执中返回实际 `clientVersion`。版本发现有 10 秒及 64 KiB 上限、禁止重定向；失败则保留旧目录并明确报错，不回退固定版本。此规则也用于 OAuth 导入/账号模型发现，不升级本机 CLI、不修改推理指纹 `0.155.1`，不更换默认模型；目录可见不代表旧版客户端符合模型最低版本或已通过生成验收。

### 模型发现能力快照
- OAuth 导入、现有 Access Token 拉取和已存账号刷新复用同一原生目录。只有 `visibility=list` 且 `supported_in_api` 缺省或为 `true` 的精确 ID 才提取能力。账号的可选 `codex_catalog` 只保留白名单字段和账号匹配摘要，不存原生提示词和工具执行配置，也不参与可路由模型集合计算。摘要不能证明目录来源或时效，管理配置仍属于受信任输入。
- 旧配置无需迁移。已有账号要启用动态字段，请在 Gateway 控制台拉取模型并保存；只读预览、失败或未提交的刷新不会替换生效快照。重新登录不替换操作员已有的 `model_selection`；要更新已选模型请显式刷新、核对并保存。后台令牌续期不等于目录刷新。
- `GET /v1/models` 在现有可见性过滤之后，按符合账号组、服务商及健康准入的首跳账号合并能力，不查询外部模型目录。路由文档的能力索引随不可变快照一起替换；启用 PostgreSQL 不再抑制本地密钥的声明。项目和访问密钥的 PostgreSQL 目录按请求重建 Astra 凭据绑定，既不在共享授权缓存中保存账号材料，也不跨调用方缓存可见结果。图片输入不代表图片生成或所有回退渠道都可收图。字段及冲突规则见[接口契约](../INTEGRATION_CONTRACT.md#model-capabilities-in-get-v1models)。

### 全模型目录、Fast、Ultrafast 与 Persistent 的发现及接入

本地与 PostgreSQL 的项目、访问密钥目录均按精确模型及凭据投影。摘要、默认详细程度、有效上下文百分比、自动压缩阈值和 WebSocket 偏好只转发经过校验的声明；多个账号取保守限额，互相矛盾的默认值不输出。刷新并保存账号目录后重新同步静态客户端，不会自动改写本机 Codex 配置。

`service_tier: "ultrafast"` 是独立速度档。官方 Codex 需要对应账号明确声明；[公开 API](https://developers.openai.com/api/docs/guides/ultrafast-mode) 仅对精确列出的 `gpt-6.2-astra`、`gpt-6.2-sol`、`gpt-6-astra`、`gpt-6.1-sol` 声明此能力。不从 `ultra` 推理强度、订阅名、通配符或兼容站推断；不为 `gpt-6.3-astra` 启用。声明不保证组织配额或地区可用性。`routeTrace.requestedServiceTier` 与 `actualServiceTier` 分别来自请求和回包；没有实际证据就不填后者。

活跃的 WebSocket 回合向下游每 120 秒发控制帧 Ping，不延长应用预算。路由或凭据改变时返回 `409 / websocket_reconnect_required`；没有上游错误帧的中断返回 `native_stream_interrupted` 并结束连接。先核实上轮是否完成，再决定是否另建连接续接；网关不自动重发。上游已有的失败事件仍按原帧转发。

1. 先用实际调用方身份检查 `GET /v1/models` 的 `data[]`。服务端模式要求精确模型、官方 HTTPS 基址、原生直连 `/responses` 及准入账号。路由文档还须匹配官方预设；PostgreSQL 按实际凭据合并后的目标区分 Codex 与公开 API，使用凭据自己的 `codex_catalog` 校验账号，不继承其他凭据的快照。仅有通配请求、改名映射、同名兼容站、Chat 桥或回退服务不构成服务端声明。显式空列表、不认识的推理集合、冲突的速度字段、隐藏或禁止 API 的 Astra 条目不会被补成支持。多个声明取交集；各账号声明的最低版本取最高值。未知不代表支持，也不代表拒绝。
2. 官方 Codex 路由 `gpt-6.3-astra` 缺项时参考 [Codex 目录 219674a](https://github.com/openai/codex/blob/219674a/codex-rs/models-manager/models.json)（[变更 #67276](https://github.com/openai/codex/pull/67276)）。`supported_reasoning_levels` 为 `low / medium / high / xhigh / max / ultra / persistent`，目录默认 `low`，`minimal_client_version` 为 `0.177.0`。公开 [OpenAI API](https://developers.openai.com/api/docs/models/gpt-6.3-astra) 只补五种固定档及 Persistent，不推断 Ultra 或 Codex 版本。更新来源时同步 `catalog/capabilities/modes.rs` 及合同测试，不改变生成默认值。
3. `additional_speed_tiers: ["fast"]`、`service_tiers: [{"id":"priority","name":"Fast","description":"2x speed, increased usage"}]` 是选择器元数据，不是请求模板。`/fast` 由客户端处理，网关不解析消息正文，也不默认开启。[Fast 模式](https://developers.openai.com/api/docs/guides/fast-mode) 的顶层 `service_tier` 接受 `fast` 和 `priority`，两者要求相同的原生资格。公开 OpenAI API 保留原值；仅向官方 Codex 的 `/responses` 和 `/responses/compact` 发送时将 `fast` 转成 `priority`，不改 Goal 元数据或 Persistent 设置。`ultrafast` 不是别名。非 Astra 的 Dots 协议仍独立处理自己的 `fast`。账号资格、费用和实际处理档位以上游为准。
4. 桌面内置 `0.179.0-alpha.5.1` 的自定义 Responses provider 可设置 `model_catalog_url = "https://<gateway>/v1/models"`，客户端附加 `client_version`，用原鉴权读取同一响应的 `models[]`。`0.155.1` 在此配置下不主动抓取该 URL；同步器可认证读取 `GET /v1/models?client_version=0.155.1` 并将完整 JSON 原样保存到客户端 `model_catalog_json` 指向的文件。避免旧的硬编码补丁或陈旧本地目录覆盖结果。若已有定制原生指令，保留客户端模板，仅按精确 ID 同步能力字段（包括空数组），不要用通用模板覆盖。能解码不等于满足官方最低版本。

**无模型消耗验收**：在仓库根目录把 `GATEWAY_TEST_CODEX` 指向待测本地 `codex.exe`，在可丢弃临时目录环境运行 `cargo test --locked --offline --no-default-features --features runtime-defaults --test suite_routing_and_console codex_modes_real_app_server_model_list -- --ignored --nocapture`。隔离配置只挂载本机模型列表，校验 `model/list` 内的夹具专用 ID、七档、Fast 及无默认服务档，不调用 `turn/start`。桌面界面需另用未带补丁的配置确认下拉选项及来源。真实模式为**已实现未实测**；另获批准后限定费用、时长和取消条件，按返回事件和用量验证，不凭目录判定。

**开关验收**：用隔离的 `CODEX_HOME`、上述 Gateway 夹具目录和仅监听回环的模拟 Responses 服务，先发一条测试消息，再分别输入两次 `/fast`，每次切换后各发一条测试消息。实测 `0.155.1` 和 `0.180.0-alpha.5.1` 的三个主请求依次省略 `service_tier`、发送 `priority`、再次省略；不要把自动命名请求计入主请求。该检查只验证客户端开关和出站参数，不证明真实账号的加速或计费结果。

#### Persistent 时间预算

`supported_reasoning_levels` 只让客户端选到 Persistent。经准入并在交集中保留 `persistent` 的精确 `gpt-6.3-astra`，还会在 Codex `models[]` 的 `model_messages.persistent_turn_budget` 收到 86,400 秒预算和 `{{ deadline }}` 模板。Gateway 自带预算说明，不采集账号提示词。采用固定截止时间，不配置滚动续期；不会改变普通请求、默认推理档位、HTTP 超时或服务端资格。预算不是最短运行时间，更不是保活任务：目标达成、取消、需要用户操作或不可恢复的错误都可能使回合提前结束。

静态 `model_catalog_json` 可以遮盖远端 URL。若静态文件保留原生模型模板，仅从受信任的 Gateway `models[]` 按精确 ID 合并上述预算子项，保留已有原生指令和用户自定上限，不从 `data[]` 或第三方补提示词。目录被替换后重新加载客户端并启动新的 Persistent 回合，检查同步器未丢弃该字段；已开始的回合不回填，也不自动重放。

另设 `GATEWAY_TEST_CODEX` 为支持该字段的 Desktop 内置可执行文件，运行 `cargo test --locked --offline --no-default-features --features runtime-defaults --test suite_routing_and_console codex_modes_real_app_server_persistent_turn_budget -- --ignored --nocapture`。在隔离目录使用真实 `app-server`、只读 Gateway 目录和独立回环模拟 SSE，验证首请求 UTC 截止时间、工具后截止时间不变、独立 High 回合无预算。该测试不消耗上游额度，不等于真实运行 24 小时。

`routeTrace.requestedPersistentMode` 仅记录识别到的请求形态：`desktop`、`desktop_with_budget_marker` 或 `upstream`。只读已有协议标记，不记录截止时间、内容或会话身份。标记可能来自历史，不能据此推断剩余时长或任务最终状态；单个 HTTP 流完成不代表整个回合结束。

**回滚**：旧快照缺字段可直接读取。刷新并保存后，`codex_catalog` 可能包含 `fast`、`ultrafast`、摘要及压缩字段、`minimal_client_version` 和 `persistent` 枚举。旧版严格解码，回退前应恢复兼容的账号目录快照，不要回退整个凭据库或用旧令牌覆盖续期结果。

### OAuth 后台自动续期
- Local SQLite 与 Server 模式后台任务启动即检查、此后每 60 秒扫描启用且含 `refresh_token` 的账号，在距离绝对 `expires_at` 不足 5 分钟时向 OAuth token endpoint 发起 single-flight 刷新（不调用模型），通过修订 CAS 持久化新 `access_token` 与轮换后的 `refresh_token`。瞬态错误按 1/2/4/8 分钟指数退避（上限 1 小时），`invalid_grant` 停止自动重试并提示重新授权。

---

## 2. Codex `/v1/responses` 网络与协议保真

适用路径：入站 `/v1/responses`（HTTP buffered / SSE 及 Responses WebSocket），目标适配器为 `openai_compatible` Direct HTTP，指纹为 `codex_cli`（或对非 Claude 模型生效的 `auto`），参考基线为 Windows 原生 `Codex CLI 0.155.1`。

### HTTP 与 JSON 字节保留规则
- Codex `/persistent` 是客户端模式，不是新 HTTP 路由。`reasoning.effort: "disabled"` 配合开发者消息的 `content_item_kinds`（`persistent_mode.instructions` 或 `persistent_mode.turn_budget`），或配合 `client_metadata["x-codex-turn-metadata"]` 中的 `reasoning_effort: "persistent"`，表示桌面端控制循环。不从用户文本猜模式。
- 仅上述桌面形态、精确的 `gpt-6.3-astra` 首跳且没有服务端持续推理或 Fast 请求时，缺少账号目录也可由已授权的 Codex 官方端点或明确配置 `codex_cli` 的原生 Responses 直连通道原样转发。只有桌面兼容通道时，`data[]` 与 Codex `models[]` 显式返回 `supports_desktop_persistent: true`，两个速度列表均为 `[]`，不把客户端循环列为上游 `persistent` 推理档。该扩展字段不覆盖账号的否定声明或失效快照。旧 `codex` 预设与 `chatgpt-codex-oauth-official-api` 使用同一套官方源、账号和传输校验。
- [公开 Responses 协议](https://developers.openai.com/api/docs/guides/persistent-reasoning) 用 `reasoning.experimental.persistent: {"deadline":"24h"}`，不能同时指定固定 `reasoning.effort`（`conflicting_reasoning_modes`）。续期 `configuration_update`、`reasoning_deadline`、时钟调用与结果、`current_time_reminder`、密文和 `response.incomplete` 的超时原因均属于原生上下文；不转换成普通聊天。上游截止时间不是 Gateway 超时配置，不改变已有等待、取消、压缩或代理超时，也不新增后台轮询服务。
- Fast / Persistent 经授权和协议筛选后按实际凭据核对声明和请求计划；不能保留语义时在发送前返回 `responses_native_mode_required` 或更具体的协议错误，不切普通档、模型或重放已发送的生成。此类请求不使用下述可选搜索删减与重发；公开持续模式不因缺少 Codex 元数据被补入 `store: false` 等客户端缺省项。固定档位在有原生声明的 Astra 混合池中也按声明筛选，无法满足返回 `unsupported_reasoning_effort`。
- 搜索能力缓存仅适用于普通 HTTP Responses，并按请求 query 隔离。已跟随重定向的 `400` 不学习、不因此重发，即使最终 URL 回到原址。缓存命中但调用方要求保留搜索时，只跳过该候选，后续候选仍须满足已有授权；WebSocket 与 compact 不读取或写入此缓存。
- **零侵入原字节复用**：入站读取有界 `Bytes` 并拒绝重复 JSON 键；当最终 `RequestPlan` JSON 与入站 JSON 语义完全相等时直接发送原始字节，不在外发 JSON 中塞入内部标记。
- **工具参数与空工具保护**：出站 `input` 仅将 `function_call.arguments` 的非字符串值规范化为 JSON 字符串；空 `tools: []` 不触发 XML 工具注入转换，完整保留 `developer`、`prompt_cache_key`、`client_metadata` 等原生字段。
- **按上游实测学习可选搜索能力**：OpenAI 兼容 Responses 首次照常发送 `web_search`。只有实际发送了该声明，且目标 HTTP 端点明确返回 `400 unsupported_web_search` 或对应 `tools[N].type` 的反序列化拒绝时，才记住该服务站、API 基址、Responses 路径和实际模型。不硬编码域名或模型。若搜索可选，当前请求重新经过发送准入，在同一凭据上去掉该声明与条件来源字段重发一次，后续请求直接适配；`function`（即使同名）、`namespace`、历史和客户端配置不变。强制搜索或搜索历史不可省略，不重发。普通 400、网络故障和 SSE/WS 帧内错误不作为能力证据。记录仅在本进程保存，最多 1024 项、24 小时到期，到期或重启后重新探测。
- **白名单请求头与顺序**：保留原始 query（≤8 KiB）及合法的原生 Codex `User-Agent/Originator`、session/thread/turn 状态头、`x-openai-subagent`、`x-openai-internal-codex-residency`、`x-codex-parent-thread-id`、`x-codex-routing-hint`、`x-openai-memgen-request`；不注入浏览器 `sec-ch-ua` / `sec-fetch` 默认头，不泄露本地 `x-request-id` 或入站鉴权头。
- **连接池代际淘汰**：按普通/恢复等待与普通/Cookie 会话隔离惰性连接池；遇到可信原生发送错误后退休当前代际连接池（不影响在途请求，且 `delivery_unknown` 绝不触发业务自动重放）。

### 无损传输与连接内续接

详见[传输合同、兼容范围和测试](responses-transport.md)。原生 WS 逐轮鉴权，只接受同一连接、同一授权及实际路由上最近一次成功终态的 `previous_response_id`。显式增量保留新增输入与工具结果，绝不从审计补历史。状态失效时向调用方返回 `previous_response_not_found`。核实上轮结果后，由调用方显式传 `previous_response_id: null` 和完整窗口。

可信配置可分别打开 `call_flow.responses_ws_delta` 与 `call_flow.responses_zstd`，旧配置默认都关。前者仅在完整前缀、真实输出和其余参数均可验证时省略旧输入，后者仅压缩符合条件的原生创建 POST 最终实体。客户端传入 Zstd 由 Gateway 在 JSON 解析前有界解码，`/compact` 也可接收，但向上游仍走既有原生 compact 协议。WS 压缩由上下游各自协商。传输优化不会触发模型摘要或重建工具历史。

现金预付费需要以完整输入核定预留上限。即使为服务商启用自动续接，网关仍发送完整输入。显式父 ID 按既有规则拒绝，不在后台代替调用方补写历史。

### 原生压缩与窗口续接

- `POST /v1/responses/compact`（含 `/v1/new-api` 别名）是独立 JSON 操作。禁止出现 `stream`，包括 `false` 和 `null`。仅可信入口标记操作，不根据 body 或调用方 Header 切换。普通生成的强制 SSE 聚合策略不适用于压缩。
- 先做既有鉴权、账号授权与协议选择，再按映射后的模型筛选原生直连候选。默认仅识别 HTTPS 标准端口的 `chatgpt.com/backend-api/codex/responses`、`api.openai.com/v1/responses`，在其路径后加 `/compact`。`codex_cli` 指纹、模型名和发现到 Responses 都不代表支持压缩。其他原生代理须由管理员确认协议后在服务商 `call_flow` 中显式声明 `native_compact: true`；`false` 禁用。沿用原有指纹设置，不能借此启用 Chat、XML 工具转换、专用产品执行器或绕过权限。旧版严格解析 `call_flow`，回滚前应移除新增字段；使用官方默认端点无需配置变更。
- 没有合格通道时拒绝（`responses_native_compact_required` 或具体的协议/工具错误），不发送普通摘要。压缩只补允许的缺省项，不注入生成用 `store`、`stream`、`tools`、`include`。回包必须含带非空 `encrypted_content` 的 `compaction` 项；若带 `object`，必须为 `response.compaction`。不解密、不抽取重组，原样返回整个窗口与用量。
- 按 [Compaction](https://developers.openai.com/api/docs/guides/compaction) 将完整 `output` 按原顺序作为下一次 `/responses` 的 `input`，再追加新问题。保留会话头、稳定前缀和缓存参数。含压缩项的续接也要求原生窗口能力，不经过消息重打包；非流式生成仍按原策略聚合 SSE。沿用既有会话亲和与授权策略，不将密文当作账号身份或权限依据。
- Codex 桌面端会插入独立上下文：`agent.goal_objective` 表示目标，`agent.browser_tabs` 表示浏览器标签页。它们不是缺少 `call_id` 的工具结果。只识别五字段 `function_call_output`（`type`、`id` 为 `fco_` 加 UUID、`namespace`、`name`、非空文本 `output`）及可选的 `internal_chat_message_metadata_passthrough`，其中仅含 `turn_id`（带连字符的 UUID）和 `create_time`（非负数）。这些字段不用于认证、路由或绑定会话。
- 含桌面工具或独立 `agent.goal_objective` 的原生 `/responses` 保留上述上下文及元数据，不补 `call_id`、不改写成用户消息。`agent.automation_run` 只识别带上述轮次元数据和带连字符 UUID 的六字段记录，不把它当成目标。非流式请求如需聚合 SSE，只调整 `stream`，不从消息重建输入。原生 `/compact`、含 `input[].type = compaction_trigger` 的 `/responses` 及压缩窗口续接即使没有工具声明也保留原项和顺序。触发项不授予压缩能力，也不把生成请求改发到 `/compact`。其他需要有损修复的工具历史仍拒绝转发。

**真实验收状态：已实现未实测。** 本地回环不能证明真实账号、模型资格或额度收益。另获授权后，以同一授权账号、模型、会话和固定合成前缀执行：预热 → 重复确认缓存命中 → 原生压缩 → 完整窗口追加问题，检查预先埋入的合成事实；用未压缩历史做对照。每步记录请求 ID、脱敏账号标识、实际模型、HTTP 状态、输入 / 缓存输入 / 输出 Token、耗时、可核对的额度前后读数与差值、回答是否正确；缺失或延迟的额度写“不可得”，不以 Token 倒推。分开比较压缩本身、下一请求以及两步合计。账号漂移或没有命中基线时单列，不能据此归因。按 [Prompt Caching](https://developers.openai.com/api/docs/guides/prompt-caching)，压缩可能改变匹配前缀，不能保证命中或节省。客户端接入、部署均另验。

### TLS 与 WebSocket 边界
- **HTTP 默认路径**：使用 `reqwest 0.12.28` + 系统 `native-tls`（Windows 上局部对齐 Codex `0.155.1` 依赖 `native-tls 0.2.14` Schannel 的 TLS 1.2 上限，保持完整证书与域名校验；Linux 运行镜像显式安装 `libssl3`）。配置自定义 CA 时走显式 Rustls。
- **Responses WebSocket**：使用固定 CLI fork（`tokio-tungstenite-native` + Rustls）支持握手头保真、`permessage-deflate` 压缩协商及系统代理 HTTP CONNECT / 双层 TLS。
