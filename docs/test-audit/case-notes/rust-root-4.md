# rust-root-4：用例断言索引

未标记改动的契约默认保留。这里记录静态审阅的实际断言和改进候选；最终采用的改动与运行状态见上一级台账。局部旧行号按审阅基线定位，不能据此认定候选已落盘或用例已在运行环境执行。

## 记录 111

已用基线 `target/test-audit/rust-workspace-baseline.json` 的 `rust-suites.gateway.testcases` 原始键序，与当前源码交叉定位 **#5596–5855，共 260 项**。以下路径相对 `src/upstream/`，`编号@行` 是测试定义及该项核查的断言或行为。未修改文件，未运行测试或构建；合成、本地回环和类型检查均不代表真实上游验收。

### Gemini API 与 Canvas Program

- `gemini/api/media/music/frames.rs`：5596@134 ASCII 预览截断及换行/NUL 归一；5597@123 UTF-8 预览不切断字符且受字节限制；5598@145 `audioChunks` 置音频标记并识别 `audio/pcm`。
- `gemini/api/request_plan.rs`：5599@128 模块化生成请求为 `POST` 并走 `generateContent`；5600@160 流式兼容 URL 与请求体。
- `gemini/canvas_program_web_reverse/tests/endpoint_contracts.rs`：5601@286 `batchexecute` 更新 bootstrap 和 prompt；5602@341 StreamGenerate 替换 prompt 并保留查询参数；5603@406 只替换首个 prompt；5604@392 无 key 模式别名；5605@62 HTTP 耗尽 `503`；5606@103 GET 非法 JSON `500`；5607@82 非法 JSON `500`；5608@42 缺 app endpoint handle `400`；5609@124 使用匹配动作的 prompt；5610@254 忽略视频下载目标；5611@234 读出音乐下载目标 URL；5612@4 显式 invoke 合同优先；5613@211 视频请求要求显式 app 合同。
- `gemini/canvas_program_web_reverse/tests/payload_contracts.rs`：5614@96 按操作选择 runtime 状态；5615@75 bootstrap 默认 `discoveryOnly=true`；5616@58 保持 probe 形状；5617@129 fetch 选浏览器 profile 状态；5618@149 创建请求匹配 `ujx1bf` 合同；5619@26 保留显式 `disabled`；5620@42 保留显式 `required`；5621@4 写 program owner 标记及默认 `preferred`；5622@291 bootstrap 不完整 `500`；5623@271 bootstrap 无 handle patch `500`；5624@251 create 无 handle patch `500`；5625@311 终态具体 app 命中时提升最新 pair；5626@232 仅 conversation 合成 app 路径；5627@190 从 create 响应提取 Canvas handle。
- `gemini/canvas_program_web_reverse/tests/response_contracts.rs`：5628@283 无效 Base64 等 bytes 错误合同；5629@193 connected fetch 成功解码及 `200`；5630@124 bootstrap 解码为 `bootstrap_program`；5631@253 GET 缺 body/非法 JSON；5632@225 普通 fetch 缺 body/非法 JSON；5633@4 patch 优先 bootstrap 的操作；5634@53 终页为泛 app 时提升最新视频 pair。
- `gemini/canvas_program_web_reverse/tests/runtime_contracts.rs`：5635@31 identity 注入 headers 和查询 key；5636@4 GET 保留方法且无 body；5637@243 支持 invoke 合同的 `music` 操作；5638@186 handle 仅同模态可用；5639@210 缺操作触发 rebootstrap；5640@163 locator 回退 payload response ID；5641@136 payload handle 结合流 response ID；5642@118 页 URL 优先 program URL；5643@103 源路径回退 conversation ID；5644@84 优先具体 app 路径；5645@25 有 WS 合同优先 canvas proxy；5646@311 browser invocation patch 保留 handle；5647@271 清 concrete handle 但保留 `shareId`。

### Canvas Web Reverse

- `gemini/canvas_web_reverse/execution/browser_requests_tests.rs`：5648@11 媒体 worker 失败仅调用一次，不 retry/fallback。`gemini/canvas_web_reverse/result/invocation.rs`：5649@223 无 code 的可重试网络错误仍给重试延迟（首轮 `2_500ms`）。
- `gemini/canvas_web_reverse/tests/audio_contracts.rs`：5650@97 browser TTS 解码错误合同；5651@4 inline 默认 `audio/wav` 并解码字节；5652@50 modular TTS 解码错误合同。
- `gemini/canvas_web_reverse/tests/input_contracts.rs`：5653@291 非 Gemini host 不要求 app 页；5654@20 browser owner 字段；5655@56 browser runtime override 优先；5656@175 form fetch 非 Gemini host 不要求 app 页；5657@114 form `fetchRequest` 形状；5658@84 connected fetch 形状及 `google_signed`；5659@198 replay worker 输入合同；5660@4 `DirectHttp` owner；5661@239 服务输入保 runtime 字段；5662@273 缺 prompt 错误。
- `gemini/canvas_web_reverse/tests/media_result_contracts.rs`：5663@312 下载图像保 JPEG MIME 和 bytes；5664@194 缺图像资产报错；5665@220 非法 inline bytes 报错；5666@161 inline `b64` 输出；5667@131 URL 输出及请求数量；5668@247 结果格式校验；5669@421 有音乐生成 token 时 accepted/pending；5670@394 只有视频且 busy 时音乐 pending；5671@376 音乐使用选定资产；5672@469 仅 locator frames 时视频 pending；5673@450 视频使用选定资产；5674@17 保留 inline 图像；5675@28 保留资产 metadata；5676@4 只收图像；5677@94 browser pool 非法 inline 标准错误；5678@113 direct HTTP 非法 inline 标准错误；5679@44 解码图像且保 MIME；5680@77 保留指定错误 code；5681@62 无 inline 得 `None`；5682@320 音乐接受音频或视频；5683@332 缺音乐资产错误；5684@348 视频只接受视频；5685@360 缺视频资产错误；5686@300 MIME 缺失或非图像时回退；5687@292 有效图像 `Content-Type` 优先。
- `gemini/canvas_web_reverse/tests/response_contracts.rs`：5688@424 pool 缺图像资产 `500`；5689@462 browser owner 重试延迟；5690@372 executor result 保 body、媒体；5691@404 保 null body text；5692@336 worker 错误字段优先；5693@354 无 body 时用 stderr；5694@326 replay 成功补缺失 status/body 默认值；5695@312 读取已有 status/body；5696@4 解码 browser 成功结果；5697@44 拒绝操作不匹配；5698@71 保留 pool `401`/`browser_session_invalid`；5699@96 connected fetch 成功解码及 `200`；5700@123 缺 result；5701@143 fetch 非成功保留 `503` 和消息；5702@166 解码有效 JSON；5703@183 拒绝缺 body/非法 JSON；5704@285 读 replay 结果；5705@299 空 stdout；5706@204 解码 executor payload；5707@228 remote browser 坏形状；5708@245 remote media 坏形状；5709@265 remote modular media 坏形状；5710@439 direct HTTP 图片缺资产；5711@496 缺文本报 `missing_text`。

### Gemini Web Reverse、Business 和共享助手

- `gemini/web_reverse/direct_http_tts.rs`：5712@376 优先音频链接并反转义；5713@386 去 URL 尾标点；5714@412 音频不可用 `503`；5715@393 MIME 按 header→URL→默认选取。
- `gemini/web_reverse/execution_tests.rs`：5716@277 无效/过大文档不接触 bootstrap/upload；5717@220 本地回环按 bootstrap→两次上传→生成，保持原字节且不跨源泄露鉴权或 Base64；5718@171 无效媒体在 bootstrap 前拒绝；5719@91 本地回环保附件字节、绑定引用且不跨源送鉴权；5720@198 保挑战/鉴权身份且无私有正文；5721@133 上传失败或无效引用阻断生成，不重试。
- `gemini/web_reverse/http_checkpoint/tests.rs`：5722@202 容量有界、缺身份 fail closed；5723@50 禁用及严格显式配置；5724@73 加密绑定状态并拒绝损坏；5725@90 本地 CAS、恢复和密文落盘；5726@167 拒损坏记录、恢复中断事务；5727@129 seed、身份、origin、key 命名空间不混用。
- `gemini/web_reverse/legacy_mixed_lane.rs`：5728@232 划分文本/TTS/其他；5729@222 仅模块化 Web Reverse 识别该 adapter；5730@305 非流/流式/TTS/媒体分路；5731@335 保留显式 HTTP required/disabled 别名；5732@252 仅文本/TTS 做 payload 转换；5733@293 专用 helper 遵循分类。
- `gemini/web_reverse/session_cookies/snapshot/tests.rs`：5734@26 绝对过期不重启 Max-Age；5735@49 同域轮转无重复且删除保持空；5736@36 保留生效默认路径；5737@76 restore 重新校验安全前缀和边界。
- `gemini/web_reverse/session_cookies/storage_state_tests.rs`：5738@21 导入 scope/绝对 expiry；5739@42 轮转与删除期间 seed 仍隔离；5740@62 恶劣或超量导入 fail closed。
- `gemini/web_reverse/session_cookies/tests.rs`：5741@96 材料有界、错误不泄密；5742@58 外域或非法 scope/前缀不改 session；5743@122 满容量仍可删除且不驱逐其他条目；5744@30 保导入顺序、父域轮转不重复；5745@46 路径作用域不越界；5746@84 请求间不共用轮转或改写 seed。
- `gemini/web_reverse/transcription_tests.rs`：5747@66 重复文件、非音频、损坏数据不上传；5748@58 null 文件名按 MIME 命名并保字节；5749@9 转写音频使用 Web 附件而非 Canvas；5750@33 不支持的选项在请求前拒绝。
- `gemini_business_helpers.rs`：5751@128 读取嵌套上传 file ID；5752@194 流的坏 JSON `500`；5753@173 坏根节点 `500`；5754@110 缺文件 ID `500`；5755@92 不支持图像 endpoint `400`；5756@144 接受单对象根；5757@155 拒绝标量根。
- `gemini_canvas_asset_helpers.rs`：5758@305 转换保 inline body；5759@497 恢复相对 handoff URL；5760@337 caller URL 拒绝 blob；5761@406 页面 URL 只允许安全 Gemini origin；5762@327 `.mp3` 推导 audio；5763@316 音频 MIME hint 优先扩展名；5764@422 展开相对资产 URL；5765@450 拒绝不受信输出目标；5766@373 仅同源、不降级跳转；5767@351 允许指定 Google 用户内容 hop 转发 Cookie；5768@469 识别已知图片签名；5769@491 空/未知签名无 MIME。
- `gemini_canvas_client_types.rs`：5770@112 API key transport 标签与模式；5771@145 harvest 模式标签和 flags。`gemini_canvas_conversation_helpers.rs`：5772@138 预览截标题；5773@154 过滤旧或空 ID；5774@119 优先 prompt 匹配。

### Debug、Direct HTTP 与编码进程

- `gemini_canvas_debug_file_tests.rs`：5775@77 并发后文件完整且目录项符合预期；5776@176 数量有界、不剪旧文件；5777@30 既有超额则跳过并保旧字节；5778@5 **仅 Windows**，替换失败保旧文件且清理 staging；5779@52 锁冲突跳过及清理 pending；5780@108 保留非普通文件；5781@140 拒路径逃逸和保留名；5782@161 超单文件大小保旧快照；5783@203 总字节限额。
- `gemini_canvas_debug_redaction_tests.rs`：5784@34 现有大值和字段数限额；5785@5 extra 与 URL 中凭据脱敏，保 status；5786@20 JWT 等先脱敏后截预览。
- `gemini_canvas_debug_snapshot_tests.rs`：5787@129 解析 `f.req` 双层 payload 并脱敏；5788@4 header 选择与最多 64 项；5789@113 敏感 header 脱敏并解析 JSPB；5790@92 字段数与大编码值限额；5791@35 保重复顺序和引号内括号；5792@22 省略损坏或过深 JSON；5793@73 额外 header 和 JSPB 哨兵脱敏；5794@56 所有投影都不保留凭据哨兵。
- `gemini_canvas_direct_http_contract_bootstrap_tests.rs`：5795@76 空 preview 元数据；5796@61 完整响应元数据形状；5797@150 空尝试清单请求合同；5798@130 正常 harvest 请求合同；5799@191 失败合同保空列表；5800@168 失败合同保尝试列表；5801@115 文本 bootstrap 标记缺 header；5802@91 文本 bootstrap 诊断形状；5803@44 无 program 页保持旧候选序；5804@7 program adapter 优先 program 页。
- `gemini_canvas_direct_http_contract_resolution_tests.rs`：5805@296 StreamGenerate 文本 headers；5806@286 preflight 语言参数 `zh-CN`；5807@267 12 个 RPC 并抽查顺序；5808@364 Google APIs 优先 header key；5809@348 clients6 优先 query key；5810@256 fast marker 的长度及尾索引；5811@201 state variant marker 顺序；5812@220 各 variant 尾值；5813@380 key 显示 `<redacted>`；5814@388 URL 日志去凭据、查询和片段；5815@50 bootstrap path 默认 app；5816@30 回退 bootstrap；5817@10 优先 URL 合同；5818@161 source 默认 app；5819@137 回退 conversation；5820@109 优先 program app；5821@83 图像 referer 回退根；5822@70 文本 prefer 具体源；5823@96 媒体用 bootstrap 页；5824@170 model header 优先 harvested；5825@191 媒体默认 header；5826@181 文本默认 header；5827@406 日志仅显示敏感 header 是否存在。
- `gemini_canvas_direct_http_error_tests.rs`：5828@130 harvest 失败回退 bootstrap `503`；5829@93 保上游 `401`；5830@157 文本 bootstrap 保 session invalid `401`；5831@4 图片 JSON 尝试耗尽 `503`；5832@22 harvest 耗尽 `503`；5833@40 跳转循环 `503`；5834@58 跳转缺 Location `302`；5835@76 不安全跳转 `302`；5836@331 图片 inline 无效 `503`；5837@313 图片 inline 缺失 `503`；5838@183 媒体 bootstrap 耗尽 `503`；5839@293 坏资产 URL `500`；5840@255 坏跳转 `500`；5841@237 Cookie 不匹配的 HTML 分支 `503`；5842@219 Cookie 不匹配的跳转分支 `503`；5843@201 跳转耗尽 `500`；5844@275 跳转缺 Location `500`。本组是错误对象合同，不是实际网络重定向测试。
- `gemini_canvas_direct_http_json_tests.rs`：5845@46 纯 HTTP 坏 JSON `500`；5846@9 JSON Future 输出 `Result<Value, GatewayError>`。`gemini_canvas_direct_http_page_harvest_tests.rs`：5847@8 单次 HTML 获取 Future、5848@39 刷新 session HTML Future 均仅核 `Result<String, GatewayError>` 类型。**5846–5848 不 poll 或 await。**
- `gemini_canvas_encoder_process_tests.rs`：5849@124 `encoder_process_probe` 是被父测试显式启动的 `#[ignore]` 子进程夹具；5850@11 admission 超时及释放恢复 permit；5851@228 已启动子进程取消；5852@49 已排队任务取消恢复 admission；5853@33 准备截止过期不启动；5854@162 保 stdout/stderr 及非零退出码 `23`；5855@178 oversized 夹具返回 `None`。

明确的断言缺口：**#5775** 没有并发中的 reader，不能证明读取方从未见部分文件；**#5807** 未断言完整 RPC 序列；**#5855** 的 `None` 不区分输出超限、超时与启动失败。

## 记录 113

## Rust 根库 #5856–6115：260 例

编号取 `target/test-audit/rust-workspace-baseline.json` 的 `rust-suites.gateway.testcases` 原键序，1-based。以下文件相对 `src/upstream/`，`@` 后为测试定义行。唯一基线 ignored 是 #6045；未见本批其他用例级平台或 feature 门槛。均为静态证据，未运行测试、Cargo 或访问真实上游。

**`gemini_canvas_encoder_process_tests.rs`**
- #5856@188 后代写 `ready` 后才触发超时；返回 `None`，观察窗内无 `late`，归还 permit。父用例显式运行另一个 ignored 子进程探针；父例本身不 ignored。

**`gemini_canvas_encoder_reaper_tests.rs`**
- #5857@110 前台成功收割后归还所有权；kill 一次。
- #5858@120 超时取消前台 wait，后台接管资源；旧 release sender 失效，kill 两次。
- #5859@143 wait 错误后持有资源直到重试成功；重试间隔至少 50 ms，kill 三次。

**`gemini_canvas_encoder_workspace_tests.rs`**
- #5860@77 取消调用方后阻塞 I/O 仍持有目录及 permit，退出后才释放。
- #5861@126 异步清理不阻塞运行时，清理前 permit 为零、完成后为一。
- #5862@150 无运行时时同步完成清理。
- #5863@67 创建失败归还 permit，原文件仍为 `source`。
- #5864@9 两工作区路径不同，保留各自源字节；未产生输出不能读取，只清理自有文件。
- #5865@52 最后一个 owner drop 前目录与 permit 均保留。
- #5866@114 未识别条目内容 `preserve` 原样保存。
- #5867@36 空、超限、非普通文件输出各返回错误。
- #5868@28 不安全扩展或超大源拒绝。

**`gemini_canvas_error_helpers.rs`**
- #5869@60 浏览器 challenge 分类保留 403。
- #5870@84 图片不可用正文分类保留 200。
- #5871@72 session invalid 分类保留 401。
- #5872@96 通用失败保留 502、`gemini_canvas_compatible`、`temporary upstream failure`。
- #5873@112 通过不同大小写的繁忙及稍后再试文案识别可重试。

**`gemini_canvas_fetch_headers.rs`**
- #5874@140 图片 fetch 固定图像 `Accept` 及来源页面 `Referer`。
- #5875@173 跨站音频 `Accept: */*`，保留 share 页面 `Referer`。

**`gemini_canvas_diagnostic_tests.rs`**（共享 `assert_safe_wire` @275：内存与 Axum JSON message 都排除夹具 token/bearer、控制字符及超长；wire 保 status/code/type。）
- #5876@249 空/重复上下文清理后不重分类；kind、503、`ctx_busy` 和 provider 保留。
- #5877@293 字段顺序、kind、retryable、fallback 与 provider 保留；上限约束整条消息。
- #5878@321 组合媒体错误的动态输入通过共享 wire 脱敏检查。
- #5879@364 页面错误及条目的 URL、detail、preview 不泄露夹具凭证。
- #5880@79 先脱敏再截短，保留 `...`；短、长纯文本边界分别校验。
- #5881@102 跨 preview 截断点的凭证被整体替成 `[REDACTED]`。
- #5882@133 捕获的真实 tracing event 有 `body_preview=` 与 `[REDACTED]`，无夹具 token/bearer。
- #5883@114 纯文本/空正文包装保留消息格式、`parse_code` 和 provider。
- #5884@235 stream parse 先脱敏再选头尾，不残留 JWT 标记或签名片段。
- #5885@91 `status=503, code=ctx_busy, message=` 前缀及组合摘要总长受限。
- #5886@63 TTS 短正文/空正文保消息、503、code、provider。
- #5887@48 TTS 先脱敏再截头尾，无 `eyJ`/`signature`。
- #5888@27 分别污染构造器六个输入并另喂 4096 字符，均走 wire 安全断言。
- #5889@386 视频错误的正文与 locator 上下文通过 wire 脱敏。

**`gemini_canvas_followup_error_tests.rs`**（各例核 provider `gemini_canvas_compatible` 及各自 code/消息。）
- #5890@61 media bootstrap 失败为 503。
- #5891@16 media follow-up 失败为 503。
- #5892@39 media follow-up 无结果为 503。
- #5893@311 modular video 不支持的数量为 400。
- #5894@122 program video 禁浏览器 fallback 为 503。
- #5895@84 program video 缺 invoke target 为 503。
- #5896@141 no-key 视频请求空 body 为 500。
- #5897@159 no-key 视频请求无效 JSON 为 500。
- #5898@199 no-key 视频轮询空 body 为 500。
- #5899@218 no-key 视频轮询无效 JSON 为 500。
- #5900@102 no-key 请求缺合同为 503。
- #5901@180 no-key 请求耗尽为 503。
- #5902@344 视频 follow-up 缺 locator 为 503。
- #5903@329 视频缺资产为 500、`gemini_canvas_no_video_asset`。
- #5904@257 视频缺 operation 为 500。
- #5905@275 视频/音乐模态不符为 503。
- #5906@239 视频 operation 超时为 503。
- #5907@293 非 modular 视频不支持的数量为 400。

**`gemini_canvas_followup_plan_tests.rs`**
- #5908@61 music preflight 保 `mode_index`、follow-up model header 和 source path。
- #5909@21 策略枚举标签为 `parity_then_legacy`、`legacy_only`。
- #5910@131 按需求数量物化，仅保首个 blob URL。
- #5911@91 调用方可用的两个外部 URL 进入响应 `data`。
- #5912@33 图片编辑上下文具备 upload/follow-up 状态。
- #5913@164 图片生成仍用 Image mode，但无编辑 upload 状态。

**`gemini_canvas_followup_target_tests.rs`**
- #5914@136 URL 候选顺序 `/app`、具体 app 页、share。
- #5915@155 强制根页且无 override 时只保根 `/app` 和 share。
- #5916@200 不同布尔输入返回各自 page target lane 枚举。
- #5917@174 接纳 bootstrap 路径，初始无 response ID，之后采纳恢复 locator。
- #5918@29 helper 保 `/app/bootstrap-handle`、`Resolved` 与恢复的 ID。
- #5919@95 无 locator 时优先 override，保 `prefer_root_app_path`。
- #5920@79 music 对错模态 payload handle 得 `None`，不替换流 locator。
- #5921@60 图片可从 payload handle 恢复 app path、conversation/response ID。

**`gemini_canvas_image_normalization_tests.rs`**
- #5922@127 调用方取消后 worker 尚持 permit，完成信号后才归还。
- #5923@15 空 legacy 输入无须 admission，返回空。
- #5924@27 饱和返回 503 `image_edit_normalization_busy`，先于无效输入错误及复制。
- #5925@111 panic 返回 `image_edit_normalization_worker_failed`，无 private worker detail，恢复容量。
- #5926@75 执行线程不同；JPEG/源 PNG 字节、MIME 及三项顺序保持。
- #5927@48 offload 前后 worker 错误 code、message、status、provider 及验证顺序一致。

**`gemini_canvas_image_recovery_tests.rs`**
- #5928@331 不同 lane 输出相应恢复策略，编辑已就绪为 `EditAsync` 和 `ReturnOriginalWithLog`。
- #5929@291 编辑/非编辑分类返回各自 template retry action。
- #5930@213 编辑禁止 legacy JSON。
- #5931@148 inline 先 prefill，流失败保原错误及 `image_json_prefill_failure` 摘要。
- #5932@238 inline 与非 inline 的物化失败动作分流，inline 用 `image_json_recovery_failure`。
- #5933@182 非 inline 流失败可用 `stream_generate_failure` 上下文尝试 JSON。
- #5934@16 program、edit、非 image 矩阵不误开 JSON，核初始动作和两个布尔标志。
- #5935@112 program-owned B64 初始 `Skip`，流失败 `ReturnOriginal`。
- #5936@279 endpoint 映射恢复模式，`ImagesEdits` 为 `EditAsync`。
- #5937@80 编辑即使无 async 标记也不重放，非编辑按 replay 条件分流。

**`gemini_canvas_page_poll_tests.rs`**
- #5938@4 图片及其他媒体缺资产保持各操作错误合同。
- #5939@149 提取失败返回 220 字符 preview 和带 attempt 7 的条目。
- #5940@124 提取成功保原 body 和单个 image 资产 URL。
- #5941@107 fetch 错误格式含 attempt 8、URL、503/code/message。
- #5942@65 refresh 成功条目为 attempt 5 加 220 字符 preview。
- #5943@79 refresh 失败保 attempt 6、503、code/message。
- #5944@292 图片 refresh 按输入选具体页或相应目标。
- #5945@326 非 refresh lane 不生成目标。
- #5946@242 剩余预算执行一秒 guard；10 秒用 8 秒剩 2 秒。
- #5947@267 仅余量容得下 retry window 时安排 sleep。
- #5948@58 stage 条目等于 `attempt=3 page_refresh=preview-body`。
- #5949@170 图片不同目标 timing，其中具体页预算 45 秒、间隔 3 秒。
- #5950@211 音乐及视频 timing 分流；音乐 90/4/20 秒（预算/间隔/单次 fetch）。
- #5951@92 URL 条目保 attempt 4、URL、`extract=missing image asset`。

**`gemini_canvas_video_completion_tests.rs`**
- #5952@113 direct HTTP 缺视频资产为 500、`gemini_canvas_no_video_asset`。
- #5953@42 缺 media 资产 code 与 `attempt=2`、`still rendering` preview 保留。
- #5954@279 accepted 响应以流的 `c_stream`、`r_stream` 等 locator 为准。
- #5955@92 completion 缺资产错误保 `job_id=job_123`、pending 和正文预览。
- #5956@184 从正文恢复 job ID，并构造 job poll 等 RPC。
- #5957@265 页面 blob 视频资产判为完成，返回原 body。
- #5958@251 `video_gen_chip` 类型正文判为 pending，保进度正文。
- #5959@129 视频 operation URI 提取核标准错误分支及下载 URI。
- #5960@6 结束 follow-up 优先保更丰富错误，而不是退化为已有 body。
- #5961@226 poll state 记录 attempt 1、8 秒建议及 `job_456` pending 诊断。
- #5962@72 completion 依据 pending 状态决定下次 sleep；首个 pending 8 秒。

**`gemini_canvas_form_helpers.rs`**
- #5963@194 浏览器 backed retry 只允许 line2 图片编辑。
- #5964@246 pool 错误正文中取 XSRF token 写入 `at`，仅重试一次。
- #5965@225 form 正确编码 `f.req` 和 `at`，URL 追加 `hl=zh-CN`/`_reqid=12345`。
- #5966@282 stream template 写 `new-token` 并置 retry 标记，禁止重复刷新。
- #5967@323 template 已有同 token 时返回 `None` 且不占用 retry。

**`gemini_canvas_image_edit_local_helpers_asset_tests.rs`**
- #5968@6 从 signaler 提取一个 PNG 资产，并保 `en-US` 等 follow-up 状态。
- #5969@158 page account 优先且合并原、页内两组 key。
- #5970@91 返回原 body、一个资产并记录 `r_e0e4aa76ab2755e3`、`c_1004db0ef60d9dda`。

**`gemini_canvas_image_edit_local_helpers_contract_tests.rs`**
- #5971@38 upload 基础合同保 `Accept`、`Accept-Language`、cookie、origin 等头。
- #5972@120 finalize 命令 `upload, finalize`、offset `0` 和 content type。
- #5973@96 start 为 `resumable`、命令 `start`、文件长度等头。
- #5974@208 资源路径从 body 回退，值 `/contrib_service/ttl_1d/body`。
- #5975@195 资源路径优先 override。
- #5976@219 非法资源路径返回 `None`。
- #5977@164 upload URL 无主字段时采用 control fallback。
- #5978@140 upload URL 优先 primary。
- #5979@182 空白 upload URL 返回 `None`。
- #5980@6 upload base URL 补尾斜杠。
- #5981@20 runtime state object key 优先 payload 的 `browser/runtime.json`。

**`gemini_canvas_image_edit_local_helpers_error_tests.rs`**（各例核 `gemini_canvas_compatible` 和各自 code/消息。）
- #5982@110 编辑会话缺 bootstrap：503。
- #5983@241 编辑会话 follow-up 失败：500。
- #5984@21 upload 缺 `client_pctx`：503。
- #5985@3 upload 缺 `push_id`：503。
- #5986@57 finalize 缺 resource path：503。
- #5987@39 start 缺 upload URL：503。
- #5988@128 page refresh 缺 bootstrap：503。
- #5989@92 post-ack 缺 bootstrap：503。
- #5990@74 post-ack 缺 app URL：503。
- #5991@182 signaler 全部 key 失败：503。
- #5992@200 signaler handoff-ready：500。
- #5993@146 signaler 缺 account ID：503。
- #5994@164 signaler 缺 API key：503。
- #5995@219 signaler poll 缺资产：500。

**`gemini_canvas_image_edit_local_helpers_snapshot_tests.rs`**
- #5996@233 heavy builder 保 request UUID、runtime/sidecar 键和 stream contract。
- #5997@260 heavy builder 保 stream contract，缺 bootstrap build/session/language 为 null。
- #5998@402 seed snapshot 保 opaque state、request hex/UUID。
- #5999@417 无 seed 为 JSON null。
- #6000@464 缺头时 origin/referer/x-origin/auth/cookie 均显示 `<none>`。
- #6001@423 完整 stream 诊断固定 URL、mode、头格式，实际填入的 auth/cookie 只显示 `<present>`。
- #6002@278 heavy response 保 runtime 键、requestUUID、stream contract。
- #6003@294 browser runtime 键、UUID、contract 取各自不同值。
- #6004@497 缺 location/content type 为 `<none>`，空 body 为 `<empty>`。
- #6005@482 response meta 保 final URL、location、content type 和正文 preview。
- #6006@339 refresh 后 response template 带 runtime 键、build/session/locale。
- #6007@358 refresh 后缺 bootstrap 字段为 null，仍保 runtime 键。
- #6008@313 refresh 前 response template 保 runtime 键与 `allowReplayTemplate=true`。
- #6009@328 不允许重放时保显式 false。
- #6010@4 template miss 保 runtime/sidecar 键和来源标志。
- #6011@31 缺 sidecar 用 null，缺 storage templates 用 false。
- #6012@122 post-refresh extra 保 request UUID、runtime/sidecar 键。
- #6013@147 post-refresh 缺 bootstrap build/session/language 均 null。
- #6014@51 pre-refresh extra 保 UUID、runtime/sidecar 键、来源信息。
- #6015@100 pre-refresh 无来源时 null，storage/remote/local template 标志 false。
- #6016@207 finalize override 保 resource path，尺寸、文件、重编码元数据可为 null。
- #6017@164 start snapshot 保 request contract、status/正文、upload URL。
- #6018@377 uploaded refs 记录一条资源路径、文件名、MIME 等。
- #6019@396 空上传 refs 为 `Vec::<Value>::new()`。

**`gemini_canvas_image_edit_local_helpers_state_tests.rs`**
- #6020@435 poll URL 精确包含 `VER=8`、`RID=rpc`、`AID=42`、`TYPE=xmlhttp` 等。
- #6021@223 缺资产结束保状态并给 `gemini_canvas_image_edit_signaler_missing_asset`。
- #6022@325 handoff-ready 核计数和时长阈值矩阵，不只看单个输入。
- #6023@474 页面失败诊断保 page URL、`503 service unavailable`。
- #6024@488 poll 错误条目为 `poll_aid=42 error=transport channel closed`。
- #6025@495 refresh 错误条目为 `refresh_creds aid=43 error=refresh token expired`。
- #6026@283 app path 变为完整 URL，重复路径去重。
- #6027@97 body 更新 session/channel 与 follow-up 状态。
- #6028@174 更新 session/channel 时保已有 `zh-CN`。
- #6029@6 body 中恢复 `r_e0e4aa76ab2755e3` 和 `c_1004db0ef60d9dda`。
- #6030@50 记录 240 字符 poll preview 同时保 locator。
- #6031@346 ready 时记录状态并返回 `gemini_canvas_image_edit_signaler_handoff_ready`。
- #6032@452 从 body 更新 channel 的最大 AID，例为 18。

**`gemini_canvas_image_edit_local_helpers_transport_tests.rs`**（除 #6036 外均仅约束 `Future::Output`，不 poll。）
- #6033@171 open channel 输出 `Result<GeminiCanvasSignalerChannel, GatewayError>`。
- #6034@247 准备 poll 输出 `Result<(GeminiCanvasPureHttpSession, GeminiCanvasSignalerChannel), GatewayError>`。
- #6035@209 prewarm 输出 channel result。
- #6036@138 用 `block_on` 实际执行缺 refresh token 分支，`None`，`auth_user == "1"`。
- #6037@105 refresh creds 输出 `Result<String, GatewayError>`。
- #6038@76 poll+refresh 输出 `Result<String, GatewayError>`。
- #6039@44 通用 request+refresh 输出 `Result<String, GatewayError>`。
- #6040@8 upload 输出 `Result<Vec<GeminiCanvasUploadedFileRef>, GatewayError>`。

**`gemini_canvas_runtime_mirror_tests.rs`**
- #6041@4 非法对象 key 在进入文件系统前无法解析为镜像路径。

**`gemini_canvas_image_encoder_tests.rs`**
- #6042@20 browser metadata 保脚本/源/输出路径及 `used`。
- #6043@44 失败 metadata：`used=false`、`stderr=failed`、`exitCode=9`。
- #6044@4 已知 MIME 映射到各自文件后缀。
- #6045@106 `#[ignore = "requires local Node, playwright-core and an installed Chromium-compatible browser"]`。本地浏览器编码 32×24 合成 PNG，核 JPEG、SHA、尺寸、比例、像素、工作路径及五秒内清理。设置进程级 `GEMINI_CANVAS_IMAGE_ENCODER_FORCE_BROWSER`，未恢复。
- #6046@61 原生 64×48 合成 PNG 变 JPEG，`engine=rust-native`；校验 SHA、尺寸、比例、像素，空和坏输入无输出。

**`gemini_canvas_music_helpers/tests.rs`**（构造错误各核对应 code/消息及 provider。）
- #6047@318 accepted=true、completed=false，优先流 locator。
- #6048@273 无效音频拒绝为 500。
- #6049@254 缺音频拒绝为 503。
- #6050@306 正文的生成 token 识别为 accepted progress。
- #6051@25 提示词被过滤：400。
- #6052@58 缺 key：401。
- #6053@43 缺音乐资产：500。
- #6054@361 已完成资产不要求 browser follow-up。
- #6055@344 pending acceptance 要求 browser follow-up。
- #6056@215 禁 browser fallback：503。
- #6057@197 缺 invoke target：503。
- #6058@92 browserless stage 未完成：503。
- #6059@73 缺 no-key 合同：503。
- #6060@132 缺 post-1060 合同：503。
- #6061@112 prelude stage 未完成：503。
- #6062@234 缺 no-key request 合同：503。
- #6063@152 page poll 失败：503。
- #6064@174 recent page poll 失败：503。
- #6065@292 音频 `audio/mpeg`、`final.mp3` 优先于视频占位。

**`gemini_canvas_music_helpers/tests/websocket.rs`**
- #6066@249 prompt 包装至 `client_content`，等于构造 helper 输出。
- #6067@259 生成参数包在 `music_generation_config`，原值保留。
- #6068@270 `playback_control=PLAY`。
- #6069@242 `setup.model=models/lyria-realtime-exp`。
- #6070@206 authenticated setup 失败保 503、setup timeout code 和相应诊断。
- #6071@134 建连失败保 503/connect-failed。
- #6072@224 缺音频保 503/missing-audio。
- #6073@77 pong 发送失败保 503/send-failed。
- #6074@113 请求失败保 500/request-failed。
- #6075@95 frame 发送失败保 503/send-failed。
- #6076@188 setup 超时保 503/setup-timeout。
- #6077@152 setup transport 错误保 503/transport-failed。
- #6078@170 stream transport 错误保 503/transport-failed。
- #6079@59 runtime binary 无效 JSON 映射错误合同。
- #6080@23 setup binary 无效 JSON 映射错误合同。
- #6081@5 setup text 无效 JSON 映射错误合同。
- #6082@41 runtime text 无效 JSON 映射错误合同。

**`gemini_canvas_official_api_helpers/tests.rs`**
- #6083@132 官方头设置 `x-goog-api-key`、保 `x-demo` 等头。
- #6084@227 仅类型：connect 输出 `Result<WebSocketStream<MaybeTlsStream<TcpStream>>, GatewayError>`。
- #6085@285 仅类型：music 输出 `Result<Value, GatewayError>`。
- #6086@255 仅类型：video 输出 `Result<Value, GatewayError>`。
- #6087@122 空白 API key 不启用，非空启用。
- #6088@104 无效 JSON 返回 500、provider 和该解析错误 code。
- #6089@204 仅类型：GET bytes 输出 `Result<(bytes::Bytes, Option<String>), GatewayError>`。
- #6090@181 仅类型：GET JSON 输出 `Result<Value, GatewayError>`。
- #6091@156 仅类型：JSON request 输出 `Result<Value, GatewayError>`。

**`gemini_canvas_pool_paths.rs`**
- #6092@103 checkout `target/debug/gateway.exe` 使用开发脚本路径。
- #6093@79 显式 payload 路径即使不存在也优先，不回退。
- #6094@112 显式 state 目录拥有日志路径，解析不建目录。
- #6095@139 immutable payload 拒绝作日志 state，不建目录。
- #6096@89 打包 EXE 从自身附近解析，不回退编译机器目录。
- #6097@124 服务端默认 `.gateway-state/logs/gemini-canvas-browser-pool.log`，不建目录。

**`gemini_canvas_program_route_helpers.rs`**
- #6098@314 pure HTTP required 才令 direct HTTP 权威。
- #6099@326 preferred 不权威。
- #6100@302 即使 execution mode 已是 direct HTTP，preferred 仍不权威。
- #6101@206 program-owned adapter 也不令 preferred 权威。
- #6102@282 图片 pure HTTP required 错误 503，program provider、code/消息匹配。
- #6103@190 preferred 仍允许尝试 music direct HTTP。
- #6104@232 官方身份字段空白时不判 explicit identity，也不拒绝。
- #6105@216 显式官方身份能检测且拒绝，核错误 code。
- #6106@244 runtime material 官方身份错误 400，program provider、code/消息匹配。
- #6107@262 TTS pure HTTP required 错误 503，program provider、code/消息匹配。
- #6108@161 video direct HTTP 在无条件默认禁用；pure HTTP 或具体 handle 时才尝试。

**`gemini_canvas_request_headers/tests.rs`**
- #6109@343 client hints 保默认 `sec-ch-ua`、mobile 等约定。
- #6110@283 捕获对齐的 Maziqc batchexecute 不携 origin/accept/priority 等宽泛头。
- #6111@18 文档导航使用 `sec-fetch-site=none`、`sec-fetch-mode=navigate` 等头。
- #6112@177 同源保 origin/referer，跨源不带该页面上下文。
- #6113@99 replay 保授权及默认 content type，不用模板 cookie 覆盖当前 cookie。
- #6114@73 响应 cookie 回写 session 的 `sapisid` 和 cookie header。
- #6115@228 同源 edit batchexecute 保 origin、`x-browser-channel` 等较宽头集合。

## 记录 93

按基线 `Object.keys` 原始 1-based 顺序定位并审阅 #6116–6375，共 260 个条目。以下是源码断言，不是运行结果。未写文件、未构建、未运行测试。

### 优化候选与未跑门槛

- **#6128 是实质断言缺口。** `gemini_canvas_runtime_helpers/tests.rs:241–256` 两次调用都传 `redis_pool=None`、`pg_pool=None`，且无断言；生产 `gemini_canvas_runtime_helpers/persistence.rs:74–96` 即使移除缺凭据、缺 patch 的提前返回，在这两个输入下仍无可观测写入。当前只锁定“不 panic”；若要锁住短路合同，需要可观测的写侧及正向对照。
- **#6218–6219 存在不同程度的 feature 假绿。** `jina_request_plan.rs:165–166` 在 reader line 未编译时直接返回；`:150–160` 负例仅断 `is_err()`，不能靠此区分目标校验和 line 禁用。建议将明确的 feature 门槛与目标错误合同分开。
- **#6275 负例的 HTTP 合同过宽。** `luma_agents/pipeline_admission.rs:9–31` 的 11 个场景只断非 2xx；零发送和余额不变是可靠哨兵，但无关 5xx 仍可误绿。可为场景增加精确状态/错误码。
- **时间优化候选，不是实测收益。** #6298/#6302 `luma_agents/settlement_lifetime_tests.rs:8–51` 直接测实钟窗口约 8 秒和 0.7–0.95 秒，并有真正的 body-close 哨兵；可把预算计算单测和连接回收证明分开，但不能以纯虚拟时钟替换两者。#6245 `luma_agents/files_tests.rs:244–249` 用固定 100 ms 等已发请求，可改用 peer 已接收屏障后 drop，保留 `wait_closed()` 和一次调用断言。
- **默认执行边界。** #6136 是 `#[ignore]` 的子进程探针，但父用例用 `--exact --ignored --nocapture` 启动，并断子进程确实执行 `1 passed; 0 failed`（`gemini_canvas_trace_process_tests.rs:39–74,168`）。#6242/#6284/#6308 则是独立的 ignored Luma 浏览器宿主，分别要求显式夹具根及 Files/Probe/Task 浏览器流程。本轮未跑这些门槛，也未跑 Jina feature 矩阵、真实物理浏览器或真实供应商。

### 逐例证据索引

路径均相对 `src/upstream/`，行号为测试函数入口。

**Gemini Canvas、Grok Web、请求头**

- `gemini_canvas_request_headers/tests.rs`：6116:45 signaler 筛掉浏览器验证头并标 same-site；6117:130 签名路径 cookie/authorization/origin；6118:60 合并 cookie 同名替换且保持顺序。
- `gemini_canvas_runtime_error_helpers.rs`：6119:117 命名诊断只附加一次，保原 code；6120:104 status/code/message 精确摘要。
- `gemini_canvas_runtime_helpers/tests.rs`：6121:127 时间戳在调用前后界内；6122:56 cookie 优先级 contract→header→storage；6123:97 明确 cookie 优先于 storage；6124:151 patch 加入运行材料、保无关字段；6125:203 patch 不覆盖 adapter/base 等身份；6126:143 ZX 值 32 位十六进制；6127:43 URL 归一化 origin 不含路径；6128:241 无池与必需输入时调用返回，无副作用断言；6129:21 缺 API key 精确 401/供应商/码。
- `gemini_canvas_text_helpers.rs`：6130:171 单工具调用 ID、名字及参数；6131:129 trim 正文、公开 model、STOP、usage；6132:207 通用欢迎语判断须配非问候输入。
- `gemini_canvas_trace_process_tests.rs`：6133:151 双 opt-in 才有原始图片且字节准确；6134:131 子进程快照隔离、JSON/text 脱敏；6135:117 upload HTTP 分支在门控前后保合同，只有开启才有目录；6136:169 隔离 probe 执行各模式内部断言；6137:103 禁用不执行诊断数据构造、不生成日志/目录；6138:79 跨进程争锁不等，释放后可写。
- `gemini_canvas_trace_writer_tests.rs`：6139:138 UTF-8 按字节而非字符计预算；6140:93 多写者记录完整且总量 ≤128；6141:83 正好写满后拒第二笔；6142:74 满日志旧字节不截断；6143:45 长 ASCII/Unicode 详情封顶；6144:59 全 body 先脱敏再裁预览；6145:151 非文件目标不改 marker；6146:119 空、标准化、裁剪及先脱敏；6147:28 敏感字段去除、单条三列 TSV。
- `gemini_canvas_upload_contract_tests.rs`：6148:100 附加上传诊断保原错误码；6149:70 finalize request 字段形态；6150:85 finalize 零字节不被吞；6151:19 finalize response metadata；6152:4 start response metadata；6153:34 start request contract；6154:52 短 token 形态；6155:116 延迟构造缓存为 snapshot/error 复用且不提前计算。
- `gemini_canvas_upload_debug_tests.rs`：6156:53 调用者取消后 worker 未结束仍占许可；6157:42 panic 非致命且归还许可；6158:26 移出 executor、共享同一 payload 指针；6159:5 禁用不执行、不取许可；6160:14 满载或关闭不排队。
- `gemini_canvas_upload_bytes_tests.rs`：6161:45 空编码结果不选非空 fallback；6162:5 编码存储与 request body 指针相同；6163:26 fallback 拥有独立存储但 body 不再复制。
- `grok_web/boundary_tests.rs`：6164:49 鉴权/限流/跳转错误码、调用次数、不重放/跟跳；6165:5 cookie 身份、nonce、用户会话检查。
- `grok_web/machine_tests.rs`：6166:54 analysis 不作答案，done 文本仅 fallback；6167:80 frame/总量/文本预算及不支持工具明确失败；6168:25 session/event 不匹配拒绝，turn 不重发；6169:40 未知事件及变化的 response ID 拒绝。
- `grok_web/tests.rs`：6170:98 坏 JSON/EOF/failed/error 不成功、不 retry、脱敏；6171:14 buffered 精确账号/模式和答案，不编造 usage；6172:121 局部输出后给 typed error、无 DONE；6173:160 输入或 audience 不支持且零网络；6174:68 完成后才终止，丢弃关闭真实 socket；6175:140 未收到终态也受总 deadline，精确 timeout 码。
- `header_map_helpers.rs`：6176:49 Bearer 前缀大小写；6177:35 trim 并忽略空值；6178:65 合法值设置、坏值不覆盖。
- `headers/tests/api_auth.rs`：6179:63 Anthropic beta 合并；6180:77 空 beta 不发；6181:37 必需 API key/version/content-type；6182:52 自定义 version；6183:122 Bedrock 自定义鉴权头；6184:112 Cohere 默认 Bearer；6185:143 custom HTTP 缺 token 时用 key；6186:134 custom 指定头和 token；6187:175 Freebuff Bearer+SDK 头；6188:100 Gemini 自定义鉴权；6189:85 Gemini 默认 `x-goog-api-key`；6190:92 modular 只发 `x-goog-api-key`；6191:199 Kiro runtime Bearer/AWS 头；6192:28 OpenAI `api-key` 模式；6193:4 默认 Bearer 和 JSON；6194:18 `x-api-key` 模式且无 Authorization；6195:166 Search 自定义鉴权不发 Bearer；6196:152 Search 默认 Bearer/JSON。
- `headers/tests/browser_sessions.rs`：6197:85 Accio runtime cookie/CNA/version；6198:64 Accio JSON/SSE/UA；6199:187 ChatAIBot token cookie；6200:21 ChatGPT 仅 cookie 时不补 Bearer；6201:4 ChatGPT session Bearer；6202:218 大 Supabase cookie 分片、无整条；6203:154 Gemini Business session Bearer；6204:45 Gemini modular Google cookie 无 Bearer；6205:136 Grok Bearer 无 cookie；6206:104 Grok SSO cookie/request ID/JSON；6207:119 自定义 session cookie 名；6208:201 Luma Web `wos-session`；6209:171 空 key 不合成鉴权，手设 cookie 保留；6210:238 Suno Bearer 与 runtime cookie。
- `headers/tests/header_precedence.rs`：6211:104 Accio 自定义覆盖默认；6212:39 内部 account-group 不转发、请求 ID 留存；6213:80 新自定义头附加；6214:90 自定义默认头覆盖；6215:22 caller 不能覆盖 Gemini key；6216:69 不可借 auth header name 恢复内部组头；6217:4 Search Accept 可选 JSON 且保鉴权。
- `jina_request_plan.rs`：6218:164 自定义 origin/path 不改写，未编译直接返回；6219:150 非法/多目标规划失败；6220:72 统一 Jina host/body/endpoint，按 Search/Reader 特性核接纳。

**Luma Agents**（本组路径再加 `luma_agents/`）

- `assets.rs`：6221:56 拒本地 scheme/凭据/不安全目标，允许正常签名 HTTPS。
- `boundary_tests.rs`：6222:339 坏材料/请求 BadRequest 且零调用；6223:289 累计元数据上限、坏资产状态不成为成功、仅一 POST；6224:56 忽略 caller/default auth，实际供应商 bearer、精确 credits；6225:235 edit/source wire 与取消不创第二任务；6226:152 HTTP 错误、redirect、启动未知不重试、保状态及脱敏；6227:181 JSON 超限/截断/坏图片拒绝；6228:7 视频提交—轮询—下载保容器与实际零 credits；6229:99 不匹配任务身份、模型、类型、状态不下载。
- `cancellation_audit_tests.rs`：6230:173 管理取消保结算/早期扣费证据且不 replay；6231:147 公开请求取消保早期已知结算/额度合同；6232:206 不合法 observation 不能记录 generation facts。
- `failure_audit_tests.rs`：6233:99 管理返回 failed 且精确账户、保迟到 charge；6234:58 公共 502 精确 moderation 码，退本地额度、审计保 charge、响应脱敏。
- `failure_receipt_tests.rs`：6235:129 lookup 期间取消不后台继续、不重 post；6236:167 非法初始 receipt 无审计 evidence；6237:57 迟到 0/小数 credits 不改原失败类别；6238:114 lookup deadline 保原失败并关闭 body；6239:93 lookup 401/429/503 或限次保持未知而非零；6240:187 私有 receipt 不公开且拒跨供应商/伪造；6241:69 任务身份/状态变更或坏 charge 拒绝。
- `files_browser_host.rs`：6242:43 ignored Files 浏览器隔离宿主。
- `files_management_tests.rs`：6243:55 无权限、外国/已禁用/旧 revision/错账号读写拒绝、no-store；6244:15 上传、列出、刷新、删除及 missing，精确 credential 和 no-store。
- `files_tests.rs`：6245:231 取消确实关闭对端 body，恰一次；6246:204 HTTP/HTML/解码上限错误不重试并脱敏；6247:25 路径、坏 base64、超限拒绝；6248:132 cursor 编码与响应白名单；6249:168 拒不匹配元数据及该路径不支持的 presigned；6250:68 错产品材料零网络；6251:86 multipart 固定目标/路由/精确字节。
- `files_upload_management_tests.rs`：6252:90 scope/坏 multipart/无授权拒；6253:54 大 multipart 可用且不经 base64，返回准确文件 ID/no-store。
- `files_upload_tests.rs`：6254:181 取消 API 不启动 PUT；6255:145 PUT 失败不 complete、未知写入不重放；6256:71 PUT/complete 精确 bytes/文件 ID/边界鉴权、接收签名不泄漏；6257:111 拒不安全目标地址/expiry/header/外国 metadata；6258:38 发送前查字节长度、metadata、TTL。
- `layering_flow_tests.rs`：6259:69 管理允许空指导、精确账户、不扣本地额度；6260:163 最后一资产坏时不返半成品并退额度；6261:18 公共空 prompt 保图层及原成功/失败结算；6262:126 非法参数 400、不提交不扣。
- `layering_tests.rs`：6263:176 RGBA16 alpha 精确验证；6264:129 坏 manifest 未下载即精确失败；6265:215 取消 asset close、无后台重试；6266:69 font weight 整数/小数保留、非法拒绝；6267:140 未完成/坏 PNG/尺寸错/透明背景不成功；6268:20 位置、顺序和文字结构拒坏且保白名单；6269:96 十张 PNG 顺序/边界/文字、资产下载隔离鉴权；6270:192 URL 模式保 manifest、不返 base64。
- `observation_tests.rs`：6271:73 并发 scope 的任务 facts 不串；6272:28 迟到 credits 在终态移交前可见；6273:57 不匹配的 settle 不写 credits，保 failed。
- `pipeline_admission.rs`：6274:40 泛型文本 plan 精确错误且不重试；6275:7 多类公开拒绝零发送、余额不变；6276:59 token usage 未知时不把供应商 credits 转成本地用量。
- `pipeline_failures.rs`：6277:153 submit/poll/asset 丢弃均取消/退费；6278:49 失败、不匹配及未验输出不计成功；6279:15 HTTP 拒绝不 retry/fallback，退余额；6280:127 三阶段 deadline 回收上游，未完成并退费用。
- `pipeline_tests.rs`：6281:50 图/编辑/视频结算一次保 native facts；6282:113 公开上传投影能成为 edit source，完成审计和收费；6283:138 显式引用绕过不适用的上传格式限制，编辑成功并结算。
- `probe_browser_host.rs`：6284:9 ignored Probe 浏览器宿主。
- `probe_failure_tests.rs`：6285:109 三阶段取消关源、不惩罚健康；6286:10 HTTP 失败保精确审计状态、不重试/降级、不泄密；6287:70 三阶段超时关源，保调用者额度。
- `probe_management_tests.rs`：6288:71 缺授权/错 origin/scope/未确认成本不发送；6289:13 精确账户打 native 审计、不做文本评估；6290:147 保存、临时、具名、自动文本探针均 unsupported 且不生成。
- `probe_tests.rs`：6291:141 默认及文本不隐式生成媒体；6292:39 媒体显式操作只用精确 sender、保 native 审计、不扣本地 key、不造文本答案；6293:13 解析要求明确操作/成本和一个精确账户。
- `reframe_flow_tests.rs`：6294:101 管理明确 operation/account、不扣本地费用；6295:154 非法参数 400/零发送/余额不变；6296:46 公共成败保任务事实和原结算。
- `settlement_lifetime_tests.rs`：6297:76 取消关 pending body、无后台工作；6298:29 60 秒请求中的 optional wait 约 8 秒封顶、保已验媒体并关源；6299:55 未验资产前不开始结算；6300:115 返回时间不足不启动读取，credits 未知；6301:144 共享元数据预算、一次 GET；6302:8 timeout 保媒体/未知 credits 并关 pending body。
- `settlement_tests.rs`：6303:100 已知/不可用 usage 不额外读；6304:46 迟到零/非零真实到公开响应和审计，结算一次；6305:125 pending 受限次数、unavailable 立即停；6306:141 异身份/状态/非法 charge 拒绝且脱敏；6307:172 结算 transport 错误不重试、保已验证媒体。
- `task_browser_host.rs`：6308:49 ignored Task 浏览器宿主。
- `task_lookup_tests.rs`：6309:142 HTTP 错不 retry，取消读关 pending；6310:172 管理绑定账号、读不改审计/额度，no-store；6311:229 无 grant/外国/旧/disabled/坏读拒绝；6312:13 一次读取分别保未知/零/实际 credits；6313:62 坏身份/状态/用量/材料拒绝；6314:122 非终态和失败只读 facts，不下载/重放。
- `tests.rs`：6315:65 已完成任务指到 HTML 不是媒体成功；6316:40 moderated 精确错误、不下载不重发；6317:7 一次提交轮询下载，资产鉴权隔离、未知保持 null；6318:93 timeout 总预算不重启任务。
- `video_edit_flow_tests.rs`：6319:115 管理成败保审计、不扣本地 key；6320:166 无效参数 400/零发送/余额不变；6321:71 公开成败用精确账户及现有收费合同、脱敏；6322:205 generation kind 错不下载、不重试/降级、不算成功。

**Luma Web / `lumalabs`**

- `lumalabs/task_tests.rs`：6323:17 旧 executor 任务形态与 402 合同；6324:34 无绑定输入拒在 worker 前；6325:148 只接允许的公共 HTTPS 音视频地址；6326:127 discovery 存实际 action type、不冒称绑定模型；6327:140 新本地 worker 不接旧裸 URL 成功；6328:107 任务上下文/action type 不同则拒；6329:71 旧式、非终态、空或坏成功形态拒绝；6330:55 完整上下文及可选 action ID 往返。
- `lumalabs/tests.rs`：6331:60 402/InsufficientQuota 穿 worker 进程，禁重放；6332:56 业务错误不可 replay；6333:45 坏 JSON 不回显输出；6334:29 非零退出不接受 stdout 成功；6335:36 stdout/stderr 元数据级预算；6336:139 caller drop 回收后代；6337:75 输入超限先于 spawn、spawn 错误正确投影；6338:68 成功精确保 signed URL；6339:131 timeout 504 并回收进程后代。
- `lumalabs_response_helpers/tests/browser_identity.rs`：6340:11 账号 UA 传到本地/远端及转发；6341:44 legacy 不提供 UA 时保浏览器默认身份。
- `lumalabs_response_helpers/tests/image_admission.rs`：6342:37 保合法格式和空输入兼容；6343:6 不支持 output/input 在 generation 前 400、错误脱敏。
- `lumalabs_response_helpers/tests/media_outputs.rs`：6344:135 下载图片 MIME 回退 URL 推断 JPEG；6345:115 media header MIME 优先及 prompt/base64 形态；6346:100 音频对象/model/prompt；6347:85 视频对象/model/prompt；6348:4 fetch 分类保供应商/503/错误文本；6349:13 204 成功；6350:18 非 2xx 精确 503/供应商；6351:42 MIME 推断可回退 URL；6352:28 明确图片 MIME 优先；6353:71 b64 模式不产生 URL 响应；6354:52 URL 模式保精确 URL/revised_prompt。
- `lumalabs_response_helpers/tests/planning.rs`：6355:57 浏览器输入精确 base URL/realm/操作；6356:106 execution context 保不支持图像输入的码和供应商；6357:84 context 保会话/token/媒体计划；6358:4 image plan 选操作/prompt/base；6359:34 media plan 提前拒不支持的图片输入。
- `lumalabs_response_helpers/tests/worker_results.rs`：6360:236 legacy 包装保空字符串；6361:229 包装精确 signed URL；6362:91 优先结构化 worker error；6363:106 无 error body 回退 stderr；6364:121 提取精确 URL；6365:134 无 URL 精确拒；6366:37 付费错误分类同时要求 code/status；6367:4 结构化 worker 402 映射 InsufficientQuota 且隐藏私有细节；6368:65 JSON 输出成功解析；6369:80 空 stdout 精确码；6370:189 verified 输出失败合同；6371:177 verified 输出精确 URL；6372:214 远程无 signedUrl 的 500/码；6373:204 远程准确读带签名 URL；6374:160 resolver 保失败码和供应商；6375:147 resolver 成功精确 URL。

## 记录 96

静态核对根库 `gateway` 基线 JSON 原始键序 **#6376–6635，共 260 项**。`HEAD=c4a385c5`；本批 `src/upstream` 未见工作树改动。未写文件、运行测试或构建。下列路径均相对于 `src/upstream/`；同组内 `:行号` 沿用该组文件。

### Luma、诊断、Cline、Perplexity：6376–6423

- `lumalabs_runtime_helpers.rs`：**6376** `:450` 从 prepared 构造 executor payload，保 base/realm/token、`image` operation/artifact；**6377** `:419` 从原输入走 executor payload，校验同样的公开形状；**6378** `:307` prepared 转 Node worker input 使用底层 `create_image_uni_1`，不等同 executor 的 `image`；**6379** `:277` 原始输入到 Node worker 保 realm、凭据及底层 operation；**6380** `:262` `Accept-Language` 去空白后取 `en-US`，缺省 `zh-CN`；**6381** `:482` executor service 准备值保显式目标、realm、token 和媒体类型；**6382** `:510` 缺 action body 返回 400；**6383** `:375` launch 保 `node-custom` 与序列化的 base/realm/operation；**6384** `:340` prepared→序列化同样保底层 operation、artifact 和会话。
- `media_response_diagnostic_tests.rs`：**6385** `:161` 显式空 worker message 优先于 body，未提供才取 `retry later`；**6386** `:219` Suno 空 body 标 `<empty body>`，保 500、provider、端点 code；**6387** `:204` 超大 body 整体省略，不泄尾部秘密，消息至多 512 字符；**6388** `:190` 先脱敏后处理旧预览边界，保 `[REDACTED]` 和错误 code；**6389** `:231` 合法 JSON 原样返回，不误扫成功数据；**6390** `:143` 原 body 先用于分类 RateLimit，安全覆盖消息仍能是 `upstream denied` 且状态为 400；**6391** `:171` 公共错误响应为 429，`retry-after: 2`，正文脱敏并保错误结构；**6392** `:125` UTF-8 按字节计门限，恰 16 KiB 可用，超过整段省略；**6393** `:79` 去认证秘密、不改 rate-limit 状态/provider/code；**6394** `:113` 去控制符、Unicode 截断不破坏字符，最多 512 且有省略号。
- `native_response_metadata.rs`：**6395** `:37` 仅保 `x-codex-turn-state`、`x-codex-routing-hint` 两条安全元数据，越界或账户秘密不输出。
- `openai_compatible_official_api_common/tests/cline_wire.rs`：**6396** `:69` 人工读取 `cline-native/cline/codex.json`；两份 Chat 逐 JSON 比对，Codex 只核模型、工具数量、指定用户内容及不透传 `input/store`（`:70–101`）；**6397** `:38` 桥接保多条原指令与策略编辑；**6398** `:55` 原生历史无损，编辑后不重放旧参数或 `reasoning_details`；**6399** `:16` SDK Chat 和等价 Responses 归成同一完整 Chat JSON，普通请求不补 `reasoning_effort`。
- `openai_compatible_official_api_common.rs`：**6400** `:392` 自定义 Responses 端点用最小桥接体及数组 `input`；**6401** `:284` 带版本 API base 不重复加版本，尾 `/` 不影响目标；**6402** `:310` 只有完整末段版本才免补 `/v1`；**6403** `:326` 显式端点相对于已配代理 base；**6404** `:348` 显式非 Chat 路径不被归一成别的路径；**6405** `:495` Chat 桥到 Responses 保模型 `gpt-5.4`；**6406** `:264` 默认 OpenAI Chat 计划走 `/v1/chat/completions`；**6407** `:519` Completions→Codex Responses，生成 `input`；**6408** `:508` Messages→Codex Responses，保 `stream=true` 与 `input`；**6409** `:381` Responses→合作方 `/v2/chat/completions`，产生 user 消息、保持非流；**6410** `:373` 官方 Responses 为 `https://api.openai.com/v1/responses`；**6411** `:433` 工具注入后重建 Responses body，不残留旧 `tools/tool_choice`，保当前输入/stream；**6412** `:276` 尾斜线不形成 `//v1`。
- Perplexity：**6413** `perplexity_web/line_tests.rs:5` 核 `perplexity_web` 协议、`line-perplexity-web-reverse-api` feature 与注册身份；**6414** `perplexity_web/session.rs:108` 超 16 KiB 登录材料拒，cookie marked sensitive、无 Authorization/调试泄漏；**6415** `:92` 拒缺登录、分号 cookie 注入及换行 UA。
- `perplexity_web/lifecycle_tests.rs`：**6416** `:34` 取消读 body，task cancelled 且请求只有一次；**6417** `:85` 200 后部分 EOF 是不可重试的 `perplexity_web_incomplete`；**6418** `:7` 已开始 poll 的 pending body 受总 deadline，报 `perplexity_web_timeout`、无第二请求；**6419** `:61` 未知长度 body 在终端前仍受 `perplexity_web_response_limit`。
- `perplexity_web/tests.rs`：**6420** `:198` HTTP 失败按 case 固定 code、不可重试、不回显上游私文、一次请求；**6421** `:266` 错 surface/到期零请求，锁官方 `/rest/sse/perplexity_ask`；**6422** `:149` loopback 验 cookie profile、精确 URI，无默认 API auth header，合成回答正常；**6423** `:236` 即使用允许跳转的通用 client，专线仍拒 redirect，目标零命中。

### Producer：6424–6548

- `producer_browser_worker_process/tests.rs`：**6424** `:189` 取消 console worker 后 parent 管理的 profile 可回收；**6425** `:158` 丢 worker future 真正 kill/reap child；**6426** `:35` 子进程 fixture 本身无模式 env 就空返回；有模式才输出、溢出、退出 23 或挂起；**6427** `:67` 父进程取到 stdout/stderr 两 marker；**6428** `:117` 退出 23 返回稳定错误；**6429** `:84` 两条管道各有独立大小上限，错误指出哪条；**6430** `:137` 真挂起子进程超时，断言固定错误和 3 秒内返回。其严格回收另有 6425 的进程存在性断言。
- `producer_browser_worker_security_tests.rs`：**6431** `:30` 多字节 UTF-8 截断仍安全；**6432** `:40` 超大 worker message/body 先省略再脱敏，尾秘密不可见、各 ≤512 字符；**6433** `:15` 命令失败与上游 body 分开清理后拼接，秘密替换为 `[REDACTED]`；**6434** `:86` body 超界返回安全上限错误且保 503/provider；**6435** `:106` stderr 超界同样先限额，不暴露尾私文；**6436** `:60` 422/`producer_worker_blocked` 元信息保留，消息脱敏。
- `producer_async_contract_tests.rs`：下列均只约束 `Future<Output=...>`，未 poll。**6437** `:74` browser worker → `Result<serde_json::Value, GatewayError>`；**6438** `:118` image HTTP → 同型；**6439** `:162` music HTTP → 同型；**6440** `:97` video HTTP → 同型；**6441** `:54` fetch video status → 同型；**6442** `:34` message stream → `Result<String, GatewayError>`；**6443** `:10` send conversation → `Result<ProducerConversationJobData, GatewayError>`。
- `producer_browser_outcome_tests.rs`：**6444** `:60` worker 高优先错误合同给 422/`producer_worker_blocked`；**6445** `:78` body 缺失用 stderr `permission denied` 保 429；**6446** `:34` 成功 extraction 解出 `conv-1`；**6447** `:46` 成功但缺 `result` 不兑现成功；**6448** `:4` stdout 结构解出 `ok=true/status=200` 及 result；**6449** `:23` 空 stdout 固定失败；**6450** `:136` verified output 入口保 worker 422/固定 code；**6451** `:125` verified output 入口保 `conv-1`；**6452** `:106` resolve 入口保同一 422/固定 code；**6453** `:93` resolve 成功保 `conv-1`。
- `producer_browser_request_tests.rs`：**6454** `:39` prepared→executor 保 `flowmusic.app`、auth/cookie、prompt/model/timeout；**6455** `:4` 原始参数→executor 保同一 wire；**6456** `:78` Node worker 输入还保异步字段；**6457** `:117` 准备层保 Bearer、cookie、prompt 与 timeout；**6458** `:285` executor service 准备锁 `producer:image`、900 秒；**6459** `:324` 缺 model 返回 400；**6460** `:232` 从 prepared launch 保 `node-custom`、worker JSON 和异步字段；**6461** `:188` 从 prepared 序列化相同 wire；**6462** `:147` 直接序列化相同契约。
- `producer_http_response_tests.rs`：**6463** `:293` send-message job extraction 保 502/provider；**6464** `:278` 成功取 `job-123`；**6465** `:252` conversation HTTP job 保 502/provider；**6466** `:239` 正例有 `job-123` 和 `queued`；**6467** `:265` conversation HTTP 的坏 JSON 得固定 500/provider；**6468** `:213` 独立 parser 读 snake_case job ID 和 queued body；**6469** `:224` 独立 parser 坏 JSON 走固定诊断；**6470** `:65` image success 产 `image.generation`、`img-42` 同时在根/data；**6471** `:87` image 坏 JSON 归固定 500/provider；**6472** `:308` send-message job JSON 解 `job-123`；**6473** `:320` 同 parser 坏 JSON 得 500/provider；**6474** `:151` video status HTTP 失败保 503/provider；**6475** `:138` HTTP 正例保 `completed` 和资产 URL；**6476** `:112` 独立 status JSON parser 同样保对象字段；**6477** `:123` 独立 parser 坏 JSON 固定 500；**6478** `:333` terminal video error 为 500/`producer_http_video_failed`；**6479** `:5` 缺 conversation ID 的稳定错误；**6480** `:35` 缺 video job ID 的稳定错误；**6481** `:20` 缺 video proposal 的稳定错误；**6482** `:183` image 重试耗尽保 500/provider/code；**6483** `:198` 会话响应非法保 500/provider/code；**6484** `:168` 图片响应非法保独立错误合同；**6485** `:50` 视频状态非法保独立错误合同；**6486** `:349` runtime 默认补 Origin/Referer；**6487** `:366` stream 强制 event-stream Accept。
- `producer_music_clips_tests.rs`：**6488** `:9` 从合法别名提取、trim 和去重，按首见序，空/非字串不入 ID；**6489** `:20` 完成集合要求各请求 ID 对应资产，覆盖重复、缺失、空集合；**6490** `:107` 总 poll 预算含间隔 sleep；**6491** `:112` 同预算含 stalled body；**6492** `:42` unusable audio 可选实际可下载 WAV。**6493** `producer_music_clips.rs:233` 两个 clip 齐备才产 `completed/media_completed` 与下载 data。
- `producer_response_policy_tests.rs`：**6494** `:5` 图片失败保上游 502/provider；**6495** `:215` 通用状态 gate 接 2xx；**6496** `:237` 状态错误显式携 override code；**6497** `:222` 普通 503 保上游 `service unavailable`，无自造 code；**6498** `:254` message stream 状态 gate 接 2xx；**6499** `:261` message stream 503 保状态、provider、消息；**6500** `:13` 无末次错误时用 exhausted 合同；**6501** `:25` 有末次错误保 503/`producer_upstream_failed`/原消息；**6502** `:159` music stream HTTP 错误先分类；**6503** `:130` 正例保 job、标题 `Neon Dreams` 和完成标志；**6504** `:210` 直接锁 `PRODUCER_IMAGE_MAX_ATTEMPTS=2`，不测实际发几次；**6505** `:70` 图片 503 归可重试；**6506** `:40` 成功保图片对象和 `img-42`；**6507** `:100` 图片 400 按终止失败；**6508** `:175` video HTTP fallback 区分认证与可降级状态；**6509** `:190` 按 timeout/失败条件分可重试、不可重试。
- `producer_video_completion_tests.rs`：**6510** `:207` completed 输出含 `video.generation`、原 job 和完成状态；**6511** `:247` 终止失败拒构造响应，固定 500/code；**6512** `:169` 状态 gate 允许非失败终态条件下继续，不等同媒体完成；**6513** `:183` 失败终态报 `producer_http_video_failed`；**6514** `:157` 无状态用 `accepted`；**6515** `:145` 顶层缺失才回退 nested state；**6516** `:132` 顶层状态优先；**6517** `:26` 必要时从协议工具总结提取 storyboard 确认 prompt；**6518** `:4` 已有 create job 不再确认；**6519** `:73` 缺 creative ID 时取 confirmation `job-confirm`；**6520** `:48` creative 提供 `job-creative` 时优先；**6521** `:117` 无 job-specific URL 才用 generic music/video URL；**6522** `:102` 优先对应 job 自身最终 URL。
- `producer_video_hardening_tests.rs`：**6523** `:76` pending 为 `accepted=true/completed=false/url=null`；**6524** `:128` 终态错误最多 `PROVIDER_ERROR_MESSAGE_MAX_CHARS`；**6525** `:102` 真实公共错误序列化不泄 token，保 provider/code；**6526** `:53` interval sleep 计入 `producer_video_poll_timeout`；**6527** `:61` stalled body 同样受总预算；**6528** `:67` completed poll JSON 保既有 payload。
- `producer_video_session_tests.rs`：**6529** `:192` 默认 clip 上下文含 `clip-123`、根 referer、当前曲和队列；**6530** `:218` 保已有 `custom-song`、`selected_model` 等显式上下文；**6531** `:125` 检出 proposal 让 gate 通过；**6532** `:137` 缺 proposal 返回固定 provider 错误；**6533** `:69` 空白 conversation ID 为 `None`；**6534** `:57` 取有效 ID 并 trim；**6535** `:154` canonical tool return 读 create job ID；**6536** `:37` URL 采集只返回视频资产；**6537** `:104` proposal 可由 tool call 或 return 识别；**6538** `:4` helper 检出工具名及 job ID；**6539** `:90` require conversation 缺失保固定错误；**6540** `:78` require 返回 `conv-123`；**6541** `:180` require create job 缺失保固定错误；**6542** `:171` require 返回 `job-123`；**6543** `:260` session plan 缺数据失败而不补造；**6544** `:242` 正例保原 conversation 和后续计划字段。
- `producer_session_helpers.rs`：**6545** `:238` 分块 Base64 Supabase cookie 解出 access/refresh；**6546** `:299` 直接使用 cookie 内 access 而不启动 refresh；**6547** `:262` 无 JWT/接近过期需刷新，远期不刷新；**6548** `:288` 解析刷新响应 `access-123`，固定 Supabase URL 和 anon key 形态。

### 公共音频、Qwen 和 request profile：6549–6583

- `public_assets/audio/tests.rs`：**6549** `:24` 允许有界 ID3v2+footer、尾 ID3v1，不要求解析 metadata；**6550** `:94` 预设取消/已到期均 `Failure::Timeout`，drop `Stop` 会设标志；**6551** `:19` 两个仓库内合成 MPEG1 stereo / MPEG2 mono 可解码；**6552** `:113` 同一缺 reservoir 帧 Symphonia 可掩盖为成功，而宿主严格拒绝；去掉首个完整帧也被拒；**6553** `:43` 逐一拒绝最后一帧内部所有截断位点；**6554** `:32` 拒 ID3-only、RIFF、HTML、空体；**6555** `:139` 第二帧 reservoir 缺历史也拒、有原始正对照；**6556** `:83` 超大 ID3 是 `Limit`，非法标志/截断是 `Type`；**6557** `:74` 拒 signal 切换和 free-format；**6558** `:53` 尾 HTML 和坏同步均拒，不跳过坏字节；**6559** `:63` 正确 header/长度但坏 Layer III payload 仍 `Type`。
- `qwen/official_api.rs`：**6560** `:143` Anthropic coding plan 保 Messages 路径与 response kind；**6561** `:164` coding Chat 用 native Chat，不重复 `/v1`；**6562** `:184` coding Responses 用 native `/responses`；后二者显式 `line-qwen-official-api`。
- `qwen/web_session/admission_tests.rs`：**6563** `:5` current profile 固定 `source=web/version=0.3.36`，auth/cookie 标敏感、拒非法材料；**6564** `:37` 不压平历史、工具或不支持参数，本地失败，正例保限制内请求。
- `qwen/web_session/decoder_tests.rs`：**6565** `:12` 单字节分片、CRLF 与最后 delta 保首尾空格和中文，DONE 恰一，无 usage；**6566** `:103` wire/frame/event/text 各自限额；**6567** `:34` finished phase 不等于 terminal；未报 usage 为 `None`，后来明确报告才取总 5；**6568** `:54` error/stopped、歧义 usage 或身份越界拒且脱敏；**6569** `:78` 不可表达输出/坏帧均拒。
- `qwen/web_session/tests.rs`：**6570** `:122` auth/rate/redirect/非法新建失败不重放，按阶段仅 1/2 调用；**6571** `:13` 固定 `/api/v2/chats/new` 与后续端点，只用当前 Bearer/材料，输出合成正文和明确 usage=5；**6572** `:162` audience、过期/seed/cookie 输入无效时 create 零请求；**6573** `:93` 部分 EOF、未知或停止都不能完成或重放，错误不含私文，正好两次请求；**6574** `:57` 首个内容无伪 DONE；终止要求显式，drop 释放 body；**6575** `:194` pending body 也计入总期限，`qwen_web_current_timeout`。
- **6576** `request_profile/context.rs:30`：scope 按任务隔离，嵌套恢复，spawn 不继承。`request_profile/cpa_full_tests.rs`：**6577** `:14` 显式 `cpa_claude_code` 没 dispatch context 即拒，普通 `cpa` 不添加 metadata user ID；**6578** `:29` JSON 键序、temperature、派生 session header、固定 UA/beta/query 在 buffered/stream 两分支一致。**6579** `request_profile/cpa_wire.rs:77`：保重复 cookie 值与敏感标记。**6580** `request_profile/workbuddy_transport.rs:41`：TLS 配置无浏览器 ALPN/Grease，固定曲线等；不是握手抓包实测。
- `request_time_browser_policy_test.rs`：**6581** `:8` 配置文本解析为相应策略；**6582** `:43` 策略拒绝辅助函数不改既有 error code；**6583** `:36` Disabled/RemoteOnly 禁本地 fallback，LocalAllowed 可用。

### HTTP 错误、搜索、Stitch 与流观测：6584–6635

- `response_error/tests.rs`：**6584** `:14` generic 与 official 用真实 HTTP 解析，header hint 优先于 body，身份仍 RateLimit，每次一发；**6585** `:96` 非法 header 回退 body 的 9,000 ms，保 `fixture error/fixture_code`；**6586** `:121` 重试入口实际两次发送，间隔至少 25 ms，保持原 code；**6587** `:56` 仅可重试状态使用 2,000 ms header hint，不把永久错误提升成可重试。
- `response_preview_helpers.rs`：**6588** `:33` 折叠空白、截断有标记、纯空白为 `<empty>`；**6589** `:27` 截断使用字符边界，`你好世界` 取前三字。`response_types_test.rs`：**6590** `:5` binary body、`audio/mpeg` 和附加头不被重写；**6591** `:21` bytes 流交付两段精确 wire（含 DONE）后 EOF。
- `search_fetch_request.rs`：**6592** `:113` 支持批量的 provider 保两 URL，不支持时发送前拒；**6593** `:100` 非法/歧义目标本地不打包；**6594** `:128` Linkup 池填必要的搜索默认值。`search_fetch_response/tests.rs`：**6595** `:47` 有有效内容并伴单项失败可识别一个有效结果；**6596** `:67` 默认不把纯 metadata 当内容，明确允许时接受；**6597** `:17` 空结果/内嵌错误按失败分类。
- `search_provider_helpers.rs`：**6598** `:410` 旧 adapter alias 仍构建 Linkup `/v1/search`；**6599** `:329` Exa contents POST 将 `url` 转 `urls`、`text=true`；**6600** `:306` Exa search POST 将 `q` 转 query，`numResults=5`；**6601** `:352` Jina Reader POST 根路径及正确请求体；**6602** `:399` Linkup balance GET `/v1/credits/balance`、无 body；**6603** `:266` Linkup Search POST、对应 `EndpointKind::Search` 且无 model；**6604** `:288` Linkup Fetch POST `/v1/fetch`；**6605** `:387` research GET 指定 ID path、无 body；**6606** `:371` research list GET 带两个 query、无 body；**6607** `:240` 各 surface 取对应配置 path；**6608** `:228` research/balance route 标签固定；**6609** `:450` search-only provider 的 balance 本地 400；**6610** `:422` 同类 provider fetch 本地 400；**6611** `:436` 同类 provider research 本地 400。
- `stitch_web/tests.rs`：**6612** `:13` cookie path/domain/prefix、轮换和 HTTPS 保持隔离，snapshot 不乱投；**6613** `:65` 只接受范围内真实 HTML 资产，manifest 保 screen ID/800×600，pending/外域/空不冒充成功；**6614** `:96` 无会话、非法输入、异 origin 各固定错误，不进入外部网络。
- `stitch_web/wire_tests.rs`：**6615** `:70` 只读 LIST 才接受来自服务器的新 XSRF，同值或其他 RPC 不刷新；**6616** `:5` 自有 bootstrap 才能提取 `-123/nemo-build`，构造 `IEkn6e` 和 `at`；**6617** `:49` project/session 路径拒 URL、父段注入；**6618** `:25` RPC 错误、错 ID、null、重复帧均拒。
- `stream/completion.rs`：**6619** `:342` CommandCode Messages completion 不把扩展控制字段当结束依据，最后状态仍取预期；**6620** `:313` 紧凑/带空格的 null 不解析 completion，`stop/length` 等非空触发。
- `stream/model_declaration/tests.rs`：**6621** `:53` 冲突、坏值和超限给 `declaredModel=null/relation=unknown` 与各自状态；**6622** `:110` 从未 poll 就 drop 仅记录 `source_dropped`，不造声明；**6623** `:83` 错误/取消只发一条观测，字节和原 `original transport failure` 继续向下游；**6624** `:38` 缺失/合成模型名均 unknown；**6625** `:23` 各协议真实 envelope 单字节切分，仍认出 `declared`、source、relation、EOF；**6626** `:125` 非字符串拒、转义/重复值按既定 JSON 语义、保大缓冲释放边界。
- `stream/observation/tests.rs`：**6627** `:264` BOM 也占行预算；**6628** `:211` BOM 计 admission，超限后不重新接受 BOM；**6629** `:237` 只有 BOM 的首行将 frame counters 归零，后续正文 BOM 原样；**6630** `:80` 注释和空 data 字段都占行预算；**6631** `:53` 已完成行共用同一 raw event 字节预算；**6632** `:251` 被丢首行不能重启 BOM 检测；**6633** `:114` 丢弃行与空 delimiter 可跨 chunk，丢弃行释放容量；**6634** `:197` 空 chunk 不推进/冲刷状态；**6635** `:28` 精确 byte budget 包括跨 chunk delimiter，完成后计数归零、行容量 ≤8。

### 实际门槛、假绿及候选

- **6396 才是本批明确人工 capture opt-in。** `cline_wire.rs:66–101` 带 `#[ignore]`，必须有 `GATEWAY_CLINE_CLI_CAPTURES` 和三份本地合成捕获；缺文件/环境会失败，不是空返回。它验证捕获→planner，不启动 Cline/Codex，也不验证上游网络。
- **6426 是父用例调用的默认空跑。** `producer_browser_worker_process/tests.rs:7–15,34–38` 未 `#[ignore]`，默认缺 `NEURO_GATEWAY_PRODUCER_WORKER_PROCESS_FIXTURE` 就返回；父例现用 substring filter。可改为明确隔离的 child 入口，父例 `--ignored --exact`，避免计为独立合同通过；保留真实退出、时限和回收用例。另 **6427** 只验证很小的双输出 marker（`:40–44,67–80`），不能单凭名称证明并发 drain 避免双管道背压；若要验证该合同，需要确定性背压夹具。
- **6437–6443 属编译签名合同而非运行验收。** `producer_async_contract_tests.rs:9–16,33–39,53–59,73–79` 等的泛型 helper 不 poll Future。可共享 helper 或作为编译断言单列；无需外部账号，也不能据此给 worker/媒体 HTTP 记“实测”。
- **编译开关与 loopback 各自记账。** OpenAI compatible 模块受 `family-openai-compatible-official-api`（`src/upstream/mod.rs:121`）；Luma helper 见同文件 `:109–116`；Perplexity 业务夹具见 `perplexity_web/mod.rs:30`，身份测试则是 `:33` 的普通 `cfg(test)`；6561–6562 为 Qwen official feature。Producer music/video 超时项目使用 `127.0.0.1:0`（`producer_music_clips_tests.rs:62`、`producer_video_hardening_tests.rs:17`）。6577 的 “opt-in” 指产品 profile 选择，不是人工测试门。
- **6550 的名称超过现有断言。** `public_assets/audio/tests.rs:94–109` 只证明解码开始前已取消/已过期，以及 `Stop` drop 置位；没有在已解码若干帧后触发中途取消。可缩准命名，或补有确定同步点的逐帧取消回归。另 **6396** 对 Codex 仅投影式断言，不能当完整 wire 等价；Producer 的多个 raw/HTTP 或 parse/resolve 包装虽然返回相同示例，但走不同边界，本批没有证据可直接删掉。

## 记录 94

只读核对 Rust 根库 `gateway` 基线 #6636–6899。编号按原 JSON 键序，从 1 开始。以下路径均相对于 `src/upstream/`，`编号@行` 指实际测试入口。未修改文件，未运行测试、构建、浏览器或真实供应商请求。

## 门槛与候选

- **#6658 是最明确的低风险候选。** `stream/tests.rs:54–65` 固定 sleep 25ms，只证明调用 `new_with_started_at` 时传入的旧时间计入首包和总耗时；同套件 `stream/typed_error_tests.rs:23` 已用 `Instant::now() - Duration::from_millis(40)` 构造旧时间。可复用这种写法并保留两个断言。本轮未验证改动。
- **#6706、#6795 各实际等待 3 秒 worker deadline。** `suno/tests/worker.rs:127–132`、`udio/tests/lifecycle.rs:42–47` 真启动 Node 子孙，先等待 loopback `ready\n`，超时后要收到 EOF 或 `ConnectionReset`。对照 #6698、#6794 的 30 秒是预算，收到 ready 即 abort，不固定等 30 秒。两家可比较共用进程机制验收或在 ready 后控制 deadline，但未证能删除各自的 504、错误身份和 abort 契约。不要把操作系统子孙回收改成纯合成流测试。
- 上述真实进程用例不需要浏览器、账户或网络供应商；确实启动的用例要求 PATH 有 `node`，另外有专门用无效二进制名称验证 spawn 前校验及 spawn 失败的负例。Suno direct 用例另有真实 loopback HTTP 和流取消门槛；它们不是仅调用 JSON helper。
- 所读范围未发现 `#[ignore]`。Suno/Udio 的部分 helper 测试形似重复，但分别钉住构造器、parser、admission 或运行入口，未证有可直接跳过项。

## #6636–6673：通用流观察、终态与用量

| 文件 | 逐例证据 |
|---|---|
| `stream/observation/tests.rs` | 6636@71 精确行预算含空帧分隔符；6637@146 补齐跨 chunk UTF-8，坏行被跳过；6638@183 大行已观察完整，随后 `capacity()==0`；6639@39 分隔符处溢出清掉 pending，下一帧仍识别；6640@100 同 chunk 超长行后恢复，容量 ≤8；6641@159 未完成行按几何增长但容量上限 5000；6642@128 恢复时分别保留 usage/completion 观察器自己的 CR 分隔规则。 |
| `stream/responses_terminal_capture_tests.rs` | 6643@55 错误或观察失败不能被随后 terminal 掩盖；6644@84 incomplete 算 terminal，但新 response 会撤销此前 completion；6645@38 item completion、`[DONE]` 或畸形 terminal 不算 response 完成；6646@93 观察器不改原 bytes 和 typed error；6647@20 跨分片及大帧仍识别真正 terminal。 |
| `stream/responses_terminal_tests.rs` | 6648@27 没终态时 drop 为 `Cancelled,false`；6649@7 真实 completion 后 client close 为 `Completed,true`，原字节不变；6650@67 非 Responses 不启用这条 terminal 解释，仍 `Cancelled,false`；6651@47 terminal 后 transport error 覆盖成功，恰一次 `Interrupted,false`。 |
| `stream/tests.rs` | 6652@82 clean EOF 回调 success；6653@96 提前 drop 回调失败；6654@121 回调只一次；6655@141 没数据快照 count/bytes 为 0；6656@69 空流首包延迟 `None`；6657@42 来首包后记录延迟；6658@54 构造前耗时也计入首包与总耗时，均 ≥20ms；6659@246 Anthropic stop reason；6660@221 OpenAI finish reason；6661@264 Responses completed 语义，三者均能映射 `tool_calls`；6662@175 Anthropic start/delta 合并 13 prompt、9 completion；6663@202 Responses 嵌套 usage 17/9；6664@150 OpenAI 最终 usage 11/7；6665@28 两帧、11 bytes。 |
| `stream/typed_error_tests.rs`；`stream/usage/tests.rs` | 6666@64 两类错误穿过观察链而不晚 poll 或成功，已出一帧仍记数；6667@126 pending 链取消仅一次失败回调、零帧；6668@14 typed EOF 先释放源再 callback，保空帧和所有快照；6669@41 新的显式零快照覆盖旧正数；6670@58 native 分片合并 input/output，无 total 不捏造，cache 为 2；6671@74 无 usage 或仅 native start 仍 unknown；6672@20 显式 total=0 和 cache 原样；6673@84 Responses 内嵌报表保超出 input/output 和的真实 total。 |

## #6674–6785：Suno

| 文件 | 逐例证据 |
|---|---|
| `suno/browser_binding.rs` | 6674@121 未实现或互斥 options 返回 `suno_browser_request_mismatch`／拒绝；6675@108 public alias 解析为 `chirp-auk`，保 `waitCompletion:false`，原 request 不改。 |
| `suno/tests/assets.rs` | 6676@5 完成音乐遇 HTML 为 `suno_asset_type`，不露私密、不回原 URL 假成功；6677@37 HTTP 错、redirect、错 MIME、截断分别 502 且不重新生成；6678@116 真流读取单体/累计预算，`suno_asset_limit` 及读取次数；6679@142 held asset 被原 deadline 关掉、`suno_timeout`、三次调用不重发；6680@83 先校验全部 target，非法 `suno_asset_target` 不露 URL，不能先下载第一项。 |
| `suno/tests/boundaries.rs` | 6681@76 direct cancel 关在途 body，原三次调用，无重放；6682@27 实际流读取执行累计 metadata 限额，核 `TOTAL_LIMIT - 1`；6683@54 无限 metadata body 受原 deadline，`suno_timeout` 并关闭；6684@6 chunked 解码超限 `suno_body_limit`、两次调用；6685@97 不跟随 redirect，不暴露 JSON/HTML 的 `private-token`、nonretry；6686@130 经真实 retry owner 仍 `Abort`/nonretry，不重新生成。 |
| `suno/tests/polling.rs`；`suno/tests.rs` | 6687@184 challenge gate 先停提交，`suno_challenge_required`/abort，不解 challenge；6688@119 重复/坏 clip 不默默过滤，身份或状态错误；6689@97 明示 no-wait 仍保两个 pending ID、不伪造完成；6690@154 feed 中失败或重复即报错，即便同页有 complete；6691@71 分散在不同快照的 partial 不能拼成完成，504 timeout；6692@6 只 poll 原 ID，输出还原提交顺序；6693@202 错 model `invalid_suno_model`、零网络；6694@84 failed clip 不能变成功 envelope；6695@58 提交后错误 abort/no retry；6696@12 foreign completed feed 身份不符；6697@38 部分畸形生成拒绝，只有前两次调用。 |
| `suno/tests/worker.rs` | 6698@135 真子孙 ready 后 caller abort，观察连接关闭；6699@63 `1 MiB+1` 输入在 spawn 无效二进制前报 input-too-large；6700@30 stdout/stderr 均受预算；6701@39 worker 业务错误保 `suno_fixture_error`，禁止回放；6702@55 坏 JSON 报 parse failed、不露原输出；6703@23 nonzero 即使 stdout 表示成功也拒；6704@75 无效二进制 spawn 失败保持 Suno 身份；6705@47 成功保 clip ID `fixture` 及 completed；6706@127 3 秒 deadline 后 504 timeout，真子孙探针关闭。共用 `assert_error`（15–20）要求 provider、精确 code、nonretry、`Abort`、不泄露。 |
| `suno_response_helpers/tests/http_responses.rs` | 6707@4 坏 challenge JSON 专用 code/provider；6708@32 challenge HTTP 非成功保 unauthorized；6709@17 成功中 `requiresChallenge=false`；6710@59 verified challenge 需验证时仍报 `suno_challenge_required`；6711@48 verified 成功 `required=false`；6712@165 坏 feed JSON `suno_invalid_feed_body`；6713@213 feed clips HTTP 失败 unauthorized；6714@197 feed clips 成功恰一项；6715@185 raw feed HTTP 失败 unauthorized；6716@175 raw feed 成功保 clips 数组；6717@71 坏生成 JSON `suno_invalid_generation_body`；6718@120 generation clips HTTP 非成功 unauthorized；6719@103 generation clips 成功保 clips；6720@153 generation poll seed HTTP 非成功 unauthorized；6721@136 poll seed 成功含一 clip；6722@91 raw generation HTTP 非成功 unauthorized；6723@81 raw generation 成功保 clips 数组。 |
| `suno_response_helpers/tests/media_outputs.rs` | 6724@148 下载图片返回条数限为 1；6725@129 base64 response 保 `image/webp`；6726@166 `music.generation`；6727@204 `video.generation`；6728@241 不支持 media 返回 `unsupported_suno_endpoint`；6729@115 materialize 无图片 MIME 时由 URL 回退 `image/jpeg` 并保原 bytes；6730@97 materialize 保 image header `image/webp`/原 bytes；6731@87 MIME resolver URL 回退 JPEG；6732@73 resolver 优先 header WebP；6733@41 b64 plan 保 poster 下载 URL；6734@4 URL response plan 保 cover URL。 |
| `suno_response_helpers/tests/upstream_errors.rs` | 6735@24 401 为 `suno_session_unauthorized`；6736@16 token 缺失且空 422 为 challenge；6737@41 asset 通用错误保 503/Suno；6738@32 asset 401 保 unauthorized；6739@51 asset 204 OK；6740@58 asset status gate 非成功保 unauthorized；6741@70 一般 upstream 204 OK；6742@77 一般 upstream 状态 gate 保 unauthorized；6743@4 challenge 错误构造 500 及 Suno 身份。 |
| `suno_response_helpers/tests/worker_results.rs` | 6744@223 远端 service envelope 保 clips；6745@246 保 null message；6746@117 failure 优先内部 worker error；6747@138 缺 worker error 才用顶层 status；6748@77 成功提取非空 clips；6749@99 空 clips 踩 `suno_missing_feed_clips`；6750@64 stdout JSON 读 `ok`/结果；6751@209 verified stdout 失败保 `suno_rate_limited`；6752@195 verified stdout 成功一 clip；6753@4 remote success 一 clip；6754@22 remote 错结构 `suno_remote_result_parse_failed`；6755@33 remote verified 非空 clips 正常；6756@51 remote verified 空 clips 拒；6757@173 resolve failure 保限流；6758@151 resolve 成功读取结果。 |
| `suno_runtime_helpers/tests/execution.rs` | 6759@193 CDP 持有认证，无需擅加 cookie；6760@210 executor payload 保 base/cookie/runtime headers/wait；6761@270 worker stdin 序列化独立保 runtime/wait；6762@327 service 输入恢复 runtime/wait；6763@375 service 缺 request body 400 `browser_executor_missing_request_body`；6764@154 browser context 恢复 video asset target；6765@106 HTTP context 识别 `cover art` 及运行材料；6766@85 browser video plan 不误标 challenge token 缺失；6767@64 image plan 标缺 challenge；6768@43 direct HTTP 无 Bearer 500 `missing_suno_runtime_bearer`；6769@4 trim base URL，保 header/prompt。 |
| `suno_runtime_helpers/tests/plans.rs` | 6770@27 `/api/c/check` 精确 body；6771@78 `/api/feed/v3` + 原 clip IDs；6772@44 `/api/generate/v2-web/` 及 plan 合约；6773@225 浏览器 Origin/Referer 为 `https://suno.com`/`https://suno.com/`；6774@116 缺 runtime Bearer 的 500/code；6775@97 缺 runtime cookie 的 500/code；6776@12 Chat plan 本地 400；6777@260 camel/snake tier 分别读 pro/free；6778@4 通用 unsupported plan 400/Suno；6779@135 edit 专用 400；6780@162 image input 专用 400；6781@150 unsupported media endpoint 专用 400；6782@174 video count 专用 400；6783@213 validator 拒多视频；6784@199 validator 拒 endpoint；6785@186 validator 拒上传图像。 |

## #6786–6858：Udio、通用辅助与 Vercel 额度

| 文件 | 逐例证据 |
|---|---|
| `udio/admission/tests.rs` | 6786@122 音乐/图像/视频各凭自己 asset 字段，在 wait/no-wait 均还原 `one,two`；6787@63 `status`/`state` 均严格，坏类型/空/过长/取消/失败即使 `finished=true` 仍拒；6788@96 completed 标志须和同一整页一致；6789@49 null/数组/缺 ID/类型错/重复/foreign 不可静默过滤；6790@105 no-wait 保全 ID 与顺序，错误 terminal 字段不捏造成功/asset；6791@143 `song_path:null` 允许 `audio_url` 作为回退，**错误类型/空白遮蔽回退的反例由 #6792 覆盖**；6792@84 必须原始 terminal 证据以及正确资产目标，拒 `"true"`、`readyToStream`、错媒体及被错误首别名遮住的备选；6793@23 空/重复/空白/超 128 bytes/超过 16 项的 ID 拒，128 bytes 合法。错误矩阵共用 11–20，断言 502、Udio 身份、nonretry/abort、脱敏。 |
| `udio/tests/lifecycle.rs`；`udio/tests.rs` | 6794@50 ready 后 abort 且子孙探针关；6795@42 3 秒 deadline→504 timeout、确认子孙关；6796@55 worker 业务 error 停 retry；6797@37 nonzero 不成功；6798@46 stdout metadata 预算；6799@65 stderr 独立预算；6800@82 多种无效输出均不泄密；6801@97 大 stdin 先拒再 spawn；6802@109 spawn 失败保 Udio 身份；6803@74 成功仍可为未完成，保 pending ID `fixture`。 |
| `udio_response_helpers/tests/media_outputs.rs`；`planning.rs` | 6804@264 图片请求数量上限 1；6805@246 b64 保 PNG/revised prompt；6806@4 `music.generation`；6807@40 `video.generation`；6808@236 materialize 默认 JPEG 及原 bytes；6809@222 materialize 图片头 PNG 及原 bytes；6810@209 MIME resolver 默认 JPEG；6811@196 resolver 优先 image header；6812@145 download URL 数量受限；6813@114 b64 plan 保 poster URL；6814@78 URL plan 保 cover URL；6815@44 execution context 读 cookie/runtime；6816@87 context 用保存的 runtime state fallback；6817@30 缺浏览器 runtime 保专用错误；6818@4 plan 正确认 Music。 |
| `udio_response_helpers/tests/upstream_errors.rs` | 6819@28 401 `udio_session_unauthorized`；6820@4 HTML checkpoint 为 `udio_browser_challenge_required`；6821@36 asset fetch 保 challenge；6822@48 asset fetch 保 unauthorized；6823@20 `user disallowed` 为 challenge；6824@56 asset status gate 接受 204；6825@63 gate 保失败 401/code/provider。 |
| `udio_response_helpers/tests/worker_results.rs` | 6826@224 service result 保 null message；6827@202 保 track/song 合同；6828@113 failure 优先内部 worker error；6829@128 无 body 时才用 stderr；6830@86 stdout 成功提取 IDs；6831@99 空 IDs `udio_missing_track_ids`；6832@60 读 stdout `ok`/结果；6833@75 空 stdout 专用错误；6834@187 verified stdout 失败保限流；6835@173 verified stdout 成功保 `track-1`；6836@4 remote success 读取 ID；6837@17 remote 错结构 `udio_remote_result_parse_failed`；6838@32 remote verified 读取 ID；6839@47 remote verified 空 IDs 拒；6840@156 resolve failure 保 Udio 错；6841@140 resolve 成功；6842@240 缺 song feed 时返回 pending track IDs；6843@256 有 song feed 则用原数据。 |
| `udio_runtime_helpers.rs`；`upstream_model_helpers.rs`；`upstream_payload_helpers.rs` | 6844@193 executor payload 保 Udio base/runtime/cookie/wait；6845@153 worker stdin 保同策略；6846@232 service decode 恢复同策略；6847@279 缺 request body 400/code；6848@109 最后保硬编码 `gpt-4o`；6849@100 首选 payload default（`gpt-3.5-turbo`），否则硬默认；6850@92 valid requested model 优先于 default；6851@89 extra-body 合并保原字段又覆 patch；6852@74 JSON string trim，空值过滤。 |
| `vercel_credit_guard_tests.rs` | 6853@109 只认普通信用额耗尽，不把 spend budget 或不可读 402 判耗尽；6854@5 相同凭证同 index，不同凭证不同；6855@12 仅受拒后查询余额、受冷却门槛控制；6856@49 pause 表满时不能忘记早先拒绝，也不贸然放其他凭证；6857@123 只认 ordinary balance，token pass 不当余额，所有零价分量逐个确认；6858@90 过期余额读取不能清掉更新的 402。 |

## #6859–6899：Vertex 与搜索兼容

| 文件 | 逐例证据 |
|---|---|
| `vertex_express/response/tests/preview.rs` | 6859@224 重复同 ID/name 元数据仍一个 tool call `explicit`，`{"x":"AB"}`；6860@99 无参 call 只有显式 call end 才成为 `{}`，STOP/MAX_TOKENS/EOF 不代关；6861@38 只认官方路径和约定空 ending；6862@63 quoted path、转义、代理对及等价 path 保同一字符串 leaf；6863@172 拒歧义路径、重复 leaf、容器冲突/超过 64 层；6864@133 拒错 union 类型/多成员、继续标志错型、重复/错身份、混用完整 args；6865@216 SAFETY 丢未完成调用、私密片段及 text，仍保 5 tokens；6866@80 顺序相同调用各有独特公开 ID；6867@116 未结束字符串不可由空 tail、`willContinue:false`、空 partialArgs 或 STOP 补完；6868@51 Unicode 拼接、嵌套数组及 scalar union。 |
| `vertex_express/response/tests/signed.rs`；`tools.rs` | 6869@45 最后帧无 text 仍收签名 `YWJj`；6870@9 `AB`、part boundaries、两个公开 tool 身份保留；6871@61 不可表示 signed parts 502/nonretry/脱敏；6872@78 safety 丢所有状态和摘要；6873@110 filter 丢既有 text/可执行 tool，保真实 usage；6874@138 生成失败 `vertex_express_invalid_response`/nonretry；6875@49 `explicit`、空参数、`before` 和 length finish 保留；6876@12 三个看似相同调用各有 unique 往返 ID；6877@93 拒重复/冲突显式 ID；6878@71 坏/分片不完整 tool 502，不修成 `{}`。 |
| `vertex_express/response/tests.rs`；`vertex_express/options/tests.rs` | 6879@78 保显式零 usage，拒不合法计数；6880@104 不并多个 choices，blocked 用 `vertex_express_prompt_blocked`；6881@50 分片投影 `AB`/`version`、真实 finish/usage/cache；6882@33 late error、坏字节和未 flush frame 拒绝、脱敏、不重试；6883@12 必须真 finished candidate，EOF 或 `[DONE]` 不是成功；6884@29 preview options 保 canonical choice 与显式 false；6885@5 省略 options 不开启也不改现有 body；6886@52 读取 lossless raw 时只抬入许可的 function config。 |
| `vertex_history/source_tests.rs`；`vertex_express/history/tests.rs` | 6887@5 同 model/text 的签名状态仍绑定产品，正确源保 `YWJj`、错产品返回各自 `*_invalid_signed_history`；6888@43 parallel results 依本地 ID 重排，不把 v1 ID 放 upstream；6889@70 拒空/未知/缺 ID、重复结果、错 name、普通消息打断及跨轮结果；6890@125 必须原轮关闭后才允许普通消息或新一轮，验证输出顺序及 ordinal=3；6891@97 拒坏旧参数/数组/null 和 Raw `functionCall`/`functionResponse` 注入，省略确实无参的字段仍合法。 |
| `vertex_oauth/response/tests.rs`；`web_search_compat.rs` | 6892@14 真实 finished candidate 与全帧为必要条件，专用 code/`vertex_user_oauth`；6893@54 不把多个 choices/不支持的 parts 合成成功；6894@66 去掉 thought text、过滤时不泄内容，正常保 `Aanswer`/`upstream-model`；6895@104 保 total=0/cache，缺失不捏造；6896@39 拒损坏或 finish 后 candidate，脱敏、nonretry；6897@138 拒不可表示的计数；6898@154 非 SSE MIME 不作成功；6899@177 HTTP 曾学习的 Responses search 兼容只复用于同 query，剔除相应 tools/include，不适配 WebSocket 或其他 query。 |

对最值得比对的重复面：#6744–6758 与 #6826–6843 各自保不同供应商 schema（`clips` 对 `trackIds`/`songs`）和不同错误身份；#6879–6883 与 #6892–6898 虽都有 completion/usage 边界，Express/OAuth 是不同 parser owner，不宜因表面相像移除产品门禁。上表记录主要断言，未展开全部表驱动输入/错误 message 字符串；没有运行证据，不能将静态保留评审算作通过。
