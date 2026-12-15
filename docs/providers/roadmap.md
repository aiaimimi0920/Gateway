# Neuro Gateway 服务商接入路线图与逐项决策总表（2026-11-28）

本文基于主干源码（`HEAD 1ee51c29` 及当前工作树）、历史 67 项盘点基线、最新实测验收回执与本机 `127.0.0.1:4200`（`.ng-devtest-4300`）只读运行审计重排生成，是后续服务商开发与验收排期的**唯一权威台账**。开发与验收规则遵循 [场景驱动开发模式与验收标准](../development-mode.md)。

---

## 1. 本地运行快照核实与去重说明

对本机日常运行实例（`.ng-devtest-4300`，路由修订 `r599-e8235e514f81`）与近 30 天（`2026-10-29` 至 `2026-11-28`）SQLite `request_audits`（共 **223,054** 条记录）只读核查结果如下：

- **配置快照（49 条 provider 配置）不等于 49 家独立厂商**：
  - 其中 **16 条**为共用 `openai_compatible_generic` 适配器的第三方兼容中转池（`zzz-api`、`casa-api`、`bitwiseplus-api`、`custom-api-*` 等），技术上属于同一条通用兼容能力线；
  - 同厂商多渠道并存：OpenAI/ChatGPT 占 3 条（`chatgpt` Codex OAuth、`openai-api`、`chatgpt-web`），Google 生态占 6 条（`gemini-api`、`gemini-web`、`gemini-canvas`、`aistudio-web`、`antigravity-oauth`、`stitch-web`），Mistral 占 2 条（`mistral-studio-api`、`mistral-vibe-api`）；
  - 另有 **6 条**专用搜索/抓取通道（`you`、`exa`、`jina`、`tavily`、`linkup`、`websearchapi`）及若干零凭据或 `402`/`403` 待充值官方模板（`azure-api`、`anthropic-api`、`groq`、`xAI-api`、`poe`）。
- **近 30 天成功审计（此前 29 条，截至 11 月 28 日共 33 个 `providerAccountId` 有 `200` 记录）拆解**：
  - **14 个**为第三方 `custom-api` 中转池实例（合计约 2.23 万次成功请求）；
  - **4 个**为 10 月底至 11 月初仅 1 次非流式连通记录的网页/实验入口（`chatgpt-web`、`antigravity-oauth`、`flowmusic-web`、`gemini-canvas`），不能算当前完整稳定交付；
  - 扣除上述中转池重复实例与单次陈旧探针后，真正按独立产品渠道支撑日常业务的**主力活跃渠道为 15 条**（另有 6 条已独立实测通过的官方搜索工具渠道，以及 `2026-11-28` 切换抽查通过的 `bedrock-api` 与 `qwen-api/DashScope`）。

---

## 2. 重算后的渠道统计与去重规则

### 2.1 去重与归并规则

1. **按「服务商 → 产品 → 接入渠道」独立计账**：同一公司的官方按量 API、套餐订阅 Key（如 SenseNova Token Plan、MiniMax M Plan、Mistral Vibe）、官方 OAuth（如 Codex OAuth）分别按独立渠道统计；多条第三方自定义兼容池统一归为 **1 条**通用 `custom-api` 渠道。
2. **聚合外壳与重复来源剥离**：原 67 项中的聚合壳已拆解，红框重复卡合并，D 区 `R01–R16` 中与原 67 项同渠道的 4 项（`R01↔#57`、`R02↔#16`、`R05↔#12`、`R11↔#31`）只计一次，绝不重复立项。
3. **场景收敛裁剪**：凡属官网私有 Cookie/PoW 会话、IDE/终端专属闭源签名或本地 CLI/SSH 屏幕解析、且模型需求已可由官方 API / 聚合网关 / 既有编码主力渠道覆盖的项目，一律归入 **「不做」** 或 **「冻结暂缓」**，不再保留虚假待办分母。

### 2.2 全局渠道统计（去重后）

| 统计分类 | 渠道数 | 覆盖范围与说明 |
| --- | ---: | --- |
| **1. 已有可用渠道**（`已部署并复验` 或专项已交付） | **15** | **聊天+编码双达标（3）**：`ChatGPT Codex OAuth`、`OpenAI Platform API`、`Cursor Remote (#15，个人实验封板)`；<br>**聊天已部署可用（6）**：`OpenRouter`、`Gemini API`、`Cohere API`、`AWS Bedrock (R10)`、`Qwen 普通 API / DashScope (R09a)`、`Kilo Free (#65)`；<br>**专项/底座可用（6 类视为 6 项或单列）**：搜索专项组（`You`/`Exa`/`Tavily`/`Linkup`/`Jina`/`WebSearchAPI` 6 条官方搜索线，此处按 5 条外部搜索 API + Jina 计或见表 C 逐条明细；下方按大类拆出：`NVIDIA NIM` 真实非流式可用 + 官方搜索组 4 类核心 + `custom-api` 通用兼容底座；精确逐条明细见第 4 节表 C 共 **17 条具体通道**）。 |
| **2. 只需补验收的渠道**（代码已齐备，仅缺场景实测收口） | **13** | **已在 4200 跑通非流式/隔离初验、待补流式或标准四步编码（5）**：`Cline 官方 API (#20)`、`Cloudflare Workers AI (#32)`、`云知声 U Plan (NEW-01)`、`Vercel AI Gateway (NEW-02)`、`Mistral Studio / Vibe (NEW-03)`；<br>**主干代码与合成测试已完备、待真实有效账号实测（8）**：`Command Code (#13)`、`SenseNova Token Plan (#27)`、`SAP AI Core (#34)`、`MiniMax M Plan (#17 归并)`、`Kiro CLI Key (#16/R02)`、`Agnes AI (#1)`、`River (#33)`、`AMD Radeon Cloud (#52)`（含既有官方 API 待充值的 `Anthropic`/`DeepSeek`/`Groq`/`xAI`/`Azure`/`Perplexity` 及 `#67 Antigravity OAuth` 复验）。 |
| **3. 值得新接的渠道**（从零新写原生协议代码） | **0（按需最多 1）** | 当前**没有**值得立即从零手写私有协议的新渠道。原清单中标准云厂商（如 `#59 七牛云 MaaS`、`#14 MiMo` 若开放标准兼容 Key）直接复用 `custom-api` 或 `gateway-provider-kit` 声明式 50 行配置即可，无需专项排期。 |
| **4. 外部资格受阻**（条款禁止或第三方客户端未开放） | **7** | `#2 AtomCode`（闭源 signer）、`R08 旧 Qwen OAuth`（已停用）——以上 3 项转**不做**；<br>`#12/R05 Grok Build OAuth`、`#25 Nous Portal OAuth`、`#44 DIM OAuth`、`R15b Suno OAuth/MCP`——以上 4 项代码/注册已备，受第三方客户端或账号资格限制**暂缓**。 |
| **5. 暂缓或不做**（场景可替代、客户端私有或逆向脆弱） | **50** | **原 67 项中明确「不做 / 合并至现有标准渠道」共 41 项**（含上述 3 项永久资格受阻项：IDE/终端私有协议、网页 Cookie/PoW、SSH 屏幕解析、签到插件及缺合同空壳）；<br>**已实现非主航道切片冻结「暂缓」共 9 项**（`#3 Copilot SDK`、`#31/R11 Vertex`、`#53 LobsterAI`、`#55 Cloudflare AI Gateway`、`#57/R01 Accio`、`NEW-04 Quick OAuth`、`R09b Qwen Coding Plan`、`R14 Luma 创作链` 及既有 Web 逆向渠道冻结维护）。 |

---

## 3. 有序开发与验收计划（Top 5 优先项）

### 用户明确立项的独立渠道

- **腾讯 WorkBuddy 个人会话（#19）**：用户明确要求后开放国内、国际两条独立渠道，见 [WorkBuddy 合同](workbuddy.md)。**已实现未实测**，不计入上方历史快照的可用渠道，不解冻 CodeBuddy IDE 或其他客户端。

- **Dots / Codex Cloud ASB（`dots`）**：按 2026-12-10 用户要求新增独立私有线程渠道；
  原理、能力与风险统一见 [Dots 合同](dots.md)。文本/工具之外已补原生流、图片输入、摘要、strict JSON schema、同进程续接、独立生图/编辑及显式认证导入；
  **真实请求通过（有限场景）**：图片桥默认关闭，仅独立 `49953` 启用。2026-12-12 新包加入图片来源标签、完整历史补图和嵌套流错误处理；修后原图片场景 **25/33** 格通过，双模型核心工具/文本/并发 **6/6**。另行明确分阶段提示的历史诊断 **5/6**，不抵消原矩阵失败；Sol 原历史场景仍 **0/5**，反序及混合成败也未全过。早前 SSE 中断根因、原工具文本联合验收仍未解决。不能声明全面稳定；未部署日常 `4200`，详细分母及证据见合同。
  不并入既有 Codex OAuth 验收，不代表网页 Dot 链接绑定、模型免费可用或已部署。
  此项为明确立项例外，不解冻下表其他私有渠道。

### 前置专项核查结论：Corsa 与 Cursor

1. **关于 `Corsa` 的核查结论（未核实 / 仓库零代码零回执）**：
   - 全仓检索 `Cargo.toml`、`src/`、`crates/`、`manifests/`、`apps/desktop/`、`git log` 及本机 `.ng-devtest-4300` 路由与 28.4 万条审计记录，**均不存在名为 `Corsa` 的服务商代码、目录模板或真实回执**，原 67 项清单亦无该名称。
   - 对照同音/近形候选逐一核实：
     - 若指本地配置中的 **`casa-api`**（`https://apikey.casa`）：仅为通用 `openai_compatible_generic` 第三方中转池，近 30 天审计 `0` 条记录，无专用代码；
     - 若指原清单 **`#39 Codar`**：主干零代码、零回执、无不可替代官方网关合同，不建议排入优先队列；
     - 若指当前工作树正在收尾的编码渠道 **`#20 Cline`**（`cline-api`，`https://api.cline.bot/api/v1`）：工作树已有请求体与软件头代码，`4200` 仅有 2 次非流式 `200` 记录，恰好缺流式与工具往返真实验收——已列为下方 **第 1 优先项**。
   - **处置规则**：若后续确认 `Corsa` 为外部独立官方兼容上游，仍按同一收敛边界执行——只接官方 API，目标严格限定为 **「真实文本 + SSE 流式 + 多轮工具调用往返」**，不扩写其他协议。
2. **关于 `#15 Cursor` 的封板结论（已部署并复验，不重做、不虚标）**：
   - `gateway-devtest-cursor-closure-20261128-0045`（提交 `0da2d0f1`）已在 `4200` 跑通 `codex-cli 0.155.1 → 4200 → cursor-remote` 的「读文件 → 改代码 → 跑测试 → 最终回复」完整编码链路及 Chat/Responses/WS/PNG/JPEG 实测。
   - **已跑通的编码链路直接封板保留，绝不重做**；未证实的请求级 Free 扣额归属与未实现的 `Anthropic Messages` / `legacy Completions` 保持明确拒绝，**不算通过，也不再排期追补**。

### 前 5 项实施排期（按投入产出比与完备度排序）

| 顺序 | 目标渠道 | 为什么先做 | 前置依赖 | 完成判定（Definition of Done） |
| --- | --- | --- | --- | --- |
| **P1** | **`#20` Cline 官方 API**<br>（`cline-api`） | 工作树已完成请求体对照、任务头 `x-task-id` 与客户端指纹适配，`4200` 已跑通 2 次非流式响应；补齐流式与工具闭环即可低成本新增一条官方编码+聊天渠道。 | 1. 收敛并合入当前工作树 `cline` 相关改动；<br>2. 1 个有效 Cline 官方账号/Key（使用免费或已授权限额模型）。 | 1. 真实文本 JSON 与 **SSE 流式**均返回 `200` 且审计记录真实 token 用量；<br>2. 用同一个隔离工作区样例跑完「读文件 → 改代码 → 跑测试 → 最终回复」多轮工具往返，`attempt=1`、零跨服务商回退；<br>3. 更新 [cline-chat.md](cline-chat.md) 回执并完成单次 `devtest` 包验证。 |
| **P2** | **`NEW-01` 云知声 U Plan**<br>（`unisound-u-plan-api`） | `2026-11-28` 已在隔离手测包跑通 `codex-cli` 原生 `/v1/responses` 两次读文件工具调用，距离完整「编码可用」仅差标准四步闭环与 `4200` 部署复验。 | 1. 收敛合入工作树 `unisoundCatalog.ts` 与验收脚本；<br>2. 现有 `u2-flash` U Plan 套餐专属 Key（禁止按量回退）。 | 1. 补测真实 **SSE 流式**响应与错误/限流透传；<br>2. 跑通标准隔离四步样例（读→改→测→最终回复），SQLite 审计确认无回退；<br>3. 随下一轮常规桌面 `devtest` 包切入 `4200` 复验一次。 |
| **P3** | **`#32` Cloudflare Workers AI**<br>（`cloudflare-workers-ai`） | 主干代码与 9,000 Neurons 每日配额保护门禁已落地，`4200` 已有 15 次真实非流式文本成功记录；无需改架构即可收口聊天流式与轻量 Embedding 能力。 | 现有已配置的 Cloudflare Account ID + 具备 `Workers AI Write` 与 `Account Analytics: Read` 权限的 API Token。 | 1. 实测 Chat **SSE 流式**输出、真实 usage 记录及不支持Responses流式的 `4xx` 零发送拒绝；<br>2. 核对 GraphQL Neurons 统计门禁生效且不跨未授权服务商回退；<br>3. 按需独立验 1 次 Embeddings 向量返回。 |
| **P4** | **`NEW-02` Vercel AI Gateway**<br>（`vercel-ai-gateway-api`） | 已在主干落地零价模型与月赠额 `402` 暂停保护，`4200` 已有 23 次真实非流式成功记录；补验流式与工具往返即可成为稳定的多模型免费/赠额主力备选池。 | 现有 Vercel AI Gateway API Key（零价档或确认未开启自动充值的月赠额档）。 | 1. 实测零价/赠额模型的 **SSE 流式**文本与真实 usage 对账；<br>2. 若用于编码备选，补跑隔离四步工具调用往返并确认 `attempt=1`；<br>3. 验证不支持或下架型号在本地准入阶段明确拒绝。 |
| **P5** | **首批官方 Key 渠道择一收口**<br>（`#13 Command Code` / `#27 SenseNova Token Plan` / `NEW-03 Mistral Vibe`） | `Mistral Vibe` 在 `4200` 已有 813 次非流式成功且线级契约已核；`Command Code` 与 `SenseNova` 均已完成全套 Hosted 双进程与桌面合成验收，零代码缺口，仅差真实 Key 临门一脚。 | 视手头可用真实凭证优先度择一：`Mistral Vibe` 现有 Key，或 `Command Code` Studio Key / `SenseNova` 订阅 Key。 | 1. 不新增无关协议代码，直接对已有真实 Key 执行「真实文本 + SSE 流式 + 用量/限流核对」；<br>2. 对目标客户端所用协议（Chat 或 Responses/Messages）跑完隔离四步编码样例，确认零回退后标为「已部署并复验」。 |

---

## 4. 逐项决策总表

### 表 A：原 67 项路线图逐项重排决策表（保留原编号 `#1–#67`）

| 旧编号 | 服务商 / 产品 / 渠道 | 目标场景 | 当前证据 | 决定 | 下一步及验收条件 |
| --- | --- | --- | --- | --- | --- |
| 1 | Agnes AI / 国际站公开 API（`agnes-api` Bearer Key） | 聊天可用 | **已实现未实测**（[合同](agnes-contract-2026-11-10.md)） | **补验收** | 待有国际站真实 Key 后验 Chat/Responses 文本、SSE 流式与真实用量；国内站、网页登录与媒体不做 |
| 2 | AtomCode / 客户端 OAuth + CodingPlan 闭源 signer | 编码 | **资格受阻**（[看板记录](magpie-expansion-2026-11-08.md)） | **不做** | 官方闭源 signer 仅注入官方构建以防外部调用；不复制社区 master key 绕过 |
| 3 | GitHub Copilot / 本地 CLI + 官方 Rust SDK（`copilot-sdk-runtime`） | 聊天 / 编码 | **已实现未实测**（[SDK 合同](copilot-sdk-runtime-contract-2026-11-12.md)） | **暂缓** | 当前仅单轮非流式文本，不支持流式、多轮与工具且依赖本地 CLI；冻结现有非默认 feature 代码，不继续扩写 |
| 4 | JoyCode / 客户端专属接入 | 编码 | **仅登记**（未核实公开网关合同） | **不做** | 客户端专属私有入口，编码需求由 Codex OAuth / Cursor / OpenAI 等既有渠道覆盖 |
| 5 | Kimi Work / 客户端工作区专属接入 | 聊天 / 编码 | **仅登记**（[盘点](magpie-expansion-2026-11-08.md)） | **不做** | 客户端私有入口；Kimi 模型需求统一通过 Moonshot 官方开放 API（`custom-api`）满足 |
| 6 | OpenCode 匿名免费层（`opencode-free` 模板 / `opencode-free-api` 预设） | 免费流式聊天 | **已实现未实测**（推理成功待验；[合同](opencode.md#4-匿名免费层opencode-free-api)） | 上游调用链路已验证，资源受限 | 无需账号或 API Key，默认 `big-pickle`；已添加至 `4200`，旧运行包实测 `401`；2026-12-01 新 devtest 已收到真实上游 `429 Free usage limit reached`，单次路由，推理正文与完整 SSE 待资源恢复后验证；不据此判定资格受阻 |
| 7 | ZCode / IDE 客户端专属接入 | 编码 | **仅登记**（未核实公开网关合同） | **不做** | 客户端专属私有入口；GLM 模型走官方开放 API 或已接入聚合渠道 |
| 8 | Qoder（含 CN、QwenWork 双卡 / COSY 签名） | 编码 | **仅登记**（[盘点](magpie-expansion-2026-11-08.md)） | **不做** | 依赖客户端 COSY 加密签名或官方 WASM；通义模型已由官方 `Qwen 普通 API / DashScope` 满足 |
| 9 | Devin / Connect + protobuf 私有协议 | 编码 | **仅登记**（[盘点](magpie-expansion-2026-11-08.md)） | **不做** | 独立 Agent 产品私有协议，非通用模型推理上游 |
| 10 | Zed / 编辑器私有 envelope + NDJSON | 编码 | **仅登记**（[盘点](magpie-expansion-2026-11-08.md)） | **不做** | 编辑器专属订阅托管通道，底层模型均有官方直连渠道 |
| 11 | Factory / 客户端专属接入 | 编码 | **仅登记**（未核实公开网关合同） | **不做** | Agent 客户端专属入口，不复刻第三方客户端产品 |
| 12 | Grok Build / Device & Code OAuth（同 `R05` `grok-oauth`） | 编码 / 聊天 | **资格受阻**（[登录合同](../provider-grok-oauth-login.md)，代码已实现未实测） | **暂缓** | 缺获准第三方 OAuth `client_id`，不借用官方 CLI 身份；xAI 需求优先走官方 `xai-api`（`R04`） |
| 13 | Command Code / Studio Provider API Key（`commandcode-api`） | 聊天 + 编码 | **已实现未实测**（[收口回执](first-three-closure-2026-11-13.md)、[合同](commandcode-chat-contract-2026-11-10.md)） | **补验收** | 见排期 P5：取得真实 Studio Key 后验文本、SSE 流式与隔离四步编码闭环；OAuth 自动签发与 System One 现金不做 |
| 14 | 小米 MiMo：按量 `mimo-api` / 订阅 `mimo-token-plan` | 标准 Chat Completions；可选同产品 `/anthropic` Messages | **已实现未实测**（无真实账号证据） | 两个独立 Key 账号池 | 依[官方接入说明](https://mimo.mi.com/docs/en-US/quick-start/summary/first-api-call)选择产品 Key 和模型。同一模型同时匹配两个产品时保留订阅，不以按量补位；使用按量须将模型单独绑定到按量池。不声明原生 Responses、余额或免费资格。 |
| 15 | Cursor / 个人账号远端纯 Rust H2 链路（`cursor-remote`） | 编码 + 聊天 + 图片输入 | **已部署并复验**（[收尾与实测回执](cursor-responses-tools.md)） | **保留** | `4200` 已部署并通过 `codex-cli` 读→改→测→回复复验，**封板不重做**；未证实的 Free 扣额与未实现的 Anthropic/legacy 保持明确拒绝，不算通过 |
| 16 | Kiro / CLI 订阅 Key 与 OAuth（同 `R02` `kiro-api-key` / `kiro-oauth`） | 编码 + 聊天 | **已实现未实测**（[OAuth 合同](../plan/provider-kiro-oauth-contract.md)） | **补验收** | 优先用真实 Kiro CLI Key 验文本、流式与四步编码闭环；`kiro-oauth` 待客户端 scope 资格确认后再验 |
| 17 | MiniMax Code / Agent OAuth（相邻 `minimax-m-plan` 订阅 Key 已实现） | 编码 + 聊天 | **资格受阻**（[Code OAuth 合同](minimax-code-oauth-contract-2026-11-12.md)；[M Plan 合同](minimax-m-plan-contract-2026-11-10.md)为**已实现未实测**） | **合并** | 放弃无第三方资格的 `mcode-public` Agent OAuth；统一归并至已实现的官方 `minimax-m-plan`（国际/国内）订阅 Key 补跑真实验收 |
| 18 | Warp / 终端私有 protobuf 接口 | 编码 | **仅登记**（[盘点](magpie-expansion-2026-11-08.md)） | **不做** | 终端客户端专属私有协议 |
| 19 | 腾讯 WorkBuddy / 国内与国际个人会话 | 聊天、客户端函数工具 | **已实现未实测** | 待本人账号验收 | [分区凭证、模型目录与 Chat SSE](workbuddy.md)；非 CodeBuddy IDE，不承诺编码闭环 |
| 20 | Cline / 官方 Chat API（`cline-api` `api.cline.bot`） | 编码 + 聊天 | **真实请求通过**（[请求核对](cline-chat.md)，`4200` 已有 2 次非流式 200，缺流式与工具续轮） | **补验收** | **排期 P1**：合入工作树代码，实测真实文本、SSE 流式、真实 usage 与隔离四步工具调用往返，验证零回退 |
| 21 | Trae / IDE 客户端专属接入 | 编码 | **仅登记**（未核实公开网关合同） | **不做** | IDE 客户端专属私有入口 |
| 22 | Open Design / 客户端专属接入 | 专项 | **仅登记**（未核实公开网关合同） | **不做** | 客户端专属功能，无网关通用场景 |
| 23 | CatPaw / IDE 客户端专属接入 | 编码 | **仅登记**（未核实公开网关合同） | **不做** | IDE 专属入口；美团 LongCat 模型已有官方 `longcat` API 渠道 |
| 24 | Loomy / 短信与双头 HMAC 14 天私有 session | 聊天 | **仅登记**（[盘点](magpie-expansion-2026-11-08.md)） | **不做** | 短期短信私有会话与积分机制，无官方长期 API 合同 |
| 25 | Nous Portal OAuth / Device OAuth（`nous-portal-oauth`） | 聊天 + Embedding | **资格受阻**（[Nous 合同](nous-contract-2026-11-08.md)，本地代码已实现未实测） | **暂缓** | 官方文档明确 Portal SSO 目前限 Hermes 自有客户端、未开放第三方注册；不借用 `hermes-cli` 身份，待开放资格后再验 |
| 26 | 商汤小浣熊 / Raccoon 客户端专属接入 | 编码 | **仅登记**（[盘点](magpie-expansion-2026-11-08.md)） | **不做** | 客户端专属私有入口；商汤模型能力由 `#27 SenseNova Token Plan` 官方订阅 API 承载 |
| 27 | SenseNova Token Plan / 官方订阅 Key（`sensenova-token-plan`） | 聊天 + 编码 + 图片输入 | **已实现未实测**（[收口回执](first-three-closure-2026-11-13.md)、[合同](sensenova-token-plan-contract-2026-11-10.md)） | **补验收** | 见排期 P5：取得 `token.sensenova.cn` 真实订阅 Key 后验文本、SSE 流式、四步编码闭环及图片输入；网页 OAuth/积分池不做 |
| 28 | InkStone / 客户端专属接入 | 聊天 | **仅登记**（未核实公开网关合同） | **不做** | 客户端专属私有入口 |
| 29 | AutoClaw / 国内与国际客户端专属接入 | 编码 | **仅登记**（未核实公开网关合同） | **不做** | 客户端专属私有入口 |
| 31 | GCP AI / Vertex OAuth & Express（同 `R11`）+ 本地 ADC | 聊天 + 编码 | **已实现未实测**（[签名轮次合同](../provider-vertex-signed-turns.md)，ADC 未实现） | **合并** | 保留已实现的 `vertex-express-api` 与 `vertex-oauth` 按企业需求补验；日常 Gemini 已由 `gemini-api` 满足，本机 ADC 自动扫描**不做** |
| 32 | Cloudflare Workers AI / Account Token + Neurons 门禁 | 聊天 + Embedding | **真实请求通过**（[实现与门禁](magpie-expansion-2026-11-08.md)，`4200` 已有 15 次非流式 Chat 200 成功） | **补验收** | **排期 P3**：补验真实 Chat SSE 流式输出、9,000 Neurons 阈值拦截与按需 Embeddings 返回 |
| 33 | River / 官方 API Key（`river-api`） | 聊天 + 编码 | **已实现未实测**（[实现说明](magpie-expansion-2026-11-08.md)） | **补验收** | 标准 Bearer API 代码已就绪；有真实账号需求时补跑聊天流式与工具调用验收 |
| 34 | SAP AI Core / 企业 Service Key 多部署（`sap-aicore-chat`） | 聊天 + 编码 + 图片输入 | **已实现未实测**（[收口回执](first-three-closure-2026-11-13.md)、[合同](sap-aicore-chat-contract-2026-11-10.md)） | **补验收** | Hosted 工具/媒体 48/48 与持久化 Responses 已收口；取得真实企业 SAP 租户凭证后验聊天流式与四步编码；未知提交人工对账不做 |
| 35 | OrcaTerm / 终端客户端专属接入 | 编码 | **仅登记**（未核实公开网关合同） | **不做** | 终端软件专属私有功能 |
| 36 | AStudio 讯飞 / AstronStudio 专用客户端 | 聊天 | **仅登记**（[盘点](magpie-expansion-2026-11-08.md)） | **不做** | 客户端专属入口；讯飞模型统一走既有官方 `xfyun-maas` 渠道 |
| 37 | Agnes Code / 专用编码客户端入口 | 编码 | **仅登记**（[Agnes 合同](agnes-contract-2026-11-10.md)） | **不做** | 客户端专属入口，Agnes 统一走 `#1` 官方 API Key |
| 38 | Tabbit / 客户端专属接入 | 聊天 | **仅登记**（未核实公开网关合同） | **不做** | 客户端专属私有入口 |
| 39 | Codar / 社区插件接入 | 编码 | **仅登记**（[盘点](magpie-expansion-2026-11-08.md)，未核实独立官方合同） | **不做** | 无明确不可替代场景与受支持官方网关合同 |
| 40 | MClaw / 客户端专属接入 | 编码 | **仅登记**（未核实公开网关合同） | **不做** | 客户端专属私有入口 |
| 41 | Antigravity CLI / 本地 `agy` ACP 子进程 | 编码 | **仅登记**（[盘点](magpie-expansion-2026-11-08.md)） | **不做** | 不引入本地 CLI 子进程桥接；同生态需求合并至 `#67 antigravity-oauth` 直连 HTTP 与 `gemini-api` |
| 42 | Muse Web / 独立 Chrome Profile 网页驱动 | 聊天 | **仅登记**（无公开 API，Prompt 伪工具） | **不做** | 官网私有网页会话且伪造工具调用，不符合网关质量红线 |
| 43 | Magicrew / 网页 JWT + 短期 `mgw_` Key | 聊天 | **资格受阻**（原插件已于 2026-11-04 停更，国内 WAF / 国际 405 阻断） | **不做** | 私有会话且已被上游 WAF 封堵 |
| 44 | DIM / 国内与海外 OIDC PKCE（`dim-user-oauth`） | 聊天 + 编码 | **资格受阻**（[本地实现回执](../progress/2026-11-08-dim-local.md)，已实现未实测） | **暂缓** | 本地四协议与刷新已完备，但缺获准的 Gateway OAuth `client_id` 注册；取得官方客户端资格后再补真实验收 |
| 45 | DeepSeek Web / 网页 Token + PoW + 私有 SSE | 聊天 | **仅登记**（无 Web 逆向实现） | **不做** | 官网私有会话且含 PoW 反爬挑战，严禁绕过；DeepSeek 统一走官方 `deepseek-api` 或聚合渠道 |
| 46 | OpenCSG / 网页 IAM 登录换 Key | 聊天 | **仅登记**（无专用代码） | **合并** | 不做脆弱的网页非标回调抓 Key；用户在控制台自取 API Key 后直接通过通用 `custom-api` 使用 |
| 47 | Notion / `token_v2` Cookie 私有 AI API | 聊天 | **仅登记**（无代码，不支持工具） | **不做** | 官网私有 Cookie 会话，易失效且可被主流模型官方 API 替代 |
| 48 | TeleAgent / 桌面会话提取 + 双层 HMAC | 聊天 | **仅登记**（无代码，无第三方续期） | **不做** | 桌面客户端私有会话与双层签名，不读取/解密第三方客户端状态 |
| 49 | ModelScope msmoli / Cookie 签到与领奖辅助 | 无（非推理） | **仅登记**（无推理模型） | **不做** | 特殊积分签到副作用脚本，不属于 AI 网关职责；魔搭推理可直接用 `custom-api` |
| 50 | Marvis / 微信与 QQ 网页登录 + MD5 业务签名 | 聊天 | **仅登记**（无代码） | **不做** | 私有客户端登录与业务签名 |
| 51 | EdgeOne / 匿名 Agent Session RPC + `events.mux` | 聊天 | **仅登记**（非腾讯云官方 API） | **不做** | 匿名网页试用私有 RPC 通道 |
| 52 | AMD Radeon Cloud / 中国站 Token Factory Key（`amd-radeon-api`） | 聊天 + 编码（Chat / Messages） | **已实现未实测**（[接入合同](amd-radeon.md)、[条款说明](amd-radeon-qualification-2026-11-12.md)） | **补验收** | 主干 `amd-radeon-api`（`rc-` Key、`/v1/models` 过滤、Chat/Messages 协议与发包前 400 拒绝、`pts` 用量查询）已落地并通过合成线测；待填入真实 `rc-` Key 实测 JSON/SSE 与工具往返 |
| 53 | LobsterAI / 有道桌面个人浏览器会话（`lobsterai-session`） | 聊天 + 编码 | **已实现未实测**（[会话合同](lobsterai-session-contract-2026-11-11.md)） | **暂缓** | 基于桌面 `source=electron` 会话且无第三方正式 OAuth 合同；冻结现有本地代码，不再追加跨请求绑定或特殊 profile 开发 |
| 54 | DuMate / 百度 Cookie 换临时 token | 聊天 | **仅登记**（无代码，无目录接口） | **不做** | 官网私有 Cookie 会话 |
| 55 | Cloudflare AI Gateway / BYOK 与统一账单路径 | 聊天 / 聚合 | **仅登记**（无专用模板；与 `#32 Workers AI` 不同） | **暂缓** | 属外部网关转发层；普通兼容路径可直接用 `custom-api` 配置，暂不重复造专用模板 |
| 56 | HF SSH Chat / `chat.hf.co:22` SSH PTY 解析 | 聊天 | **仅登记**（无代码） | **不做** | SSH 终端屏幕解析脆弱且单模型；Hugging Face 需求直接通过官方 HTTP Router（`custom-api`）满足 |
| 57 | Accio Work / 阿里 Accio 渠道核对（同 `R01` `accio-oauth`） | 聊天 | **已实现未实测**（[DB 刷新合同](../provider-accio-db-refresh.md)） | **合并** | 与既有 `accio-oauth` 合并跟踪，不建第二套池；当前无日常使用需求，保持冻结暂缓 |
| 58 | MonkeyCode / 国内与国际客户端专属接入 | 编码 | **仅登记**（无代码） | **不做** | 客户端专属私有入口 |
| 59 | 七牛云 MaaS / Modelink | 聊天 / 编码 | **仅登记**（无专用预设） | **合并** | 标准 OpenAI 兼容云 API，直接使用网关通用 `custom-api` 接入，不单独排期写专用协议 |
| 60 | 百智云 / 社区未发布源码项 | 聊天 | **仅登记**（未核实公开 API 合同） | **不做** | 缺少稳定官方合同与独立使用场景 |
| 61 | 灵犀 / 快照缺实现文件 | 聊天 | **仅登记**（未核实协议合同） | **不做** | 客户端私有入口且缺协议合同 |
| 62 | 豆包工作 / 快照缺实现文件 | 聊天 | **仅登记**（未核实协议合同） | **不做** | 客户端私有工作区；豆包模型需求走火山方舟官方标准 API（`custom-api`） |
| 63 | Dola / 海外客户端入口（缺实现文件） | 聊天 | **仅登记**（未核实协议合同） | **不做** | 客户端私有入口且缺协议合同 |
| 64 | CodeBuddy IDE / 腾讯 IDE 客户端专属接入 | 编码 | **仅登记**（无代码） | **不做** | IDE 客户端专属私有通道 |
| 65 | Kilo 免费池 / 官方匿名免费网关（`kilo-free`） | 聊天可用 | **已部署并复验**（[合同与说明](kilo-free.md)，`4200` JSON + SSE + 用量实测通过） | **保留** | 已按匿名免费 Chat（JSON/SSE）及 `429 Retry-After` 冷却完成交付；不含付费池，无需追加开发 |
| 66 | EAC 授权聚合网关 / 第三方私有聚合器 | 聚合 | **仅登记**（无代码） | **不做** | 不嵌套第三方非官方授权聚合运行时 |
| 67 | Gemini Code Assist / Antigravity（`antigravity-oauth`） | 编码 + 聊天 | **真实请求通过**（[OAuth 与恢复合同](../antigravity-oauth.md)，`4200` 有历史 200 记录） | **补验收** | 合并覆盖 Cloud Code 直连 HTTP 路线（不另做 `#41` CLI）；按新标准补一次当前版本的流式与工具往返复验 |

---

### 表 B：补充扩展渠道（`R01–R16` 非重叠项与 11 月新增渠道）决策表

> 注：`R01`（见 `#57`）、`R02`（见 `#16`）、`R05`（见 `#12`）、`R11`（见 `#31`）已在表 A 合并计入，此处不重复列出。

| 编号 | 服务商 / 产品 / 渠道 | 目标场景 | 当前证据 | 决定 | 下一步及验收条件 |
| --- | --- | --- | --- | --- | --- |
| NEW-01 | 云知声 / U Plan 套餐 API（`unisound-u-plan-api` 原生 Responses） | 编码 + 聊天 | **真实请求通过**（[验收记录](unisound-u-plan.md)，隔离包跑通 `u2-flash` 两次读文件工具调用） | **补验收** | **排期 P2**：补齐 SSE 流式验证与标准四步「读→改→测→回复」隔离样例，并随手测包切入 `4200` 复验 |
| NEW-02 | Vercel / AI Gateway（`vercel-ai-gateway-api` 零价与月赠额） | 聊天 + 编码 | **真实请求通过**（[说明](vercel-ai-gateway.md)，`4200` 近 30 天 23 次非流式 Chat 200 + 正数用量） | **补验收** | **排期 P4**：补验真实 SSE 流式响应与工具调用往返，确认零价与月赠额 `402` 暂停隔离符合预期 |
| NEW-03 | Mistral AI / Studio & Vibe API（`mistral-studio-api` / `mistral-vibe-api`） | 聊天 + 编码 | **真实请求通过**（[线级对照回执](../progress/2026-11-24-mistral-studio-vibe-api.md)，`4200` 分别 1,298 / 813 次非流式 200） | **补验收** | **排期 P5**：实测 SSE 流式与 `codestral` 隔离四步编码闭环，核对无跨渠道回退 |
| NEW-04 | Amazon / QuickWork Social OAuth（`quick-oauth` 双向 WS） | 聊天 / 编码 | **已实现未实测**（[Quick 合同](quick-oauth-contract.md)） | **暂缓** | 本地 OIDC 动态注册与 EventStream WS 已落地；无真实账号刚需前暂缓，不空跑开发 |
| NEW-05 | OpenCode：按量 `opencode-api` / 订阅 `opencode-go-api` | 聊天 + 编码 + Embedding（原生 Chat / Responses / Messages / Embeddings） | **已实现未实测**（[接入合同](opencode.md)，无真实账号回执） | 两个独立 Key 账号池 | 依官方 Console / Go 规范使用 `oc_sk_` / `sk-` Key 与 `x-opencode-session` 会话头；共享模型命中 Go 订阅池时不向按量池溢出；按量池过滤并拒绝仅限官方客户端的零价免费聊天模型；含 Go `/v1/usage` 只读额度查询。待填入真实 Key 后验流式与四步编码闭环 |
| NEW-06 | Together AI / 官方聚合推理 API（`together-api` / `together-openai`） | 聊天 + 编码 | **已实现未实测**（[接入合同](together.md)，无真实账号回执） | **补验收** | 已补齐桌面模板、`/v1/models` 目录解析（仅文本类型）、原生函数工具保真、`together-status` 状态页与回环线测；Embeddings 需专用推理端点，不纳入当前固定公共 API 模板；待填入真实 API Key 后验流式与工具往返 |
| NEW-07 | Perplexity / 官方 Search API（`perplexity-search-api` / `perplexity-search`） | 专项能力（网页搜索） | **已实现未实测**（[搜索工具说明](../search-fetch-tools.md)，无真实搜索回执） | **补验收** | 已独立于 Sonar 聊天 `perplexity-api` 补齐桌面搜索模板、`POST /search` 探测契约、`perplexity-status` 状态页与 `search` 通用池映射（不含 Fetch）；待填入真实 Key 验 1 次真实网页搜索返回 |
| R04 | xAI / 官方模型 API（`xai-api`） | 聊天 + 编码 | **已实现未实测**（[审查回执](../progress/2026-10-27-xai-api-template-review.md)，当前 `4200` Key 返回 `403`） | **补验收** | 代码复用标准 OpenAI 兼容底座；更换有效额度 API Key 后按聊天流式 + 编码四步标准补验 |
| R08 | 阿里云 / 旧 Qwen 免费 OAuth | 聊天 | **资格受阻**（上游原免费 OAuth 已停用） | **不做** | 官方入口已下线，通义需求统一走 `R09a` 普通 API |
| R09a | 阿里云 / Qwen 普通 API（`qwen-api` / DashScope） | 聊天 + 编码 | **已部署并复验**（[收尾抽查](cursor-responses-tools.md#1-当前交付与部署状态已部署并复验)，`4200` SSE + 原生 usage 对账通过） | **保留** | 聊天流式与计量已复验；后续若将通义接入编程 CLI，再按需补跑一次四步工具闭环 |
| R09b | 阿里云 / Qwen Coding Plan 订阅 Key | 编码 | **资格受阻**（官方条款限定交互编码工具用途，网关转供边界未决） | **暂缓** | 保留既有独立配置支持，不与普通 API 混池，不主动扩写 |
| R10 | AWS / Bedrock Converse API（`bedrock-api` Bearer / IAM） | 聊天 + 编码 | **已部署并复验**（[收尾抽查](cursor-responses-tools.md#1-当前交付与部署状态已部署并复验)，`4200` EventStream + 原生 usage 对账通过） | **保留** | 聊天流式与计量已复验；如需承担编码主力再补跑一次四步工具闭环 |
| R14 | Luma Labs / 四渠道（`Agents API`、`LLM Inference`、`OAuth/MCP`、`Web`） | 图像/视频专项 + 聊天 | **真实请求通过（仅 MCP 目录/刷新）** / 其余**已实现未实测**或 `402` 额度受限（[四渠道状态](luma-development-status.md)、[Inference 合同](lumalabs-inference-contract.md)） | **暂缓** | 按用户已确认的额度放行规则封存现有成果：MCP 目录/刷新可用，Web 创作与高消耗分层暂缓，有明确充值预算需求再启用 |
| R15b | Suno / 官方 OAuth + MCP | 音乐专项 | **资格受阻**（[双渠道与 MCP 注册合同](../provider-suno-channel-contract.md)，官方提示当前账号暂未开放连接 AI 应用） | **暂缓** | 客户端注册已完成，待上游开放账号资格后再接续工具合同，不绕过限制 |
| R03 / R06 / R07 / R12 / R13 / R15a / R16 | 官网私有会话组（`Grok Web`、`FreeBuff Web`、`Qwen Web`、`Perplexity Web`、`ChatAIBot Web`、`Suno Web`、`Udio Web`） | 聊天 / 媒体逆向 | **已实现未实测**（仅有本地合成/回环探针，见 [网页会话合同](../provider-session-material-import.md)、[FreeBuff](../provider-freebuff-business-wire.md)、[Perplexity Web](../provider-perplexity-web.md)、[Suno](../provider-suno-channel-contract.md)） | **暂缓（冻结）** | 均属官网私有 Cookie/浏览器会话；保留既有源码不删，但按新开发模式**停止一切功能扩写**，优先使用各家官方 API |

---

### 表 C：既有主力渠道基线核对表（原 67 项之外）

| 渠道标识 | 服务商 / 产品 / 渠道 | 目标场景 | 当前证据 | 决定与维护策略 |
| --- | --- | --- | --- | --- |
| `chatgpt` (`codex-oauth`) | OpenAI / ChatGPT Codex OAuth 官方后端 | 编码可用 + 聊天可用 | **已部署并复验**（`4200` 近 30 天 **179,609** 次成功，含 141,555 次 Responses 流式与日常多轮编码；[合同](../codex-wire-fidelity.md)） | **保留（核心编码主力）**：持续守护稳定性，不做破坏性重构 |
| `openai-api` | OpenAI / Platform 官方 API Key | 编码可用 + 聊天可用 | **已部署并复验**（`4200` 近 30 天 **3,781** 次 Responses 流式成功 + 用量对账） | **保留（核心官方基线）** |
| `openrouter` | OpenRouter / 官方聚合 API Key | 聊天可用 | **已部署并复验**（`4200` 近 30 天 **103** 次成功，JSON 31 + SSE 72 + 用量；[验收](../progress/2026-10-25-openrouter-template-acceptance.md)） | **保留（多模型聚合主力）** |
| `gemini-api` | Google / Generative Language API Key | 聊天可用 | **已部署并复验**（`4200` 近 30 天 11 次成功 + `2026-11-28` 切换复验通过；[验收](../progress/2026-10-27-gemini-api-template-acceptance.md)） | **保留**（编码场景如需使用可按需补验四步工具） |
| `cohere` | Cohere / 官方 Chat v2 API Key | 聊天可用 | **已部署并复验**（`4200` 近 30 天 12 次成功 + `2026-11-28` SSE 切换复验通过；[验收](../progress/2026-10-27-cohere-template-acceptance.md)） | **保留** |
| `nvidia` | NVIDIA / NIM 官方 API Key | 聊天可用（非流式已验） | **真实请求通过**（`4200` 近 30 天 **39** 次非流式成功 + 用量；[验收](../progress/2026-10-25-nvidia-template-acceptance.md)） | **保留**（高频使用流式前补测一次 SSE） |
| `you` / `exa` / `tavily` / `linkup` / `jina` / `websearchapi` | 6 家官方联网搜索与网页读取 API | 专项能力（搜索/抓取） | **真实请求通过**（均通过独立真实账号搜索验收，见 `docs/progress/2026-10-25..26-*-template-acceptance.md` 与 [搜索工具说明](../search-fetch-tools.md)；注意不可发 `chat_completions`） | **保留（搜索专项基线）** |
| `custom-api` | 通用 OpenAI 兼容自定义渠道（承载本地 16 个第三方池） | 聊天 / 编码通用兼容 | **已部署并复验**（`4200` 近 30 天超 **22,300** 次真实 JSON/SSE 请求通过） | **保留**：所有无特殊协议的标准兼容新厂商一律直接走此底座，不单独立项写重复代码 |
| `anthropic-api` / `deepseek-api` / `groq` / `poe` / `azure-api` / `perplexity-api` | 主流厂商官方标准 API Key 模板 | 聊天 / 编码 | **已实现未实测**（当前本机无有效余额/Key：Anthropic/DeepSeek 为历史 `402`，Groq 为 `403`，Azure/Perplexity 仅本地合同审查，见 `providerTemplateAdaptation.ts`） | **按需补验收**：代码完备，切勿因模板存在误标为当前可用；待充值真实 Key 后按场景验收激活 |
| `flow-web` | Google / Flow 网页会话（非 FlowMusic） | 账号、积分、项目、图片与视频规格报价、项目视频状态 | 目录与空项目查询 **真实请求通过**（2026-12-13 隔离复验，非 4200 验收）；非空视频状态 **已实现未实测**；图片和视频生成 **资格受阻** | [纯 HTTP 验证](../provider-session-material-import.md#google-flow-账号检查)：137 个视频规格、70 个明确报价。两次单图及一次 Omni 1.2 Flash 3 秒视频均被拒绝（HTTP 200、RPC 7）；9:16 单图和视频均为 `flow_web_unusual_activity`。不启用浏览器或未验收的生成路由 |
| `gemini-web` / `gemini-canvas` / `chatgpt-web` / `aistudio-web` / `flowmusic-web` / `stitch-web` | 早期网页会话渠道 | 辅助聊天 / 专项实验 | `gemini-web` 近 30 天 15 次非流式成功；其余近 30 天仅 0–1 次记录（[说明](../provider-session-material-import.md)） | **冻结维护**：仅维持已跑通能力的被动兼容，不再投入新功能研发 |
