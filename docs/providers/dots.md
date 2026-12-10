# Dots / Codex Cloud 渠道合同

## 定位与证据

- 厂商：OpenAI；产品：Codex Cloud / Dots；接入渠道：用户显式提供 Access Token 的 **ASB 私有线程 RPC**，以及独立的 Codex Images HTTP 产品。
- Gateway 标识：preset/profile `dots`，adapter `dots_compatible`，auth mode `dots_access_token`，feature `line-dots-cloud-session-api`。
- 本渠道不是普通 OpenAI API、既有 Codex `/responses` 或网页 Dot 分享链接；与现有 ChatGPT 账号池分开配置。
- 当前状态：**已实现未实测（当前工作树，未提交；源码级门禁已通过，真实上游与部署未验收）**。本地回环夹具只证明实现与已审查协议样例一致，不证明账号资格、模型可用、实际执行模型身份、额度免费或平台支持该私有接口。不得点亮已完成/已部署标记。

本轮按用户明确要求新增独立实验渠道，属于路线图冻结私有协议之外的按需例外；不解冻其他渠道，不修改日常运行实例或凭据。

## 两个参考项目的实际原理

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

两者共用 Aeon 谱系，不是两份独立上游验证。参考代码中提前 EOF 合成成功、缺失 usage 估算、缺少部分工具结果自动报失败，以及某些工具续接失败后的历史重放，都不纳入 Gateway 合同。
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
  └─Resume → Attach → AddUserMessage         原线程新 turn，仅发送末尾新增用户输入
```

使用 Gateway 现有凭据密封存储、五阶段管线、候选调度、审计、限流、canonical 响应转换，不启动 Node/CLI/browser worker，也不新增数据库表或重写既有数据。
普通冷启动多轮历史是明确的文本投影，并非 ASB 原生角色历史导入；图片作为原生输入附加。已认领的会话只发送新增输入；工具往返保留同一活动 turn，不重放已执行工具。

## 能力与明确拒绝

- 支持 Chat Completions / Responses 文本和客户端 function 工具；工具别名为 `gateway_tool_<index>`，避免与云内置工具同名。
- JSON 与 SSE 共用同一执行状态机；**SSE 原生增量转发**，读取上游与消费下游由同一个流驱动，不使用后台无界生产队列。晚到失败以流错误结束，不能撤回先前已发的文本；没有真实终态时不合成成功。
- Chat `stream_options.include_usage` 接受布尔值，仅 `true` 发送独立用量帧；仅限流式请求。
- 聊天图片输入只收 PNG/JPEG data URL：每请求至多 4 张，单张解码字节至多 1 MiB、总计 2 MiB，完整有界解码；拒绝远程 URL、动画 PNG、未映射的 detail。普通消息与工具结果分别映射原生 image/inputImage，不转换为描述文本。
- Responses `reasoning.summary:"auto"` 映射原生摘要请求，`"none"` 省略；只输出上游 summary，不把 raw reasoning 伪装成摘要。Responses 使用 reasoning/summary_text 条目；Chat 的 `reasoning_summary` 是本渠道扩展字段。
- strict JSON schema 以原对象映射 `AddUserMessage.outputSchema`，不改写 schema 或降级为提示词。仅接受有界子集：根 object、`strict:true`、完整 required、`additionalProperties:false`，至多 64 KiB/32 层；拒绝 `$ref` 和未知关键字。
- 显式 `reasoning.effort` / `reasoning_effort` 原样传递已知档位，不自动降档；`service_tier` 支持 `default`、`fast`、`flex`、`ultrafast` 的已知 wire 形状，不宣称账号具备相应资格。
- 未指定 effort 时省略，不复制参考的 `medium` 默认值；也不复制参考的高权限 sandbox/approval 默认值。上游是否接受这些省略尚未实测。
- 模型 ID 由账号目录或用户显式配置提供，无默认“最新模型”清单。目录字段不作为成功推理回执。
- 支持同进程、最新响应 ID 的 `previous_response_id` 增量续接，ID 为 `resp_dots_...`，来自 Responses JSON 或 SSE 响应事件，不是 HTTP 响应头；不支持网页 Dot URL 绑定、跨进程持久化会话、云端应用/内建工具执行、音视频、强制工具选择或 strict/deferred/custom/namespace tools。
- `temperature`、`top_p`、`max_tokens`、`max_output_tokens`、`n` 等未证实能无损映射的控制项零发送拒绝。Anthropic Messages 的必需 `max_tokens` 不作静默丢弃，因此首版不声明该入站协议可用。
- 用量只取上游明确返回的计数；缺失为未知，不用字符估算或补零。聊天公开 `model` 是请求路由别名，不是模型身份证据；JSON 与 SSE 均校验上游声明冲突，但当前仅 JSON 向管线登记真实模型声明，SSE 审计身份保持未知。独立 Images 仅投影上游显式返回的 `model`，缺失不合成。
- 普通无工具终态使用最后有效的 `tokenUsage.last`；工具链中该字段可能回放前一步快照，且累计字段语义未证实，因此暂停及最终续接响应均保持用量未知，避免重复计量或把最后一步冒充整轮。
- 未证实的条目种类会明确拒绝；现有参考尚无动态工具生命周期通知的样本，不把未知通知解释成可执行工具，也不宣称已验证其兼容性。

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
- 推荐 Responses 使用 `previous_response_id` 加 delta；多工具或正文加工具的 full-output replay 可能因 canonical 分组差异不匹配，显式续接会拒绝，不静默续错。自产 reasoning summary 条目也不宣称可完整重放。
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

回环测试只覆盖代码与合成协议，multipart 用例只证明 Request→提取→归一化→Dots 准入，不冒充完整 HTTP router/pipeline 验收。尚未执行真实账号推理/生图、真实流式用量审计、目标编码客户端“读文件 → 改代码 → 跑测试 → 最终回复”或日常实例部署复验。未修改运行实例、凭据或数据库，未提交或推送。
