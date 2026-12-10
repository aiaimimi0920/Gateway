# Dots / Codex Cloud 渠道合同

## 定位与证据

- 厂商：OpenAI；产品：Codex Cloud / Dots；接入渠道：用户显式提供 Access Token 的 **ASB 私有线程 RPC**，以及独立的 Codex Images HTTP 产品。
- Gateway 标识：preset/profile `dots`，adapter `dots_compatible`，auth mode `dots_access_token`，feature `line-dots-cloud-session-api`。
- 本渠道不是普通 OpenAI API、既有 Codex `/responses` 或网页 Dot 分享链接；与现有 ChatGPT 账号池分开配置。
- 当前状态：**真实请求通过（隔离 API 手测包用 `dots-2` 验证了真实 Codex 桌面 app-server 的 `functions.exec` 回填和下一轮续接，`dots-1` 复测仍限流，未部署）**。请求模型名和路由别名不证明实际执行模型身份；本地回环夹具、单次线上成功和账号目录均不能证明稳定可用、额度免费或平台支持该私有接口。

本轮按用户明确要求新增独立实验渠道，属于路线图冻结私有协议之外的按需例外；不解冻其他渠道，不修改日常运行实例或凭据。

## 三个参考项目的实际原理

1. `jashd9528/dot2api`，审查提交 `259e0d9552636196424e9da3afc6c26510e82051`：
   当前 `src/server.js` → `BotService` → vendored Aeon 客户端，单 Node 进程直连 ASB。
   `docs/protocol.md` 与旧 `src/codex.js`、`src/aeon.js` 描述过本地 CLI/代理方案，不是当前主入口。
   Bot 独立保存身份与模型配置；本机认证文件仅只读，手动导入可独立刷新。
   当前 SSE 先缓冲整轮，再核对终态/模型证据后放行；Dots 链接因 resolver 未证实返回 `dot_binding_unverified`。
2. 用户提供的 `C:/Users/vmjcv/Desktop/magpie plugins`：
   `Codex Aeon` Provider 插件、独立兼容网关及测试界面共用 `lib/aeon-client.mjs`，
   把 ASB 线程、事件、动态工具映射为 Chat/Responses/Messages。
   另含预热线程池、会话复用、图像入口和授权刷新；Gateway 只实现下述明确边界，不引入其运行时或自动刷新。
   `package.json` 自声明 MIT，未发现独立 LICENSE 或可核实插件来源仓；本轮仅参考 wire 事实，独立实现 Rust，不复制或分发其源代码。
3. `361programmer/opencode-codex-aeon-auth`，审查提交 `54d775c4686cfba35cd4b86a6fce366efc8f2175`：
   `lib/protocol/tools.mjs` 注册 OpenCode 提供的动态工具；`lib/aeon-client.mjs` 将工具调用交还客户端，收到结果后 Attach 并向原线程回填。

三者共用 Aeon 谱系，不是三份独立上游验证。三份已审查的实现都跳过仅声明类型的 Responses `web_search` / `web_search_preview`，没有自带托管搜索；若客户端把搜索声明为普通函数，走的是客户端执行、客户端回填的通用工具链。这不能证明 ASB 自身是否有未公开的原生搜索能力。参考代码中提前 EOF 合成成功、缺失 usage 估算、缺少部分工具结果自动报失败，以及某些工具续接失败后的历史重放，都不纳入 Gateway 合同。
参考作者注明的 2026 年 12 月 8–9 日测试与模型清单不是 Gateway 的实测证据。

## 原生执行链路

聊天与模型目录固定发往 `https://codex-cloud-backend.chatgpt.com/grpc`：

```text
POST JSON {method: "/oaiproto.codex_app_server_backend.<Service>/<Method>", request: {...}}
DiscoveryService/ListModels                  只读目录，不生成内容
ThreadService/Prewarm                        ephemeral + aeon_child + deferredEnvironment
ThreadService/Attach                         application/x-ndjson，先订阅事件
ThreadService/AddUserMessage                 发送文本/图片及原生控制项，读取 turn ID
  ├─真实 turnCompleted 成功                  输出正文/实际 usage
  └─serverRequest.itemToolCall               输出客户端函数调用，保留待续状态
      └─Attach → RespondServerRequest        重新订阅原线程，再整批回传工具结果，不新建 turn

已完成会话 + previous_response_id
  └─Attach → AddUserMessage                  原临时线程新 turn，仅发送末尾新增用户输入
```

使用 Gateway 现有凭据密封存储、五阶段管线、候选调度、审计、限流、canonical 响应转换，不启动 Node/CLI/browser worker，也不新增数据库表或重写既有数据。
普通冷启动多轮历史是明确的文本投影，并非 ASB 原生角色历史导入；图片作为原生输入附加。已认领的会话只发送新增输入；工具往返保留同一活动 turn，不重放已执行工具。

## 能力与明确拒绝

- 支持 Chat Completions / Responses 文本和客户端 function 工具；工具别名为 `gateway_tool_<index>`，避免与云内置工具同名。
- JSON 与 SSE 共用同一执行状态机；**SSE 原生增量转发**，读取上游与消费下游由同一个流驱动，不使用后台无界生产队列。晚到失败以流错误结束，不能撤回先前已发的文本；没有真实终态时不合成成功。
- Chat `stream_options.include_usage` 接受布尔值，仅 `true` 发送独立用量帧；仅限流式请求。
- 聊天图片输入只收 PNG/JPEG data URL：每请求至多 4 张，单张解码字节至多 1 MiB、总计 2 MiB，完整有界解码；拒绝远程 URL、动画 PNG、未映射的 detail。普通消息与工具结果分别映射原生 image/inputImage，不转换为描述文本。
- Responses `reasoning.summary:"auto"` 映射原生摘要请求，`"none"` 省略；只输出上游 summary，不把 raw reasoning 伪装成摘要。Responses 使用 reasoning/summary_text 条目；Chat 的 `reasoning_summary` 是本渠道扩展字段。
- Responses `include:[]` 不请求额外输出，等同省略。默认兼容模式另接收桌面客户端的单项 `reasoning.encrypted_content` 请求（见下文）；其他扩展零发送拒绝。校验错误可在 `dots_unsupported_request` 后附固定字段或类别提示，不在错误或审计中回显请求值或未知字段名。
- 已授权的原生 Codex Responses 路线仍原样透传桌面工具请求；Dots 默认使用下述协议桥接，不给其他不保留桌面语义的适配器放行，也不改变账号授权。
- strict JSON schema 以原对象映射 `AddUserMessage.outputSchema`，不改写 schema 或降级为提示词。仅接受有界子集：根 object、`strict:true`、完整 required、`additionalProperties:false`，至多 64 KiB/32 层；拒绝 `$ref` 和未知关键字。
- 显式 `reasoning.effort` / `reasoning_effort` 原样传递已知档位，不自动降档；`service_tier` 支持 `default`、`fast`、`flex`、`ultrafast` 的已知 wire 形状，不宣称账号具备相应资格。
- 未指定 effort 时省略，不复制参考的 `medium` 默认值；也不复制参考的高权限 sandbox/approval 默认值。已用这些省略项完成一次隔离双模式实测，不代表所有账号、模型或组合均接受。
- 模型 ID 由账号目录或用户显式配置提供，无默认“最新模型”清单。目录字段不作为成功推理回执。
- 支持同进程、最新响应 ID 的 `previous_response_id` 增量续接，ID 为 `resp_dots_...`，来自 Responses JSON 或 SSE 响应事件，不是 HTTP 响应头；不支持网页 Dot URL 绑定、跨进程持久化会话、ASB 云端应用/内建工具执行、音视频、点名强制客户端函数、strict/deferred 工具或下文之外的 custom 格式。兼容模式的托管网页搜索由 Gateway 执行，不是 ASB 内建工具。
- `temperature`、`top_p`、`max_tokens`、`max_completion_tokens`、`max_output_tokens` 等未证实能无损映射的控制项零发送拒绝。Anthropic Messages 的必需 `max_tokens` 不作静默丢弃，因此不声明该入站协议可用。
- Chat `n:1` 与省略等价；不支持多候选。Chat/Responses `tool_choice:"required"` 要求声明至少一个客户端工具，通过线程初始化指令提示模型，在每个新回合看到有效调用前不把纯文本终态当作成功。这不是 ASB 原生强制解码，不自动开启新 turn 重试。实测逐轮覆盖开发者指令会发出与新回合 ID 不一致的原始事件，因此不使用该覆盖，也不放宽事件身份校验。
- 客户端明确报告失败（Chat `role:"tool"` / Responses `*_call_output` 的布尔 `is_error:true` 扩展，或 Responses 工具回填 `status:"incomplete"` / `"failed"`）时，错误内容作为动态工具结果 `success:false` 送回原线程、原 turn。无错误正文时使用固定失败说明；接受空输出数组。不根据普通文本中的 `error` 等字样猜测执行结果。丢失／错误类型的回填组仍返回可纠正的 `409`，不消费待续状态，也不捏造缺失的工具结果。
- 已注册且线程／回合明确匹配的 ASB 工具调用若参数包络无效，网关用 `success:false` 回复原服务器请求，让模型在当前回合修正或继续；不向客户端公开坏调用。每回合最多三次自动失败回复，未知工具、未知命名空间、审批请求及不匹配的事件仍明确失败。
- 用量只取上游明确返回的计数；缺失为未知，不用字符估算或补零。聊天公开 `model` 是请求路由别名，不是模型身份证据；JSON 与 SSE 均校验上游声明冲突，但当前仅 JSON 向管线登记真实模型声明，SSE 审计身份保持未知。独立 Images 仅投影上游显式返回的 `model`，缺失不合成。
- 普通无工具终态使用最后有效的 `tokenUsage.last`；工具链中该字段可能回放前一步快照，且累计字段语义未证实，因此暂停及最终续接响应均保持用量未知，避免重复计量或把最后一步冒充整轮。
- 已声明的动态函数可携带 `itemStarted` / `itemCompleted` 生命周期通知；仅识别其身份，不从通知生成调用、消费工具结果或执行云端工具。真实调用仍以 `serverRequest.itemToolCall` 为准，未声明、未知或云内置工具继续明确拒绝。

### Codex 桌面 Responses 默认兼容模式

- 默认开启，无需环境变量。启动时显式设置 `GATEWAY_DOTS_DESKTOP_TOOL_BRIDGE=0` 可恢复严格模式；兼容只影响 Dots 的 Responses。
- 接受顶层 `tools` 和一个 developer `additional_tools` 声明中的 namespace。非 strict、非 deferred 的 JSON `function` 保留参数 schema；同一短名可出现在不同命名空间，重复声明拒绝。ASB 使用独立别名；Gateway 在 JSON/SSE 恢复原 `namespace`、短 `name` 和 `call_id`。
- `custom` 支持纯文本，以及已抓取并固定 SHA-256 的 Codex 桌面 `functions.exec` Lark 语法。后者接收非空源文本：其完整 grammar 的 `plain_source: SOURCE` 分支定义了这个语言。通过单一 `{"input":"..."}` 字符串包络注册并在返回前检查，按 `custom_tool_call` 和独立 SSE 事件逐字节还原，不宣称 ASB 原生受约束解码。网关不执行这些客户端工具或源文本；未知 grammar 不出站。
- 用同一调用方、账号、凭据、模型和工具声明续接。全量回放需匹配历史指纹；显式 `previous_response_id` 支持增量回填。回填类型必须匹配 `function_call_output` 或 `custom_tool_call_output`，且同一批 `call_id` 必须齐全，结果仅送回原线程、原活动 turn 与原服务器请求。
- Chat 和默认兼容模式的 Responses 接受 `parallel_tool_calls:false`。每个暂停批次最多公开第一个有效调用；其余已注册且身份明确的调用收到同一回合的失败结果，计入上述恢复预算。这不是对 ASB 上游调度的承诺。
- `reasoning.context:"all_turns"` 和 `include:["reasoning.encrypted_content"]` 使用进程内的 ASB 线程维持上下文，不返回伪造的加密推理，也不支持导入外部推理条目。`prompt_cache_key`、`client_metadata` 有界校验后只在兼容入口接纳，不转发、不用于鉴权、路由、会话绑定或计量。`text.verbosity` 的 `low`/`medium`/`high` 是出站提示，不是 ASB 强制参数；`text.format` 的结构化输出约束独立保留。其他未知控制字段、未支持的工具或媒体仍明确拒绝。
- 接受已实测的 Codex 桌面 `/goal` 上下文：无 `call_id`、带 `fco_` UUID 和文本 `output` 的 `agent.goal_objective` 条目。它保留为用户级历史上下文，不当作开发者指令、不参与工具调用配对、不执行工具。其他无关联 ID 的工具回填仍按原校验规则处理。
- 接受 Codex 桌面 `collaboration.spawn_agent` 产生的 `agent_message` / `NEW_TASK`。该客户端在 `encrypted_content` 字段中放的是委派任务原文；网关只识别已核实的父子消息结构，把原文连同消息头作为用户级文本保留，不解密任意内容、不替客户端创建子代理。继承的旧工具记录和中途 developer 消息只按顺序保留为历史，不重新执行、不提升为初始化指令。子代理首轮新建 Dots 线程，不接管父线程；未识别的代理消息形状仍明确拒绝。

### Gateway 托管网页搜索

- 默认兼容模式识别 Responses 的 `tools:[{"type":"web_search"}]`，也接受旧版 `web_search_preview` 和 `web_search_preview_2025_03_11` 声明及显式 `tool_choice`。三者使用同一工具，禁止重复声明，输出均为 `web_search_call`。只有 Dots 在原线程及原 turn 调用已注册的专用工具时，网关才代为执行。搜索子请求固定走 [通用 `search` 工具池](../search-fetch-tools.md)，以原调用方重新鉴权，保留账号组及凭据限制、单独计量和审计；不借用其他 Key、不更换推理账号。受限 Key 需同时允许 `responses` 和 `search`，以及相应模型及搜索账号。
- 每轮最多三次搜索，每次至多 8 秒且不能越过 Dots 截止时间；每次回填最多六条带 URL 的结果。只向搜索供应商发送有界查询，不转发 Dots 凭据、消息历史或整份原始请求。网页和摘要是外部资料，不是工具指令。
- JSON 和 SSE 的 `web_search_call` 分开于客户端函数调用，不需要客户端回填。只在请求 `web_search_call.action.sources` 时附加来源列表（可与 `reasoning.encrypted_content` 同时请求）；仅当本次响应正文使用了确实返回的来源 URL，才在相应 Markdown 链接范围添加引用。全量回放中的网关搜索项及引用仅作展示，不触发查询，也不作为新的搜索证据。
- `auto` 模式下，搜索后端不可用、超时或无可用结果，以工具失败回填后由 Dots 在原轮继续；不会为此把请求打成 HTTP 400。`tool_choice:"none"` 不执行搜索；`external_web_access:false` 禁止联网，首版没有离线索引，模型若调用则收到无结果，而不是擅自联网。显式 `{"type":"web_search"}` 或仅声明搜索并指定 `required` 时，不能在无成功搜索的情况下返回完成。首版只支持查询动作，不开放网页抓取、域名过滤、位置或搜索上下文参数。

## 图像生成与编辑

- 固定独立产品路径 `https://chatgpt.com/backend-api/codex/images/generations` 与 `/backend-api/codex/images/edits`，不走 ASB，不作为聊天失败回退。
- 复用 Gateway Images 入站和凭据管线；编辑上传归一化后映射 `images:[{image_url:"data:..."}]`。multipart 中未知/重复参数或无效 n 不得被静默丢弃后发送。
- `n` 为 1–4；输出格式 PNG/JPEG/WebP，`response_format` 仅 `b64_json`。`size` 只校验 `auto` 或正整数 `宽x高` 的 wire 形状，不宣称任意尺寸均获上游支持。
- 不支持 mask、远程源图片、流式生图或静态模型别名推断；所需模型 ID 由用户明确配置。输入图片沿用上述 PNG/JPEG 数量和大小限制。
- 整个事务受统一超时约束，最多 4 个并发事务；响应体至多 32 MiB，解码共用 2 个阻塞工作配额、8192 像素边长与 64 MiB 分配上限。输出完整解码，核对实际格式、请求/上游格式及明确尺寸声明。
- 只投影已知回执字段；真实用量需 input/output/total 完整且一致，部分计数保持未知，不透传未知内部 metadata。不估算计费，不自动重试。

## 身份、取消及恢复

- Dots 新增账号优先使用「用 ChatGPT 登录」：复用既有 PKCE、state 与本机回环回调，浏览器授权后自动尝试保存一次到独立 Dots 账号池。失败保留明确重试入口，取消立即阻止尚未提交的自动保存；已接受的提交不伪装为撤销成功。新版手测包已交付，真实账号授权仍待验收；授权期间须保持 Gateway 登录弹窗打开。
- 备用方式允许手动录入 Access Token，选填 `ChatGPT-Account-ID`，或显式粘贴/选择 auth JSON，仅提取 access token/account ID。导入有大小、深度、节点数及重复键/多位置冲突限制。
- 手动导入不保存原始 auth JSON、refresh token 或 ID token，也不从用户提交的 JWT 推断身份；浏览器 OAuth 身份仅从固定 token endpoint 的响应中读取。导入缺少 Account ID 时清除旧身份头；敏感信息授权撤回或账号切换会阻止未完成文件读取继续写入，撤回导入恢复原 token/ID 配对及已获取目录。
- 沿用框架清除密钥后保留可编辑账号的合同；空令牌账号请求在本地直接返回 `401`，不发送上游，不等同于账号可用。
- 不自动查找或读取 `~/.codex/auth.json`、Magpie 登录库或其他应用凭据。浏览器登录取得独立授权，仅保存 access token、账号身份与过期时间，不保存 refresh token，也不自动续期；过期后重新点击登录。授权材料不返回前端，不读取或刷新其他应用凭据。
- URL、adapter、auth mode、专用执行器必须匹配；禁止任意 URL/path/header/body override 或通用协议探测消费 Dots 凭据。
- 工具和会话续接要求已认证且非空的 Gateway 调用方身份；DEV_MODE/无身份只允许无工具的无状态请求，不缓存会话。调用方取自真实认证上下文，不信任 body user/session 提示。
- 活动及缓存会话共用 64 个配额；工具暂停 TTL 120 秒，已完成会话 TTL 10 分钟，容量不足可淘汰最老已完成会话但不挤掉待工具状态。缓存只留 canonical 历史 SHA-256，不保留完整历史正文/图片。
- 状态绑定 caller、provider、credential、token、Account ID、模型及发送策略；完整工具结果整批校验后原子认领。路由在选账号和 Hosted 预扣前锁定原身份，仍检查当前资格/健康/协议，绝不靠换账号恢复；鉴权阶段仍可能提前读取模型映射元数据，不承诺所有数据库访问都晚于续接校验。
- latest-head ID 认领后即失效，不支持分支；未知、过期、跨身份或配置漂移明确失败，不把增量请求降级为 Prewarm。无显式 ID 的完整历史只在精确匹配时复用。
- `Resume` 查找的是已保存线程，不能作为临时线程的续接前置；原临时线程不可重新 Attach 或接收新增输入时明确失败，不重建、不重放。
- 推荐 Responses 使用 `previous_response_id` 加 delta；除桌面 namespace 桥接的逐输出条目格式外，多工具或正文加工具的 full-output replay 可能因 canonical 分组差异不匹配。自产 reasoning summary 条目不宣称可完整重放。
- TTL/取消释放本地 Attach 与内存；已知 turn ID 时尽力发送有界 `InterruptTurn`。关闭本地连接不能证明远端取消成功。
- Prewarm 已成功但 AddUserMessage 回执丢失时可能不知道 turn ID：返回结果未知，不猜 ID、不自动重发、不调用未经证实的 ArchiveThread。
- 上述禁止重发指 Gateway 应用层重试与回退；共用 HTTP 客户端对明确未被服务端处理的底层协议拒绝仍使用既有安全重试策略，不宣称所有网络层重发均被关闭。
- 进程重启丢失全部续接状态，显式 ID/工具结果返回明确错误，绝不回放工具以“恢复成功”。本轮不新增跨进程/跨副本续接；同一会话须命中同一 Gateway 进程。

## 配置与使用

1. 同机桌面控制台添加并保存 **Dots** 服务商 → **添加账号** → **用 ChatGPT 登录** → 点击 **通过 ChatGPT 登录**。授权管理端敏感操作后，Gateway 自动打开浏览器；在浏览器登录并授权，无需查找文件或复制 Token。
2. Gateway 在 `127.0.0.1:1455` 接收回调并自动保存到 Dots 账号池；端口占用会明确报错。打开浏览器失败时可点击授权链接，保存失败时可点击 **保存到凭证池** 重试。远程 Web 控制台不承诺本机自动回调，可使用手动回调备用入口。**备用：导入凭据** 保留选文件、粘贴 JSON 和手动 Token 流程。
3. 模型可先留空。重新打开该账号，点击 **拉取模型**，然后保存模型列表；若明确知道模型 ID，也可直接手填。OAuth 保存不请求 Codex 模型，也不证明 Dots 账号资格或真实调用成功。

本渠道浏览器 OAuth 尚未完成真实账号验收，不自动续期。真实材料只在本机操作，不要发到聊天或提交版本库。
已有账号可在控制台读取 ASB 目录；编辑身份或密钥后须先保存，不能把新旧凭据拼接探测。实时目录读取受管理认证、敏感信息授权及配置修订边界保护；普通模型分级入口只使用已配置模型，不触发 ASB 请求。

示意配置（仅占位符；不要把真实密钥写入版本库）：

```yaml
providers:
  - id: dots
    preset: dots
    adapter: dots_compatible
    protocol_profile: dots
    base_url: https://codex-cloud-backend.chatgpt.com
    auth_mode: dots_access_token
    explicit_credentials_only: true
    credentials:
      - id: dots-account
        api_key: REPLACE_WITH_EXPLICIT_ACCESS_TOKEN
        supported_models: [EXACT_ACCOUNT_MODEL_ID]
        headers:
          ChatGPT-Account-ID: OPTIONAL_ACCOUNT_ID
```

## 验证边界

2026-12-10 第二阶段工作树验证：

- 最终 `runtime-defaults` 定向 `nextest` **323/323 通过，6673 项未选中**（run ID `5c56d566-f21d-4029-bdf6-81f341ca82e6`）；覆盖 Dots、call_flow、protocol_resolution、implementation_lines、preset、caller scope 及直接受影响的共享图片校验路径。原第一阶段失败夹具和本轮发现的路由阶段校验顺序问题均已修复并复验。
- 本轮前端 Dots 用例与既有相关回归已运行；最后的导入撤权修正有 17 个唯一相关用例通过证据，最终 TypeScript 类型检查通过。重叠运行不累加为唯一用例总数。
- `cargo check --lib --no-default-features` 及仅启用 `line-dots-cloud-session-api` 的独立编译探针通过；据此修正了共享图片模块的 feature 接线。feature-off 专用单测未执行，不以编译探针代替。
- Dots manifest、全量格式检查、权威有效行数门禁通过；随后窄修另通过增量格式/快速行数检查。权威检查 6685 文件，超过 500 有效行的受管源文件为 0。任务范围 diff/UTF-8 无 BOM 检查通过。
- 本机内存先前不足，按用户授权使用 Windows 笔记本 `lan-laptop`（`CODE`）。内存释放后本机复用已有缓存完成上述测试；笔记本私有 Rust/MSVC/Node 工具链完成 **desktop devtest** 编译/打包，成功操作耗时约 48 分 48 秒（首次冷构建，不代表热增量耗时）。全部热资源位于其 C: 项目根，未修改系统虚拟内存或终止其他项目。
- 构建源为 HEAD `73c8c73d19d2555781f73a1bd266330dfbe5978d` 加未提交改动的受控快照，共 7087 源码文件；明确省略 889 个 tracked 运行数据/截图等输出，不冒充完整本机脏树复制。源码回执 SHA-256 为 `014eb1291e512f361d118e13a14f71291a311604187b031dd120e083c0c890c5`，包内 source fingerprint 为 `d873e8443d9961e47904e291f0c31bac1a717c84353cfe3d0e0f678f9430e20a`；回传后再次独立核对 Git 清单与全部源码字节通过。
- 手测包：`C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-20261210-01`，`buildKind=devtest`、`edition=desktop`，不是正式 Release。回传 ZIP 位于仓库 `.tmp/dots-delivery/gateway-devtest-dots-20261210-01.zip`，56,009,498 bytes，SHA-256 为 `21d30ac0d49996ac70c9ea713361b6e082969731377fd29e67638bb07145178c`。远端/本机全 ZIP 摘要一致，3384 个文件逐一与远端构建回执一致，manifest、构建凭据及完整性 smoke 均通过；未使用 `-LaunchUi`。
- 本机另以独立临时数据目录、随机回环端口执行打包后端隔离启动：SQLite 启动/重启、余额持久化、失败退款、密钥轮换及 drain 通过；`modelCalls=0`，零 Redis/PostgreSQL 连接，所有测试进程已退出，未创建包旁 `.ng`。汇总证据为仓库 `.tmp/dots-delivery/acceptance.json`，传输工具另有 12 项轻量契约测试通过。
- 以上交付回执文字是在构建后补入本合同；包内源码指纹对应此前冻结快照，不声称该包包含这段最终验收文字。未因纯文档回执再次编译。

### 浏览器一键登录交付（2026-12-10）

- 复用现有 OAuth 框架，Dots 独立保存账号，不拉取 Codex 模型、不保存 refresh token。前端自动打开浏览器、轮询回调并尝试保存一次；文件导入仅作为备用。
- 定向后端 `nextest` **118/118 通过，6882 项未选中**（run ID `b2d092ab-c5fb-492a-b7ec-78ea237524e6`）；前端面板 **24/24**、实际账号弹窗接线 **5/5** 通过。覆盖取消与迟到回调、权限恢复、切换服务商、保存重试及身份与令牌准入。TypeScript、`cargo fmt --all --check`、权威有效行数门禁和范围内 `git diff --check` 通过；6689 个受管文件中超过 500 有效行的文件为 0。
- Windows 笔记本 `lan-laptop` 完成 **desktop devtest** 增量构建与打包，操作耗时约 13 分 54 秒。交付目录：`C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-oauth-20261210-01`；不是正式 Release，保留旧包，未切换运行实例。
- 受控快照为上述 HEAD 加未提交改动，共 7091 源码文件；源码回执 SHA-256：`e4b054f99d6d99d444ada645837316104619e2c6851357a164408b6de11544e2`。构建前后远端来源校验、回传后的本机源码独立核对均通过。
- 回传 ZIP 共 56,030,812 bytes，SHA-256：`4112328101d6fe06a27cae77ddcfd19fe8464e67ca57dd79c4afbe06de03a2c0`；3384 个文件逐一与远端构建回执一致，解压前校验路径和链接边界，解压后再次核对哈希，本机包完整性 smoke 通过。`gateway-ui.exe` SHA-256：`248e0da300104787ccfbe7b05911fc707de88906dd7248ce94bc2707ea5863b6`。
- 本新版未执行 `-LaunchUi`、真实浏览器账号授权或上游请求，也未重跑旧包的隔离存储启动验收；没有创建包旁 `.ng` 或修改真实凭据。原始构建与回传证据在 `.tmp/dots-delivery/gateway-devtest-dots-oauth-20261210-01.zip.receipt.json`。本节交付记录在冻结构建后补入，不声称包内来源包含本节文字。

### `gpt-6-astra` 双账号真实请求复验（2026-12-10）

- 旧版收到带 `startedAtMs` / `completedAtMs` 的正常条目时误报 `dots_item_unsupported`。当前工作树接受这两个生命周期元数据字段，仍拒绝未知或多载荷条目；本轮使用包含修复的隔离 `debug` 后端，不是手测包或日常实例。
- `/v1/chat/completions`：一个账号普通 JSON 与 SSE 均返回 `HTTP 200` 和 `DOTS_OK`；SSE 收到 `finish_reason: stop` 和 `[DONE]`。响应与 SQLite 审计的输入、输出及总 token 数一致。审计确认两次均命中指定账号、仅尝试 Dots 一次，无跨服务商回退；独立执行模型身份未获证实。
- 账号 `dots-1` 曾直连上游收到 `DOTS_OK` 与 `TURN_STATUS_COMPLETED`，不等于通过 Gateway。隔离后端实测该账号普通请求两次 `HTTP 429`（定向复查未收到可用的重试秒数，未再发流式请求）；此前流式虽收到 `HTTP 200`，但连接在真实终态前中断，审计为失败。不能据此判定账号无模型权限或额度已耗尽。
- 脱敏回执：`target/provider-evidence/dots-astra-dual-account-20261210-143302.json`、`target/provider-evidence/dots-astra-dots-1-20261210-143540.json`；隔离临时 Key 已撤销，测试进程正常退出，临时数据已清理。未切换日常实例或更改其账号配置与数据库。
- 同一修复版复测：可用账号连续通过三次连通性请求（普通两次、流式一次）；随后原样发送「法国的首都在哪里？」，`HTTP 200` 返回「法国的首都是巴黎。」。四次均命中该 Dots 账号，仅一次路由尝试；`dots-1` 再次返回 `429`，停止该账号本轮请求。回执：`target/provider-evidence/dots-astra-paris-20261210-144001.json`。

### 函数工具与续接修复的隔离复验（2026-12-10）

- `runtime-defaults` 的 Dots 定向 `nextest` **90/90** 通过（run ID `b25411ee-4994-43e7-a44d-21829c73fb39`）。API devtest 包完成编译、来源与完整性校验，目录为 `C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-tools-20261210-170423`；不是正式 Release。
- 使用包内 `gateway.exe` 在独立回环端口和 SQLite 启动，只启用 `dots-2` 的账号副本。**11/11 场景通过（16 个 `HTTP 200`，1 个预期 `HTTP 400`）**：Chat Completions 和 Responses 各自的 JSON/SSE 函数工具往返均返回客户端提交的随机码；Responses JSON/SSE 只发送 `previous_response_id` 和新增输入均保留上下文。另通过 JSON Schema、PNG 输入、完整历史及非法参数拒绝，原样问法国首都得到「法国的首都是巴黎。」。
- SQLite 审计与 17 条请求逐一匹配，只命中复制的 Dots 账号，每条仅一次路由尝试、无回退。临时 Key 已撤销，测试进程正常退出，临时数据已清理；日常路由文件字节未变，未恢复其账号开关。脱敏回执：`target/provider-evidence/dots-astra-tools-isolated-20261210-170423.json`。

### 桌面默认兼容模式复验（2026-12-10）

- Dots 与 Responses 定向 `nextest` **187/187** 通过（run ID `91a753fb-63c4-4552-8dc5-a5c3ce42bf9d`）。API devtest 包完成来源与完整性校验，目录为 `C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-compat-20261210-205013`；下列复验使用包内 EXE，未显式打开兼容开关。
- `dots-2`：`gpt-6-astra` JSON 回答「巴黎」；namespace 函数 SSE 全量历史回填、纯文本 custom 保留原字符串并经 `previous_response_id` 流式续接均通过。实际安装版 Codex app-server 的 `gpt-6.2-sol` 流式桌面请求带原生 namespace、grammar 和 `reasoning.encrypted_content` 请求项，收到完整的「巴黎」回复。`gpt-6-astra` 桌面流中允许测试限定的 `functions.exec` 算术调用，已观察到 app-server 回填 `custom_tool_call_output` 和 `781821`，随后收到最终答案；下一用户轮也正确重复该值。未知 include 和 grammar 各预期返回一次 `400 dots_unsupported_request`。
- `dots-1`：独立网关请求命中指定账号后收到上游 `429`，未继续该账号的工具场景。审计未观察到跨账号/服务商回退。两个临时 Key 均撤销，进程正常退出并清理数据；未更改日常路由或切换实例。脱敏回执：`target/provider-evidence/dots-compat-dual-20261210-205013.json`。此段为出包后补记。

### 工具失败续推复验（2026-12-10）

- 隔离 API devtest `gateway-devtest-dots-tool-recovery-20261210-221047` 只使用 `dots-2`：5/5 场景通过，9 个 `HTTP 200`、1 个预期 `409 dots_tool_results_mismatch`。Responses 函数 JSON/SSE、namespace custom SSE、Chat 函数 SSE 均在明确失败回填后返回随机恢复码；错误类型纠正后仍能续接，独立问答返回「巴黎」。
- SQLite 审计全部归属 `dots-2`，每条仅一次路由尝试、无回退；临时 Key 已撤销、测试进程正常退出、私有数据已清理。未启动手测 UI 或切换日常实例。脱敏回执：`target/provider-evidence/dots-2-tool-recovery-20261210-221047.json`；指令位置诊断：`target/provider-evidence/dots-required-wire-20261210.ndjson`。此段为出包后补记。

### 托管 `web_search` 隔离复验（2026-12-10）

- Dots 与 Responses 定向 `nextest` **139/139** 通过（run ID `853b5190-3dc7-4b85-b8f3-73cdad87b7fe`）；API devtest `gateway-devtest-dots-web-search-20261210-230409` 完成来源与完整性校验。
- 包内 EXE 隔离运行，使用真实 `dots-2` / `gpt-6-astra` 和回环搜索夹具。**4/4 场景返回 `HTTP 200` 并完成**：强制搜索 JSON 与自动搜索 SSE 均在最终正文使用了夹具独有的随机码，验证了来源和引用；无 `search` 权限时 SSE 报告工具失败但正常完成推理；纯文本问答仍返回「巴黎」。
- SQLite 审计确认四次推理仅命中 `dots-2`、各一次尝试且无回退，两次授权搜索独立留痕；回环搜索只收到查询和自身的凭据，未收到聊天上下文。两个临时 Key 均已撤销，测试进程正常退出，私有数据已清理，日常路由未变。未联调公网搜索商或桌面引用显示。脱敏回执：`target/provider-evidence/dots-2-hosted-search-20261210-231452.json`。此段为出包后补记。

回环测试只覆盖代码与合成协议，multipart 用例只证明 Request→提取→归一化→Dots 准入，不冒充完整 HTTP router/pipeline 验收。尚未实测真实生图、目标编码客户端“读文件 → 改代码 → 跑测试 → 最终回复”或日常实例部署复验。
