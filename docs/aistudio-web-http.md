# AI Studio Web：Playground HTTP 调用

`aistudio-web` 是独立的服务商模板，preset 为 `aistudio-web-reverse`，目标为
`https://aistudio.google.com/prompts/new_chat`。它不合并 Gemini Web、Canvas，
也不把官方 Gemini API Key、旧 Build app 或 CodeAssistant 当作 Playground 调用。

## 调用过程与运行依赖

生产路径为 Gateway canonical 请求 → Rust HTTP 执行层（网页 bootstrap、
模型目录、偏好与日志上下文、WAA challenge 与经摘要校验的解释器）→ 隔离的一次性子进程
`gateway.exe --aistudio-runtime`（静态链接的 Rust WAA 运行时与 SpiderMonkey）→
HTTP `GenerateContent` → 终止帧校验 → Gateway 公共 API 响应。

图片、音频、视频和 PDF 输入通过受限的 inline part 发送。WAA binding 按内容顺序包含
文本和媒体 base64，而不是仅绑定可见提示词；专用 ASR 可只含音频。无需 Drive OAuth、
上传、持久云端附件或清理文件，不读取用户 Drive，也不回退浏览器上传。

调用时不启动 Chrome、Edge、Firefox、Playwright、CDP 或 Node HTTP worker。
`gateway.exe --aistudio-runtime` 作为一次性隔离子进程，在读取配置、打开数据库和监听端口前分流；
只有该子进程初始化嵌入在 `crates/gateway-aistudio-waa` 中的 SpiderMonkey 上下文，
常驻服务进程绝不初始化 JS 引擎。每次生成使用 fresh proof，没有官方 API 或浏览器回退。
缺少已链接的 SpiderMonkey 运行时在发送认证网络请求前失败（`aistudio_http_waa_helper_missing`）。
该路径不是“完全不执行 JavaScript”的 HTTP 客户端。

该能力由默认开启的 Cargo feature `aistudio-waa`（随 `line-aistudio-web-reverse` 在 `api`、`web`、
`desktop` 三种版本中默认启用）提供，不再分发或加载 `aistudio-proof.exe`、`aistudio-runtime.dll`，
也不再依赖 Go 或 LLVM-MinGW 工具链。子进程环境被清空（仅保留 Windows `SystemRoot`），不从工作目录、
PATH 或环境变量搜索外部 helper。`crates/gateway-aistudio-waa/build.rs` 按
`spidermonkey.lock.json` 锁定的发布包（`aiaimimi0920/spidermonkey-msvc-static`）与 SHA-256，
或显式绝对目录 `GATEWAY_SPIDERMONKEY_DIR` 静态链接 MSVC ABI 的 `aistudio_mozjs_shim.lib`、
`js_static.lib` 与 `jsrust.lib`；WAA 宿主逻辑由上游 AIStudio2API `internal/waa`
（固定版本 `9b694a6b7c6439db1767a577994dfcc87a3cf588`）完整迁移为 Rust。
当前只有 Windows x64 MSVC 目标链接原生运行时。构建校验归档和静态库摘要、回读后端链接状态，
打包检查构建凭据并随包保留 SpiderMonkey（MPL-2.0）与 AIStudio2API（MIT）的来源及许可说明。
离线条件及验证命令见[构建合同](devtest-build.md#ai-studio-静态库依赖)。

Rust 负责私有子进程管道的输入限额、字段校验、结果封装和公共图片检查。图片只允许四个固定
HTTPS 域，固定公网 DNS 解析结果，不带认证信息、不走代理、不跟随跳转，最长 10 秒、
流式计数最多 4 MiB，非空且为 HTTP 200、`image/` 才通过。该检查不负责解码图片。
同一次 proof 中所有页面和子框架共享 4 个图片线程、16 个排队位置和 64 次注册预算。
URL 超过 16 KiB、队满或已过期时返回加载失败，超出注册预算时整次 proof 失败。
排队、执行及交回 VM 的回调均计入未完成任务，关闭时取消尚未开始的任务。

TTS WAV、PCM 格式化无需 ffmpeg；MP3 编码优先使用可信宿主设置的绝对路径
`AISTUDIO_FFMPEG_BIN`，未设置时可从宿主 PATH 的绝对目录解析已安装的 ffmpeg；
忽略相对／当前目录 PATH 项，不分发编码器。编码器仅通过管道处理 PCM，禁止访问网络协议，不写媒体临时文件；
缺失依赖在发送认证网络请求前失败。调用者不能通过请求体指定可执行文件。编码管道读写失败、
输出超限、超时或调用取消时，按宿主进程树清理，不返回截断的音频。

## 凭据与生命周期

浏览器仅在选择网页登录时用于用户正常登录、随后导入必要 scoped Cookie；也可通过
专属网页会话 JSON 粘贴／文件入口离线导入自己的最小材料。账号的
`runtime_state_object_key` 指向 schemaVersion 1 的 `aistudio-web` Cookie 对象。
对象由 Gateway 正常存储 owner 读取，不接受调用者在请求中指定可执行文件或任意目标。
不导出完整浏览器状态，不把 Cookie、认证头、proof 或网页正文放入日志／验收报告。

Cookie 材料上限 32 KiB、64 条；首次网络请求前按紧凑 JSON 计数，Cookie、body（含两种
system 字段拼写和 JSON 转义）、模型、超时与输出格式总计不超过 9 MiB，超限返回 413。
请求媒体合计上限 6 MiB、16 个媒体 part，WAA binding 上限 9 MiB，contents 的可见内容文本
连同分隔空格上限 8 KiB。HTTP 目标固定、禁止重定向；解码后生成响应上限
32 MiB，输出媒体及文本合计上限 20 MiB。总调用 deadline 最长 180 秒，隔离 proof 子进程
有独立 65 秒外层超时（内部 60 秒截止时间），MP3 编码最长 15 秒且输出最多 8 MiB。
proof 准入上限为同一 Gateway 进程内 2 个；子进程由 `kill_on_drop` 与超时边界回收。
这不是多实例全局并发限制，也不构成未经测量的内存峰值保证。

隔离 proof 子进程不输出异常文本、阶段名或分段计时。失败时只返回 `ok: false`，本地截止时间
已到时另带 `timedOut: true`；若二进制未链接 SpiderMonkey 则退出码为 2。常驻进程将启动或未链接
失败归为 `aistudio_http_worker_failed`（不处罚模型），将超时归为 `aistudio_http_deadline_exceeded`，
其余运行失败归为 `aistudio_http_waa_failed`。错误不回显输入片段，不触发重试。

用量仅接受非负 JavaScript 安全整数（包括 `4.0` 这样的整数写法），缺少输入、候选、总量
中任一项时整组未知，不补零。非法计数按响应错误处理。

离线单测通过合成 HTTP 和原生执行回调校验执行顺序、准入失败零请求、摘要错误不调用原生执行、
生成失败不重放；另在 Rust 内直接校验 Cookie 签名、Playground wire 编解码、媒体 base64 规范性、日志上下文
protobuf 重编码、WAV/PCM 封装及 `gateway-aistudio-waa` 的 challenge／URL／编码／事件循环合同，
无需启动浏览器、网络或真实账号。

管理 UI 的“添加账号”及账号库“手动添加”现已接入 AI Studio 专用网页登录导入。
可填写账号名称；普通登录阶段无自动化／调试连接，用户进入对话界面后只关闭本次专用
窗口，程序随后短暂重开导入必要 Cookie。该导入会话单进程最多并行 1 个，外层超时
25 分钟，浏览器／Node 沿现有进程树 owner 回收。导入仅执行只读 bootstrap／ListModels，
不执行生成、Drive 授权或 WAA proof，不要求先配置原生库。

私有子进程管道中的 Cookie 由 Rust 正常对象存储 owner 写入；普通管理响应和路由配置
只保留对象引用，随后沿现有 revision/CAS 合并保存。仅将目录中存在、当前实现支持的
四项模型纳入账号：`gemini-3.5-flash-lite`、`gemini-3.5-transcribe`、
`gemini-3.8-flash-lite-tts`、`gemini-3.1-flash-lite-image`，不伪造 `verified_models`。
网页登录导入入口限 Windows 本地桌面浏览器，尚未接远程宿主；新管理入口的真实重新
登录整链尚未验收，已存账号不因本轮 UI 修改而重新导入。

“添加账号”的网页会话 JSON 分支不启动浏览器，也不执行 bootstrap／ListModels；只做
格式、作用域、大小及必需签名 Cookie 校验，然后交给同一存储和 revision/CAS 保存链。
默认模型是手动路由提示，非已发现目录或 verified models。详见
[网页会话材料导入合同](provider-session-material-import.md)。该分支的合成回归不代表新材料
已通过真实上游认证；调用仍复用已有 HTTP-only 执行链。

bootstrap 重定向到 Google 登录时返回固定 `aistudio_http_login_required`，不自动跟随登录页。
当前没有完成长期 Cookie 刷新及 `Set-Cookie` 持久化验收，可能需要用户正常重新认证；
不能把一次成功解释为永久免登录。生成没有幂等键，失败不自动重试或改道重放。

`GenerateAccessToken` 的 `401 / unauthorized_client` 仅表示缺少可选的 Drive 授权，
不是整个登录失效。该 RPC 已从生产 inline 路线移除，诊断分类仍有回归保护。

## 控制台文本测试

在服务商测试中选择目标账号、`gemini-3.5-flash-lite` 和一道题。显式试题和测试计划
使用该账号的 Playground 文本调用路径，不切换账号。未配置计划的空探测、模拟传输、
映射到图片／语音／转写模型的文本题均不执行生成。`passed` 仅表示收到完整非空答复，
设置标准答案后另看 `correct`。

测试结果会直接提示可识别的失败原因，详情保留错误码。缺少原生组件
（`aistudio_http_waa_helper_missing`）发生在向 Google 发送请求之前，保留失败审计但
不因此处罚被测试模型。重新登录不能修复部署问题。仅在明确收到 `aistudio_http_login_required` 时提示 Google 要求重新登录；
登录资料不完整、权限不足和模型不可用分别提示。

## 支持的公共入口

| 入口 | 范围 |
| --- | --- |
| `/v1/chat/completions` | 文本及 inline 图片、音频、视频、PDF 理解 |
| `/v1/images/generations` | 单图生成，原生图片模型，`b64_json` 或 data URI 响应 |
| `/v1/images/edits` | multipart 图片编辑；不支持 mask、批量、quality/style 等控制 |
| `/v1/audio/transcriptions` | multipart 音频，专用 ASR 或普通多模态模型；JSON 或纯文本 |
| `/v1/audio/speech` | 原生 TTS voice；WAV（默认）、PCM、MP3 |

图片可用 OpenAI `image_url` data URI；音频可用 `input_audio`（例如 wav/mp3）；PDF 可用
`file`/`input_file` 的 `file_data` data URI。视频可用 Gemini `inlineData` 或 `fileData`
data URI part。兼容 `inline_data` 等 snake_case 别名。不解析远程 URL、本地路径或外部 file ID。

`gemini-3.5-transcribe` 当前只支持自动语言、无 prompt hint 的基本转写，不伪造时间戳、
说话人或 verbose JSON；普通多模态模型可以接受受限语言／上下文提示。TTS 不静默忽略变速
或额外控制；截断语音不作为完成音频交付。图片 `size` 按现有宽高比映射，不保证精确像素尺寸。

## 已验收结果

2026-12-13，Rust HTTP 执行层与静态链接的 `crates/gateway-aistudio-waa`（MSVC SpiderMonkey
`v152.0.4-aistudio2api.1-msvc.1`）在桌面 `devtest` 包隔离实例上达到 **真实请求通过**：
仅挂载 `aistudio-web`（`aistudio-web-reverse`）路由时，公共 `/v1/chat/completions` 使用
`gemini-3.5-flash-lite` 完成真实文本生成（HTTP 200、21 字节随机校验令牌精确匹配、`finish_reason=stop`），
随后公共 `/v1/images/generations` 使用 `gemini-3.1-flash-lite-image` 完成真实图片生成
（HTTP 200、1024×1024 JPEG、467,589 bytes）。全程 245 次进程树采样仅观察到隔离子进程
`gateway.exe`（`--aistudio-runtime`），未观察到浏览器、`node.exe` 或 `aistudio-proof.exe`，
实例经 `/v1/internal/gateway/runtime/drain` 正常退出（exit 0）。

以下保留 2026-11-01 旧运行组件的历史证据供对照：
Gateway 公共 `/v1/chat/completions` 使用 `gemini-3.5-flash-lite`，
非流式文本与 buffered SSE 各一次真实调用成功：HTTP 200、随机文本精确匹配、
`finish_reason=stop`，SSE 含 `[DONE]`。调用进程树采样未发现浏览器，独立实例正常 drain。
这不是官方 API 回退或 fixture 成功；详情见
[r36 真实验收记录](progress/2026-11-01-aistudio-http-public-api-r36.md)。

同日新增多模态公共 API 验收：图片、PDF、音频、视频理解，图片生成／multipart 编辑，
专用 ASR JSON／text，以及 TTS WAV／PCM／MP3，均已有真实成功证据；生成的 WAV
再经专用 ASR 转写与原句匹配。三个隔离实例均正常 drain，进程树采样未观察到浏览器。
首批 12 项中有两项返回通用错误，后续仅针对这两项分别新建单项验收并成功；保留失败，
不声称首批全绿或稳定性问题已解决。图像编辑的颜色修改成功，但文字不保证保真。

## 能力边界

- 生产 HTTP 实现保留多轮顺序、system instruction 和基本采样参数，兼容 canonical 的
  `system_instruction` 字段。图片、TTS 可返回纯媒体，不强行要求附带文本。
- 完成帧必需；重复文本 delta 必须追加，不能误当累计前缀丢弃。PCM chunks 按序合并，
  thought 文本及媒体不返回给调用者。专用 ASR transcript metadata 不重复追加。
- SSE 当前在完整响应后转换并返回，属于 buffered SSE，不是真实逐 token 流式透传。
- 当前网页音乐和视频生成入口标注 Paid；视频入口要求关联付费 API key。本轮未关联密钥、
  未启用付费请求，也未交付这些生成接口。这是账号前置条件及实现边界，不是平台不支持。
- Live 实时双向会话尚未接入；当前 Playground 模型目录未发现 embeddings 模型，
  不借用 Build 或官方 API 来冒充 Playground 支持。未实现的原生 schema／函数等控制仍明确拒绝。
- 显式 fixture 合同保留；fixture 通过不作为真实上游证据。
- WAA challenge 使用 `src/upstream/aistudio/web_reverse/execution/http/bootstrap.rs` 内置的官网网页公开 WAA key，
  不使用用户的 Google Cloud 凭证，也不复用 AI Studio RPC key；不需要部署方另行注入授权。
- 桌面托管模式默认隔离父进程的 `GATEWAY_*` 环境；网页登录导入（`scripts/aistudio-auth-worker.mjs`）仍运行包内
  Node 导入脚本，生成链路已全部收敛进 `gateway.exe`。
- 正常管理 UI 的专用导入已接线并有合成回归；真实交互尚未完成整体验收。
  单包回归仅验证内部组件随包交付及定位，不代表真实原生构建、上游授权或正式分发审计完成。
