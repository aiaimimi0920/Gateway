# Dots / Codex Cloud 渠道合同

## 定位与证据

- 厂商：OpenAI；产品：Codex Cloud / Dots；接入渠道：用户显式提供 Access Token 的 **ASB 私有线程 RPC**，以及独立的 Codex Images HTTP 产品。
- Gateway 标识：preset/profile `dots`，adapter `dots_compatible`，auth mode `dots_access_token`，feature `line-dots-cloud-session-api`。
- 本渠道不是普通 OpenAI API、既有 Codex `/responses` 或网页 Dot 分享链接；与现有 ChatGPT 账号池分开配置。
- 当前状态：**真实请求通过（有限场景）**。独立 `49953` 已运行桌面跨对话上下文、历史图片来源校验及 RPC 错误检查修复包。原图片矩阵仍有缺图、历史重看和输出形状失败，原工具文本联合验收及早前 SSE 中断根因也未解决。**原生工具图片未修复，不能宣称全面稳定，未部署日常 `4200`**。当前账号为用户确认的新登录账号副本，历史 `dots-2` ID 不再代表当前账号；`dots-1` 副本保持禁用。请求模型名和路由别名不证明实际执行模型身份；本地回环夹具、单次线上成功和账号目录均不能证明稳定可用、额度免费或平台支持该私有接口。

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
  └─Attach → AddUserMessage                  原临时线程新 turn；默认仅发送末尾新增用户输入
      └─显式图片桥 + 精确完整历史             从本次入站历史重送已确认桥送的工具图，再发新增用户输入
```

使用 Gateway 现有凭据密封存储、五阶段管线、候选调度、审计、限流、canonical 响应转换，不启动 Node/CLI/browser worker，也不新增数据库表或重写既有数据。
普通冷启动多轮历史是明确的文本投影，并非 ASB 原生角色历史导入；图片作为原生输入附加。已认领的会话默认只发送新增输入；显式图片桥的完整历史续轮另按下述契约重送工具图片。工具往返保留同一活动 turn，不重放已执行工具。

## 能力与明确拒绝

- 支持 Chat Completions / Responses 文本和客户端 function 工具；工具别名为 `gateway_tool_<index>`，避免与云内置工具同名。
- JSON 与 SSE 共用同一执行状态机；**SSE 原生增量转发**，读取上游与消费下游由同一个流驱动，不使用后台无界生产队列。晚到失败以流错误结束，不能撤回先前已发的文本；没有真实终态时不合成成功。
- Chat `stream_options.include_usage` 接受布尔值，仅 `true` 发送独立用量帧；仅限流式请求。内部用量不依赖公开帧的订阅开关：仅在已验证的最后一帧交付时发布真实计数，缺失仍未知，终帧前取消或流失败不发布成功用量。最外层交付 `[DONE]` / `response.completed` 时完成本地结算，不要求客户端再次读取 EOF；该语义不等于客户端应用层已确认收到所有字节。
- HTTP 200 内的迟到 ASB 错误保留结构化逻辑状态及失败分类，与已观测到的 HTTP 状态分开审计；NDJSON 顶层及 `result.error` 均立即处理，保留同层状态，不能把嵌套失败当心跳后误报 EOF/超时。JSON 编码 message 不应丢失外层有效状态。流错误摘要使用固定标签，不持久化任意上游 code；本地取消或截止不继承供应商错误，也不按部分用量结算。
- 聊天图片输入只收 PNG/JPEG data URL：每请求至多 4 张，单张解码字节至多 1 MiB、总计 2 MiB，完整有界解码；拒绝远程 URL、动画 PNG、未映射的 detail。普通消息与工具结果分别映射原生 image/inputImage，不转换为描述文本。**普通 JPEG 输入已通过真实对照；原生工具图片仍不可见，默认关闭的显式兼容桥通过即时 JPEG/PNG 识图，但联合语义验收仍有失败**，不能据此声明默认配置或全部图片场景可用。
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
- 客户端明确报告失败（Chat `role:"tool"` / Responses `*_call_output` 的布尔 `is_error:true` 扩展，或 Responses 工具回填 `status:"incomplete"` / `"failed"`）时，错误内容作为动态工具结果 `success:false` 送回原线程、原 turn。无错误正文（包括空字符串、空数组、仅含空文本块）时使用固定失败说明，仅修改出站内容，不改写历史指纹或成功空输出。不根据普通文本中的 `error` 等字样猜测执行结果。丢失／错误类型的回填组仍返回可纠正的 `409`，不消费待续状态，也不捏造缺失的工具结果。
- 已注册且线程／回合明确匹配的 ASB 工具调用若参数包络无效，网关用 `success:false` 回复原服务器请求，让模型在当前回合修正或继续；不向客户端公开坏调用。每回合最多三次自动失败回复，未知工具、未知命名空间、审批请求及不匹配的事件仍明确失败。
- 用量只取上游明确返回的计数；缺失为未知，不用字符估算或补零。聊天公开 `model` 是请求路由别名，不是模型身份证据；JSON 与 SSE 均校验上游声明冲突，但当前仅 JSON 向管线登记真实模型声明，SSE 审计身份保持未知。独立 Images 仅投影上游显式返回的 `model`，缺失不合成。
- 普通无工具终态使用最后有效的 `tokenUsage.last`；工具链中该字段可能回放前一步快照，且累计字段语义未证实，因此暂停及最终续接响应均保持用量未知，避免重复计量或把最后一步冒充整轮。
- 已声明的动态函数可携带 `itemStarted` / `itemCompleted` 生命周期通知；仅识别其身份，不从通知生成调用、消费工具结果或执行云端工具。真实调用仍以 `serverRequest.itemToolCall` 为准，未声明、未知或云内置工具继续明确拒绝。

### Codex 桌面 Responses 默认兼容模式

- 默认开启，无需环境变量。启动时显式设置 `GATEWAY_DOTS_DESKTOP_TOOL_BRIDGE=0` 可恢复严格模式；兼容只影响 Dots 的 Responses。
- 接受顶层 `tools` 和一个 developer `additional_tools` 声明中的 namespace。非 strict、非 deferred 的 JSON `function` 保留参数 schema；同一短名可出现在不同命名空间，重复声明拒绝。ASB 使用独立别名；Gateway 在 JSON/SSE 恢复原 `namespace`、短 `name` 和 `call_id`。
- 顶层纯 `custom` 声明及仅含 `custom_tool_call` / `custom_tool_call_output` 的历史，同样必须经过保留 Responses 语义的路由守卫，不能落入普通转译候选。Responses 函数历史的 `arguments` 可为字符串或对象；对象按既有归一化规则序列化后参与精确历史校验，不忽略参数值、不承诺任意 JSON 文本等价。custom `input` 仍只接受原始字符串。
- `custom` 支持纯文本，以及已抓取并固定 SHA-256 的 Codex 桌面 `functions.exec` Lark 语法。后者接收非空源文本：其完整 grammar 的 `plain_source: SOURCE` 分支定义了这个语言。通过单一 `{"input":"..."}` 字符串包络注册并在返回前检查，按 `custom_tool_call` 和独立 SSE 事件逐字节还原，不宣称 ASB 原生受约束解码。网关不执行这些客户端工具或源文本；未知 grammar 不出站。
- 用同一调用方、账号、凭据、模型和工具声明续接。全量回放需匹配历史指纹；显式 `previous_response_id` 支持增量回填。回填类型必须匹配 `function_call_output` 或 `custom_tool_call_output`，且同一批 `call_id` 必须齐全，结果仅送回原线程、原活动 turn 与原服务器请求。
- Chat 和默认兼容模式的 Responses 接受 `parallel_tool_calls:false`。每个暂停批次最多公开第一个有效调用；其余已注册且身份明确的调用收到同一回合的失败结果，计入上述恢复预算。这不是对 ASB 上游调度的承诺。
- `reasoning.context:"all_turns"` 和 `include:["reasoning.encrypted_content"]` 使用进程内的 ASB 线程维持上下文，不返回伪造的加密推理，也不支持导入外部推理条目。Gateway 自产公开摘要的回放见下文；不把摘要降级为普通正文。`prompt_cache_key`、`client_metadata` 有界校验后只在兼容入口接纳，不转发、不用于鉴权、路由、会话绑定或计量。`text.verbosity` 的 `low`/`medium`/`high` 是出站提示，不是 ASB 强制参数；`text.format` 的结构化输出约束独立保留。其他未知控制字段、未支持的工具或媒体仍明确拒绝。
- 接受 Codex 桌面 `/goal` 上下文：无 `call_id`、带 `fco_` UUID 和非空文本 `output` 的 `agent.goal_objective` 条目。可选的[目标回合元数据](../codex-wire-fidelity.md#原生压缩与窗口续接)只用于结构校验，不作为工具结果发送。桌面跨对话消息 `codex_app.send_message_to_thread` 仍限五字段 `function_call_output`，且文本限 1 MiB，符合 `<codex_delegation>` 包裹来源线程 UUID 和非空 `input` 的结构。识别结构不证明发送者身份，不从该 UUID 查找或绑定会话。
- 两种独立上下文在 Dots 兼容模式下均为用户级文本，不提升为开发者指令，不参与调用配对，不执行工具。带桌面工具声明或历史的原生 Codex 路线则原样保留这些条目，不补造关联或重写成普通消息；其他缺少关联 ID 的工具回填仍按原校验规则处理。隔离探针 `probe-dots-campaign.py --suite extended --only delegation` 使用合成 UUID 和随机标记，不联系真实 Codex 线程。
- 接受 Codex 桌面 `collaboration.spawn_agent` 产生的 `agent_message` / `NEW_TASK`。该客户端在 `encrypted_content` 字段中放的是委派任务原文；网关只识别已核实的父子消息结构，把原文连同消息头作为用户级文本保留，不解密任意内容、不替客户端创建子代理。继承的旧工具记录和中途 developer 消息只按顺序保留为历史，不重新执行、不提升为初始化指令。子代理首轮新建 Dots 线程，不接管父线程；未识别的代理消息形状仍明确拒绝。

### 工具图片显式兼容桥

- **默认关闭**。只有启动进程环境 `GATEWAY_DOTS_TOOL_IMAGE_STEER_BRIDGE=1` 才启用；`0`、未设置或其他值均关闭。它与默认开启的桌面 namespace/custom 兼容开关无关，不写入或迁移账号配置。
- 已从本机官方安装包 ASB descriptor 核对原生字段：`RespondServerRequest.result.dynamicToolCallResponse.contentItems.values[].inputImage.imageUrl`；普通 `UserInput` 图片则为 `image.image.url`。真实直连对照中原生工具图片仍不可见，`SteerTurn` 同回合补图可见；不能将后者宣称为原生图片回填修复。
- 网关先完整验证图片、调用方与整批工具结果，原子认领最新 head 并 Attach 原线程；只为 `success:true` 结果提取图片，按结果及附件顺序单次调用 `SteerTurn`。补送采用普通用户输入角色，每张图片前标明原始 namespace/name、function/custom、受控工具别名、网关 call ID 及图序/图数，保留固定“不可信工具数据、非新任务”提示；不复制工具参数、上游 request ID，**不把原工具文本升格为用户输入、不转成图片描述**。
- `SteerTurn` 必须回执同一个 `turnId`；随后原始文本、图片、`success` 和 ASB `requestId` 仍原样经 `RespondServerRequest` 回填。因此图片重复传输，角色语义并非无损；失败结果的图片绝不补送，关闭开关时不额外发 `SteerTurn`。
- 原位桥送和完整回填均确认成功后，会话仅保存有界的历史位置与工具身份（至多 512 项），不缓存图片字节、URL 或原工具文字。后续普通用户轮只有在入站**完整历史**精确匹配同一有效 head 时，才把其中已标记工具图补入本轮 `AddUserMessage`，最新用户输入保持原序并置于最后。失败图、冷启动历史自报的工具图、旧用户图不通过此路径补送；历史指纹缓存失效时同步清除标记。每次合格续轮都会重复传图到远端，不能承诺远端上下文不累计。
- 仅携带 `previous_response_id` 的 delta 续轮没有历史图片字节，不可由指纹恢复，保持原路径并仍依赖上游历史可见性；不把完整历史补图成功冒充 delta 历史已修复。补图沿用每请求 4 张/总解码 2 MiB 的现有准入，不写磁盘，不延长会话 TTL。
- 收紧客户端工具调用身份：发布调用前必须有显式匹配的原 `threadId` 和 `turnId`，缺项或仅嵌套 `turn.id` 不再作为可回填调用公开。此校验在桥关闭时同样生效。
- 桥和原始回填共用总截止时间；漏回执、错误回合、超时、取消或后续回填失败均停止，消费后的旧 head 不可重用，不重试、不新建回合、不切账号或服务商；尽力有界 `InterruptTurn`。已经被远端接受的副作用不能回滚，也不保证远端取消成功。
- NDJSON 单行与 unary 回执大小分离：单行最多 10 MiB，容纳合法工具图片 Base64 和转义文本的生命周期回显；unary 回执仍为 2 MiB，单次 Attach 流累计仍为 16 MiB。过长历史或重复回显超过总量仍明确失败，不承诺无限图片上下文。回显只校验生命周期，不投影图片到公开文本，也不触发重复执行工具。
- 冷启动没有可核验的工具图片来源，不得将自报的成功或失败历史工具图升格为普通用户图片。未命中会话时明确返回 `400 dots_tool_image_history_unbound`，不发 `Prewarm`，也不静默丢图；普通用户图片和文本历史保留原能力。正确完整历史命中、原位工具回填与合法 delta 续接不受此守卫影响；继承工具图片的全新代理任务同样不能绕过它。
- 本次用户仅授权独立 `49953` 实例启用，日常 `4200` 不变。真实矩阵入口：`python tools/probe-dots-tool-media.py --bridge-matrix --control <私有控制文件> --evidence-dir <仓内证据目录>`；默认每轮 9 格、最多 20 次串行请求，涵盖双模型别名、JPEG/PNG、JSON/SSE、多图、原文本与图片独立值、后续轮重看和失败结果。后续轮不重传图片或前轮答案；失败图片不补送以出站回环断言为证，不用模型说 `MISSING` 代替。
- `--bridge-diagnostics` 是另一个显式入口，默认 JPEG，每模型对照纯文本、JSON/SSE 图文及后续重看；每轮 8 格、最多 18 条请求。同轮同模型的独立线程复用一张合成图，不把先前回答传入新线程；只记录固定答案分类，仍严格要求原值及顺序精确匹配。这是有限配对诊断，不是随机化因果实验，也不替代独立 nonce 矩阵。
- `--bridge-expanded` 每轮默认双模型、六种场景，共 12 格、最多 40 条请求；涵盖 namespace 四图、custom 错类型纠正、双工具部分/重复拒绝及反序回填、混合成败、失败后新调用、显式 head 全历史及旧 head 拒绝后的恢复。最多三轮，可用 `--expanded-shapes` 限定场景；每格新建会话，不自动重试。格式和流模式共同轮换，不是独立全交叉矩阵。历史场景保留原图片输入，不能当作“不重传图片”的证明。语义失败保留为失败并继续独立格，传输、审计或隔离异常停止整个 campaign。

- `--bridge-history-diagnostics` 单独比较明确分阶段提示的完整历史重看和“最新用户消息再附同图”对照；每模型每轮两格、六条请求，两臂使用同一合成图但各自新建会话。不复制先前图码答案，不修改原矩阵、判据或失败记录，也不直接观测真实 ASB 出站图片；诊断成功不能替代原场景验收。
- 普通冷历史拒绝专项由 `probe-dots-campaign.py --suite extended --only unbound-media` 执行：每模型覆盖 Chat/Responses、JSON/SSE、成败历史工具图共八条预期拒绝，并核对精确错误及审计；本地适配器一次尝试不等于向 ASB 发送过请求。

### 会话与截止边界

- 同一临时线程最多 4096 个用户回合，包含初始回合；达到上限后，新回合在消费 head、Attach 或 AddUserMessage 前返回 `409 dots_turn_limit`。最后一个回合仍可完成已发布的工具调用；用户可显式开始新会话，网关不自动重放或切换线程。
- 接收路径在处理已缓冲 NDJSON、排队增量及搜索返回后检查总截止时间，已到期返回 `504 dots_timeout`，不把 ready 终态当成成功。此约束不是客户端最后一帧的硬性交付时限；已经交付的成功终帧不会改判失败。
- Unary 回执与 Attach 在顶层和 `result` 层共用错误检查。非空 `error` 或单独出现的失败 `code` 都在读到时终止处理，保留同层状态并走既有有界清理；`error:null`、`code:0/"OK"` 本身不改写成功回执。不递归扫描通知或工具参数中的业务码。此保护以回环为证，不将假设的上游包络当作真实事故根因。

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
- 活动及缓存会话共用 64 个配额；工具暂停 TTL 120 秒，已完成会话 TTL 10 分钟，容量不足可淘汰最老已完成会话但不挤掉待工具状态。缓存保留 canonical 历史 SHA-256；显式图片桥另留有界位置/工具身份标记，不保留完整历史正文/图片。
- 状态绑定 caller、provider、credential、token、Account ID、模型及发送策略；完整工具结果整批校验后原子认领。路由在选账号和 Hosted 预扣前锁定原身份，仍检查当前资格/健康/协议，绝不靠换账号恢复；鉴权阶段仍可能提前读取模型映射元数据，不承诺所有数据库访问都晚于续接校验。
- latest-head ID 认领后即失效，不支持分支；未知、过期、跨身份或配置漂移明确失败，不把增量请求降级为 Prewarm。无显式 ID 的完整历史只在精确匹配时复用。
- `Resume` 查找的是已保存线程，不能作为临时线程的续接前置；原临时线程不可重新 Attach 或接收新增输入时明确失败，不重建、不重放。
- 推荐 Responses 使用 `previous_response_id` 加 delta。JSON/SSE 均按实际公开输出顺序记录 Responses 历史指纹，支持自产 `reasoning/summary_text` 连同 namespace/function/custom 调用的完整回放；摘要内容、ID、顺序及所在历史位置必须与同一调用方的有效线程精确匹配。只认形状不证明来源；篡改、跨身份、过期、重启丢失状态及带摘要的代理分叉均零发送拒绝，不新建线程重放，也不消费尚可纠正的 head。摘要回放独立于桌面工具兼容开关，外部密文和 raw reasoning 仍不接受。
- 完整回放最多 256 条摘要、摘要文本累计 1 MiB，并沿用消息及请求体上限；会话最多缓存 512 条历史指纹。公开输出不受较小的入站回放限额截断；指纹缓存满后仍正常交付终态，保留原 ASB 线程和 `previous_response_id` / 完整工具结果组的 delta 续接，但不能再校验该线程的全量历史。超过入站回放预算时同样应使用 delta，而不是删掉部分历史后伪装全量回放。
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

### 公开摘要回放修复与隔离复验（2026-12-11）

- 修复 Gateway 自产 `reasoning.summary` 在下轮被本地拒绝的问题：JSON/SSE 按公开条目顺序缓存指纹，全量回放仍绑定原调用方、凭据、模型和有效会话，不删除摘要或降级重建线程。路由泛错 `responses_native_tools_required` 不等同于 Dots 上游错误，也不能用事后的禁用账号快照解释用户最初遇到的故障。
- `runtime-defaults` 定向 `nextest` **401/401** 通过（run ID `0207183f-82fc-40b3-8558-2472a98d17de`）；覆盖摘要 JSON/SSE 多轮、namespace 工具回填、篡改/过期拒绝、严格模式及缓存容量边界。独立探针 **8/8** 离线测试通过；格式、有效行数、范围 diff 与 UTF-8 无 BOM 检查通过。未执行 feature-off 专用测试。
- API devtest：`C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-reasoning-20261211-01`，来源及包完整性校验通过；`gateway.exe` SHA-256 为 `5ce5e5352ea4069b907f474cb4feb73eb1a5ef6eb0a72488678094c1cda3b21a`。不是正式 Release，未替换日常实例。
- 原 `dots-2` ID 已不在当前配置；经用户再次确认，仅启用其指定新登录账号的隔离副本。第二轮真实 `gpt-6-astra` 的 JSON/SSE 各完成「namespace 工具调用 → 全量回填 → 下一轮全量续接」，**六次 HTTP 200、真实终态及随机码校验通过**；审计逐条确认指定凭据、一次尝试、无回退。两个模式均未返回非空公开摘要，因此探针按证据不足退出非零，**不宣称真实摘要回放或篡改负例已验收**；这些路径目前仅有上述本地回环证据。
- 两轮临时 Key 均已撤销、隔离进程正常退出、私有数据已清理，日常路由字节未变。脱敏回执：`target/provider-evidence/dots-reasoning-live-20261211-01.json`（短请求）及 `dots-reasoning-live-20261211-02.json`（JSON/SSE）。出包后仅调整独立探针输入并补记本段，后端源码及 EXE 未改动，不声称包内包含补记后的文档或探针。

### 工具语义与异常续接扩测（2026-12-11）

- 新增回归先复现两处兼容缺陷，再修复：纯 custom 请求未进入无损语义路由守卫；Responses 函数历史的对象参数在归一化后的历史匹配前被误拒绝。保留普通 function 路由、custom 原始字符串和非法参数的零发送拒绝。
- 扩展 `runtime-defaults` 定向 `nextest` **302/302** 通过（run ID `68592309-d8b2-45c1-9572-b1a1edb3e920`，6760 项未选中），其中新增 10 个测试函数。覆盖混合顶层/inline namespace、相同短名、对象参数回放及篡改、多工具缺失/重复/反序混合成败回填、两个同正文但不同摘要会话的交叉拼接、活跃流取消、已收到摘要 item.done 但未交付终帧时取消、同 turn 旧摘要重放去重。JSON/SSE 成功链路跨两种传输；负例不概括为双传输均已执行。
- 两份探针离线测试 **19/19** 通过；固定模型贯穿隔离路由、临时 Key、请求和审计。工具链探针每次最多 12 条请求，首个异常立即停止；真实摘要未出现时不假报摘要回放通过。SSE 验证工具 item.done、输入 done 与终帧一致，脱敏回执不存正文、参数、摘要或凭据。格式、权威有效行数门禁（6721 文件）、范围 diff 与 UTF-8 无 BOM 检查通过。
- API devtest `C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-expanded-20261211-01` 已通过来源及完整性 smoke；EXE SHA-256 为 `45adf93b674188b772c30f62cc98cdcb527b954b3d5bb3b70d82615578275c0a`，source fingerprint 为 `71920b15857039b4a19271bfcfc9a531ddf0c621ec59cb0d8be46e8c013598a6`。这是当前脏工作树的 API 手测包，不是正式 Release。
- 使用该包和用户指定账号的隔离副本，`gpt-6.2-sol`、`gpt-6-astra` 各通过两条四步工具链：混合 namespace 函数（首个调用参数转对象）、无 namespace 的纯 custom；均完成「首调用 → 全量历史明确失败回填后重试 → 成功结果 delta 回填 → `previous_response_id` 新用户轮」。**16 次 HTTP 200、真实 completed 终态、工具身份和随机码校验全部通过**，JSON/SSE 交替；逐条审计为指定凭据、一次尝试、仅 Dots、无回退。两模型的公开响应均未观察到非空摘要，故未执行真实摘要篡改与完整回放分支，不将本地摘要证据冒充真实通过。
- 脱敏证据：`target/provider-evidence/dots-expanded-sol-live-20261211-01.json`、`dots-expanded-astra-live-20261211-01.json`。两次临时 Key 均已撤销，隔离进程 exit 0、私有数据已清理；日常路由字节、账号开关和两个运行进程未改，包旁无 `.ng`。本段包与真实回执为出包后补记，未为纯文档再次构建；未部署或提交推送。

### 独立实例与并发、错误归因审查（2026-12-11）

- 按用户授权启动独立回环 `127.0.0.1:49953`，仅导入 Dots 服务商及两个账号副本，仅启用用户确认的 `vmjcv222@…` 账号；`dots-1` 副本仍禁用。数据位于仓内私有 `.tmp/dots-independent-20261211-01`，不得发布控制文件、Key、路由凭据或数据库。日常 `4200`、账号开关和数据不参与切换。
- 本轮修复五类代码缺陷：畸形 Dots 摘要逃逸续接守卫；容量竞争时误淘汰完成会话及释放后配额被抢；矛盾/缺失回合 ID 的终态错误被误归因；总时限超时误报 `502`（改为 `504 dots_timeout`，仍不重试/回退）；NDJSON 无换行空白尾部被误判坏包（真实终态前 EOF 仍失败）。不将这些机制直接归因为用户过去所有故障。
- `runtime-defaults` 的 Dots 定向 `nextest` **162/162** 通过（run ID `be47cee2-ab54-4349-a481-191bad0873c6`）；包含确定性交错配额回归、坏摘要不能跨服务商冷启动、回合归属验证、暂停时钟的 buffered/NativeEvents 超时及 InterruptTurn、空白尾行与坏 JSON 区分。超时测试不是公开 HTTP/SSE/审计全链路验收；feature-off 用例未在本轮执行。
- 四份独立探针的离线测试 **27/27** 通过。新增 `probe-dots-session-race.py` 最多七次请求、两并发、无重试；`probe-dots-existing.py` 在已隔离实例上进行有限场景复验，不停止或删除实例。并发审计使用严格一一多重集合匹配，核账号、模型、状态、协议、stream、尝试及回退，不以完成顺序假造请求 ID 关联；重复、缺失、额外审计均失败。
- 修前包实测：两个模型 Chat JSON/SSE 基线成功；`gpt-6-astra` 的两独立 head、同 head 并发认领、旧 ID 拒绝及各自后续上下文通过，五次 `200`、两次预期 `409`。畸形摘要负例明确未通过：前四次虽为 `400`，审计却记录一次适配器尝试；“前坏后好”返回 `409` 而不是形状错误 `400`。脱敏证据为 `target/provider-evidence/dots-independent-{baseline,race-before,invalid-before}-20261211-01.json`；不能把本段修前结果当作新包复验。
- API devtest `C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-independent-20261211-01` 完成来源和完整性 smoke；EXE SHA-256 为 `4f8a06bcb819d614d45a403a8a96c67f616027335ad752af41f7e1a694c380d6`，source fingerprint 为 `439c16a7cd066d761de9e991935c0d7a0d83f5ec4c279a86dac7b7d80c93cbae`。复用主 `target` 的本次 devtest 构建耗时 6 分 16 秒，不是正式 Release。格式、范围 diff、UTF-8 无 BOM 和权威有效行数门禁通过（6727 文件，无 >500 有效行源码）。
- 仅将独立实例 drain 后换为新包，确认旧 PID 已退出（未取到旧进程退出码，不记录为 exit 0）。新包共 **32/32** 请求及审计检查通过：`gpt-6-astra` / `gpt-6.2-sol` 各两次 Chat JSON/SSE 基线及七步并发续接，`gpt-6-astra` 八步混合 namespace / 纯 custom 失败回填、重试、成功 delta 和新用户轮，另六次 JSON/SSE 畸形摘要负例。合计 **22 次 HTTP 200、4 次预期 409、6 次预期 400**。22 次成功审计均为指定账号、模型、一次 Dots 尝试、无回退；十次负例全部 attempt=0、无服务商/凭据及 upstreamStatus。Chat token 用量三项与审计一致；修前两条基线用量也已补核。
- 证据汇总：`target/provider-evidence/dots-independent-final-20261211-01.json`（列出六份修后场景回执）。指定账号副本继续启用，独立实例保留运行；本轮临时 Key 已撤销并从 SQLite 回读确认，私有数据不删除、不打包。日常路由哈希及原两个进程身份未变，包旁无 `.ng`。本段包和实测回执为出包后补记，未为纯文档重编。
- 本轮真实响应仍未出现非空公开摘要，不宣称真实摘要回放通过；晚到 SSE 错误的公开业务错误帧、上游真实超时/坏包和目标编码客户端完整任务仍未验收。并发实测不是 64 槽满载压力测试，配额竞争修复以确定性交错回环测试为证。

### 多轮场景复验与隐藏用量修复（2026-12-11）

- 修前包先完成三轮双模型核心矩阵（18 组、102 次请求）及长历史、身份、批次、schema、取消专项。随后真实复现：Chat SSE 省略 `include_usage` 或设为 `false` 时，公开帧按约定没有 usage，但内部审计也丢失了上游实际计数。修复在原流上附加 `NativeEventsWithUsage` 计量句柄，不新增后台读取任务、不改变客户端公开字段；仍以真实终态及最后帧交付决定提交。
- Dots 定向 `runtime-defaults nextest` **215/215** 通过（run ID `396587d0-1082-47de-8ea0-09135cd1c09a`，6857 项未选中）。公共 Chat 路由→回环 ASB→SQLite 覆盖三种订阅状态与已知/未知用量，精确核对公开计数、审计和已知用量余额；另验终帧前 drop 不发布 usage。复用同一已构建测试二进制，发送管线 **147 通过、2 忽略**，流生命周期 **55/55** 通过；重叠用例不累加为唯一总数。探针离线 **48/48**、全量格式检查、权威有效行数门禁（6738 文件，无 >500 有效行源码）、范围 diff 与 UTF-8 无 BOM 检查通过。
- API devtest：`C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-campaign-20261211-01`；来源和包完整性 smoke 通过，增量构建耗时 **6 分 14 秒**。EXE SHA-256：`f88542ff449bf613b91a8a21df877fa4aef49937b212898d70b66726f700ecf4`；source fingerprint：`9aeb1f62a964c9a6f1e602ddaa1f7d4fdb2cfc3e64b06a0cfb7b0d323c47503a`。仅 drain 独立旧实例（exit 0）并换包到 `49953`；新 PID `41376`，日常进程 `4692/24092` 和路由保持不变。
- 新包分别执行 **三轮 × `gpt-6-astra` / `gpt-6.2-sol`** 核心与扩展矩阵，共 **60 组、318 次网关请求**：54 组非媒体场景全部通过，6 组媒体对照未通过。合计 `258 × HTTP 200`（其中 6 次主动取消）、`42 ×` 预期 `409`、`18 ×` 预期 `400`，不能把全部 318 次都称为成功上游推理。所有请求与只读审计一一匹配；成功及取消均归属指定账号、一次 Dots 尝试，无跨服务商回退。

| 新包场景 | 通过组数 | 请求数 | 验证内容 |
| --- | ---: | ---: | --- |
| Chat JSON/SSE 基线 | 6/6 | 12 | 正文、帧顺序、终态及公开/审计用量 |
| namespace / custom 工具链 | 6/6 | 48 | 明确失败回填、纠正、成功 delta、下一用户轮 |
| 并发续接 | 6/6 | 42 | 独立 head、同 head 竞争、旧 ID 拒绝及恢复 |
| 长历史 | 6/6 | 78 | 多轮 JSON/SSE、全历史篡改拒绝、原 head 纠正后续接 |
| 调用方/模型隔离 | 6/6 | 30 | 不同 Key 使用不同随机码、跨 Key/模型拒绝与原身份恢复 |
| 多工具批次 | 6/6 | 24 | 双调用、缺失/重复结果拒绝、反序完整回填 |
| 嵌套 schema | 6/6 | 12 | Chat/Responses 输出精确匹配；不单独证明强制解码 |
| usage 三态 | 6/6 | 24 | 三种公开帧约定、内部真实计数、非流式选项拒绝 |
| 取消恢复 | 6/6 | 18 | `response.created` 后断开、cancelled 审计、旧 head 拒绝、新请求恢复；不证明远端取消确认 |
| 同图及工具文本对照 | 0/6 | 30 | HTTP/终态及审计均有效，但工具结果正文不符合预期 |

- 媒体对照使用同一张随机四位码 JPEG、独立线程和相同工具定义：普通 Responses 图片 **6/6** 精确识别，工具图片 **0/6**，并非收到 `200` 就算通过。同组数组文本结果 `gpt-6.2-sol` **3/3**，`gpt-6-astra` **0/3**。再补 12 次诊断：Astra 在中性工具名、四位文本提示下，字符串/数组结果均未通过；换成一般“secret text value”提示后，两模型的数字/带前缀字符串均通过。现有证据不能把文本失败归因于数组转换，也不能把图片失败直接归因于 `imageUrl` 拼写；未获得可核验的 ASB 工具回填 descriptor，因此未猜改 wire 或把图片降级成文本。
- 探针无自动重试、最大并发 2，持续检查真实终态、固定账号/模型及无回退；请求超时受共享 campaign 截止时间限制，清理窗口独立保留。固定端口还核对监听 PID/EXE。临时 Key 有一小时失效兜底，正常结束逐条撤销并从 SQLite 回读，本轮所有 campaign 标签共 **26 个 Key 均为 revoked**。独立实例保留，包旁无 `.ng`，未修改原账号和日常数据。
- 汇总：`target/provider-evidence/dots-campaign-final-20261211-01.json`；主矩阵位于 `dots-campaign-core-after-20261211-01/`、`dots-campaign-extended-after-20261211-01/`，文本诊断为 `dots-text-result-{control,diagnostic}-after-20261211-01.json`。修前隐藏用量反例为 `dots-campaign-usage-before-20261211-01/`，修前两轮同图对照为 `dots-campaign-media-contrast-20261211-01/`。证据只保留分类和审计元数据，不落盘图片、正文、工具结果或凭据。
- 这些是有限场景复验，不是长期稳定性保证；工具图片与特定工具提示下的语义不稳定仍未解决，真实非空摘要仍未出现，完整目标编码客户端任务和日常部署均未验收。本段是出包后补记，未为文档再次构建；未 commit/push。

### 流终态结算与错误归类修复（2026-12-11）

- 修复四类确定性缺陷：Chat `[DONE]` 交付后直接 drop 被误记取消及退款；明确失败的空字符串／空文本块未生成固定工具错误说明；嵌套 RPC 包络、无效状态字段及 JSON 编码 message 丢失真实状态；迟到流错误在最终审计和账号模型记录中丢失结构化分类。最后一项只持久化固定分类／类型与数值状态，Dots 流诊断使用固定标签，避免任意上游 code 进入摘要。取消、预算截止和已标记的原生传输错误保留原中性边界，不扩大为全局网络反馈重构。
- 最终 `runtime-defaults nextest` **406/406** 通过（run ID `983ea7bf-6d7e-45b5-8172-addce76a2346`，6676 项未选中），覆盖 Dots、发送／终结管线、请求预算和流生命周期。新增公开路由→回环 ASB→SQLite 用例验证三种 usage 订阅下终帧交付结算、终帧前取消退款、迟到 429 分类及不按部分用量收费；恶意 code 外形字符串不得出现在流审计中。另锁定显式状态优先、原始 JSON carrier 不回显，以及空失败正文只修改出站内容而不改写历史。出站 RPC 的固定工具失败文本由回环断言验证。
- 探针离线测试 **53/53** 通过；`cargo fmt --all --check`、权威有效行数门禁（6742 文件，无 >500 有效行源码）、任务范围 diff 与 UTF-8 无 BOM 检查通过。最终测试日志为 `target/provider-evidence/dots-lifecycle-final-tests-20261211-01.log`。
- API devtest：`C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-lifecycle-20261211-01`，来源与包完整性 smoke 通过，本次增量编译 **6 分 02 秒**。EXE SHA-256：`0a6c00d8c7c8df57ede8578882fea171abe1df4228cb818f262e08847b1d6b26`；source fingerprint：`77de7cce648e11ccc455afa7d8726e7a6db125681fe27185ac94182875e7eb6d`。仅 drain 独立旧实例（exit 0）后换包至 `49953`，PID `34544`；不是正式 Release，不含桌面管理 UI。
- 新包专项 **三轮 × 两个模型别名，共 90 次 HTTP 200** 全部 completed 且逐条审计匹配：18 次 Chat 在完整 `[DONE]` 后立即关闭 socket，不再读取 EOF，涵盖 `include_usage` 的 true／false／省略；18 条审计均保留真实用量，公开计数存在时精确对账。另 24 条三步工具链、72 次请求覆盖省略 output、空字符串、空数组、空文本项，均经过原调用失败回填→新调用 ID 重试→随机 marker 成功回填，JSON/SSE 交替。真实 TCP 用例只证明客户端不再读 EOF，不证明服务端此前从未 poll EOF；交错时序由确定性单测补充。
- 追加双模型聊天、namespace/custom 工具链、并发续接与提前取消恢复 **40 次** 复验。新包总计 **14 组、130 次请求**全部符合场景预期：`124 × HTTP 200`（其中两次预期主动取消）、`6 ×` 预期 `409`；审计为 122 completed、2 cancelled、6 failed。不得将预期拒绝或取消算作成功推理。所有请求与审计一一匹配，已发送请求均为指定账号的一次 Dots 尝试，无跨服务商回退。
- 预检曾捕获日常路由相对上次隔离基线发生变化；只读确认指定账号材料与副本一致，保留日常配置及旧基线后记录本轮新基线。新基线后全程未修改日常路由，日常进程 `4692/24092` 身份未变。当前三组 campaign 新建五把临时 Key，均撤销并只读回验；隔离库历次 campaign Key 共 31 把全部 revoked。独立实例保留，包旁无 `.ng`，未修改原账号。
- 汇总：`target/provider-evidence/dots-lifecycle-final-20261211-01.json`；专项、核心与取消回执分别位于 `dots-lifecycle-live-20261211-01/`、`dots-lifecycle-core-live-20261211-01/`、`dots-lifecycle-cancel-live-20261211-01/`。迟到 RPC 错误与错误码隐私以回环测试为证，没有人为制造真实上游限流；工具图片问题仍未解决，本轮没有重复未改 wire 的图片测试。真实非空摘要仍未出现，完整目标编码客户端任务和日常部署仍未验收。本段为出包后补记，未为文档再次构建；未 commit/push。

### 工具图片显式兼容桥与隔离复验

- 用户明确接受“保留原工具结果、同回合以普通输入角色补送真实图片”的兼容代价，仅允许独立实例启用。实现见上文合同；不删除原图片、不复制原工具文本到用户角色，不把图片转描述，不重放已消费的 head。原生 `RespondServerRequest` 同图对照仍失败；早期直连 `SteerTurn` 成功实验的原回填是纯文本，不能冒充本次保留原图文的 Gateway 验收。
- Dots `runtime-defaults nextest` **183/183** 通过（run ID `d1f6615b-110d-40e6-b49a-9234987267b1`，6910 项未选中）；覆盖开关、完整批次、JSON/SSE、原结果逐项保留、显式线程/回合关联、失败图片跳过、错/漏回执、超时/取消及旧 head 不可复用。两张约 900 KB 真 PNG 的大回显及 10 MiB 单行、16 MiB Attach 总量边界通过；大回显用例仅断言最终响应不含图片，未逐中间 SSE 帧断言，也未模拟 Steer 回执前的事件时序。
- 额外同进程并行重跑曾 **7/8**，超时夹具未在时限内观察到期望出站方法，根因未定；不能把图片解码配额竞争写成已证实原因。未改源码，进程隔离 `nextest` 及同二进制桥相关 **8 项串行三轮**均通过，保留失败日志。最终探针离线 **68/68** 通过；Rust 格式、有效行数、范围 diff 与 UTF-8 无 BOM 检查通过。
- **API devtest**：`C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-image-bridge-20261211-01`，增量编译 **6 分 57 秒**，来源与包完整性 smoke 通过。EXE SHA-256：`725d2d8414b5691cbb7ec751db250a12181d95f7f8ef35e21a061f8c1f51c6b0`；source fingerprint：`3760910b88e4bb67697052757091c77ee19944fa1fc2dbc88c123124402abb2c`。仅 drain 独立旧实例（exit 0），新 PID `3364`、端口 `49953`，启动开关为 `1`；不是正式 Release，不含桌面管理 UI。
- 首次三轮矩阵 **27 格、60 条请求**，严格联合语义通过 **17/27**，不是全通过：

| 首次矩阵验收项 | 结果 | 证据边界 |
| --- | --- | --- |
| 同回合即时图片 | **18/18** | 双模型别名、JPEG/PNG、JSON/SSE、单图/双图顺序精确匹配；其中 6 格因原文本不匹配仍判整格失败 |
| 下一回合重看 | **5/6** 图片匹配 | 首轮仅 `RECEIVED` 且不公开码，续轮不重传图或答案；Sol 一次图码不匹配，未保留原答案，不能区分缺图或误读 |
| 成功工具结果中的原文本 | Sol **9/9**、Astra **0/9** | 独立 nonce 精确匹配；不包含无文本对照，也不能仅凭原矩阵区分模型、格式和传输影响 |
| 明确失败的工具图片 | **3/3** | 原文本保留、图片报告缺失；不补送 RPC 以 Rust 出站夹具为证 |

- 追加两轮同 JPEG 配对诊断 **16 格、36 条请求**，严格联合语义 **7/16**；即时图片 **8/8**、后续重看 **4/4**，原文本 Sol **7/8**、Astra **0/8**。Astra 的两次**纯文本、不会触发图片桥**对照也返回 `MISSING`，因此图片桥并非这类文本失败的必要条件，尚不能定位到 Gateway 丢文本或上游模型投影。Sol 另一次重看读对图片但文本为 `MISSING`。不修改或降低精确判定，不把工具文本额外升格到用户角色来掩盖问题。
- 两组共 **43 格、96 条 HTTP 200**，只有 **24 格**全部满足语义预期；同回合图片合计 **26/26**、历史图片 **9/10**。96 条均有真实终态及唯一关联审计，并再次从 SQLite 只读回验；全部为指定账号的一次 Dots 尝试，无回退。HTTP/审计成功不替代图片和原文本联合验收，汇总明确保留 `acceptanceComplete:false`。
- 汇总：`target/provider-evidence/dots-image-bridge-final-20261211-01.json`；矩阵与诊断目录分别为 `dots-image-bridge-live-20261211-01/`、`dots-image-bridge-diagnostic-20261211-01/`。两轮临时 Key 已撤销，隔离库历次 campaign Key 共 **34 把均为 revoked**；日常路由哈希、`4692/24092` 进程及回环 `4200` 监听未变，包旁无 `.ng`。独立实例保留运行，未 commit/push。
- **当前只证明显式桥的即时图片通路有效，不是原生回填修复，也不宣称 Dots 全面稳定。** 历史图片偶发不匹配、原工具文本语义失败、真实编码客户端完整任务仍未解决或未验收。最终诊断探针和本节文字为出包后新增，后端源码与 EXE 未改，不因纯证据补记再次构建。

#### 扩展图片与异常恢复验收（2026-12-12）

- 复用上述 API devtest、PID `3364`、独立 `49953` 和原授权账号副本，未改生产 Rust 或重新出包。新增扩展探针及离线保护，**88/88** Python 测试通过；检查严格响应/调用 ID、签名保持、首个响应和 ACK 的公开终态不泄露图码、语义失败与 wire 失败分离、预期拒绝的精确审计阶段、仅保留有界位置标签而不保存图码。公开终态检查不等于逐条 SSE 增量检查。
- 首次校准 8 条请求中，namespaced 重复回填按路由前校验返回 `400 dots_unsupported_request`、零尝试；探针错误预期一次本地适配器尝试而停止。已按真实调用链修正精确期望，原失败回执保留；部分回填仍要求 `409 dots_tool_results_mismatch`、一次本地适配器尝试，不能将两种审计任意互换。
- 第二次新会话四图 SSE 回填真实断流：公开 HTTP 为 `200`，但没有正常终态，审计 `failed`、`provider_transient`、`upstream_interrupted`，逻辑状态 `502`。逻辑状态不冒充上游实收 HTTP 状态；具体根因尚未证明，未重放已消费的 head。
- 此后完整矩阵 **三轮 × 两个模型别名 × 六场景，共 36 格、120 次请求**全部执行；传输、预期拒绝及逐条审计符合契约，**仅 29/36 格满足全部语义要求**。包含 `96 × HTTP 200`、`18 ×` 预期 `409`、`6 ×` 预期 `400`，不能将拒绝算成成功推理：

| 场景（整格严格验收） | `gpt-6-astra` | `gpt-6.2-sol` |
| --- | ---: | ---: |
| namespace 单工具四图、混合 PNG/JPEG 顺序 | 3/3 | 3/3 |
| custom 错类型拒绝后完整历史回填 | 3/3 | 3/3 |
| 双 namespace 部分/重复拒绝后反序双图回填 | 3/3 | 0/3 |
| 双工具混合成功/失败图片 | 3/3 | 2/3 |
| 失败工具后新调用与新图 | 3/3 | 3/3 |
| 历史重看、旧 head 拒绝及最新 head 恢复 | 3/3 | 0/3 |

- 错类型、部分、重复及旧 head 四类预期拒绝各 **6/6**；最新 head 回填在传输层全部恢复，但图像语义只 **5/6**，不能混称“恢复全部通过”。Sol 三次历史重看均返回 `MISSING`。Astra 的本轮通过不抵消前轮原工具文本失败。
- 再以 Sol 全新会话对三个失败场景做三轮定向复测，**9 格、36 条请求，仅 1/9 格通过**；传输与审计仍全部符合契约。双图反序 **0/3**、历史链 **0/3**、混合成败 **1/3**。新增脱敏位置分类确认：三个双图结果均返回两个 `MISSING`，三次历史重看均返回 `MISSING`；两次混合成败也把应可见的成功图报为 `MISSING`，另一次最新 head 的新图同样报缺失。这是模型回答的观察，不直接证明上游未收到图片，也不能将既有 `wrong_value` 分类倒推为当时也返回 `MISSING`。
- 本次四个 campaign 总计 **49 格、166 条请求**，包括校准中止和真实断流，不能用后续复测覆盖它们。全部审计 ID 唯一关联并从 SQLite 精确回读；已选择账号的请求均一次 Dots 尝试，无回退。四把临时 Key 已撤销，隔离库历次 campaign Key 共 **38 把均为 revoked**；日常路由哈希、进程 `4692/24092` 和回环 `4200` 监听未变，包旁无 `.ng`。汇总：`target/provider-evidence/dots-image-expanded-final-20261212-01.json`；四组原始脱敏回执目录为 `dots-image-bridge-expanded-20261212-01/` 至 `-04/`。
- **结论仍是验收未完成**：跨工具图片与历史图片缺失回答可重复出现，SSE 中断根因未定；未静默降级图片、未提高重试次数、未切换日常实例或账号，也未 commit/push。此轮修正的是测试器与证据口径，不声称修复上述生产语义问题。

#### 图片上下文与嵌套错误修复后的复验（2026-12-12）

- 生产代码新增每图原始 namespace/name、function/custom、call ID 与图序标签；只记录已确认桥送成功的工具图来源，精确完整历史续轮重新发送这些图。原工具结果、失败标志与顺序不变，原工具文本不复制到用户角色。具体授权、缓存和重复传输代价见上文。标签缺失是已确认实现缺口，但不能据后续通过率把它归因为全部真实失败。
- Attach 的 `result.error` 不再误当无关事件忽略，保留同层状态/代码并按现有错误路径终止；`error:null` 仍是心跳。回环覆盖 JSON/SSE 的嵌套 429/503、无重放和有界取消，不伪造完成事件；**没有证明早前真实 SSE 中断就是这个缺陷引起**。
- 出包前 Dots `runtime-defaults nextest` **191/191** 通过（run ID `e5586a5e-42f4-4460-8f61-f38f8ec83dc7`）；Rust 格式、有效行数门禁、范围 diff 与 UTF-8 无 BOM 检查通过。出包后追加“工具结果 delta 回填 → 完整历史重看”的出站 URL、来源及 RPC 顺序回归 **1/1** 通过（run ID `0fec9a18-98e0-4981-8281-ae1229998070`，含 JSON/SSE 两种路径）；首次补测构建中断无结论，保留日志，完成重跑后才计通过。诊断探针离线 **93/93** 通过，早停标签补强后相关 **5/5** 再验通过；最终格式、快速行数、范围 diff 与 48 文件编码检查通过。这些补证不改变运行包里的生产代码。
- **API devtest**：`C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-image-context-20261212-01`，增量编译 **8 分 17 秒**，来源与包完整性 smoke 通过。EXE SHA-256：`be49cdb3ed366f77cbf47804127c369e0ea8a2a07875cc55db954ebac3348f4a`；source fingerprint：`fc858e1032cc79c064b61fe57b07830a7514de4fb89fb29f79e1e7dfadf59d97`。仅替换独立 `49953`，新 PID `40516`，图片桥开关仍为 `1`；非正式 Release，无桌面管理 UI。重启输出收集器未正常返回，核实新进程、监听、readiness 和配置后仅停止该收集器，未强杀运行服务；不声称获得了此次旧进程退出码回执。

| 修后真实 campaign | 严格通过格数 | 请求数 | 关键结果 |
| --- | ---: | ---: | --- |
| Sol 原失败三场景，三轮 | **5/9** | 36 | 反序 3/3，混合成败 2/3，历史 0/3 |
| 原双模型六场景，两轮 | **20/24** | 80 | Astra 12/12；Sol 8/12，仍含反序缺图、历史缺图与一次失败后新图输出数量错误 |
| 双模型文本、namespace/custom 工具链、并发续接 | **6/6** | 34 | 原签名、head 与归属检查通过 |
| Sol 分阶段历史提示及显式用户图片对照，三轮 | **5/6** | 18 | 分阶段历史 3/3；显式用户图片 2/3，另一次 schema 不合要求 |

- 原矩阵不变的两组图片测试合计 **25/33**，仍有八格失败。Sol 反序合计 **4/5**、混合成败 **4/5**、原历史场景 **0/5**；不能只引用首组三次反序通过而声称修复完成。失败后新图一格返回了应有图码但多了 `MISSING` 项，仍按输出数量错误判失败。
- 原历史提示同时包含确认回合的禁披露与最终 JSON 要求，存在范围歧义；独立分阶段诊断的通过提示了这一影响可能性，但没有随机化配对或真实出站图观测，**不是根因证明，更不能把修改测试提示当作生产修复**。用户侧再次附图的对照也非全部通过。既有回环证明完整历史补图字段与顺序，不能证明每次上游都把图交给模型。
- 四组共 **168 请求，严格通过 36/45 格**：`139 × HTTP 200`、`22 ×` 预期 `409`、`7 ×` 预期 `400`。全部审计 ID 唯一并从 SQLite 精确回读；上游请求仅指定账号、一次 Dots 尝试，无回退。四把临时 Key 已撤销，隔离库历次 campaign Key 共 **42 把均为 revoked**。日常路由哈希、`4692/24092` 进程与回环 `4200` 监听未变，包旁无 `.ng`。
- 汇总：`target/provider-evidence/dots-image-context-final-20261212-01.json`；原始目录为 `dots-image-context-focused-20261212-01/`、`dots-image-context-expanded-20261212-01/`、`dots-image-context-core-20261212-01/`、`dots-image-context-history-control-20261212-01/`。保留 `acceptanceComplete:false`。仅 `previous_response_id` 的 delta 历史仍依赖上游保留；原工具文本联合语义、真实编码客户端完整任务及日常部署仍未验收。新增诊断、测试及本段为出包后补证，不二次构建或改写包来源凭据，未 commit/push。

#### 桌面跨对话上下文及 RPC 失败状态（2026-12-12）

- 04:12:54（北京时间）的日常审计 `r712-e3f58cb1b4e1`：两个 Dots 凭据均为 `account_disabled`，ChatGPT 等候选被 `responses_native_tools_required` 过滤，尝试数 0。对应对话出现了独立的 `codex_app.send_message_to_thread` 条目。没有原始 HTTP 请求工件，不能认定该条目是当时唯一原因，更不能归因于 Dots 上游。
- 修前独立 Dots 实例对同结构的合成消息 JSON/SSE 均返回 `400 dots_unsupported_request`。原生 Codex 路线另做本地模拟上游对照：修前 API 包普通输入 200，单加跨对话消息或目标条目即触发 `400 responses_native_tools_required`；修后三者均 200，捕获的 `input` 与入站逐项相同，畸形条目仍 400、零发送。不是实际 ChatGPT 账号验收。
- 修前回环还复现了 Attach 单独返回 `code:8` 时误报 504；修后顶层和 `result` 的 429/503 均在 JSON/SSE 回环保留。Rust 定向 `nextest` **353/353**（`484770da-5b92-46f3-817e-c38e93f38d72`），Python 探针最终 **98/98**；全量格式及有效行数门禁通过（6761 文件，>500 为 0）。探针加强历史 ACK、重看响应 ID 校验。核心矩阵首次预检在创建 Key 前超时；本机 TCP 枚举单测量 11.34 秒，探针将进程核对上限由 10 秒改为 25 秒，保持 PID/EXE 和回环校验，并为两次撤销预留时间。此出包后探针改动仅补跑离线测试与快速行数检查。
- **API devtest**：`C:/Users/Public/Project/Release/Gateway/gateway-devtest-dots-delegation-20261212-01`，增量编译 7 分 11 秒，来源及完整性 smoke 通过；旧进程正常退出（exit 0），仅独立 `49953` 换包，PID `46144`，图片桥启用。日常路由与先前基线有变化，只读核对授权账号副本除启用状态外完全一致后保留旧基线、更新隔离控制记录；本轮日常进程及路由未改。
- 新包主验证 **86 条请求**，均核对审计。两个模型别名各两轮跨对话场景：16 次 JSON/SSE 首轮与显式完整历史续接精确返回随机标记，8 次畸形负例零尝试。聊天、工具链、并发续接 6/6 组共 34 条；无来源历史工具图 16/16 条按预期拒绝。Sol 原图片三场景 12 条，反序与混合成败通过，完整历史重看仍回答 `MISSING`。
- 追加 **22 条**配对诊断：每对同图、独立会话，交替顺序，仅将初始开发者提示的禁披露范围限定在 ACK，保持原问题、图片路径与判据。历史重看原提示 1/2、限定提示 2/2；不足以认定根因，生产网关未改写提示。第二对原提示在重看成功后的 `new_call` 出现 `BrokenPipeError`，探针停止，未重放。该组审计匹配失败，独立库剩余一条 `cancelled / request_consumer_closed`，90043 ms、无上游状态；与探针 90 秒期限吻合，但不能据此确定上游故障原因。
- 汇总 `target/provider-evidence/dots-delegation-final-20261212-01.json`：新包共 108 条（73 次 HTTP 200、34 次预期 400/409、1 次无响应），108 条唯一审计已回读，不等于全部语义或关联通过。修前和修后新增的 8 把临时 Key 均撤销，隔离库累计 51 把均为 revoked。未切换日常实例、未提交或推送。

回环测试只覆盖代码与合成协议，multipart 用例只证明 Request→提取→归一化→Dots 准入，不冒充完整 HTTP router/pipeline 验收。尚未实测真实生图、目标编码客户端“读文件 → 改代码 → 跑测试 → 最终回复”或日常实例部署复验。
