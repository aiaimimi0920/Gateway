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

管理入口复用 `POST /v1/internal/gateway/console/gemini-auth-sessions`（离线 `webSessionJson` ≤64 KiB、1–64 条 Cookie；本地 Windows 宿主另支持专用浏览器登录）。各产品的 Cookie 集合存入受保护对象存储，路由配置保留 `runtime_state_object_key`；Gemini Web 主认证字段仍沿用现有密钥提交机制，旧的平面 Cookie 配置继续可读。

Gemini Web 和 Gemini Canvas：凭据池的「添加账号」、账号库的「手动添加」和通用添加入口均打开所选池的录入表单，默认「普通浏览器登录并自动导入」。确认敏感信息权限后，点击「网页登录并导入」，在 Gateway 所在 Windows 电脑新开的普通 Chrome/Edge 独立窗口中只登录本次要导入的账号，进入 Gemini 后关闭该浏览器窗口，保持 Gateway 导入对话框打开。随后自动检测、导入所选池并沿现有授权/CAS 链保存，无需获取 JSON 或发送提示词。失败不发布账号草稿；保存是否生效以保存成功提示为准。JSON 保留为高级兼容入口。

普通浏览器模式通过显式 `browserMode: "system"` 请求启动，校验管理认证、敏感信息权限、目标模板/官方地址与当前修订；旧客户端未指定模式时保留原助手 API，当前 Web/Canvas UI 不再使用该助手。登录阶段不使用 Playwright、自动化或调试参数，不读取日常浏览器资料；关窗后短暂重开 Gateway 自有临时 profile，限回环 CDP 读取 Cookie，关闭进程并清理目录。只保留 Gemini 作用域内未过期的非分区 Cookie；账号索引固定为新 profile 的默认账号 `0`。本模式尚不支持远程宿主或 Linux。

Windows 两次启动都向 Chrome/Edge 传入普通盘符形式的临时目录。Rust 规范化得到的 `\\?\` 路径可能让浏览器重开后丢失持久登录状态。每次启动前均重新核对目录身份，清理仍以原规范路径为准；不会复制日常浏览器资料或延长站点会话有效期。

新录入器使用 Rust 和本机 Chrome/Edge，不依赖 Node.js。关窗后先只读检查官方 Gemini 顶层页面的默认账号路径、可见账号控件和输入区。兼容本地化菜单、页眉中的 Google 头像按钮、可编辑输入区及开放的网页组件；不跨框架读取。页面检查只返回固定状态码，不返回姓名、邮箱、页面内容或头像链接。`gemini_account_control_missing` 表示只识别到输入区，`gemini_composer_missing` 表示只识别到账号菜单，不等同于账号失效。

浏览器确认登录后仍须通过本地 Cookie 格式、作用域及请求头校验。Gateway 按现有出站策略对官方 `GET /app` 做一次只读联网检测（6 秒，不跟随跳转、不重试）。若返回明确登录跳转、HTTP 401 或重新登录页面，在写入对象和生成草稿前拒绝保存。浏览器中尚未完成的验证也不能导入。

联网检测与保存分开提示。浏览器已确认登录且材料有效时，网络故障、超时、Google 对独立 HTTP 请求的异常流量验证、非登录跳转及不完整页面等仅提示连接未确认，不丢弃账号草稿。只有完整的实时页面信息才显示网页连接正常。导入对话框展示检测结果，凭证是否已保存以授权提交结果为准。检测不发送聊天或生成请求，不代表模型或额度测试通过，不改变实际调用时的认证、挑战或错误处理。

录入期间配置草稿或授权改变时停止接收结果，保留用户编辑。普通浏览器仍可能要求 Google 安全验证，Gateway 不绕过验证或关闭账号保护。真实 Google 登录与当前页面布局仍待手测。独立旧版 `gemini-canvas-chat` 继续使用原助手和手动完成信号，不支持会话 JSON。

系统录入会话通过无请求体的只读 `POST /v1/internal/gateway/console/gemini-auth-sessions/:session_id` 查询状态，
使同源浏览器与授权、创建请求保持相同的 `Origin`，不会触发手动完成。保留原 `GET` 接口兼容旧客户端；
同源浏览器的 `GET` 可能不带 `Origin`，不会将其 `Host` 视为等价授权。系统录入会话允许正常的敏感信息授权自动续期：轮询携带当前有效 `x-secret-grant`，
另以仅存内存的 `x-gemini-auth-owner` 保留创建时授权的回执归属（服务器只保存其哈希并绑定管理主体）。
归属凭据不代替有效授权；无 owner 头的旧客户端仍须使用原授权。授权丢失、身份/宿主切换、
配置修订或未保存草稿变动仍使旧结果失效；异步完成交给最新授权下的保存回调。
关窗后的 CDP 检查在统一 20 秒内重新枚举默认账号 `/app` 页面，跳过介绍页和其他账号页，
允许页面导航后重建上下文，不把页面存在或 Cookie 存在当作登录成功。关闭 Gateway
导入对话框目前只停止前端接收，请同时关闭专用录入浏览器，避免旧会话继续占用导入名额。

| 模板 (`preset`) | 必填 Cookie 与域名作用域 | 当前运行方式与能力边界 |
| --- | --- | --- |
| `gemini-web` | `.google.com` / `gemini.google.com` 的 `__Secure-1PSID`（可选补 `__Secure-1PSIDTS`），`path="/"`，`authUser: "0"` | Direct HTTP 会话引导与文本对话，已登记模板实测回执 |
| `gemini-canvas` | 匹配 `https://gemini.google.com/` 的 `SAPISID` / `__Secure-1PAPISID` / `__Secure-3PAPISID` | **调用阶段纯 Rust Direct HTTP**（`q4uTj` / `RouteLlmRequest`，不启动浏览器）；已验文本、buffered SSE、生图/改图、TTS WAV、图文/音视频/PDF 理解；音乐与视频生成未开放（返回 `gemini_canvas_host_media_contract_unavailable`）。生图优先使用运行时抓取的页面 API key，未抓到时回退到代码内置的官网公开页面 key（`GEMINI_CANVAS_PUBLIC_PAGE_API_KEY_FALLBACKS`），不使用用户的 Google Cloud 凭证 |
| `aistudio-web` | `SAPISID` + `__Secure-1PAPISID` + `__Secure-3PAPISID` 三项齐全，匹配 `aistudio.google.com` | Rust HTTP + `gateway.exe` 隔离宿主静态链接原生运行时（生成不启动浏览器或 Node），支持多模态对话、生图/改图、ASR 与 TTS；详见 [AI Studio Web](aistudio-web-http.md) |
| `stitch-web` | `.withgoogle.com` / `stitch.withgoogle.com` 有效会话 Cookie（如 `OSID`），`authUser: "0"` | 纯 Rust HTTPS 调用 Nemo `batchexecute`，操作别名 `stitch-design` 返回项目与 HTML screen 清单（单次最长 180s，不支持工具/附件/逐 token 流） |
| `flow-web` | `.google.com` / `flow.google.com` 的 `__Secure-1PSID`，`authUser: "0"` | Google Flow 账号与积分、项目列表、模型目录及报价：**真实请求通过**（Rust Direct HTTP）；图片和视频生成：**资格受阻**，不发布模型路由。与下文 `flowmusic-web` 独立。 |

### Google Flow 账号检查

在服务商或账号的「测试」中选一个已启用账号，点击「验证登录并查积分」「读取项目」或「模型报价」。无需配置模型，打开弹窗不会自动查询。积分为当次可用值，只有上游提供有效时间时才显示重置时间；项目按 ID 去重，最多显示 50 项。

管理接口 `POST /v1/internal/gateway/console/providers/{id}/probe` 需要管理认证和 `x-secret-grant`。请求 `{"credentialIds":["账号 ID"],"flowRead":"credits"}` 或将 `flowRead` 改为 `projects`、`models`，不能同时提交模型、提示词、媒体或测试计划。检查 `result.results[0].status`，成功数据在 `flowWeb`，不只看 HTTP 状态码。旧单账号测试及无请求体的池测试只查积分。响应为 `no-store`，不写测试历史、模型健康、计费或登录材料。

「模型报价」将目录和账号积分合并在一次 `batchexecute` 请求中。只展示图片和视频系列（含放大等处理规格）；按当前账号档位匹配唯一、明确的积分数。缺失、歧义或复杂报价显示「未提供」，与明确报价 0 区分。目录的启用标记和报价不是调用授权，也不是实际扣费凭据；不写入 `supported_models`、路由或公共模型列表。

选择视频系列后，可在当次目录内按模式、时长、分辨率、方向筛选。只保留同时满足所有选定条件的规格；多个选项逐个显示 ID 和报价，不按相近时长、分辨率或其他账号档位替换。无法确认参数的规格仍可在清空筛选后按 ID 查价。编辑、放大不把输入限制当成生成时长，放大报价不是从文生视频到最终分辨率的合计价。

「读取项目」→「查询视频任务」使用 `{"credentialIds":["账号 ID"],"flowRead":{"videos":"项目 UUID"}}`。每次在同一会话重新核对项目列表，只有当前账号列表中的前 50 个项目可选。结果 `flowWeb.kind="videos"`，包含 `projectId`、`truncated` 和最多 50 个可识别的视频条目（`mediaId`、`status`、可选 `createdAt`）。状态为 `running`、`completed`、`failed` 或 `unknown`。这是一次项目快照，不是全量作业历史；无可识别条目不等于项目从未生成过视频。

「单独查看」使用 `{"credentialIds":["账号 ID"],"flowRead":{"video":{"projectId":"项目 UUID","mediaId":"媒体 UUID"}}}`，沿用同一项目权限检查和上游查询。Gateway 在列表截断前按媒体 ID 精确筛选，仍返回 `kind="videos"`，仅含 0 或 1 条，`truncated=false`。空列表仅表示此次快照未见该任务，不推断完成、失败或删除。任务详情中的「刷新状态」保留原账号、项目和媒体 ID；「返回列表」重新读取项目。不自动轮询、下载媒体、返回提示词或签名链接。

失败信息区分上游 HTTP 状态与 RPC 状态（例如 `Google Flow RPC 7`），不回显上游正文。明确的额度、异常活动和模型权限原因优先；仅有 RPC 8 时报告 `flow_web_resource_exhausted`，不能断定积分用尽。单任务查询和新增诊断为**已实现未实测**，不改变下文的生成资格结论。

项目查询参考 [magpie-flow-video 的项目请求](https://github.com/isisosiris107-hub/magpie-flow-video/blob/38700c1f51e588aea1cf8235b21c6c1e3cf9f0f1/flow.mjs#L407)、[任务状态样例](https://github.com/isisosiris107-hub/magpie-flow-video/blob/38700c1f51e588aea1cf8235b21c6c1e3cf9f0f1/test.mjs#L138-L155) 和 [gflow-py 的状态字段](https://github.com/franksong2702/gflow-py/blob/cc3d45726982a295a462a6d68cd4c7ed9a14f9e5/src/gflow/_proto/parsers.py#L253-L266)。视频规格按 [两版公开目录样本](https://github.com/isisosiris107-hub/magpie-flow-video/tree/38700c1f51e588aea1cf8235b21c6c1e3cf9f0f1/fixtures) 识别输入类型、方向、时长与目标分辨率；未接入参考项目的运行时或生成流程。

协议参考 [gflow-py 的目录字段](https://github.com/franksong2702/gflow-py/blob/b43ca08698abf76e04430e07556fa5b3828eacd8/src/gflow/_proto/parsers.py#L87-L148)，未引入外部运行时。[gflow-cli 的 direct_http](https://github.com/ffroliva/gflow-cli/blob/07c619457d5df5395e2f9a89e5460a976cf05b8f/docs/DIRECT_TRANSPORT.md#L1-L11)、[flowfast](https://github.com/JvanLeeuwen4/flowfast/blob/6d2ebc0185bfaea30a079180806474142cc921ae/README.md#L22-L24) 和 [gflow-py](https://github.com/franksong2702/gflow-py/blob/b43ca08698abf76e04430e07556fa5b3828eacd8/README.md#L11-L15) 在提交生成时仍依赖浏览器验证，不符合本渠道的请求约束。

2026-12-12 用隔离 Gateway 管理路由与现有账号实测 `flow.google.com` 的 `nzlxg`、`UpteDb` 和 `HTrJv`，当次共返回 13 个系列、144 个规格，未替换日常实例。参考 [agy-google-flow 的账号查询思路](https://github.com/LanceHE6/agy-google-flow/blob/a536cc64bb4dc5d486ed583b228b48ba371ae3c4/server/browser.mjs)，不使用其浏览器生成流程。请求阶段不打开浏览器、不跟随登录跳转、不重试。没有可验证的纯 HTTP 生成授权流程时，即使手工配置图片或视频路由，也在提交前返回 `503 flow_web_fresh_proof_unavailable`，不切换到其他渠道。

2026-12-13 隔离管理路由复验：积分、项目、目录及项目视频查询（`Zzl0ze`）均为**真实请求通过**。13 个系列共 144 个规格，视频规格识别 137/137，其中 70 个有明确报价。唯一项目的场景和媒体列表均为空，已按带模型清单的空项目响应处理；非空视频任务状态仅通过离线测试，**已实现未实测**。未提交生成、未写回凭据。脱敏回执：`target/provider-evidence/flow-web-video-read-20261213-041506.json`。

**纯 HTTP 生成资格受阻**。此前两次分别授权的隔离单图验证均使用原账号、唯一现有项目、实时报价为 0 的 `BELUGA_THINKING_MED`。两次均为 HTTP 200，但 `ogiZ0b` 的 RPC 状态为 7，未返回载荷，积分读数均为 1050 → 1050。可用积分不等于[每日图片模型额度](https://support.google.com/flow/answer/16729550?hl=en)。

| 单图请求体 | 拒绝证据 | 脱敏回执（`target/provider-evidence/`） |
|---|---|---|
| 1:1，14 槽，参考 [gflow-py](https://github.com/franksong2702/gflow-py/blob/cc3d45726982a295a462a6d68cd4c7ed9a14f9e5/src/gflow/_proto/builders.py#L112-L133) | 旧探针在状态文本中匹配到 `unusual_activity`，未保留原始帧 | `flow-web-image-20261213-0057.json` |
| 9:16，12 槽，按 [gflow-cli 同模型实测组合](https://github.com/ffroliva/gflow-cli/blob/07c619457d5df5395e2f9a89e5460a976cf05b8f/docs/DIRECT_TRANSPORT.md#L32-L41)；无参考图 `item[2]=null`、`payload[2]=1` 也见 [Flow Kit](https://github.com/crisng95/flowkit/blob/0ff5b5e514ab4881c71b97f467f27853961225f4/agent/services/flow_batch.py#L385-L399) | Gateway 库测试按 RPC 状态字段识别为 `flow_web_unusual_activity`；无数字公开码。停止提交，凭据对象修改时间未变 | `flow-web-image-portrait-20261213-020241.json` |

仅改这些业务字段不足以恢复生成，不能推断 Google 已通过请求体校验或确定具体触发条件。HTTP 403、RPC 7 与明确的异常活动均不按登录失效处理。成功响应目前仅按[媒体与工作流关联样例](https://github.com/ffroliva/gflow-cli/blob/07c619457d5df5395e2f9a89e5460a976cf05b8f/tests/api/transports/test_migrated_images.py#L40-L81)离线验证，不下载或记录图片链接。记录匹配不代表图片可下载、模型已确认或扣费已结算。

单图提交只在默认忽略的 `flow_web_live_image_http_once` 测试中，非生产路由。需要单独授权、指定本地对象根和账号；`FLOW_WEB_IMAGE_ACTION=quote` 只查价。提交必须另选 `submit-one`、显式给出积分上限和本次授权的 UUID。上限只校验当次报价，不保证结算金额。同一 UUID 不重复提交；遇到拒绝、超时或结果不明不得自动重发。

**文生视频隔离验证（2026-12-13）**。[magpie-flow-video 作者报告](https://github.com/isisosiris107-hub/magpie-flow-video/blob/38700c1f51e588aea1cf8235b21c6c1e3cf9f0f1/README.md#L281-L284)多种规格生成成功。Gateway 测试按其[文生视频业务字段](https://github.com/isisosiris107-hub/magpie-flow-video/blob/38700c1f51e588aea1cf8235b21c6c1e3cf9f0f1/flow.mjs#L353-L400)和[回执样例](https://github.com/isisosiris107-hub/magpie-flow-video/blob/38700c1f51e588aea1cf8235b21c6c1e3cf9f0f1/test.mjs#L121-L155)实现，不运行第三方代码、不移植其人机验证处理，不能视为完整复现。原账号实时查到 Veo 3.1 Lite 8 秒和 Omni 1.2 Flash 3/5 秒分别为 10、9、15 积分。只读演练回执：`target/provider-evidence/flow-web-magpie-dry-run-20261213-050416.json`。

单独授权后，隔离驱动调用 Gateway 的 Flow Rust 模块，用原账号、唯一现有项目提交 1 条 `macaron_cookie_t2v_3s`（9:16、720p、报价 9）。HTTP 200，`YhhmEf` 的 RPC 状态为 7，按状态字段识别为 `flow_web_unusual_activity`，无数字公开码、载荷或任务回执。余额读数 1050 → 1050，不代表最终结算。未重发、未写回凭据、未切换日常实例。脱敏回执：`target/provider-evidence/flow-web-video-once-20261213-051419.json`。

默认忽略的 `flow_web_live_video_dry_run` 只查项目、目录并在本地组装草稿。`flow_web_live_video_http_once` 要求单独授权、本地账号、`FLOW_WEB_VIDEO_ACTION=submit-one`、一次性 `FLOW_WEB_VIDEO_RUN_ID` 且未设置只读标记；仅测试上述 3 秒规格，报价上限 9。提交前原子占用运行号；只有唯一回执对应的项目和媒体 ID 才可用于有界只读轮询，受理不等于完成。遇到拒绝、超时或未知结果不重发。两个入口均不在生产路由中。

Gemini Web 和 Canvas 保留 Cookie 的域、路径、安全标志和过期时间，`/app` 与 RPC 分别选择适用项。如果登录快照里有 Gemini 域的 `OSID` 或 `__Secure-OSID`，可一并导入，不要把其他 Google 产品的同名 Cookie 混入。支持 Chrome 导出的 `expirationDate` 或 Playwright 的 `expires`（二选一），未提供时视为会话 Cookie；可提供与域写法一致的 `hostOnly`。仍须使用下方 Gateway JSON 外层结构，不读取第三方服务账号、API Key 或完整浏览器状态。参考 [Gemini2API](https://github.com/xwteam/gemini2api) 和 [Gemini2API Plugin](https://github.com/xwteam/gemini2api-plugin) 的 Cookie 作用域设计，未引入第三方插件或自动保活。

Gemini Web / Canvas HTTP host 遇到 Google 异常流量验证时，分别报告 `gemini_web_browser_challenge_required` / `gemini_canvas_http_challenge_requires_user`。验证跳转在推理 API 返回 `503`，内部审计保留上游原始 `302`；Gateway 不跟随跳转、不自动换账号或重试，也不因该错误降低凭据健康状态。明确的 Google 登录跳转则报告会话失效并返回 `401`。普通浏览器能打开网页不代表 Gateway 的 Direct HTTP 也已通过验证。

验证 Canvas 账号的文本调用时，在服务商测试中选择该账号和 `gemini-3-flash-preview`，发送一道有预期答案的题目。标准 `gemini-canvas-browser-relay` 模板复用实际聊天的 HTTP 路径，不切换账号。测试结果中的 `passed` 表示收到了完整回复，`correct` 才表示答案匹配。图片和语音模型不执行文本测试，显示 `unsupported` 不代表登录失效。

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

没有现成 JSON 时，可以在已登录的 Gemini 标签页打开 Chrome/Edge 开发者工具，进入「应用（Application）→ 存储（Storage）→ Cookie → `https://gemini.google.com`」。按上表仅把所需行的名称、值、域、路径及有效期填入示例；保留原有 `secure`、`httpOnly` 属性，过期时间用 Unix 秒，浏览器显示 `Session` 时用 `-1`。只在本机操作，不要导出整份浏览器状态或网络记录。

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
