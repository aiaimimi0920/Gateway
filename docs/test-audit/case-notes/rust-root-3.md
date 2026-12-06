# rust-root-3：用例断言索引

未标记改动的契约默认保留。这里记录静态审阅的实际断言和改进候选；最终采用的改动与运行状态见上一级台账。局部旧行号按审阅基线定位，不能据此认定候选已落盘或用例已在运行环境执行。

## 记录 83

静态审阅 **#3356–3635，共 280 例，无跳号**。编号沿用 `target/test-audit/rust-workspace-baseline.json` 的原始顺序。路径相对 `src/protocol/`，`ID@行` 指测试定义。仅 **#3565** 在基线标为 `ignored`。未改文件、未运行；本地 wire 夹具不代表真实上游通过。下一起点 **#3636**。

### #3356–3422 Producer、Quick OAuth、Qwen

- `producer/request_normalize_tests.rs`：3356@39 各媒体入口拒绝 streaming，保留对应 400/code；3357@90 Music 保留 raw body、`thread-9`、两段文本及未指定模型；3358@177 Image 默认 clip/默认模型并保留 endpoint；3359@195 b64 图片格式 → 400 `unsupported_producer_image_response_format`；3360@218 Music 无 model 时仍空并保留 prompt；3361@233 Video 使用默认模型并接受 song alias；3362@156 显式模型优先于 `type`，不会把 `gemini-image` 当 Producer；3363@127 Video 接受嵌套 clip/session alias 并设默认模型；3364@149 无 clip → `missing_video_clip_id`。
- `producer/request_plan_tests.rs`：3365@104 音乐 send plan 使用 `/__api/conversation`、正确 kind、body 等于专用构造结果；3366@86 Chat 本地拒绝，400 `unsupported_producer_endpoint`；3367@96 不支持 media 还保留 `producer_compatible`；3368@78 直接 request-plan 入口同样返回该 400/code/provider。
- `producer/response_tests.rs`：3369@10 根据合成会话数据构造 `img-42` 公共资产 URL；3370@139 auth 无效不发 URL、保留上游原值；3371@156 未知 `avatar` 类型保留 type 与原值、不发 URL；3372@173 保留上游 `created`，缺失则生成在观测区间内的时间；3373@97 顶层 URL 优先并保留模型/type，不多包上游值；3374@79 缺/空 ID → 500 `producer_missing_image_id`；3375@57 非对象 → 500 `producer_invalid_image_response`，两例均锁定 provider 和消息。
- `producer/tool_call_stream_tests.rs`：3376@132 空主 alias 阻断 camel/job URL 替代，保留 stream fallback，工具返回记录仍在；3377@155 自定义与默认错误均保留 500/provider/固定错误；3378@194 抽出工具 job 与 stream job、conversation 和 status path；3379@70 只收有效工具 part，取最后有效 job，保留消息/URL 顺序；3380@22 EOF 冲刷无分隔最后一帧，保留输出形态和事件顺序。
- `producer/video_response_tests.rs`：3381@380 畸形请求走默认 prompt，缺的媒体字段仍空，生成 created；3382@343 preview/ratio/resolution/duration 与 stream 字段经 alias 保留；3383@202 已完成时 `completed=true, accepted=false`，保留公开结构；3384@307 pending 时反向标记，无确认 job/URL 时仍为 null；3385@264 完成状态和 URL 缺一不可；3386@34 proposal 提示涵盖 vision/比例/字幕等协议字段；3387@74 多套 alias 同时存在时精确取主值；3388@51 非对象、缺 prompt 等返回约定 400 及消息；3389@99 选已有 proposal 的开始时间、时长和比例；3390@130 明确确认 alias 的优先级及非对象错误；3391@152 精确比较 proposal 与 fallback 对应的确认提示。
- `quick_oauth/integration_tests.rs`：3392@150 自动 loopback 先 302、后 200，取得合成 bearer；3393@99 手工粘贴授权及 refresh 的 token/邮箱/轮换值符合本地 peer；3394@215 WebSocket 缓冲/流保留文字、17 tokens/cache read 4，并走会话删除。
- `quick_oauth/tests.rs`：3395@123 商业 region 正反例和 Debug 遮盖；3396@18 eventstream 往返保留 delta，坏 CRC 为 `quick_oauth_eventstream_crc_mismatch`；3397@49 outbound `rawInputEvent` 载荷解码为 `session_create`/`s1`；3398@60 turn 保留 model/prompt/thinking，识别工具及 persona override。
- `qwen/official_api.rs`：3399@131 从 adapter/基址识别现有官方接入，退役 DashScope 不被识别；3400@117 接受两个 Coding Plan profile，拒 legacy profile 并检查对应基址。
- `qwen/web_reverse/tests.rs`：3401@138 无空行分隔 `data:` 仍累积正确文本和 stop；3402@128 普通 message JSON 得到文本；3403@117 EOF 冲刷末帧得到 `巴黎`/stop；3404@153 空成功 → `qwen_web_empty_response`；3405@192 auth 错误归无效会话、provider 正确；3406@163 HTML challenge 分类；3407@177 200 JSON 的兼容 challenge 标志也被正确分类；3408@74 文本工具 bridge 注入后 pack 保留指令、开启 function calling 与预期版本；3409@58 多轮 system/user/assistant 文本均在折叠结果；3410@104 answer frame 出 `"content":"hello"`；3411@93 thinking frame 不出正文；3412@203 流包含正文与 `[DONE]`。
- `qwen/web_reverse/usage_arithmetic_contract.rs`：3413@34 未溢出时精确求和；3414@75 分项溢出不覆盖上游总量 17；3415@60 无总量时溢出饱和 `u64::MAX`；3416@49 已报告总量优先，部分字段/缺 usage 按约定保留。
- `qwen/workspace_response_tests.rs`：3417@77 函数工具与 legacy 兼容形态保留 `lookup`、参数与工具停因；3418@62 length/filter 停因及空串正文保留；3419@18 畸形/未完成 choice → `invalid_qwen_workspace_response`、不可重试且无私有消息；3420@103 不能无声丢弃坏工具；3421@10 正文取 chat choices 而非 Responses extension，缓存用量准确；3422@117 可选 usage 缺失保持无、合法保留 total/cache、非法失败。

### #3423–3459 Registry、请求 profile、sources

- `registry/official_profile_tests.rs`：3423@4 Google 旧官方 alias 收敛新 profile；3424@32 Qwen Web/WebUI/replay alias 收敛 `qwen_web_chat`；3425@199 指定十条重构专线在默认编译启用；3426@193 NVIDIA、Grok 同样启用；3427@52 preset alias 映射到正统 Qwen profile；3428@72 根据 Google 官方基址区分 AI Studio 和 Vertex 系列；3429@94 profile/adapter 到 line feature 的代表性映射精确。
- `registry/tests.rs`：3430@277 特殊 provider 保留 Udio Music、Canvas Images 等原生 family；3431@4 显式 `groq` hint 优先于通用 OpenAI URL；3432@171 强 Codex 基址覆盖旧宽泛 OpenAI hint；3433@36 退役 DashScope 不冒充官方 Qwen，其他 Qwen 专线保留；3434@199 Accio 的 hint/phoenix URL 可推断；3435@130 ChatGPT 官方 API、Codex backend 分开；3436@101 ChatGPT Web reverse 的 hint/基址识别；3437@72 Gemini Web 的 hint/基址识别；3438@228 NVIDIA hint/基址识别；3439@16 Azure、Perplexity 由基址推断；3440@294 LumaLabs selector 覆盖图/音频/视频；3441@324 Producer 覆盖图/音乐/视频；3442@256 通用 OpenAI 与 search selector 可匹配各自子 family；3443@317 Suno 三类原生媒体；3444@310 Udio 三类原生媒体。
- `request_profile.rs`：3445@43 Auto 使用模型或部署 hint 推断客户端 profile；显式/反例分别核对，不要求所有模型走 Claude。
- `response_sources_stream_tests.rs`：3446@34 Chat→Responses 完成时 source 列表只投一次，unknown usage 不造；3447@291 finish 帧仍消费最后正文、usage-only 尾部保留 3 和来源；3448@259 正文冻结后再来 content/tool delta 报错，不输出坏内容及成功末帧；3449@128 Responses→Chat 非法扩展报错、无 `[DONE]`、无 finish reason；3450@107 正向非法扩展报错、无 completed/incomplete；3451@185 已知 usage 仍按原 drain 语义验证，唯一 terminal 保留 sources 和 total 3；3452@241 原生 Responses 原字节透传；3453@151 terminal 前重复/非法位置列表失败、无成功末帧；3454@73 反向只在一条 stop 帧附 sources，正文原样、无 usage；3455@213 `usage:null` 与真实 object 分别保留语义，不凭空加 sources。
- `response_sources_tests.rs`：3456@97 显式空列表被省略，合法投影保留、未知字段不投影；3457@64 两类 JSON unpack 都拒绝非法/过量来源；3458@26 正文和来源原样、model=`unknown`，不造 usage/tools；3459@43 旧 canonical 序列化不变，空 wire sources 不增加字段。

### #3460–3526 Responses

以下路径相对 `src/protocol/responses/`。

- `input_call_ids.rs`：3460@182 干净请求逐值不变；3461@263 碰撞/歧义 alias 不造配对；3462@240 本地 ID 不冲突，不能盗用 output item ID 造远端引用，非法图/引用拒绝；3463@229 从权威 output 恢复缺 call ID，不改 output；3464@196 远端历史保留原 call ID，移除旧键；独立请求重建配对并保留图。
- `input_ids.rs`：3465@36 replay 只移除外部 message ID，正文及其余条目不改。
- `terminal.rs`：3466@422 streaming observer 对 delta、冲突、坏帧/终止与完整 value 的约束一致；3467@470 一组 nested JSON 正负例在两个 observer 上同判。
- `tests/accumulate_tests.rs`：3468@30 incomplete 保留 `partial`、停因和用量；3469@4 已有正文后显式失败仍报 `responses_stream_upstream_error`、不泄露详情；3470@58 SSE item 复原 `call_1`/参数与工具停因；3471@119 恰字节上限接受正文；3472@153 超上限为 `responses_stream_too_large`。
- `tests/normalize_response_tests.rs`：3473@227 success 输出 completed/function_call；3474@69 success 的 ID/对象/状态/正文及 usage/cache 结构；3475@58 保留 `previous_response_id`；3476@35 messages 数为三、角色顺序正确；3477@52 缺 input 只验失败；3478@193 接受顶层 function tool、保留 `weather` 与 schema；3479@159 function/output 归一化为 assistant/tool，保留 call ID 与 required；3480@4 字符串变单条 User，保留模型与 Responses endpoint；3481@21 instructions 转前置 System，后接 User；3482@120 Agnes alias 还原两组计数，缺项/缺用量不造总数；3483@248 平铺工具项保留 `call_1`；3484@267 嵌套工具项保留名称/参数；3485@88 正文及实测 usage 9/6/15、cache read 3。
- `tests/pack_tests.rs`：3486@265 无 type raw part 包成 `input_text`；3487@137 JSON tool result 转普通 output 字符串；3488@98 文本 tool result 同样为字符串；3489@217 空 assistant 占位不输出，只剩真实 function item；3490@46 保留 input 数组、移除 `max_output_tokens`；3491@176 assistant 历史使用 `output_text`；3492@4 无 system 提供精确默认 instructions；3493@306 Anthropic any → required；3494@348 OpenAI 指名工具 → Responses function 对象。
- `tests/terminal_error_tests.rs`：3495@82 精确结构化分类保留 health 类，但不修改 retry/fallback，不注入 retry-after；3496@211 分片失败前 partial 可见，随后一次错误、无私有值或成功末帧，源停止；3497@46 Debug/Gateway/protocol 的错误文本固定有界、不泄私有源链；3498@180 未知/冲突的代码不能改变 health 类，已知限流对照能准确分类。
- `tests/to_openai_chat_tests.rs`：3499@302 合法 `Hi` 先出，末帧超限只报一次且无 stop；3500@234 已完成 Responses 上的 XML 工具文本在已启用桥接条件下形成工具帧/参数/工具停因；3501@4 失败前 partial 保留、只报一次、不泄密或发 stop/DONE；3502@34 incomplete → length、usage 5、末尾 DONE 且非 stop；3503@66 text delta、stop 和 usage 7；3504@151 原生工具 ID、参数及工具停因转到 Chat。
- `tests/to_responses_order_tests.rs`：3505@69 EOF 发布未命名工具 `tool_3`，按顺序输出 arguments/item done，既有身份不变；3506@19 延迟 announce 的 added 索引 `[1,2,0]`，close `[0,1,2]`，参数碎片及事件顺序正确。
- `tests/to_responses_tests.rs`：3507@122 已有文本，后帧超限不能发 completed；3508@281 Anthropic-like stream 输出 completed，内容/item ID/status 与用量正确；3509@206 原生 error 原字节透传；3510@180 `[DONE]` 后同块 trailing 内容不透出且不合成 completed；3511@145 原生正常流原字节透传；3512@4 Chat 文本流从 created 到 completed，正文/用量保留；3513@59 工具 arguments delta/done 及 completed 中工具结构保留；3514@232 等真工具名再发 added，保留 `fc_call_1` 和 `weather`。
- `to_openai_chat_error_tests.rs`：3515@10 正好限额原生 Chat 原字节且正常 EOF；3516@26 超限是 typed protocol error、只 poll 一次并 drop；3517@51 已产 partial 后保留 typed `BrokenPipe`，核 poll/drop 与取消。
- `to_responses_error_tests.rs`：3518@128 CPA 已完成但待传输 EOF 时仍可取消且 drop 一次；3519@11 CPA 完成后排空 EOF 复用连接，不重复 completed；3520@147 原生完成后的 transport `tail reset` 不吞；3521@115 pending 取消一次 poll/drop；3522@31 恰好限额且跨块输入仍输出原字节；3523@50 超限 typed protocol 错、停止 poll 及 drop；3524@78 partial 后保留 typed `body reset`，不补 completed。
- `to_responses/perplexity/tests.rs`：3525@39 只有 snapshot 的 EOF/DONE 都失败，已读 snapshot 不变且无 completed；3526@48 snapshot 乱序或标准内容后插入均失败且无完成。

### #3527–3635 SAP AI Core

以下路径相对 `src/protocol/sap_aicore/`。再以下用 `L/` 表示 `responses_lifecycle/`，`P/` 表示 `responses_lifecycle/store/dispatch/tests/public/`，`W/` 表示 `wire_tests/`。

- `auth.rs`：3527@208 256 活跃 token slot 满时保正在用的 slot 与已有 key，新增报 `sap_aicore_auth_capacity` 且不重试。`fixture.rs`：3528@101 仅允许合成身份和精确的 fixture origins，换 origin 或凭据形态拒。`image_input.rs`：3529@169 encoded 字节预算与标准 base64 正反例；3530@155 多个 Responses image part 共用总预算，耗尽后拒绝。
- `L/store/authorization/tests.rs`：3531@12（helper @16–139）本地授权不会追加扣费、跨账号/路由替换失败，OAuth/推理均零发。
- `P/account_limit.rs`：3532@5 精确账户并发上限 1，首请求占 permit，等待完成后第二个可获。`P/admission.rs`：3533@154 未发送但退款写失败暴露本地 recovery ID、非 retry、零 wire，保留证明；3534@64 continuation 受 circuit 限制，但 cleanup 仍可用；3535@107 模型拒绝 429、保留公共限速 bucket 语义、零 wire；3536@22 32 槽耗尽等 tracker 拒绝分支 503/准确 code、无扣/发送、create audit 结束。
- `P/circuit.rs`：3537@23 half-open 单 trial，其余报 circuit open，成功释放；3538@86 本地 settlement failure 报 `sap_aicore_response_settlement_pending`，不误记远端健康。
- `P/health.rs`：3539@17 HTTP/坏体错误保持 delivery unknown 与 reserved hold，不泄私有消息；3540@148 健康写失败不改变 completed receipt、余额、审计；3541@86 mutation 失败计一次健康，GET 不清理或重新计作生成；3542@125 上游任务失败才记失败及 200，取消不混入，均只发一次。
- `P/health_boundaries.rs`：3543@86 body deadline 保留已见 200、delivery unknown、neutral，并检查 trial 行为；3544@145 health lock timeout 等待达到下界，receipt/单扣/单发及已知状态保留；3545@34 stale model 在 OAuth/预扣前拒绝。
- `P/inventory.rs`：3546@23 无持久 operator 凭据 401，授权 inventory 分页。`P/ordinary.rs`：3547@5 普通 native Responses 不被 stored handler 接管，store/predecessor/metadata 原样、只发一次。
- `P/recovery.rs`：3548@53 recovery proof 失败不可推断退款资格，扣款保留、零 wire；3549@6 recovery 越过坏行分页，检查 cursor 与余额推进，drain 后停止。
- `P/safety.rs`：3550@131 无 usage 的 settlement recovery 不发 GET/OAuth/再扣，receipt 可完成、usage 仍空；3551@69 缺 ID 先 404 后限速 429、无 wire；已有记录仍受 policy pin，hold 不变；3552@208 projection conflict 409 只暴露本地 ID，不泄载荷，随后 GET 正常；3553@36 scoped key 与并发 cancel 最终只发一次 cancel、只结算一次，DELETE 不重复扣；3554@126 有 usage 的 settlement error 只返回本地 ID，不给 `resp_created`，恢复原记录/用量且不重放（3550/3554 共享 @135–200）。
- `L/store/dispatch/tests/public.rs`：3555@119 断连仍保留 receipt、审计断连标志、单扣/单发；3556@56 create/get/delete 以 `resp_gw_` ID 操作，公开别名、usage 5、隐藏上游 ID。
- `P/streaming.rs`：3557@6 background stream queued 后按 `starting_after` 续上序号、合法续接保留本地 ID/usage 5，仅一次 create；3558@120 live 成功与可恢复错误分别验终止/挂起、receipt 及审计；3559@127 慢订阅/并发 GET 场景流量有界且不因订阅者阻塞结算。两者共用 @138–304。
- `L/store/dispatch/tests.rs`：3560@236（helper @240–356）pending/retrieve/cancel/delete 的状态与实际请求次序，不重放或二次扣；3561@46（@50–229）仅改合法 predecessor，冻结不明确 hold，公开结果不泄漏上游身份、两次 create 区分有无前驱。
- `L/store/recovery/message_tests.rs`：3562@152 无 usage 的 message recovery 经重开与并发 ledger 后保留消息、结算余额、无剩 recoverable。`L/store/recovery/tests.rs`：3563@214 SQLite additive/reopen，独立连接竞争不双结算，末余额 90 且队列清空。`L/store/route_binding.rs`：3564@83 pin 对已绑定身份有效，复制 tag 或替换路由/账户不满足匹配。
- `L/store/tests.rs`：3565@394 **ignored**，先锁定隔离 loopback PG fixture，再核独立连接 CAS；3566@224 SQLite additive reopen/CAS，legacy 缺 pin 不预扣，未知记录可预留且 mutation/ledger 保有唯一胜者。
- `L/tests.rs`：3567@24 正确方法/URL、路径段 admission、resume 的 query 与无 body；3568@131 pending 非终态 usage，错 ID/非法值拒，合法完成保留 usage；3569@72 存储 create POST 只重写已解析前驱，保留其余控制。
- `tests.rs`：3570@37 Azure EU20 service key 绑定精确 origin，不接受 AWS key/坏 endpoint；3571@228 Bedrock pool 模式排他并参与 keep binding，禁止相关覆盖；3572@26 显式 key/空池编译、专用 profile/feature、无默认模型；3573@116 legacy 版本不自动加 stream options，但显式设置保留；3574@186 native Responses 保留 token/reasoning/input/include，换部署拒；3575@167 图像 opt-in 只允许合法部署配置；3576@71 目标、secret、transport 的非法覆盖拒；3577@142 service key 不进入通用 headers/discovery；3578@98 三公开入口落到约定版本/工具的 wire，排除 Codex/Claude 专线。
- `W/auth_tests.rs`：3579@90 token 错误遮盖、不可重试、不缓存、不发推理；3580@4 同 key 并发只拿一次、有 expiry 和替换 secret 的重取路径；3581@50 按部署/资源组隔离，三不同 token slot；3582@128 X.509 绑定合法 key，坏字段拒并复测原 key。
- `W/azure.rs`：3583@5 Azure EU20 JSON/SSE 返回同正文，DONE 只属流，审计 5、绑定身份与 wire。`W/bedrock/media.rs`：3584@37 inline image 成 native bytes、流/非流结算正确；3585@95 未启用或有损媒体 400，无 OAuth/推理/扣费。`W/bedrock.rs`：3586@58 原生 chat wire、单结算，不泄私有模型/metadata；3587@144 晚到 CRC 错误无 DONE/usage、不完成、退款、不重放；3588@116 超出支持范围在 OAuth 前 400。
- `W/bedrock/tools.rs`：3589@349 工具流 EOF 前取消，无 DONE/usage、退款、释放 peer；3590@391 显式 choices 精确映射为 toolConfig；3591@184 歧义历史 400、零 OAuth/推理；3592@241 无效结果 JSON/流错误、无成功终止、退款且不重放；3593@134 两轮工具返回 200，原生参数保真、身份与 5 tokens 审计、余量正确。
- `W/boundaries.rs`：3594@115 通用 connectivity probe 明确 Unsupported，零发；3595@4 SSE 取消保留已见 200、审计 cancelled、usage 未知、退款及释放；3596@75 未实现端点无 OAuth/推理、不完成/不扣；3597@50 未知拒绝不回显 key、不完成、退款、一发。
- `W/discovery/orchestration.rs`：3598@27 缺权 403/零 wire，授权只列绑定运行态 workflow、no-store。`W/discovery.rs`：3599@221 Azure 只返回匹配 origin 的 `azure-local`，核调用序列；3600@329 Bedrock 未授权零发，授权只读且不强制模型 meta；3601@384 分页到界标 `truncated`，错误上游不泄详情；3602@248 权限和输入失败不发，合法只读/no-store/筛选；3603@425 X.509 lookup bearer 成功，不返回 private key、不保存。
- `W/failures.rs`：3604@4 坏 JSON/SSE 不泄 secret 或造终止，审计非完成、退款、一次发。`W/health/admission.rs`：3605@8 OAuth recheck 使用一次 admission，JSON/SSE 成功及 200 审计正确。
- `W/health/fallback.rs`：3606@150 未发 Next 恢复既有三态状态、无 inference attempt、只一 OAuth、额度不变；3607@140 JSON fallback 只有普通 inference 一发、精确选中账户/模型/usage，并保留 SAP 零发拒绝事实；3608@145 SSE 同账本合同，另核公开模型与唯一 DONE（共享 @62–132）。
- `W/health.rs`：3609@35 HTTP 错保留状态及健康归因、一次发送、不泄密；3610@118 OAuth/planner 失败无推理 provider/status/attempt。`W/health/stream.rs`：3611@84 OAuth 后连接失落是单个 neutral attempt，502、无 upstream HTTP status；3612@5 POST 有 200 的流各结一次终态，失败 transport 不错误惩罚健康。
- `W/management.rs`：3613@99（helper @102–133）keep 不可改资源组/部署/产品，draft 不变；3614@138（@141–167）service key 创建后落正确 ID，不回显；3615@38（@41–96）grant/replace/keep/CAS，保留稳定账户和新 key、不回显/无 refresh；3616@171（@174–197）既存账户 discovery 在 secret 使用前返回 400、结果无 secret。
- `W/media.rs`：3617@185 chat override 与各非法入口媒体均过统一拒绝 helper，OAuth/发送前挡住并退款；3618@262 配置需稳定版本和部署级 scope，credential override 组合分别校验；3619@32 inline image 用 chat wire，三入口 JSON/SSE 保留正文/终止与正确结算；3620@79 native Responses inline image wire 保真、公开模型与 usage、每轮发送计数正确；3621@128 拒不支持原生图像时无 OAuth/推理且不扣。
- `W/mtls_tests.rs`：3622@183 无效 TLS/重定向返回指定错误、不传 Location/private key、不生成或扣费；3623@133 X.509 两推理复用 token，JSON/SSE 正常、审计准确及遮盖；3624@240 证书变更后不借旧 token，核 OAuth 命中变化。
- `W/orchestration.rs`：3625@23 只投最终结果、保留固定公开模型、不泄模块/上游名；3626@290 没有正确图像配置 400/零发，启用后公共 JSON/SSE 保留公开结果；3627@117 缺最终结果 → 502，不用 intermediate，退款、单发；3628@64 未支持控制 400 `invalid_sap_aicore`、不 OAuth/推理；3629@350 signed reasoning 的坏输入在 OAuth 前拒绝，有效 JSON/SSE 往返；3630@162 文字分片保留，只采用权威最终 usage，不泄私有阶段/模型；3631@255 取消后释放并退款、审计 cancelled、只发一次；3632@208 坏尾可保留已出增量但不造终止，退款且不重放。
- `W/orchestration_tools.rs`：3633@89 JSON/SSE 两轮工具运行，公开模型不变、模块细节不露、正确终止；3634@201 缺 stream 工具身份不造 DONE/usage/tool_calls 停因，退款不重放；3635@166 坏工具请求 400 `invalid_sap_aicore`、零 OAuth/推理、余额不扣。

### 可采取的改进

- **锁定错误而不是泛失败**：#3420、#3457、#3461、#3477、#3576 当前主要以 `is_err()` 判通过。可对公共错误已稳定的分支补 code/status；对于内部拒绝，保留相邻合法正例，避免无关 parse 错误掩盖回归。#3596/#3621 已有零发送与不扣费证据，重点是补公共拒绝分类，不需要重复搭端到端夹具。
- **结构化验证 SSE 终态**：#3412、#3500、#3503、#3504 等主要依赖聚合字符串存在性。建议复用结构化帧解析器，精确比较顺序、终止唯一性及 tool ID/参数；保留 #3505–3506 的独立事件顺序合同。
- **不要误合并不同信任边界**：#3366–3368 表面同为 400/code，但入口不同；适合共享断言，不宜删分支。#3607–3608 共用账本 helper，但 SSE 的唯一终态是独有证据。
- **重型和可观察性**：#3565 继续单列，仅隔离 PG 卡可执行；不计常规覆盖。#3544 的 `elapsed >= 5s` 只证明等待达到下界，若要提速，应先有可注入超时或确定性锁同步证明等价，不能直接删等待。

## 记录 85

按基线 `Object.keys` 的 1-based 原始顺序核对了 #3636–3915，共 280 个源码入口；同步包装用例追到异步断言。以下是静态证据，不代表用例已执行，也不代表 Hosted 夹具连过真实供应商。未改文件、未构建、未运行测试。

### 可行动发现

- **#3651、#3695：精确拒绝合同没被锁住。** `sap_aicore/wire_tests/responses.rs:112–128` 和 `sensenova/wire_tests/boundaries.rs:94–97` 检查非 2xx，并有零发送、余额不变、未完成审计等有效哨兵；但未区分预期拒绝和同样发生在发送前的无关 5xx。可按场景断机器错误码和预期 HTTP 状态，保留现有副作用哨兵。
- **#3762：终止回调只断参数，没断实际被调用。** `stream_transport_tests.rs:15` 为 `TrackedStream` 传入 `|_, success| assert!(!success)`；后续断传输错误、终止、源 poll/drop，但若回调未执行，此断言不会生效。另有两条 Kiro 路径受 `line-kiro-official-vendor-api` 编译特性控制。可加恰一次回调的计数，并把特性覆盖和用例通过分开记账。
- **#3863：图片内容完整性没被验证。** `udio/tests/outputs.rs:95` 检查 `image/png` 和 `b64_json` 是字符串；未验证字符串可解码及字节与夹具相等。
- **执行边界：** 例如 #3665 的 `sap_aicore/wire_tests/server_hosted.rs:18` 明写 `#[ignore = "Requires isolated Hosted PostgreSQL schema and Redis; retains scoped fixture data"]`。基线收录和默认运行不是一回事。

### 编号映射

所有路径以 `src/protocol/` 为根；同组路径仅写一次。行号指测试入口，包装用例另给主要助手断言位置。

**SAP AI Core**（本组再加 `sap_aicore/`）

- `wire_tests/probe/health.rs`：3636:116 坏 JSON 失败仍保留已收 HTTP 200、路由尝试与发送各 1；3637:5 按 OAuth/推理阶段核尝试、HTTP 状态、120000 ms、脱敏及精确凭据健康；3638:81 观察 OAuth 已启动后取消，无推理、上游状态或凭据归属。
- `wire_tests/probe.rs`：3639:131 取消关闭对端 body，审计取消、不记健康失败、不扣余额；3640:114 上游错误报告失败且不含私有错误；3641:25 成功、答案脱敏、5 token、精确凭据、投递内容和预算正确且不扣余额；3642:70 失败无答案、无用量且余额不变；3643:98 缺用量仍成功且不捏造 token。
- `wire_tests/probe_management.rs`：3644:110（136–144）禁用或错模型标 `unsupported`，OAuth 和推理均零发送；3645:25（55–104）授权拒绝不发送、各计划来源成功、账号策略、四条精确凭据审计和脱敏。
- `wire_tests/reasoning.rs`：3646:117 Chat 响应族、旧 cap 转成 `max_completion_tokens=32`、未授权 effort 不透传；3647:92 编译按配置有效性接受/拒绝；3648:50 禁用或非法 effort 不成功，OAuth/推理零发送且不扣费；3649:5 JSON/SSE 答案和终止、一次 OAuth 换两次推理，精确路径/资源组/鉴权及 effort/cap、5 token 和扣费。
- `wire_tests/responses.rs`：3650:200 已打开 SSE 后取消，发送一次、余额不变、取消审计；3651:82 远端状态/不支持输入拒绝且 OAuth/推理均不发、余额不变、无 completed 审计；3652:138 失败流不产完成事件、不泄漏私有错误、余额不变且不重发；3653:16 原生工具及结果续接、`store=false`、保输入/tools/choice/reasoning、模型重写、2/3/5 token 和扣费。
- `wire_tests.rs`：3654:111 多端点 JSON/SSE 的公共模型、答案、各族终止和 2/3/5 token；3655:170 两独立工具 ID、精确参数及第二轮成功、完成审计和余额。
- `wire_tests/server_hosted/bedrock_images.rs`：3656:7（33–73）未授权 inline image 不发，启用后精确 Bedrock body、脱敏、两次推理及审计。
- `wire_tests/server_hosted/orchestration.rs`：3657:7（34–139）401/400 且零发送；v2 工具往返、参数/模板/流字段、公共别名、单终止帧、四次发送和审计。
- `wire_tests/server_hosted/pinned_route.rs`：3658:10（114–233）绑定会话、聚合来源、别名/凭据、跨实例撤销后 404、公共 receipt ID 不等于上游 ID、一次结算和正确归属。
- `wire_tests/server_hosted/probe.rs`：3659:95（123–174）跨实例读探针阶段、发送数、用量、退避、健康与脱敏；3660:181（201–214）创建屏障前后分别是 running 未知证据和 cancelled 零尝试，外部无发送。
- `wire_tests/server_hosted/probe/storage.rs`：3661:92（112–130）终结写失败不宣称成功、不重放、保留原 running 行和一次实际发送；3662:6（49–85）缺扩展拒绝且零发送、旧数据不补造尝试数、迁移后成功并带一次尝试。
- `wire_tests/server_hosted/reasoning.rs`：3663:9（45–103）凭据 overlay 不启用能力；启用后 JSON/SSE、精确上游 effort/cap、两发送无重试及两审计。
- `wire_tests/server_hosted/responses.rs`：3664:6（37–64）原生 JSON/SSE、拒绝路径零发送、两发送匹配 endpoint/鉴权/资源组、`store=false`。
- `wire_tests/server_hosted.rs`：3665:19（69–122、294–327）x509 鉴权负向分支与公共 JSON/SSE 正向分支，精确 OAuth、推理和跨实例审计。
- `wire_tests/server_hosted/stored_health.rs`：3666:7（49–163）503 后输出 delivery unknown，receipt/hold 留存、不宣称未发，精确凭据健康及失败审计。
- `wire_tests/server_hosted/stored_stream.rs`：3667:8（64–156）SSE 公共 ID、pending receipt、成功终结及中断后由另实例取回并单次结算，核 create/retrieve 审计与上游调用。

**Search API**（`search_api.rs`）

- 3668:438 四种虚拟路由及共享旧别名映射；3669:347 不支持端点错误码；3670:289 Fetch 多 URL 连接文本；3671:281 Fetch 单 URL、类型和默认模型；3672:362 缺查询的 400；3673:314 ResearchCreate 查询文字；3674:340 ResearchGet 路由及 ID；3675:327 ResearchList 类型、模型、空消息和两查询参数；3676:302 ResearchCreate 类型、模型和内容；3677:273 Search 默认模型和文字；3678:356 Search/Fetch 模型不能互用；3679:261 Search 类型、协议族、模型、文字。
- 3680:399 Fetch 转 `urls`、保 `text`、不带 `url`；3681:372 剥离 `model`、保 `q`/`depth`；3682:386 Exa 发送 `query`/`num_results`、不带 `q`；3683:412 旧 `linkup` 反序列化为 `SearchApi`；3684:430 四个公开模型字符串。

**SenseNova**（本组再加 `sensenova/`）

- `chat_images/tests.rs`：3685:80 规划和终检都拒绝不支持内容，错误码一致；3686:54 保留原始 `cache_control`、推理历史、工具 ID、effort；3687:26 不支持角色内容得到精确错误且消息不泄漏夹具内容。
- `tests.rs`：3688:194 策略替换保历史推理，篡改历史 400；3689:25 规范 profile/feature、无默认模型且配置编译成功；3690:100 原生 Messages 保字段、剥调试字段、图像模型拒绝码；3691:128 Responses 模型能力与 `reasoning.effort`、不可支持字段/模型/流组合拒绝；3692:67 原生路由规避通用 Codex/Claude 分支，精确 URL/响应类型/鉴权，并拒绝被更改计划；3693:36 拒绝非法账户和凭据配置字段。
- `wire_tests/boundaries.rs`：3694:4 SSE 取消审计无用量、不扣余额、不记健康失败；3695:74 不支持端点/持久化操作拒绝，零发送且不计费；3696:49 失败不泄漏 KEY、无完成审计且余额不变。
- `wire_tests/chat_images.rs`：3697:17 图片 URL 与有效模型真实走合成 peer，答案/SSE 终止、两调用、5 token 及扣费；3698:62 拒绝 400+码，路由尝试零、无凭据、余额不变。
- `wire_tests/chat_media_admission.rs`：3699:5 按角色/流拒绝不支持内容，精确拒绝候选、无健康状态、零发送；同夹具合法请求成功并扣费。
- `wire_tests/chat_reasoning.rs`：3700:104 非法历史 400+码、零尝试/发送/扣费，合法对照成功；3701:36 流/非流保推理和工具关联、两发送无重放、精确审计和 2/3/5 token。
- `wire_tests/local_restart.rs`：3702:11（51–137）发现不改版本不生成，保存后重启保版本/凭据/目录，内部 probe 不扣余额，三公开路由成功并逐次记账。
- `wire_tests/management.rs`：3703:47（75–128）目录响应 no-store/不泄密/不写草稿，CAS 保存保 stable ID/原 key/目录、旧版本拒绝；3704:193（227–248）无权限 403，创建/替换保持身份和其他凭据，响应不泄密；3705:170（182–189）跨产品 keep 拒绝且草稿不动；3706:132（147–166）管理授权 403、账户不匹配 400、草稿原样。
- `wire_tests/native_messages.rs`：3707:5 原生路径、鉴权、thinking/effort/image 一次发送，公共模型及 5 token；3708:92 无效 token plan 400+码、零发送、不扣费；3709:52 SSE 保 unsigned reasoning、答案、终止和公共模型，精确用量。
- `wire_tests/native_responses.rs`：3710:5 保原生 reason/image/output/usage、公有模型重写和一次发送；3711:50 `response.incomplete` 和 `max_output_tokens` 原样，非 `[DONE]`、无内部模型、审计 2/3/5。
- `wire_tests/probe.rs`：3712:120 取消确实关 body、审计取消、不记健康失败且不扣费；3713:103 错误报告脱敏且 failed；3714:24 答案脱敏，精确凭据/请求体、5 token、不扣余额；3715:59 失败无答案/用量、不扣费；3716:87 成功但缺用量不捏造。
- `wire_tests/probe_management.rs`：3717:115（133–154）禁用或错模型 `unsupported`，零发送；3718:25（55–109）管理授权、各计划源、账号策略及四个精确上游请求和审计。
- `wire_tests/response_contract.rs`：3719:4 502、`sensenova_response_failed`、无泄密、无完成审计、不扣费。
- `wire_tests.rs`：3720:100 多端点答案/公共模型/各自流终止、2/3/5 token；3721:155 两不同工具 ID 与精确参数，续接答案及扣费。
- `wire_tests/server_audit.rs`：3722:270（278–319）失败/取消各一条终态，取消沿用原审计 ID 且对端关闭、无用量；3723:210（219–224、324–328）审计开不了则零发送，返回存储失败；3724:124（133–198）真实调度两 tick、间距与无重复、两内部审计、重建后结果和 Redis slot 保留；3725:231（245–262）终结持久化失败，不重放且留 running 行。
- `wire_tests/server_hosted.rs`：3726:9（46–86、132–164）Hosted 账户入口跨族 JSON/SSE、正确终止/请求、准确审计，无内部探针标签。
- `wire_tests/stream_failures.rs`：3727:66 502 和精确错误码、不完成不扣；3728:4 各流失败不泄漏、不产成功终止、不完成不扣。

**SSE、流与传输**

- `sse_parse.rs`：3729:202 评论旁数据保留；3730:216 数据字段分隔空白后的 `hello`；3731:209 `[DONE]` 原样；3732:195 两帧；3733:254 event 不跨帧黏滞；3734:234 JSON SSE 格式；3735:240 输出 event 和 data；3736:246 无 event 时仅 data；3737:164 CRLF JSON 一帧；3738:172 event 和 data；3739:180 多行拼成 `\n`；3740:187 两帧内容和次序；3741:156 单帧 JSON 无 event；3742:225 跳过非数据行。
- `stream_decode.rs`：3743:417 需更多输入→帧→继续等；3744:535 边界预算成功、少一档报错；3745:516 容量增长 1024→2048→4096 且封顶；3746:448 15 字节上限报错；3747:478 分块缓冲后保 event/data；3748:470 多行数据 `a\nb`；3749:545 仅丢流头 BOM、保数据内 BOM；3750:428 `a`、`b` 顺序及再等输入；3751:458 event 加多行数据；3752:438 8 字节上限；3753:524 正好等于预算通过，小预算报错；3754:491 strict 拒绝半帧及无效 UTF-8、legacy 保可解析数据；3755:507 同 chunk 先出完整帧、再报后段溢出。
- `stream_error_tests.rs`：3756:45 协议变体保文本不冒充 transport；3757:27 精确显示和 serde InvalidData source；3758:56 序列化错误源链保留；3759:4 provider 文本不推断 typed 分类，显式 RateLimit/`safe_code` 保留且显示不变；3760:68 TimedOut transport 原始 source 指针及显示。
- `stream_transport_tests.rs`：3761:71 Bedrock 本地状态错误为 Protocol，立即 drop、只 poll 一次且终止；3762:15 编码器到 tracking 保 BrokenPipe，终止并仅一次 poll/drop（Kiro 有 feature 条件）；3763:92 原始 HTTP 错误 source 身份与 timeout/connect/decode 标志保留；3764:127 类型化协议边界保 decode 文本及 Protocol 变体。

**Suno**（本组再加 `suno/tests/`）

- `outputs.rs`：3765:4 clip 图片 URL 与 `image/webp`；3766:58 `video.generation`/video/MP4 URL；3767:117 空集、缺目标资产、未完成均不 ready，有对应资产和 complete 才 ready；3768:94 feed 提取音频 URL 和 tags。
- `requests.rs`：3769:92 browser token 固定时间戳序列化；3770:81 feed v3 presence/clipIds/limit；3771:29 歌词使用 custom、描述空、保 tags/tier；3772:14 默认 simple、空歌词 prompt、默认 mv、空 override、存在 transaction UUID；3773:4 `MusicGenerations`/默认模型；3774:65 默认、旧公开及上游模型映射；3775:45 图片默认 URL。
- `worker_contracts.rs`：3776:135 输入序列化；3777:63 输出解析；3778:117 spawn 错误隐藏脚本路径；3779:102 stdin；3780:90 超时；3781:78 wait；3782:39 空输出区分 stderr 与 `<empty>`；3783:27 无 clips；3784:12 成功却无 result；3785:150 remote 解析。上述分别断 HTTP 500、`suno_compatible`、专用码和精确消息。3786:4 不支持端点为 400、供应商及 `unsupported_suno_endpoint`。

**工具选择和注入**

- `tool_choice.rs`：3787:145 规范化 required；3788:170 Bedrock 指定工具形状；3789:162 解析指定 weather；3790:154 required enum；3791:179 `prompt_only` 标签。
- `tool_inject/streaming_error_tests.rs`：3792:103 pending 后取消使源 drop 一次；3793:11 透传字节块相等；3794:40 overflow 为 Protocol、精确码、不重放、一次 poll/drop；3795:74 `body deadline` 仍为 Transport，终止、两 poll、一次 drop。
- `tool_inject/tests/history.rs`：3796:201 XML 工具调用标签；3797:93 原生 assistant/tool 历史转换为 assistant XML 和 user result，校正 ID 与清除原字段；3798:44 插入 system 工具描述且保 user；3799:6 清 tools/choice、保原系统提示且注入格式；3800:85 无需注入时消息数不变；3801:149 assistant/user 转换保序列化结果；3802:220 `xml_escape` 转义。
- `tool_inject/tests/parser.rs`：3803:425 结构化复杂 JSON 参数类型和值；3804:214 weather 单调用空对象；3805:327 指定 weather 参数原文；3806:299 单 weather 空参数；3807:365 `search_web` 及两个参数；3808:396 两独立 `read_file` 调用及参数次序；3809:385 非调用文本原样；3810:6 单 `read_file`、精确参数和空余文本；3811:26 weather 和原 JSON 空白；3812:176 weather 和紧凑 JSON；3813:255 weather 城市参数；3814:255 下述更正；3815:115 单 weather；3816:89 单 weather；3817:45 单 weather；3818:195 weather 精确参数及空余文本；3819:346 参数原文；3820:159 工具之外的前缀文本保留；3821:528 `call_type=function`；3822:503 两 ID 不同且 `call_` 前缀；3823:454 去思考保 `Done.`；3824:461 无思考文本不变；3825:475 Unicode 答案保留；3826:468 不应删除的文本原样；3827:447 剥思考后答案；3828:482 移除思考但保留并解析一条工具调用。**3813 的入口为 :176 后的另一测试并非这里列的 :255；以同轮扫描原始输出为准：3813:176 所断为 Hangzhou，3814:255 所断为 San Francisco。3812:26 所断是带空格的 Hangzhou；3811:6 所断是 `read_file`。** 更正后的对应为 **3810:273、3811:6、3812:26、3813:176、3814:255**。
- `tool_inject/tests/policy.rs`：3829:34 Anthropic compatible 不注入；3830:72 DeepSeek/OpenAI compatible 注入；3831:43 Gemini/AI Studio/Cohere/Bedrock 等原生族不注入；3832:22 Claude 不注入；3833:6 GPT 不注入且大小写兼容；3834:13 o 系列不注入；3835:79 自定义/Llama/Qwen 注入。
- `tool_inject/tests/prompt.rs`：3836:6 工具定义、说明、必选/可选类型和调用格式；3837:41 无 schema 参数时不输出参数节；3838:58 required 提示至少一项；3839:77 specific 提示仅指定工具。
- `tool_inject/tests/streaming.rs`：3840:63 chunk 框架、id/model、finish、tool id/name/args；3841:40 提取 `hello`；3842:46 `[DONE]` 无正文；3843:51 无 content 则 None；3844:57 注释及空行 None；3845:31 三类 opening 与普通/空文本例；3846:247 原始块完全透传；3847:347 空流零 chunk；3848:326 上游错误保持 Transport 源文、缓存不重放；3849:158 工具后发精确 `[DONE]` 并终止；3850:307 1-chunk 检测限；3851:285 4-byte 检测限；3852:261 4-byte replay 限，三条均不重放；3853:89 两块（工具与 `[DONE]`）、正确 finish/name；3854:208 原始块完全透传。

**Udio**（本组再加 `udio/tests/`）

- `model_binding.rs`：3855:24 显式模型进入 `gen_params.model_type`；3856:14 默认型；3857:37 冲突的四类错误属性、Abort 和脱敏；3858:81 非法模型拒绝及精确码；3859:5 可信模型绑定准确写出。
- `outputs.rs`：3860:114 平台视频对象、供应商、kind/URL；3861:70 一首歌、ID、音频 URL 和 ready；3862:52 两种返回形状提取 ID；3863:95 图片 base64 模式、MIME 与字段存在；3864:22 图片/视频有目标资产才 ready；3865:4 可流式、有估算时长但仍未完成。
- `requests.rs`：3866:48 多首请求写 `num_songs=2`；3867:4 prompt/seed/lyrics 类型保留，不发送公开 model；3868:59 默认和显式一首都省略 `num_songs`；3869:77 captcha 字段别名统一映射；3870:20 延续请求的音频路径/曲目/类型/裁剪/config。
- `worker_contracts.rs`：3871:159 输入序列化；3872:87 输出解析；3873:141 spawn；3874:126 stdin；3875:114 超时；3876:102 wait；3877:63 空输出和 stderr fallback；3878:28 runtime 缺失；3879:36 result 缺失；3880:51 track ID 缺失；3881:12 Chat 端点拒绝；3882:174 remote 结果解析；3883:4 不支持端点。各自断专用码/HTTP 状态；多数还断 `udio_compatible` 与精确消息，#3881 只断 400 和码。

**上游 Body、Vercel Free、Vertex**

- `upstream_body_charset_tests.rs`：3884:148 body reset 按原网络错误分类、不冒充 Timeout，code/provider/status/retryable 一致；3885:190 socket 真实收请求后按 timeout 处理、保 provider；3886:22 原始与有界 charset decoder 多输入等值；3887:172 pending future drop 释放 body；3888:76 BOM/字符集对照 `"A"`；3889:102 未知长度流限制、精确读取上限、源 drop。
- `upstream_body.rs`：3890:235 恰好预算成功 `abcdefgh`；3891:250 chunked 溢出精确码和 8-byte 提示；3892:228 已知长度过阈值、等阈值、未知三分支；3893:285 UTF-8 与坏字节 replacement；3894:266 实际超限归属上游供应商；3895:294 声明超限在分配前拒绝、精确码/供应商/64 MiB 提示。
- `vercel_free.rs`：3896:224 正常文档通过，坏 host/model 拒绝；3897:204 请求 body 表驱动按 allowed 判定。
- `vertex_express/keep_tests.rs`：3898:76 替换与清除凭据；3899:13 元数据更改可 keep、目的地变更拒绝；3900:58 跨绑定 keep 拒绝。
- `vertex_express/tests.rs`：3901:55 空凭据池可编译，profile/family/implementation line 正确且不设 refresh；3902:205 精确 `x-goog-api-key` 和头数，空 key 计划拒绝；3903:19 凭据/模型格式和长度边界；3904:79 提供者与凭据 override 被拒、不可擦除绑定，保规范鉴权头；3905:44 正确归属 Vertex host/path；3906:138 拒绝原始覆写和更改计划，精确生成/流 endpoint。
- `vertex_oauth/authorization_tests.rs`：3907:43 OAuth URL、loopback、scope、PKCE S256、verifier 强度/字符和 state 独立，不泄露敏感值；3908:83 synthetic grant code/client/TTL 和 Debug 脱敏；3909:153 同授权回调不可重复接受、独立 attempt 可成功；3910:101 坏回调、AccessDenied 和 StateMismatch；3911:26 客户端输入格式/长度及 Debug 脱敏；3912:140 授权与 refresh 过期以及空 refresh 拒绝。
- `vertex_oauth/business_tests.rs`：3913:102 非自有 payload 不误认、仍保兼容校验；3914:74 quota header、序列化不含私有值、修改后反序列化拒绝及缓存保 auth mode/header；3915:30 合法声明编译通过，错误产品或继承拒绝。

## 记录 87

按 `target/test-audit/rust-workspace-baseline.json` 中 `rust-suites.gateway.testcases` 的原始键序静态核对 **3916–4195，共 280 项**。`HEAD=c4a385c5`，本批测试文件未出现在 `git --no-optional-locks status --short -- src` 的改动清单中。未运行测试、构建或修改文件。下文列出测试入口和实际可核对的断言；路径均相对于 `src/`。

### Vertex OAuth、Vertex signed turn、讯飞：3916–3973

`V/` = `protocol/vertex_oauth/`。

- **3916** `V/context_rotation_tests.rs:29`：原本未知的 refresh 期限和 scope 报告可补录；反向轮换不允许丢失证据。**3917** `:45`：client、scope 或 target 不可搬移，已有字段不可丢；同一时刻的等价表示允许，纳秒原值保留。**3918** `:79`：过期原证据可保留但不能发 refresh；非法上下文不可轮换。**3919** `:8`：期限可缩短，响应省略 scope 不丢既有证明，不能借旋转延长已知期限。
- **3920** `V/context_tests.rs:104`：闭合 schema 拒未知、缺失或重复的授权字段；scope 证据必须明确。**3921** `:141`：过期 registration 可校验读取，但不能生成网络用 grant。**3922** `:32`：构造保 `explicit-client`、显式 target、scope/secret 证据，序列化不含 token。**3923** `:154`：新授权只有 access 时返回 `MissingRefreshToken`。**3924** `:62`：公共客户端 secret、未报告 scope、未知 refresh 期限不猜测或补入存储。**3925** `:80`：错 scope/target 或非法期限不能通过校验或生成 refresh。
- **3926** `V/context_wire_tests.rs:13`：持久化再读只恢复捕获的 OAuth 客户端；一次本地请求可轮换 token，target 不变且期限缩短。**3927** `:88`：响应省略或报告更晚时仍保原 token 和原绝对期限，每种情形只发一次。
- **3928** `V/material_tests.rs:165`：已经消耗的寿命不能从收到响应时重新开始；日期计算溢出拒绝。**3929** `:18`：绝对 access 到期由开始时间加 3600 秒，保服务端报告的 refresh 到期和 scope。**3930** `:107`：拒已知字段重复及 65,537 字节响应。**3931** `:120`：已知字段 `null` 拒绝；未知扩展兼容。**3932** `:34`：新授权必须拿到新 refresh；既有授权允许响应省略、但不接受无效值。**3933** `:76`：scope 为服务端报告、不是用户身份；省略保持 `None`，调试不暴露私值。**3934** `:50`：拒不合类型、非法 token 及期限溢出。
- **3935** `V/target_tests.rs:25`：数字项目和旧域名前缀项目保持单路径段，可进行 URL 往返。**3936** `:97`：反序列化 target 仍先验，错误数据不得推导 base URL。**3937** `:6`：global/regional 项目地址均含 projects/locations，区别 Express，保 quota project。**3938** `:70`：拒可能改变 URL origin 或不合长度/形状的 location。**3939** `:113`：multi-region 走 `aiplatform.{location}.rep.googleapis.com`，非普通地域猜测。**3940** `:40`：拒非法资源段、quota header 文本及超长值。
- **3941** `V/transport_boundary_tests.rs:140`：code 需要新 refresh，旋转值可换成新 token，但已知期限只缩不延。**3942** `:111`：两个过期 grant 路径均在网络前拒，mock 零调用。**3943** `:63`：对解码后累计字节计限额；压缩、分块及声明长度不替代真实读取，截断不是成功。**3944** `:89`：headers/body 已共享同一时间预算，结果 `Timeout`，发送一次。
- **3945** `V/transport_tests.rs:158`：超大解码响应拒绝，单一 send/read deadline 超时不重试。**3946** `:182`：取消丢 response，mock 维持一次，不能晚交成功。**3947** `:31`：code/refresh 使用各自 owner form，清默认秘密 header；code 保精确 verifier/redirect，不能混入 refresh 字段。**3948** `:135`：按固定类映射错误，不依据私文错误描述；每例一次。**3949** `:90`：未旋转 refresh 时保原 token/绝对期限；公共客户端不送 `client_secret`。**3950** `:114`：拒重定向；源端一次、目标零次，不转发授权 form。
- **3951** `protocol/vertex_turn/stream_tests.rs:68`：已签终止后插入新的内容，两条正向 translator 均失败且无成功标记。**3952** `:50`：普通 delta `A` 与签名快照 `B` 不匹配，两条正向分支皆失败。**3953** `:157`：反向拒 preterminal 或错误层级的 signed state。**3954** `:87`：反向已发 `A`、终端快照 `B`，不产成功。以上失败断言集中在 `:35–47`。**3955** `:104`：文本/分片工具使两个正向分支均产 `gateway_vertex_turn`；只在 Responses 分支做反向，反向验成功帧和扩展存在，不核精确回放字段。
- **3956** `protocol/vertex_turn/tests.rs:127`：实体和文字工具标记原样保留，不生成工具调用。**3957** `:73`：parts、signature 和总字节分别超限拒绝。**3958** `:115`：未带扩展的旧 canonical 表示仍无扩展，不补字段。**3959** `:86`：Base64 字母表与 padding 原样保留。**3960** `:24`：未知字段、歧义 part 或非法 Base64 产生固定不可重试错误。**3961** `:10`：原生 Google parts 往返不改，公开文本 `A`，调试输出隐藏签名。**3962** `:97`：terminal slot 拒早到、重复或非终端 metadata。
- **3963** `protocol/xfyun_websocket/tests.rs:108`：检查 wss host/path 及 `authorization/date/host` query 存在，未比对签名值。**3964** `:206`：SSE 含请求 ID、delta、`stop`、`[DONE]`。**3965** `:186`：空中间帧不产片段或 usage、不结束。**3966** `:97`：打包校验原生 `app_id`、domain、温度、`max_tokens=256` 和消息结构。**3967** `:153`：成功帧取正文、终止和 usage。**3968** `:134 → :116`：request plan 同时检查签名参数存在、原生 body 和请求计划字段。**3969** `:140`：不支持的 endpoint 被拒绝，HTTP 400。
- **3970** `protocol/xfyun_websocket/usage_arithmetic_contract.rs:33`：未溢出时精确求和。**3971** `:78`：组件加和溢出时仍使用上游报告总数。**3972** `:63`：回退求和溢出饱和至 `u64::MAX`。**3973** `:48`：报告总数优先，省略 completion 的正例和省略 prompt 的拒绝分别覆盖。

### 凭据目录同步：3974–4182

`F/` = `provider_credential_folder_sync/`。

- **3974** `F/account_cache.rs:224`：按持有字节预算逐出 first、保 second。**3975** `:212`：命中刷新 LRU，third 插入时逐出 second。**3976** `:237`：超大账户返回给调用者但不进缓存，保留字节为零。
- **3977** `F/account_selection/tests/aliases.rs:37`：旧两段 family alias 走 legacy 选择 helper。**3978** `:47`：payload 声明 surface alias 后走同一选择合同，区别在输入别名来源。
- **3979** `F/account_selection/tests/failures.rs:121`：消耗 retained metadata 限额后不再复制 base，错误不泄 base URL。**3980** `:99`：取消调用丢在途 loader，标志/缓存未提交。**3981** `:81`：材料只留在原缓存，发现结果不持第二份。**3982** `:9`：存储/解析错误保原 code，不泄合成 key，也不标已发现。**3983** `:141`：即使迟到的结果已读好，也不能越过 deadline 被采纳。**3984** `:42`：合并 deadline 涵盖两次 loader，取消当前读，不提交发现状态。
- **3985** `F/account_selection/tests.rs:227`：已 hydrated 的账户可直接用于选择。**3986** `:152`：普通选择不加载，发现时只读取 `key`，label 不是识别证据。**3987** `:200`：snake_case base 仍与既有 hydrated 排名一致，选 `A-key`。**3988** `:182`：保 inline map 排序，懒发现不改变胜者。**3989** `:120`：先区分静态 key 再做旧 OAuth 选择，只有 key 时不可混作 OAuth。**3990** `:73`：一次按 `oauth/key` 加载并复用缓存；启用官方 Kiro feature 时还检查归一化 `auth_mode`、静态 key。
- **3991** `F/credential_paths.rs:181`：综合预算超后 interner 空、字节清零，不保部分键。**3992** `:170`：重复路径不重复耗费字节。**3993** `:152`：索引保持创建顺序；同路径最终是 `newer`。**3994** `:196`：intern 后 credential 元数据副本无 `source_path`，entry 仍持共享路径。**3995** `:138`：相同规范路径共享同一 `Arc`。
- **3996** `F/deletion/tests.rs:251`：显式事件去重路径和 ID，生成非空事件 ID、计数 2。**3997** `:26`：从删除事件提取相对 JSON 路径。**3998** `:110`：仅已 materialize 的目录凭据命中显式删除。**3999** `:172`：仅出现新的删除命中时才刷新摘要、计数与审计。**4000** `:283`：imported/exported 算 materialized，pending 不算。**4001** `:41`：缺文件只命中活动且由目录同步拥有的凭据。
- **4002** `F/import/tests.rs:29`：目录交叠删除 `first/duplicate/nested/near` 四项，保 observed/ineligible 行及审计。**4003** `:92`：无显式意向仍处理 missing，关联 keys 清零，无显式事件。**4004** `:106`：显式阶段 404 后不进入 missing，行与各 4 个 runtime keys 均留存。**4005** `:76`：只显式删 `explicit`，`missing` 和其 4 keys 不受影响。**4006** `:8`：先显式再 missing，每 ID 一次，最后两行及 keys 均清。**4007** `:122`：missing 404 不吞，先前显式删除仍记录，missing 保留。
- **4008** `F/normalization/freebuff.rs:39`：raw CLI receipt 不允许直通 Freebuff 或跨进 OpenAI；拒绝信息不泄私值。**4009** `F/path_budget.rs:100`：重复路径仅计一项。**4010** `:119`：merge 传递 overflow 并清空路径。**4011** `:109`：溢出不留下部分删除意图。
- **4012** `F/run/owner/tests.rs:14`：runtime 退出释放等内存 future 的 worker/permit，无迟到效果，引用回到一份。**4013** `:59`：原生调用阻塞时退出不先放 permit；解除后有且仅有一次效果。
- **4014** `F/run/tests/blocking.rs:12`：工作阻塞时单线程 executor 仍推进并释放夹具。**4015** `:50`：共享 blocking pool 忙时独立 worker 仍可 admission，且 permit 不重复发。**4016** `:35`：worker 自驱 async timer，timer 前后同 worker 线程、非调用 executor。
- **4017** `F/run/tests.rs:24`：runtime clone 忙时 409 且输入工厂调用零次，释放后可再提交。**4018** `:52`：取消 caller 后 permit 保留至迟到效果完成，之后可再领取。**4019** `:79`：原 400 错误原样传递，随后运行成功。**4020** `:92`：panic 固定映射 500 和 `"folder sync run operation task failed"`，之后 permit 可用。**4021** `:109`：不同 runtime 隔离，enable 更新不等待正在运行的工作。
- **4022** `F/status/config.rs:116`：全量投影负责 enabled，同步禁用时清运行状态。**4023** `:130`：observer 保 enabled 字段但能清被禁用的 watch 状态。**4024** `:144`：使用共享权威 enabled override，watch 状态不被这项投影覆盖。**4025** `:100`：静态配置投影保持 runtime 的 enabled/watch，同时填 root/interval。
- **4026** `F/status/run/tests.rs:72`：失败摘要保此前 import/export 与删除历史，附新错误。**4027** `:96`：旧运行不覆盖时间、计数和最新错误。**4028** `:133`：旧运行只并审计，较新摘要和路径仍为准。**4029** `:36`：最新删除事件仅并一次，路径/计数一致。**4030** `:5`：合并运行结果仍保 watcher 的时间/错误以及未完成阶段的并发更新。
- **4031** `F/status/store/tests.rs:156`：enabled 和覆盖值按一个 snapshot 提交并读回。**4032** `:193`：旧快照可读并提升到 tagged keys，同时保历史和 watch 字段。**4033** `:83`：竞争达到上限返回 409，2–8 次内结束，不盲写。**4034** `:127`：坏 JSON 不调用变换、不覆盖 `{broken`。**4035** `:141`：缺 key 时初始化，返回值等于 Redis 已提交 JSON。**4036** `:56`：并发初始化不抹掉已创建 snapshot，保大整数与错误。**4037** `:109`：读写不丢 `u64::MAX`、`usize::MAX` 精度。**4038** `:13`：CAS 重试保并发运行摘要、删除审计及 watch，最后导入数为 7。
- **4039** `F/tests/catalog_media_search.rs:10`：媒体线路分别锁 family/platform/surface，含 `suno-music → suno`。**4040** `:85`：搜索族精确区分 Tavily、Exa、Jina 搜索和阅读路径。**4041** `F/tests/catalog_text.rs:168`：NVIDIA 与 Grok 分别归 `nvidia-openai` / `grok-web-reverse-api`。**4042** `:207`：剩余线路的明确映射（如 xAI `xai-platform/xai-openai`），不是上线/完成度检查。**4043** `:10`：波次三名称下是 Azure、Bedrock、Cohere 等官方 API 路径映射。**4044** `:80`：波次四名称下锁 Groq、Together 等 OpenAI 兼容路由和别名。
- **4045** `F/tests/classification.rs:114`：Gemini 官方/网页/程序 family 不混为同类。**4046** `:40`：Phoenix surface 优先 Accio，`accio-manager` 归 `accio`。**4047** `:55`：官方 NIM 归 `nvidia`，兼容 `nvidia-platform` 和 `nvidia_nim`。**4048** `:13`：Qwen web 归 `qwen-web-chat`，旧 web aliases 同归。**4049** `:207`：ChatAIBot 图像固定 `chataibot-images`。**4050** `:71`：ChatGPT platform 的 Web/Codex 双路径分别归一。**4051** `:156`：Gemini 模块化线路分别映射到已声明 surface。
- **4052** `F/tests/filesystem.rs:107`：歧义源路径在规范化前被拒，目录状态不被部分修改。**4053** `:230`：显式配置的 root link 可用，导入/导出/清扫均在信任边界，没有外部目标产物。**4054** `:133`：扫描遇外部目录 link 报错。**4055** `:142`：扫描遇内部目录别名也报错，而非静默忽略。**4056** `:40`：导出原子替换并移除临时材料。**4057** `:60`：导出等 root owner 释放后才完成。**4058** `:165`：硬链接 leaf 不能覆盖外部文件，字节仍是原值。
- **4059** `F/tests/filesystem/limits.rs:131`：短 metadata 不遮蔽真实 stream 超限。**4060** `:168`：pretty 序列化在精确字节限额处保持输出；少一字节拒绝。**4061** `:102`：reader 容许精确四字节，五字节拒绝。**4062** `:204`：读取硬停在预算加一个 sentinel，实测消费 5。**4063** `:149`：导出超限时 `new` 目录未建立。**4064** `:136`：文件材料按 byte 限额，精确大小可读、减一拒绝。**4065** `:22`：JSON 数量允许精确上限，再多一个即失败。**4066** `:158`：超限不覆盖已有 `"existing material"`。**4067** `:122`：metadata 先表明 5>4，`NeverRead` 不应被调用。**4068** `:60`：扫描深度接受末层文件，额外目录失败。**4069** `:44`：目录和非 JSON 同样占扫描 entry。**4070** `:80`：扫描限额不允许部分 stale 删除，原字节不改。**4071** `:183`：路径按 Unicode 字符计 512，513 拒绝。
- **4072** `F/tests/filesystem.rs:180`：linked export 不可创建外部 `new` 目录。**4073** `:153`：linked export 不可改外部已有文件。**4074** `:253`：root 缺失是错误，不当权威空列表。**4075** `:14`：普通材料写/扫描/读回，保持 `.JSON` 路径及 SHA-256，相同第二次导出跳过。**4076** `:207`：扫描后换掉祖先路径，读取重新验证而拒。**4077** `:260`：只清 `stale.JSON`，保 `keep.json`/`notes.txt`。**4078** `:190`：树中有 link 整批清扫拒绝，内外样本均原样。**4079** `:90`：越界相对路径被拒，外部字节不动。
- **4080** `F/tests/layout.rs:247`：全部 Qwen canonical surface 走各自三段布局。**4081** `:107`：Gemini 模块布局保 surface slug。**4082** `:221`：ChatAIBot 使用 nested rollout 目录。**4083** `:172`：Qwen/Gemini rollout 使用嵌套布局。**4084** `:21`：wave3 service/surface 层次固定。**4085** `:62`：Gemini official 默认 `api_key`、web 默认 `session_auth`，模块性质可区分。**4086** `:156`：嵌套路径拆出 service、`gemini-canvas-images`、material 描述。**4087** `:13`：Windows `\` 归成路径索引用 `/`。
- **4088** `F/tests/normalization_accio_oauth.rs:202`：归一化材料经一次导出再导入，选定 canonical 字段逐个相等。**4089** `:110`：无证据不添 client/到期/刷新 authority，已有 refresh 不丢。**4090** `:236`：原生 planner 用 canonical token、设备、模型和固定 `generateContent`，不转发 refresh/sg/source。**4091** `:87`：秒、毫秒和已过期绝对日期分别保原语义。**4092** `:136`：歧义/非法期限被拒且不延长、错误脱敏。**4093** `:157`：类型、secret 冲突、外来 refresh 目标均拒并脱敏。**4094** `:219`：冲突/畸形 access aliases 不选择赢家。**4095** `:185`：有效 audience 非本产品或设备非法即拒。**4096** `:47`：保完整 grant，清除外发 body 的认证副本。
- **4097** `F/tests/normalization_canvas.rs:227`：源凭据无 share override 时仍可导入，不编造 `shareId/shareUrl`。**4098** `:7`：把手工导出结构转换到 Canvas 归一结构，逐字段比对。**4099** `:271`：合法 share URL 派生 share ID。**4100** `:86`：保程序 handle 来源，不激活 `googleApiKey/apiKeys`，顶层 `apiKey` 为空。**4101** `:310`：递归 `rawSource` 解包后无下一层 `rawSource`，保有效源字段。
- **4102** `F/tests/normalization_chatgpt.rs:193`：接受 EasyRegister 两次失败后的 Codex 导出形状，保必要认证字段。**4103** `:154`：Codex 导入使用 ChatGPT 的 surface slug。**4104** `:248`：真实合并结果可解析；`base_url` 别名未造成重复字段解析失败。**4105** `:7`：同类 EasyRegister 资料在 ChatGPT Web 归一化中逐项校验配置/认证。
- **4106** `F/tests/normalization_kiro.rs:65`：legacy 派生 machine 写入 canonical OAuth 和 `extra_body.kiroMachineId`。**4107** `:36`：完整 registration 提升成 canonical，保合成 access/refresh、Bearer 与版本 `0.7.1`，不保重复 alias。**4108** `:56`：标准/legacy refresh 冲突拒绝，错误不含任何两份秘密。
- **4109** `F/tests/normalization_kiro/safety.rs:40`：等价 aliases 可过，冲突或错误类型拒。**4110** `:130`：refresh-only 允许空 `api_key`，不可继承 provider access。**4111** `:229`：历史过期 registration 保 `client_secret_expires_at=1`，与 legacy 矛盾则拒。**4112** `:89`：无到期资料不编期限，不留 `rawSource` 或嵌套认证归档。**4113** `:76`：只有 root refresh token 的旧材料保零 machine。**4114** `:104`：保 `2020-01-01T00:00:00Z`，与 session expiry 冲突拒。**4115** `:240`：忽略的账户外层 alias 不进入真实 UA 身份。**4116** `:61`：显式 machine 与 canonical context 跨轮换不变，冲突拒。**4117** `:202`：继承的显式 machine 优先于 legacy refresh hash，并进入 UA。**4118** `:184`：真实 merge/header 用新 Bearer 和固定 machine，不含 refresh/注册 secret。**4119** `:140`：拒跨产品和不可信业务/refresh 目标。**4120** `:165`：拒继承认证副本和账户 alias 歧义。**4121** `:9`：registration 缺字段/未知类型不得用默认补齐。**4122** `:118`：Bearer-only 不合成 registration，保零 machine；负例非法形状仍拒。
- **4123** `F/tests/normalization_kiro_key.rs:109`：静态 key 导入不得转换 OAuth 池或越过选定 surface。**4124** `:35`：基于产品身份、早于共享 executor/profile 和 mutable labels 做区分。**4125** `:136`：默认导出 `api_key` 而非共享 OAuth profile 的材料。**4126** `:70`：官方 feature 下静态 aliases 归 `api_key/auth_mode`，无 OAuth machine/秘密副本。**4127** `:91`：拒 OAuth session、错 kind 或冲突 aliases，错误不暴露 key。
- **4128** `F/tests/normalization_kiro_key/safety.rs:228`：旧 opaque Bearer 保 `bearer_token`，不按字面猜产品或深扫旧 `rawSource`。**4129** `:190`：显式 native 字段和一层材料声明不可跨入 OAuth/generic 池；导出同拒。**4130** `:123`：export 拒跨产品覆盖和伪 marker，旧 OAuth 仍 `kiro-compatible/bearer_token`。**4131** `:150`：轻量信息用 inline base；无产品声明不猜选。**4132** `:7`：官方 feature 下 merge 只留新 key，保 `Exact.Model/Version` 大小写和原型。**4133** `:39`：空、非原子、畸形、过大 key 和嵌套别名均拒。**4134** `:92`：继承 registration、认证 alias 或互斥配置不接受。**4135** `:65`：raw 目标、认证 flow/header/session 及未知覆盖均失败。
- **4136** `F/tests/normalization_web.rs:344`：Accio manager 文件变 canonical 导入，移除额外 body 的认证副本。**4137** `:127`：ChatAIBot 手工 token 来源可转为应有 web 材料字段。**4138** `:204`：ChatAIBot session worker 资料正确提取。**4139** `:275`：Gemini web cookie session 转成对应导入结构。**4140** `:7`：Qwen browser worker 输出转换成其 web session 材料。**4141** `:83`：Qwen 原 auth seed 及对应字段在归一过程中保留。
- **4142** `F/watcher/debounce/tests.rs:55`：select 等待取消后 timer 沿用原 deadline。**4143** `:93`：禁用释放已注册 waker，带注册前正向对照。**4144** `:33`：旧 timer 完成不消费新窗口。**4145** `:26`：过期 timer 不跨 disable。**4146** `:43`：后来事件保首次 deadline。**4147** `:106`：释放 owner 后 waker 的弱引用不可升级。**4148** `:66`：同 timer 只触发一次，后续 poll pending。
- **4149** `F/watcher/mailbox/tests/epoch.rs:78`：已出队旧信号在折叠 disable 后不再 current。**4150** `:54`：disabled storm 零节点，启用后只保新路径，closed 优先报错。**4151** `:26`：新 epoch 保存精确路径、最新两种节点顺序。**4152** `:95`：并发 epoch 边界保全部新删除路径，队列耗尽无多条。**4153** `:10`：已排队旧信号不能跨 coalesced disable。
- **4154** `F/watcher/mailbox/tests.rs:160`：取消 receive 后下次通知仍可读。**4155** `:20`：重复 change 风暴仅一个节点。**4156** `:36`：错误风暴只一个节点，诊断更新为 `error 999`。**4157** `:145`：最后 sender drop 会在有界等待内唤醒 receiver。**4158** `:50`：最后信号排序保证最终 watch 状态。**4159** `:123`：disabled 或 closed 两种分支都不执行构造回调。**4160** `:175`：overflow 记标志且不保部分意图。**4161** `:70`：混合风暴最多两个 pending 节点。**4162** `:81`：并发 sender 的不同删除路径全保留。**4163** `:115`：receiver drop 后 callback send 失败。
- **4164** `F/watcher/native/tests.rs:203`：初始化失败返回 `None`、owner 未运行。**4165** `F/watcher/native/tests/lifetime.rs:8`：取消 setup 后迟到资源仍在 native 非 executor 线程销毁。**4166** `:75`：真实 native watcher 和 polling watcher 启动后可 shutdown 并释放回调生命周期。**4167** `:42`：Tokio runtime shutdown 释放 native owner，销毁不在辅助 executor 线程。
- **4168** `F/watcher/native/tests.rs:57`：原生销毁阻塞时 async executor 保持推进。**4169** `:179`：占满 blocking pool 后 native owner 仍 ready。**4170** `:211`：native panic 在 readiness/cleanup 上报告固定错误而非挂起。**4171** `:112`：readiness deadline 返回错误，迟到 setup 最终有清理，未早完成。**4172** `:154`：setup/destruction 同线程且非 executor。**4173** `:29`：原生 setup 阻塞等待期间 executor 仍推进并使 owner ready。**4174** `:84`：shutdown deadline 先返回，真实销毁随后完成。
- **4175** `F/watcher/tests.rs:8`：access-only 事件不触发。**4176** `:18`：JSON 变更触发。**4177** `:30`：provider 目录变化触发，非材料路径有反例。
- **4178** `F/watcher/work/tests.rs:11`：elapsed timer 在处理旧 control 之前重查折叠 disable，不执行残留工作。**4179** `:42`：迟到 control reconcile 不清新 epoch 的路径。**4180** `:84`：观察到 disable 清待处理集合，重复 disable 不进新 epoch。**4181** `:104`：overflow 无部分意图；epoch 重置清标志、可重新接收。**4182** `:65`：相同 enabled 值不发布控制更新，保删除路径和首个 deadline。

### 调度与 refresh：4183–4195

- **4183** `provider_credential_probe_scheduler/nous_tests.rs:123`：禁用策略和 shutdown 不安排工作，无模型调用、无审计。**4184** `:82`：四条失败可持久化、无 usage，随后无 due/replay。**4185** `:18`：两轮各四条真实调度 tick，审计各报 token 5，四个计划 slot 至少推进 60 秒，重开不补发。
- **4186** `provider_credential_probe_scheduler/products_tests.rs:174`：禁用与 shutdown 时模型和 OAuth 两路均零调用、零审计。**4187** `:133`：四条失败有审计且无 usage，后续无 due/replay。**4188** `:61`：两轮共八次，四个 slot 真实持久化和重开，审计 token 5，另证只一次 OAuth 调用。**4189** `:23`：并发 claim 两者只一胜，默认 slot 独立；已有写者锁时未 due 跳过，到期等值可领取。
- **4190** `provider_credential_probe_scheduler.rs:173`：slot key 保 provider 与 credential 边界，两者变化不会碰撞。
- **4191** `provider_credential_refresh/accio/server_tests.rs:13`：真 DB runtime 重开后管理端和公共请求使用 successor，保精确纳秒到期和当前材料，Redis sentinel 未被替写。**4192** `:101`：shutdown 请求停止后等待原 refresh 完成，状态 `Published`，重启无第二次发送。**4193** `:123`：未确认 refresh 保 `Sending`，重启仍只一次 refresh，不自动做 inference。
- **4194** `provider_credential_refresh.rs:345`：ChatGPT Web refresh payload 合并账号/凭据来源，保 adapter、`https://chatgpt.com`、credential ID 及现有 access。**4195** `:393`：有 refresh 且近过期在 86,400 秒窗口内为 due；缺 refresh 或仍新鲜时为 false。

### 假绿风险、门禁性质及候选

1. **17 项真实服务门禁，不是空返回型假绿。** 4002–4007 与 4191–4193 的 `#[ignore]` 要求隔离 PostgreSQL/Redis 并串行；`F/import/tests/fixture.rs:35–65` 和 `provider_credential_refresh/accio/server_fixture.rs:65–91` 对 env、数据库和 Redis run guard 强校验。4031–4038 是只需守卫 Redis 的独立 `#[ignore]`，`F/status/store/tests/fixture.rs:15–35` 缺 env 会失败、匹配 guard 后才改 fixture keys。该 Redis fixture 没有像另两组一样验证 loopback host，不能将“匹配 guard”转述为“源码强制 loopback”。
2. **平台/feature 门不算通过。** link/hard-link 用例的 `cfg(any(unix, windows))` 可见于 `F/tests/filesystem.rs:132–229`；Windows junction 和 Unix symlink 建立失败会失败，不是 skip（`F/tests/filesystem/fixture.rs:33–46`）。4126、4132 有 `line-kiro-official-vendor-api` 编译门槛；3990 是函数内部分断言受该 feature 控制，不是整个测试被裁。默认通过不能替代这些分支的运行证据。
3. **3955 和 3963/3968 有可证的断言缺口。** 3955 两个正向分支都有，反向只有 Responses（`protocol/vertex_turn/stream_tests.rs:124–150`）；反向正例不核文本、工具 ID/args 的确切投影，仅验扩展存在。3963/3968 只验签名 query 名存在，无法识别错误的签名值（`protocol/xfyun_websocket/tests.rs:108–134`）。可补确定性签名向量并厘清两条测试各自负责 wire 签名还是计划集成；不宜仅凭相似就删除。
4. **可疑陈旧名不等于陈旧合同。** 4042 名称含 `remaining_unfinished_platform_lines`，函数体实际锁现行映射值，不查实现或上线状态（`F/tests/catalog_text.rs:207`）；可考虑去掉进度措辞。Vertex 3944 精查“headers + body 都未单独到期、合计越界”的边界，3945 同时覆盖解码大小与基本超时；尚不足以认定重复。未找到有证据可直接移除的过时合同行为。
5. **耗时最大候选是 4185/4188，不是假外网。** 两项使用真实 SQLite 调度、合成 peer、135 秒外层等待和至少 60 秒 slot 推进（`nous_tests.rs:52–74`、`products_tests.rs:99–125`）。fixture 的 `return` 是等到精确审计次数、完成状态和四条结果后的退出，不是条件缺失时跳过（两个 `fixture.rs:77–96` / `:56–78`）。若要缩短，应先证明可控时钟能保 due、slot、重启及相同 wire 证据，或保一条真实时钟烟测、其余走同 owner 的确定性路径；本轮没有实测提速。

## 记录 112

按 `target/test-audit/rust-workspace-baseline.json` 的 `rust-suites.gateway.testcases` 原始键序复核 **#4196–4475，共 280 项**。下列路径相对于 `src/`，`#编号@行` 指现行源码测试入口；括号内为被入口调用的 helper。未写文件、未运行测试或构建。目录、协议探针与 YAML 候选断言不代表真实供应商通过。

### #4196–4252：凭据绑定及目录发现

- `provider_credential_refresh.rs`：#4196@447 持久化错误保留 `invalid api key`、含 `[REDACTED]`，不含原密钥与会话。
- `provider_discovery/binding.rs`：#4197@158 固定 `argon2id1` wire 向量仍验过；#4198@151 旧 receipt 接受尾斜杠、拒不同 key；#4199@136 新 receipt 同输入不同盐，同地址变体可验，错地址／key／格式拒绝。
- `provider_discovery/agnes_catalog_tests.rs`：#4200@7 Bearer 无 Cookie，媒体过滤及去重后两模型，来源绑定、序列化不含 token；#4201@56 非法、空、纯媒体、超限及重定向失败且错误不回显 key。
- `provider_discovery/anthropic_catalog_tests.rs`：#4202@73 循环游标、重定向及非法页失败不泄密；#4203@18 只用 `x-api-key`/版本头，游标保留特殊字符、两次 GET、返回两模型且绑定来源。
- `provider_discovery/model_catalog/cloudflare_tests.rs`：#4204@47 无 `total_pages` 的过滤分页仍得两模型；#4205@77 vendor 错误、坏 ID、空或无界页失败不泄 token；#4206@7 Bearer、`Text Generation`、`per_page=100`，两模型绑定精确账号。
- `provider_discovery/cohere_catalog_tests.rs`：#4207@18 Bearer、`endpoint=chat`、精确游标及两次请求，两模型且绑定来源；#4208@76 循环、重定向、坏页、空页及超限失败不泄密。
- `provider_discovery/model_catalog/commandcode_endpoints.rs`：#4209@57 旧 JSON 不新增字段，新结构回读 endpoints，错 preset 或无效元数据拒绝；#4210@92 保留已知路径、去重、不猜未知路径，非字符串拒绝。
- `provider_discovery/commandcode_catalog_tests.rs`：#4211@7 无认证头/Cookie，按 chat、messages、responses、`/systemone` 投影精确路径并回读；#4212@86 坏、空、纯媒体、超限或重定向目录失败且错误不含 key。
- `provider_discovery/gemini_catalog_tests.rs`：#4213@18 `x-goog-api-key` 而非 Bearer、精确分页 token、两模型／两次调用、来源匹配；#4214@79 循环、重定向、坏／空／超限页失败不泄密。
- `provider_discovery/model_catalog/qwen_adversarial_tests.rs`：#4215@81 未完成 body 被取消、仅请求一页；#4216@212 分别撞单页与全轮解码限额，请求数 1／5；#4217@9 超大声明长度及读体错误失败、错误脱敏；#4218@169 空、不安全、非聊天项不生成路由；#4219@188 重定向、HTTP 失败及 OpenAI 形状拒绝；#4220@120 不一致或不完整成功页拒绝、最多两请求；#4221@32 次页不重置整轮时限，失败且记录两请求。
- `provider_discovery/model_catalog/qwen_tests.rs`：#4222@119 错产品／非法 key 返回错误且不回显；未独立观察零网络。#4223@77 精确端点／尾斜杠、无缺省区域、拒不可信 URL 部件和超长标签；#4224@4 2048 模型／103 页，末项为 `qwen-contract-2047`；#4225@25 两页精确路径、页号、workspace、Bearer，结果 17 模型并绑定账号地址。
- `provider_discovery/river_catalog_tests.rs`：#4226@48 空、坏、超限及重定向失败不泄 key；#4227@6 Bearer GET 无 Cookie、两个模型及来源、不接受错 preset／地址、不生成 `verified`。
- `provider_discovery/sensenova_catalog_tests.rs`：#4228@7 Bearer 无 Cookie、媒体过滤去重、国际来源绑定、不存 key；#4229@62 非法、空、纯媒体、超限及重定向失败不泄 key。
- `provider_discovery/model_catalog_tests.rs`：#4230@64 有界 GET、拒重定向、无 `verifiedModels`、错误脱敏；#4231@353 旧记录可缺目录，拒错来源／preset／坏模型；#4232@222 Groq 精确来源、无验证证据、零 POST；#4233@13 Mistral Studio/Vibe 头有区别，无 `x-affinity`，拒仿冒域名；#4234@323 OpenAI 平台来源约束而保留旧 OpenRouter；#4235@290 OpenRouter 拒错来源、preset 及元数据；#4236@198 Poe 拒错来源或 preset。
- `provider_discovery/together_catalog_tests.rs`：#4237@9 顶层数组保留可调用文本并投影其路径，排除 embedding 与伪来源；#4238@92 缺失／非支持字符串类型拒绝；#4239@106 旧文本路由可恢复，旧 embedding 不投影，缺端点的旧记录按契约拒绝。
- `provider_discovery/zenmux_catalog_tests.rs`：#4240@9 精确模型名单、拒错 preset 和仿冒来源、非法请求不回显 key。
- `provider_discovery/openrouter.rs`：#4241@36 已知来源统一 API 前缀；#4242@52 无关或歧义来源不认作 OpenRouter。
- `provider_discovery/sampling.rs`：#4243@72 有界、跨家族采样，空输入为空；#4244@85 Messages/Gemini 优先匹配各自原生文本模型。
- `provider_discovery/tests.rs`：#4245@87 URL 候选有界去重、保留代理前缀、不重复拼接协议段；#4246@147 识别目录格式与 Gemini Interactions，坏目录失败；#4247@9 无目录时显式模型仍可验证 Chat/Responses；#4248@69 坏或无界模型输入先返回输入错误；#4249@45 诊断保留 HTTP 401 与分类、不带响应体／key／base；#4250@202 Chat 不可用时选 Responses/Messages；#4251@121 同源候选、拒错误形态及不安全 URL、模型 ID 段精确编码；#4252@165 保存工作 Chat 路径和 `argon2id1:` 绑定，不存原 key，错材料拒绝应用。

### #4253–4321：额度、探针与限流

- `provider_quota/generic_balance.rs`：#4253@15 Luma 通用覆盖返回 `luma_mcp_management_only`。
- `provider_quota/tests.rs`：#4254@103 Accio payload 支持额度；#4255@208 剩余额度折算消耗 80%，并读 `usagePercent=12.5`；#4256@157 剩余 15% 降优先级但不禁用；#4257@189 Accio `x-utdid`、`x-app-version`、`x-cna`；#4258@98 Codex 支持额度；#4259@150 未到上限为 `available`；#4260@108 解析 `5h`/`7d`，后者已用 31%、剩余 0.69。
- `provider_quota/transport_error_contract.rs`：#4261@83 Accio 截断体保留读取错误且不泄 URL；#4262@98 成功保留控制面请求形状和 `remaining=75`；#4263@63 Accio 断连保留 `provider_quota_request_failed` 并脱敏；#4264@88 通用余额截断体保留读取错误且不泄 URL；#4265@153 上游 429 映射 409/`BadRequest`；#4266@158 503 保持 503/`ServiceUnavailable`；#4267@118 成功投影确切账号、凭据及原始余额；#4268@73 通用余额断连保留分类并脱敏。
- `provider_runtime/codex_model_probe.rs`：#4269@253 终态 output 为空时接收完成 item，仍需终态并保留用量；#4270@238 仅 delta 或失败不算完成，成功得到 `OK`；#4271@274 终态文本优先，流 item 排序去重，无完成结果拒绝。
- `provider_runtime/dim_model_probe.rs`：#4272@240 非空完成文本才算证明；截断、空终态、错误及混入工具失败。
- `provider_runtime/grok_web_model_probe_tests.rs`：#4273@78 无显式请求／禁用／未知模型／无授权不通过，fixture 零请求；#4274@42 使用普通授权和选中账号的 Cookie、UA、`expert` 模式，两请求且报告脱敏。
- `provider_runtime/http_probe.rs`：#4275@218 CommandCode 拒通用探针，TCP 50 ms 无连接；#4276@243 Grok OAuth 通用探针不报成功，TCP 100 ms 无连接；#4277@136 Luma 返回 `luma_mcp_management_only`。前两个窗口不宜仅缩短就宣称等价。
- `provider_runtime/kiro_api_key_probe_tests.rs`：#4278@83（helper :86）缺显式请求／授权、禁用或错模型不通过，fixture 零调用；#4279@43（:46）单次精确账号请求、`tokentype=API_KEY`、`KIRO_CLI`、精确模型及输出脱敏。
- `provider_runtime/kiro_oauth_runtime_probe_tests.rs`：#4280@26 单次使用选中 OAuth 账号 Bearer 及精确 `profileArn`、模型，无 `tokentype`，另核不支持结果。
- `provider_runtime/model_probe_audit_tests.rs`：#4281@209（:212）等准入时取消，无 worker／行并释放许可；#4282@5（:8）创建和未读输出 drop 维持终态写入所有权，正确释放许可；#4283@173 无运行时 drop 仍释放许可，数据库保留 `running`，不伪造终态；#4284@237（:240）无存储／服务端无 principal 不伪造审计；#4285@60（:63）录制及未 poll 的 finish drop 写取消，无 token 用量；#4286@139（:142）存储错误向上返回，原行不伪装已完成或取消；#4287@85（:88）提交后的终态写入不因等待者 drop 消失，关闭前排空并释放许可。
- `provider_runtime/perplexity_web_model_probe_tests.rs`：#4288@80（:83）缺显式请求／授权、禁用或错模型 fixture 零尝试；#4289@46（:49）选中账号单请求、正确 UA/问题／`turbo`，报告无材料。
- `provider_runtime/qwen_model_probe_cancellation_tests.rs`：#4290@6（:9）外层取消后只发原账号一次、精确模型和 workspace；审计有完成时间、无 token 和健康状态，错误脱敏。
- `provider_runtime/qwen_model_probe_management_tests.rs`：#4291@136（:139）授权范围、禁用、错模型拒绝、零尝试；#4292@11（:14）单测与策略读取共享发送器，四次均走同账号、非流、`max_tokens=256`，四条完成审计。
- `provider_runtime/qwen_model_probe_tests.rs`：#4293@83（:86）空 key 失败且不触发 fixture；#4294@60（:63）无实际请求为 `unsupported`，无目录或生成调用。
- `provider_runtime/qwen_model_probe_response_tests.rs`：#4295@121（:124）drop 关闭真实 HTTP，审计不 `completed`、无 active 健康；未断言取消最终落盘。#4296@69（:72）产品／flow 等错误先拒、零尝试且不泄材料；#4297@5（:8）逐响应验证完整有界文本、模型/凭据身份与脱敏，尝试数等于样本数。
- `provider_runtime/qwen_web_probe_tests.rs`：#4298@75 缺显式请求／禁用／错模型／无授权不发；#4299@42 选中账号两请求、正确 Cookie/UA 和 `qwen3.7-plus`、报告脱敏。
- `provider_runtime/test_quota.rs`：#4300@165 相对／绝对余额路径保留同源；#4301@184 拒跨源、userinfo、空路径、错误 scheme；#4302@205 真实账户减少计 3，不将持平或增加记作免费／请求归因；#4303@216 重置记 `reset-or-replenished`、不同币种 `unavailable`。
- `provider_runtime/test_results.rs`：#4304@155 错答仍 callable，但 0 分／`below-standard`，未评分为 `unrated`。
- `provider_runtime/tests.rs`：#4305@82 `AppIdNoAuthError` 属永久凭据失败；#4306@68 `deactivated_workspace` 同；#4307@75 token invalidated 同；#4308@162 console probe point 显示实际 GET 路径和公开查询，隐藏敏感 token；#4309@108 browser-backed 返回 `Unsupported`，未独立观察网络；#4310@62 普通 OpenAI 非 Codex；#4311@89 持久化错误脱敏；#4312@53 识别 Codex；#4313@126 Grok 或通用适配器 `Unsupported`；#4314@150 Freebuff 有状态探针不走 strict；#4315@138 strict search 缺 `balance_path` 不支持。
- `provider_runtime/vertex_express_probe_tests.rs`：#4316@69 非法 key 返回 `invalid_vertex_express_api_key`，零调用；#4317@115 正常探针精确账号与模型，报告脱敏；#4318@223 工具或超大文本不算文本成功；#4319@156 必须显式请求、启用、授权与精确模型，外源请求 403；#4320@44 合法模型 ID 单段，2048 边界可接受，非法段拒绝。
- `rate_limit/memory.rs`：#4321@89 并发 admission 受配额限制，多维拒绝不提前消耗 `new` 维，随后独立维度可 admit。

### #4322–4387：Redis、等待策略与队列

- `redis/credential_cache/tests.rs`：#4322@195 camelCase 读取材料 key、Bearer 会话与 keepalive；#4323@240 两种命名读到同一对象 key／账号名；#4324@135 提取 `store=false`、`max_tokens=1024`；#4325@114 preset=`codex`；#4326@160 Cookie 名 `sso`、服务 URL、提前 120 秒；#4327@101 空模型列表匹配任意；#4328@84 精确匹配正反例；#4329@92 glob 正反例；#4330@15 未来 expiry 得正 TTL；#4331@4 无过期时间为 `None`；#4332@9 过去为 `None`；#4333@31 JSON 回读同 ID、kind、key；#4334@23 四级凭据优先序；#4335@270 真 Redis 写入、读回同 ID、删除后无值。
- `redis/keys.rs`：#4336@151 folder 状态与开关键都使用 `provider-credential-folder-sync` 集群 hash tag。
- `redis/provider_sync.rs`：#4337@183 TTL 默认 600；#4338@251 全失效只断言 `deleted >= 1`；#4339@188 payload JSON 往返 key/provider；#4340@176 `gw:provider:payload:` 前缀加 provider ID；#4341@204 写、读回 key、删后空；#4342@231 批计数 2，只读回首条。
- `redis/response_cache.rs`：#4343@296 相同输入同 key；#4344@304 模型不同 key 不同；#4345@312 温度不同 key 不同；#4346@320 `gw:rcache:` 前缀；#4347@327 缺省与显式 `null` 同 key；#4348@339 时间串 20 字符、末 `Z`；#4349@390 失效断言删除数至少 1；#4350@349 默认启用、TTL 300/3600、最大 512 KiB；#4351@361 写入读回模型及 `hits=1`。
- `redis/usage_tracking.rs`：#4352@518 入队出队找回请求 ID；#4353@457 5 字符估算 2；#4354@447 空串 0；#4355@452 4 字符 1；#4356@463 100 字符 25；#4357@473 从 1000 扣至 900，超额请求拒绝；#4358@424 Anthropic 适配器大小写无关、总计 7；#4359@406 Anthropic 解析 15/25/40 及 cache creation；#4360@371 OpenAI cache read=6；#4361@344 OpenAI 10/20/30；#4362@359 缺总数推为 12；#4363@387 Responses 14/9/23、cache read=5；#4364@433 缺 usage 为 `None`；#4365@439 null body 为 `None`；#4366@493 返还后剩 800；#4367@504 按真实用量结算后剩 800。以上十个真 Redis 项为 #4335、#4338、#4341–4342、#4349、#4351–4352、#4357、#4366–4367，源码均 `#[ignore = "requires live Redis"]`；失效仅查计数、批写只核首项、出队只核 ID 是断言补强候选，不是可删除证据。
- `request_wait/oauth_tests.rs`：#4368@15 初始凭据不可用，解析恢复后取 `new-fixture-token`；#4369@44 永久失败为 `oauth_reauthorization_required`，不可恢复、不继续 refresh。
- `request_wait/policy.rs`：#4370@64 仅明示的官方模板默认长等待。
- `request_wait/queue/identity_tests.rs`：#4371@44 冲突返回 `recovery_wait_identity_conflict`，原门和 3 请求／51 字节计数不动；#4372@89 发布时 FIFO 仍用原 gate，取消后计数归零；#4373@15 两方向复用 owner、共用 provider 限额、drop 清空；#4374@137 256 对名称后拒继续发布；#4375@69 旧快照不抹已登名称、重定向拒绝且 gate 同指针；#4376@117 lease 先 drop 不早放 owner／19 字节，unlock 后归零。
- `request_wait/queue/session_tests.rs`：#4377@64 匿名请求各占槽并在完成释放；#4378@17 同 key 正好 16 会话、重复只占原槽但仍计请求／字节，最后清零；#4379@81 同 label 不跨 key 合并，provider gate、总计和内存独立；#4380@99 同会话仍受 provider/global/bytes 限额；#4381@138 turn 持槽到 unlock、取消 waiter 释放引用。
- `request_wait/queue.rs`：#4382@230 取消第二个 FIFO 等待者，后续能行且清零；#4383@208 全局、单 provider、保留字节限额独立；#4384@192 拒超过单 key 和内存的请求，drop 清空计数及身份表。
- `request_wait.rs`：#4385@65 900 秒 `Retry-After` 不缩短；未显式给值走 60 秒例；#4386@74 超大 hint 不溢出且 task 可取消；#4387@51 未知执行和永久错误不可恢复，明确模型冷却可恢复。

### #4388–4475：路由、配置、OAuth 刷新与预设

- `routing/candidate/endpoint_policy.rs`：#4388@231 AI Studio 保存的浏览器覆盖仍投影 `DirectHttp`；#4389@250 Canvas 旧浏览器偏好同样投影为 `DirectHttp`。都不观察浏览器进程。
- `routing/candidate.rs`：#4390@622 旧协议名规范化 `linkup_search`；#4391@614 旧搜索 adapter 规范化；#4392@651 只有 chat 自定义地址时 Responses→Chat、不反向；#4393@553 旧 runtime-state payload 补缺少的传输字段并保留对象 key；#4394@587 Canvas 默认直连；#4395@515 未来 `until` 冷却；#4396@509 无值不冷却；#4397@522 过期不冷却；#4398@541 缺头默认为空、model 为 `None`；#4399@531 JSON 回读 adapter/key/model；#4400@659 Qwen 风格同协议 Chat 直达、Messages 可桥接且不硬开流；#4401@578 默认执行 `DirectHttp`；#4402@596 视频覆盖为 `BrowserBacked`、音乐仍直连；#4403@641 仅 Responses 路径时三文本入口可桥接且强制流；#4404@630 只支持显式配置的 Search/Fetch，不冒出 Research 或 Balance。
- `routing/capability_memo.rs`：#4405@139 仅按账户／模型记录内置图像工具拒绝，不误伤纯文本或自定义函数，也不跨 provider。
- `routing/config/admission/tests.rs`：#4406@22 目录探查不推进轮询计数，拒绝的 model mapping 不选入，只中准入账号；#4407@58 动态恢复不复活人工禁用凭据或规则；#4408@75 Vercel 目录与候选都校验实际账号 tier 和映射目标，不能拿其他 tier 冒充。
- `routing/config/aliases.rs`：#4409@156 glob 包含正反例，短栈规范化与长名通用路径同义。
- `routing/config/candidates/fallback_tests.rs`：#4410@5 备用上限 6、去重且低优先级，不推进主轮询；#4411@61 请求组独自不能扩大显式 provider，可由授权约束明确增加候选。
- `routing/config/copilot/tests.rs`：#4412@14 不向 payload/debug 投影 token，配置可回读，启用取决于 feature；#4413@57 拒混合传输，旧文档无新 secret 字段仍可读；#4414@38 显式启用、有 token 且 feature 打开才可选；#4415@91 脱敏投影，按稳定身份保留／重排／更新／清除，拒缺相应 patch。feature 用于断言预期，不是整例跳过。
- `routing/config/cursor/tests.rs`：#4416@19 provider／凭据层旧 ACP 声明均拒；#4417@40 无账号／重载后仍保留私有模型、公开目录不列、错误不可重试且 abort；#4418@119 保留 alias／目录无账号拒绝，失败不变 revision；#4419@91 保留元数据不馈给目录／定时探针，非法替换不发布。
- `routing/config/freebuff_session_tests.rs`：#4420@126 YAML 往返后精确账号保有业务对象与模型，兄弟账号无之；#4421@98 拒继承、alias 或畸形 authority，不降到旧路径；#4422@86 无 typed receipt 的合法旧 adapter 路径仍有效；#4423@15 固定产品及可脱敏或清除材料可验证；#4424@33 provider 与 credential 双层拒非产品目标／所有权冲突；#4425@72 拒不完整、超长或不安全私有材料。
- `routing/config/payload.rs`：#4426@8 `auth_mode=bearer` 往返并给每凭据、不由 style 隐式更改；#4427@36 原生 Codex preset 不隐式暴露 operator 头，显式覆盖才有 `User-Agent`/`Originator`。
- `routing/config/pool_auth_tests.rs`：#4428@100 `any` 保留 API/OAuth 旧轮询及不支持模型 fallback；#4429@177 base 无已知凭据、不借严格规则跨 provider 封锁；#4430@155 OAuth 禁用或无权不改走 API key/组外账号；#4431@214 pending 或不支持 OAuth 不进入映射／单 alias 候选；#4432@33 `oauth_only` 不退回不支持模型的旧 fallback；#4433@20 轮询前剔 API key；#4434@45 正常路由取 OAuth mapping，显式探针仍精确绑定 API 账号；#4435@240 policy 变化使旧 owner 退役、旧视图不选，当前策略可选；#4436@83 显式 `oauth_only` 可往返，`any` 与旧缺省序列一致，拒未知值；#4437@115 不完整 refresh 材料 fail closed，不重写 token/endpoint。
- `routing/config/probe_identity_tests.rs`：#4438@24 探针 profile、凭据引用及模型与正常候选相同，不误用 provider profile；#4439@43 同 revision 刷新后旧 payload 绑定失效，新绑定可查。
- `routing/config/refresh_handoff_tests.rs`：#4440@186 endpoint／头变化不与当前自动轮转混用旧 owner；#4441@148 仅正常自动发布下精确轮转沿用 owner/generation；#4442@37 退役快照不能新开刷新或挑当前共享材料，迟到结果不能覆盖当前；#4443@95 真授权替换有独立 single-flight，旧票不能写或标记新账号需重授权。
- `routing/config/refresh_state_tests.rs`：#4444@80 取消释放 guard、成功清退避；#4445@48 未来时区时间未到期；#4446@39 缺失、非法、过去值应 refresh 而非延寿；#4447@15 重启依据实际 expiry，不从完整 lifetime 重计；#4448@56 指数退避有界、终态失败阻断。
- `routing/config/test_policy/tests.rs`：#4449@48 旧文档序列化不加 policy 字段，默认账号可覆盖；#4450@10 pool/subpool/account 正确继承及显式禁用，只调度 `one`／`three`，不重写子策略或 key。
- `routing/config/tests/account_group_policies.rs`：#4451@119 组内 provider 禁用隔离，只得允许账号 `c2`，默认组无候选；#4452@4 整 provider 禁用和模型规则共同约束，sonnet/opus 精确账号差异且受限组不能走 opus。
- `routing/config/tests/account_groups.rs`：#4453@4 组过滤早于凭据轮询，只选指定 key；#4454@63 inventory 显示 1.25 倍乘数、两成员和实际账号；#4455@32 immutable snapshot 惰性初始化后复用 inventory cache；#4456@128 provider/账号保留 vendor 字段并以 camelCase 序列化；#4457@197 组精确返回默认账号和凭据账号；#4458@245 未知／禁用分别 `NotFound`／`Disabled`。
- `routing/config/tests/api_presets.rs`：#4459@133 旧 search alias 统一 adapter/family；#4460@160 Anthropic adapter 与 family；#4461@176 Codex OpenAI adapter 投影账号头和 UA；#4462@41 Linkup 投影 search/fetch/research/balance 路径与 family；#4463@21 NVIDIA 为单一 OpenAI 兼容候选；#4464@4 OpenAI 单 provider/候选及 adapter；#4465@78 Perplexity `/v1/sonar`、无 Responses 路径；#4466@104 Perplexity Search `/search`、`query`、专用 family；#4467@198 Xfyun HTTP 模型 `xophunyuan7bmt`、`/v2/chat/completions`；#4468@232 WebSocket 模型 `xop35qwen2b`、`/v1.1/chat`、`appId`。
- `routing/config/tests/browser_presets.rs`：#4469@76 Qwen Web 旧 alias 落同 adapter/profile/family；#4470@98 Gemini Business 保留 widget 路径、`configId`/session；#4471@184 Canvas browser-relay 仍投影 `DirectHttp` 且保留存储对象 key；#4472@138 Canvas adapter、images family、对象 key、账号名与 share ID；#4473@4 Producer 图片／视频候选及 Bearer 会话；#4474@38 Udio 专用 adapter/family 和 Cookie 会话。
- `routing/config/tests/call_flow.rs`：#4475@104 auto 可从现有 discovery 选相应协议；另一模型负证据保留且不选路。

## 记录 88

静态审阅 **#4476–4755，共 280 例，无跳号**。编号取 `target/test-audit/rust-workspace-baseline.json` → `rust-suites.gateway.testcases` 原始键序，1-based。下列路径相对 `src/`，`@` 为测试定义行。未写文件、未运行测试或构建。基线仅 **#4721** 标为 `ignored`；下一起点 **#4756**。以下是测试的断言门槛，不是运行通过证明。

### #4476–4548 路由配置

- `routing/config/tests/call_flow.rs`：4476@122 Basispoints adapter 不变，凭据禁用覆盖保留；4477@18 序列化与编译保留 Anthropic format、独立 policy 及凭据覆盖；4478@88 discovery/debug override 不能改定形 format；4479@46 旧配置不补 `call_flow`，保留旧 client profile；4480@61 不兼容 executor 编译失败、不能发布配置。
- `routing/config/tests/candidates.rs`：4481@110 列表纳入指定支持模型及 alias、不纳入不应公开模型；4482@124 模型对象 `object=model`、`owned_by=neuro-gateway`；4483@4 Claude 只选 `anthropic-default`；4484@25 Codex 高优先级候选居首；4485@12 GPT 仅列 OpenAI/Codex 两路；4486@35 无模型时三候选；4487@102 无匹配时三候选；4488@73 未配置路由时兼容映射与 canonical provider 都可选，正确上游模型；4489@42 精确支持模型只选 `codex-main` 并保留上游模型。
- `routing/config/tests/catalogs.rs`：4490@89 catalog 不让已禁路线恢复，也不能绕过 source 验证；4491@15 reload 后 catalog 在公开列表、凭据 inventory 与精确候选中仍可见。
- `routing/config/tests/credentials.rs`：4492@165 不同凭据候选使用同逻辑 provider ID；4493@211 preset 与多凭据合编保留两项、各继承 preset headers；4494@310 凭据 key 覆盖父 key，未设则继承；4495@193 缺 ID 时按序生成 `my-provider-cred-0/1`；4496@60 provider/credential headers 和 extra body 合并；4497@254 候选保留 credential ID、session auth 和 keepalive；4498@127 XFYun 翻译后的模型名选中正确凭据；4499@332 disabled 凭据不选、全禁用 provider 跳过；4500@24 一 provider 内三凭据而非三 provider；4501@293 `provider_count()` 仍为 1；4502@93 六次选取两轮固定 round robin；4503@4 旧单凭据仍编译为父 payload key、无显式池。
- `routing/config/tests/empty_pools.rs`：4504@15 显式空池保留 `explicit_credentials_only`，不生成默认路由/探测或可用凭据 inventory；4505@47 legacy default 可选，首条显式凭据仍可选。
- `routing/config/tests/flowmusic.rs`：4506@6 FlowMusic 空/显式凭据模板只允许 HTTP Music，实际候选 adapter/family 如约。`routing/config/tests/mimo.rs`：4507@47 父与账户不能改计费主机；4508@11 同模型 plan 耗尽不隐式切 metered，候选与 key 匹配各账户。
- `routing/config/tests/model_fallback.rs`：4509@88 hop 顺序、允许 provider/上游模型及 disabled policy 都受控；4510@176 对未校验文档运行时遇环/第 5 hop 均停止、无候选；4511@9 合法虚拟 fallback 通过，自环、多跳环与 alias 环有诊断。
- `routing/config/tests/model_selection.rs`：4512@146 后台 discovery 合并不抹掉手填模型/来源证据；4513@76 空 selection 不继承 legacy 也不激活路由；4514@124 alias 和多目标仍列出并正常路由；4515@38 重载后无需验证凭据也按 selection 精确取舍模型；4516@104 坏 ID、超字节或超条数拒绝，来源去重；4517@19 ZenMux 精确 slug 绑定具体账户/key。
- `routing/config/tests/probes.rs`：4518@98 显式全局 credential ID 命中正确 provider 并保留 disabled；4519@128 provider default 探测标识为 `default-provider::default` 且 enabled；4520@155 UI 查询先 trim 原 ID、响应回规范值；4521@183 读取最新 OAuth access token；4522@47 按 provider 列出全部池凭据及 default；4523@4 scheduled target 同时含 default 与池内目标。
- `routing/config/tests/product_call_flow.rs`：4524@63 不兼容产品、adapter 或配置组合不发布；4525@28 产品 preset 不凭空创建/合并账户，填入显式账户后保留产品 ID 与独立身份。
- `routing/config/tests/refresh.rs`：4526@175 `u64::MAX` 生命周期封顶 100 年，不导致时钟异常；4527@124 legacy 匿名状态首次 strict save 后还是同一 `Arc`；4528@4 替换 provider 退休旧 owner၊迟到刷新不能写回，新 owner 不同；4529@57 未变化 provider 保留 `Arc`/generation 且仍可提交刷新。
- `routing/config/tests/rules.rs`：4530@125 `sonnet` → `claude-sonnet-4-6`；4531@151 search/fetch 虚拟模型映射旧路由模型；4532@144 未知/未传 alias 均空；4533@24 无通配只精确匹配；4534@30 `o*` 匹配 `o1/o3-mini`，不匹配其他前缀；4535@10 `claude-*` 匹配指定后缀且不跨前缀；4536@4 `*` 也匹配空串；4537@18 `*-mini` 只匹配预期后缀；4538@84 空 store 无路由、provider、候选或模型；4539@45 未解析环境变量保原占位；4540@51 无占位字符串不变；4541@37 已知环境变量正确替换，并清理测试变量；4542@57 未解析可选 keepalive 时禁用该设置；4543@93 无 preset 的 YAML 仍产生一个 provider/有效路由；4544@110 未知 preset 只验失败。
- `routing/config/tests/search_tools.rs`：4545@72 通用 search/fetch 授权过滤后的显式 provider 池，不靠模糊 alias；4546@65 无 search provider 时无候选；4547@48 保留组约束和 credential model 限额；4548@32 search/fetch 各解析到支持的具体模型，不回落 Chat。

### #4549–4582 凭据路由与延迟

- `routing/credential_routing/tests/api_presets.rs`：4549@26 Anthropic raw 凭据正确 adapter/family/优先级；4550@42 Codex preset 使用 OpenAI adapter 且注入指定 headers；4551@66 未知 preset 用原始 OpenAI 凭据、优先级 40；4552@135 FreeBuff 使用专用 adapter/family；4553@85 Grok 专用 adapter、OpenAI family；4554@4 OpenAI raw 凭据生成 `cred:cred-1`、保留 label/adapter/认证材料；4555@116 Qwen Web 历史 preset alias 仍归专有 adapter/profile。
- `routing/credential_routing/tests/call_flow.rs`：4556@57 不信任未校验 discovery target，保留原基址与 flow；4557@5 Redis raw/preset 两种保留有效格式/profile；4558@37 非法或模型被禁 flow 无候选，不回退 legacy。
- `routing/credential_routing/tests/media_sessions.rs`：4559@39 ChatAiBot 是 cookie image adapter；4560@4 Gemini Business 是专用 image adapter、session bearer；4561@72 LumaLabs 是 cookie adapter 和原生 family；4562@155 Canvas 有 runtime state key 时允许空 API key；4563@129 Canvas 候选保留 adapter/family 和 runtime key；4564@108 LumaLabs video hint 落同产品 adapter/对应 video family。
- `routing/credential_routing/tests/metadata.rs`：4565@135 保留自定义 `X-Custom-Header=value`；4566@75 保留两项 extra，包括 `temperature`；4567@30 用户/账户/平台等所有权优先级严格降序；4568@4 缺 key 无候选；4569@17 缺基址无候选；4570@94 cookie session 元数据和 keepalive 均进入 payload。
- `routing/credential_routing/tests/search.rs`：4571@31 Exa 专用 family、`x-api-key`、search/fetch 映射；4572@85 Jina Reader 只 fetch；4573@61 Jina Search 带 search 路径；4574@4 Linkup 带约定 search adapter/family/path；4575@109 WebSearchAPI 路径映射；4576@135 You 路径/family 映射；4577@157 raw Perplexity Search 也走 search adapter。
- `routing/latency/tests.rs`：4578@98 采样值有界有限，零时长最小按 1.0；4579@63 hot/cold 键容量和过期索引有界、过期估计为空；4580@108 改任一身份维度即读不到原历史；4581@15 EWMA 只用近期样本，恰在 TTL 边界失效；4582@46 流与缓冲的历史和过期互相独立。

### #4583–4627 模型熔断与容量反馈

- `routing/model_circuit/balance_tests.rs`：4583@6 余额限制为账户级 Level 3、可跨 provider fallback、不污染 group；4584@55 本地拒绝/任意 403 都 neutral，不能当显式上游拒绝来重放。
- `routing/model_circuit/capacity_tests.rs`：4585@26 backoff 按确切边界自动到期，无需 probe；成功只重置同 subject；4586@122 达容量时不驱逐活跃限制/lease，清理后条目释放；4587@98 容量拒绝不打开硬熔断，attempt 只记一次，取消 lease 清理；4588@81 25,001ms 的显式最短等待被保留；4589@55 旧成功不能清新拒绝、neutral 清临时状态；4590@70 上游最短等待到 `u64::MAX` 也不截短。
- `routing/model_circuit/failure.rs`：4591@99 capacity neutral，但真正 rate limit 仍触发且有默认 delay；4592@131 provider 能力拒绝对 model circuit neutral；4593@117 IP block 归 provider scope，反馈 `ProviderUnavailable(0)`。`routing/model_circuit/health_control/reset.rs`：4594@90 池内恢复启用会 reset，仅暂停或改元数据不 reset。
- `routing/model_circuit/network_tests.rs`：4595@20 egress 探测失败普遍拦截，恢复只回滚当轮改变；4596@60 manual reset 屏蔽旧反馈，恢复时不复活；4597@79 egress gate 报 `gateway_network_unstable`、neutral、不租 trial 或触发 fallback；4598@94 loopback probe 至少一站可达即认可，不带凭据且不跟 redirect；4599@197 IP block 只把指定 provider 的模型升到 Level 3，其他不受影响；4600@48 网络恢复不抹真实上游 Level 1；4601@145 屏蔽迟到 transport，不清已确认的 quota 拒绝；4602@168 恢复后释放未观测试探 lease，不补记旧 transport 异常。
- `routing/model_circuit/provider_tests.rs`：4603@25 普通 model/余额失败不放大到 provider；4604@51 provider IP 限制 Level 3，检查 trial 升级及陈旧完成；4605@76 不相干的 egress 恢复不能清 provider IP block。
- `routing/model_circuit/tests.rs`：4606@111 成功 churn 可回收，但保留活跃 ticket/限制；4607@19 短窗连续失败开路，同目标只一试探；4608@147 末 owner drop 释 trial、保留 level；4609@183 扩展模型名上限不扩大 provider/group 上限；4610@88 请求级错误不计，诊断型 403 进入明确分类；4611@55 旧 success 不清新 generation，完整 trial 可清；4612@133 多 group acquire 原子，trial 成功重置 level；4613@71 neutral trial 不累计失败也不泄 lease；4614@45 success 打断失败串，老失败不跨窗累计；4615@32 transport trial 在预期秒级边界前拒、到点放行；4616@166 transport unknown 计入而任意 unknown/超长键不保留；4617@208 unavailable 直接 Level 3，trial 失败升四；4618@80 上游 2 小时等待不被 1 小时截断。
- `routing/model_circuit/transient_tests.rs`：4619@157 显式限制在取消/恢复期间保持保守的时间门；4620@90 旧 in-flight burst 不抬 level 或延 cooldown；4621@45 一次完整 trial 成功恢复、重置计数；4622@115 持久 rate-limit 默认等待和短熔断相同；4623@62 queue full 即便已有 outage 历史也用 30 秒；4624@133 rate limit 不污染 balance/provider scope；4625@74 显式零/短/长及溢出等待边界；4626@32 transient 阶梯 10/20/40/60 秒；4627@105 试探取消后的 lease 等 5 秒才放，原 level 保留。

### #4628–4692 协议选择、排队与分数

- `routing/protocol_resolution/grok_web_tests.rs`：4628@7 Grok Web 仅把适用的输入归 Chat，不扩大到 legacy/Messages。`routing/protocol_resolution/tests/call_flow.rs`：4629@5 非法产品 executor 不被 admission；4630@21 合法 selection 同步 candidate/payload 而不放宽 policy。
- `routing/protocol_resolution/tests/candidate_selection.rs`：4631@32 无匹配 family 返回 `None`；4632@22 支持同家族则更优先，Responses 得同家族加分；4633@186 Canvas image edit → Canvas Images；4634@132 LumaLabs video → Videos；4635@168 Producer image → Images；4636@69 Producer native media → Music；4637@150 Suno 视频 → Suno Videos；4638@204 Udio 视频 → Udio Videos；4639@112 Gemini API surface 同时有文本、TTS、media families；4640@86 LumaLabs 声明图/音频/视频；4641@4 per-model 矩阵覆盖全局 family list，只留 Responses；4642@103 Producer 图/音乐/视频齐全；4643@54 OpenAI modality 入口归各自 wire family；4644@41 通用 search policy 匹配明确 search surface/candidate；4645@95 Suno 三种 media family；4646@124 Udio 三种 media family。
- `routing/protocol_resolution/tests/commandcode.rs`：4647@6 allowed 与 forced family 交叉决定 admit，合法时核 native 路径，不交换 Chat/Messages/Responses。
- `routing/protocol_resolution/tests/gemini_bridges.rs`：4648@172 AI Studio Web speech → OpenAI Audio Speech；4649@137 AI Studio Web 跨文本入口 → Gemini GenerateContent；4650@158 AI Studio embeddings → OpenAI Embeddings；4651@186 AI Studio image generation → Gemini GenerateContent；4652@76 Gemini API modular 跨文本 → GenerateContent；4653@97 Gemini API modular 核生成媒体和 TTS 路径；4654@23 Canvas program modular 核跨文本、TTS 和生成入口；4655@4 Canvas reverse modular 核文本及 speech 兼容族；4656@200 Gemini Web reverse modular 保留旧 mixed lane 的 TTS/media。
- `routing/protocol_resolution/tests/systemone.rs`：4657@6 请求 family/序列化为 SystemOne，要求产品 catalog 与 allowlist。`routing/protocol_resolution/tests/text_bridges.rs`：4658@74 Accio 跨文本入口走 Responses；4659@38 Anthropic 跨文本走 Messages；4660@95 ChatGPT Web reverse 走 Web Chat；4661@56 FreeBuff 走 OpenAI Chat；4662@4 无 legacy path 的 Completions 回 Chat；4663@15 有 legacy path 用 legacy family；4664@27 只配置 Chat path 的 Responses 回 Chat。`routing/protocol_resolution/tests.rs`：4665@125 Together text 模板公布 Chat、不公布专用 embeddings。
- `routing/queue/tests.rs`：4666@99 breaker open 排健康候选后；4667@205 cooldown 也排后；4668@74 空候选为空；4669@222 quota 耗尽的候选直接排除；4670@80 effective weight 按 high/mid/low 排；4671@180 随机策略仅断言返回三项；4672@148 round robin 保持不同优先级降序；4673@161 同优先级轮转不扰动优先顶项；4674@191 单候选原样入队；4675@135 已第一的 sticky 不变；4676@118 sticky `c` 提到首位。
- `routing/score.rs`：4677@200 breaker open 时 health/score=0、degraded 有原因；4678@284 遍历状态/失败/容量组合所得 score 在 `[0,1]`；4679@324 余额耗尽 score=0 并有原因；4680@259 并发满时容量=0 且降级；4681@253 半占用 capacity=0.5；4682@306 高利用率有告警；4683@214 inactive health≈0.05 且降级；4684@317 低利用率不降级；4685@247 无并发限制 capacity=1；4686@270 超并发钳位到 0；4687@186 理想 provider score≈1、无降级理由；4688@225 一次失败 health≈0.9；4689@232 十次失败 health=0；4690@238 二十次失败不低于 0；4691@342 warning 余额减分且可解释；4692@276 并发上限 0 按无限制，capacity=1。

### #4693–4712 运行时收口

- `runtime_background_tasks_tests.rs`：4693@81 等待 join 的 caller 取消后 worker 仍在册，释放后下一次 join 回收；4694@41 同 worker 完成后、seal 前可重新 spawn（1 秒有界）；4695@94 两个 joiner 都 pending，drop 第一个后第二个仍能完成；4696@22 拒重复 worker 且不 poll 被拒 future，原 handle 仍在；4697@108 取消 waiter 不丢 `Discovery: panicked`，不泄 panic payload、不跳过其他 worker，多次 join 报同错；4698@67 已 request stop 或 owner 已 seal 都不接新 worker；4699@135 worker roster 和 close 状态在两个 runtime 间隔离。
- `runtime_completion_tests.rs`：4700@58 server 成功而 cleanup 失败时返回可 downcast 的 cleanup error；4701@73 两者都失败仍执行 cleanup、最终保留 `server_fixture`；4702@27 server 失败也须等 cleanup；4703@39 runtime cleanup 同时失败时不替换原 server failure，release 前不能返回；4704@22 server 成功也须等 cleanup。
- `runtime_lifecycle_tests.rs`：4705@263 已请求 shutdown 时各旧 loop 无需等首次 sweep，2 秒内完成；4706@179 HTTP 正常退出后后台 panic 仍传播并关闭本地池；4707@106 bind 失败须等已准入写事务、先不关池，最终保留 `std::io::Error`，重开确认事务已提交且维护未重插退役记录；4708@33 bind 失败触发 shutdown 且关本地池；4709@298 空闲 scheduler 停止唤醒不等下一个 tick；4710@193 内部 drain 后本地维护仍在、实际 heartbeat 继续到 HTTP 停止；4711@70 重复 bootstrap 不重复注册，bind 失败 join 全部、池关闭，stop 后不能复注册；4712@59 HTTP 正常退出后本地 pool closed。

### #4713–4755 站点健康、Splitter、存储任务与刷新

- `site_health/official/catalog_tests.rs`：4713@6 各 Statuspage selector 排网站、不展开到模型，schema 漂移不伪健康；4714@53 Exa v3 保留 Search group，未识别状态为 unknown；4715@71 Together 只归一化约定状态、不纳入Web aggregate。`site_health/official/gemini.rs`：4716@92 只从 JSON data bootstrap 读取 fixture key，不执行脚本或接受重定向。
- `site_health/official/remaining_tests.rs`：4717@101 Aliyun 空事件只给 `no_public_incidents`，不能推断 Qwen 模型健康；业务拒绝 fail closed；4718@160 较大的 Azure HTML 限额只属该端点，标准/Bootstrap 同尺寸仍 `response_too_large`；4719@17 Azure 表按区域，如 `Azure OpenAI / americas / East US`，N/A 不算 outage；4720@36 拒错列、重复 region/script 假表；4721@123 **ignored**，捕获的真实响应样本离线 replay 要求 Azure 至少 50 区域且核其他 adapter 的计数/语义，不能算常规通过；4722@81 xAI 只取 API product，不取 Grok 站点或全局状态，不扇出模型。
- `site_health/official/tests.rs`：4723@23 Datadog 以 gateway 叶节点 `degraded_performance` 为准，非网站；4724@60 DeepSeek 精确组件只映射指定 model IDs；4725@34 Flashduty 活跃变动按服务作用域，schema 漂移未知；4726@72 Gemini 已解决事件/UI 事故不会挡 API；4727@5 Statuspage 选各产品如 Codex API，不伪造百分比或模型扇出。
- `site_health/parsing.rs`：4728@125 channel 聚合 `16/18*100`，可缺可选计数，非法计数失败；4729@138 无样本/重复/超范围/group 值不当 healthy。
- `site_health/transport/dns_tests.rs`：4730@87 畸形或 query 不匹配的 DNS 应答拒绝；4731@10 只对公共 host 的纯 fake-IP 结果进入恢复，字面 IP/localhost 等不进入；4732@44 公共 DNS 所有地址被固定且保留 8443；4733@67 拒混入私网/metadata/fake 地址及超量结果。
- `site_health/transport/tests.rs`：4734@50 自定义传输不采用系统 proxy，不跳转，loopback 收到 302 以 `http_error` 返回；4735@32 字面 fake-IP/metadata 在连接或 DNS 恢复前拒绝；4736@4 默认 public-only、显式私网也不允许 metadata；4737@81 不可信 URL 不能带凭据或侧信道组成部分。
- `splitter/tests.rs`：4738@4 reload 只执行本地合法 worker，比较 startup/candidate 正反例；4739@73 readiness timeout 返回错误且小于 1 秒；4740@51 drain 关闭新 lease，保有活跃请求直到 release。
- `state/stored_response_tasks.rs`：4741@174 drain 或 caller drop 先发生均不能开始 send，用 panic sentinel 确保未调用；4742@207 caller disconnect 不取消已准入 writeback，caller 取消与后台记录各自完成；4743@241 满槽返回 `sap_aicore_response_busy` 且不运行工作，释放后可运行；4744@190 cancel/drain 都唤醒原本 pending 的等待者。
- `token_refresh/server_cache_tests.rs`：4745@4 cache patch 保留 quota 42/未知字段，拒覆盖新授权；4746@71 Grok CAS 检查原 context、持久化缩窄 scope，旧/不符输入拒。
- `token_refresh/tests/accio_cache.rs`：4747@7 repair 保留有效 cookie 与真实绝对 expiry，过期 TTL=1，不允许 reassignment/坏类型；4748@68 normal CAS 绑定旧 cookie，错材料零提交、正确提交恰一次并保存最终材料。
- `token_refresh/tests/accio_guard.rs`：4749@64 Accio endpoint 不能伪装成 generic adapter；4750@38 即使 endpoint 正确也不能走 generic form；4751@51 foreign refresh destination 在构造请求前拒。
- `token_refresh/tests/accio_lifecycle.rs`：4752@93 仅 cookie 重新授权也退役旧 generation，迟到结果不覆盖保存材料；4753@53 pending cookie 等持久化，失败后只重试磁盘，运行时/磁盘值有明确阶段；4754@6 scheduler 分别轮换/保留/首次设置 cookie，并保留绝对 expiry，每组仅一个上游 grant。`token_refresh/tests/accio_material.rs`：4755@55 cookie 修改改变 material ID 与 identity digest，但不改变 refresh family。

### 建议保留的门槛与改进候选

- **补错误分类，不只 `is_err()`**：#4480、#4507、#4524、#4544、#4629、#4749、#4751。#4750 的负断言尤其宽：只否定 `Ok(Prepared::Generic(_))`，也会接受无关错误；建议锁定正确的专用分派或预期拒绝。不要降级同组的正反例。
- **加强集合及顺序断言**：#4486/#4487 只有数量，建议分别核候选 ID、顺序或明确无顺序契约；#4671 只看数量，至少校验结果是输入的无重复排列，不用概率断言要求每次都换序。#4500/#4501 可共享 fixture，但单 provider 与池中凭据数是两条不同约束。
- **薄层矩阵可表驱动，不删交叉覆盖**：#4533–4537、#4633–4638、#4640/#4642/#4645/#4646 和容量评分分支可复用 fixture/断言，保留每种边界的独立诊断。未跑时序，不能据此承诺编译或执行提速。
- **确定性调度优先**：#4707 的 50ms“仍在等待”是排空排序证据的一部分，不能直接缩短或删掉；若将来提速，应改成同步门控且仍验证事务持久化、I/O error 优先和池关闭次序。#4710 保留实际 heartbeat 观察；#4721 继续单列离线捕获件 replay，不能视作实时状态或普通 CI 覆盖。

## 记录 89

按 `target/test-audit/rust-workspace-baseline.json` 的 `Object.keys` 原始顺序定位了 #4756–5035 共 280 个 Rust 根库测试入口，读取实际断言，并追读了部分共享断言助手。以下是静态审阅，不是运行结果。未修改文件、未构建、未运行测试；未在本轮验证 CI 是否另有任务显式执行 ignored 测试。

### 可行动发现

1. **#4908 没有直接证明在网络前拒绝。** `src/token_refresh/tests/transport.rs:55–64` 的 `unsafe_endpoints_are_rejected_before_network` 只检查 `is_err()`；传输错误也能满足。可以断精确的本地校验错误，或引入可观测的零发送哨兵。相邻 #4907 已对跳转目标做零发送检查，两例的证据强度不同。
2. **#4906 没区分四种错误路径。** 同文件 `:16–30` 对坏 JSON、超限、空 access 和无效寿命，只断 non-terminal、`error.code` 不含合成秘密。可以锁定各失败阶段允许的错误分类，补真实可观察错误表面的脱敏断言。#4905 的 terminal/非 terminal 对照已有价值，不应因形式相似而合并掉。
3. **#5026、#5028、#5035 的名称强于断言。** `src/upstream/browser_worker_runtime_helpers.rs:218–220` 的 `assert_script_checked_in` 仅检查 `script_path.exists()`；目录也能满足，不证明版本控制跟踪、安装包包含或 worker 能启动。如果目标只是路径解析，至少断 `is_file()` 并改名；若目标是发布包含，应由包内容门禁验证。
4. **四条真实 Redis 用例要单独记账。** #4768/#4769 的 `cache_recovery_real_redis.rs:47,79` 和 #4798/#4799 的 `durable_real_redis.rs:115,161` 都有 `#[ignore = "requires explicit disposable Redis URL"]`。这四条验证真实 Redis CAS/Lua 或独立 runtime 的发送栅栏，不能以默认根库通过替代。

### 逐例索引

以下路径以 `src/` 为根；共享文件只写一次，行号均为测试入口。断言摘要压缩到主要生产契约，省略重复的夹具初始值。

**`token_refresh/tests/`：材料、缓存与持久发送**

- `accio_material.rs`：4756:5 cookie 保留；4757:83 generic JSON 不产生专属 cookie/绝对到期；4758:17 专属刷新准备可达；4759:29 旧 record 字节、family/material/digest、locator 固定；4760:94 旧记录不生成新字段。
- `accio_recovery.rs`：4761:95 已过期的轮换写盘、Published、仍禁止 dispatch 且仍待刷新；4762:39 重启无网络重放 cookie/access/原绝对到期；4763:6 cookie 改动改变 material 不改变 family，既有 Sending 继续阻挡。
- `cache_recovery.rs`：4764:124 缓存故障阻止后继，修好后允许一次后继；4765:152 无公共 coordinator 的 Worker 仍以私有 owner 修缓存；4766:75 从 Result 恢复已激活记录，不重复激活并补缓存；4767:27 Published 重启修缓存、保配额、幂等且不重新换 token。
- `cache_recovery_real_redis.rs`：4768:80 分别变更权威/授权/交易/缓存见证，真实 Lua 阻挡不匹配；4769:48 新 runtime 修旧缓存，精确 token、TTL、配额及未知字段。
- `cache_recovery_safety.rs`：4770:15 同 revision 的 Aborted/Committed 可共存且仅一次换 token/缓存提交；4771:101 删除后同材料加回不继承旧 publication；4772:146 publication 缺失/坏格式不得凭 token 相同修复；4773:57 孤立候选不被结算，只有已提交候选结算。
- `cache_target_tests.rs`：4774:122 generic 匹配允许兼容值、拒绝类型错误等；4775:173 修缓存须精确原 endpoint/client/绝对到期且离线；4776:6 Grok 身份、产品、端点、client 和到期漂移阻止修复；4777:225 Server writer lock 阻发送且无 pending/cache write。
- `cache_wire.rs`：4778:230 回收连接的 `UNWATCH`/`PING`/nonce 响应不改缓存。
- `dim_cache.rs`：4779:7 修复保配额，绑定 subject/site/mode/refresh；4780:59 正常 CAS 更新 Dim context，保无关字段。
- `dim_lifecycle.rs`：4781:119 Result 零 HTTP 重放原 context/绝对到期，变 Published；4782:92 新 subject 不被迟到结果覆盖，且仍保 Result；4783:73 未确认持久化仅重试磁盘；4784:7 两并发仅一次交换，保存缩窄 scope、context、期限及 owner 连续性。
- `dim_material.rs`：4785:34 缺 context 保旧 material hash/JSON；4786:57 错 site/缺或异产品 context 拒绝提交；4787:6 material 绑定主体等字段，允许缩窄而非反向扩大。
- `durable_ack.rs`：4788:122 publication ACK 丢失仅补证据和缓存，不新 revision/交换；4789:33 reserve ACK 丢失永不发送，重启也不获发送权；4790:64 Result ACK 丢失不先 apply/cache，重启可恢复。
- `durable_backend.rs`：4791:40 默认不支持的后端无发送不改凭据；4792:67 Antigravity 预校验先于永久 reserve，纠正后原 family 可发送。
- `durable_gate.rs`：4793:37 无权威 runtime 零发送；4794:81 Result 本地恢复、不发第二次 HTTP；4795:22 writer lock 阻挡，解锁才一次发送；4796:54 独立本地 runtime 总共一次；4797:6 未知发送跨重启保留栅栏。
- `durable_real_redis.rs`：4798:116 两个真实 Redis runtime 只允许一次发送，保存 Published；4799:162 新 runtime 不重发不明结果，并仍保原凭据。
- `durable_recovery.rs`：4800:27 发送后取消和重启仍是 Sending、一次发送；4801:50 已过期 Result 保原绝对时间并仍待刷新；4802:210 同一时间不同小数拼写不挡发布或同 refresh token 后继；4803:165 继承/空泛型 access 和未知到期保持可刷新；4804:97 已撤销的迟到 Result 仍先写盘，但不覆写重授权；4805:191 元数据修改不解锁未明 family；4806:135 两 credential ID 共享 refresh token 仍只消费一次。
- `grok_context.rs`：4807:116 generic/xAI API 不能附专属 context；4808:43 生成专属 endpoint/client；4809:30 JSON→YAML→JSON 保完整 context；4810:58 keep 绑定 client/scope/principal/issuer/存在性；4811:181 秘密独立，完整显式旋转与元数据 keep 合法；4812:91 外产品或混旧 refresh 拒绝；4813:155 无 refresh/未启用也拒绝非法 snapshot；4814:134 无扩展时保固定 document/YAML digest。
- `grok_lifecycle.rs`：4815:68 单飞且无轮换时保旧 refresh；4816:17 context 变动退休旧 owner、不应用迟到结果；4817:91 缩 scope 等 Result 确认，仅重试磁盘且重启保缩窄；4818:139 已缩 scope 的后续扩大不应用。
- `grok_wire.rs`：4819:193 receipt 区分 consent/真实 issuer、principal、scope，Debug 脱敏；4820:147 请求拒绝、缺期限、扩 scope 或主体冲突不应用且不连续发送；4821:106 调度实际 wire 绑定 client/principal，轮换后重启保 context。
- `kiro_cache.rs`：4822:7 修复保 quota/未知字段/绝对到期，拒注册漂移；4823:57 普通 CAS 匹配旧 context，不复活已清 refresh、不改 registration。
- `kiro_guard.rs`：4824:52 AWS OIDC 不可伪装成泛型表单；4825:42 外部目标在准备阶段可恢复拒绝；4826:29 Kiro 不进 `Prepared::Generic`。
- `kiro_lifecycle.rs`：4827:242 缺 access 到期不发布、不走 generic retry，留 Sending；4828:117 策略修改复用 owner，注册修改退休且不能重发旧 family；4829:202 无网络重放精确 context/期限并 Published；4830:7 单飞、JSON wire、轮换/不轮换、绝对期限及重启；4831:164 注册变化不绕 Sending；4832:90 ACK 失败仅写盘后应用、不重复交换。
- `kiro_material.rs`：4833:57 过期注册在准备阶段返回重授权错误，另有 feature 未启用分支；4834:30 已脱敏 context 即使指定 generic endpoint 也没有 refresh owner。
- `kiro_runtime.rs`：4835:60 cache repair 拒跨 profile、mode、目标；4836:110 换 profile 退休旧 owner、迟到结果不应用；4837:31 刷新/重建保 profile ARN、独立端点和新鉴权。
- `lifecycle.rs`：4838:199 并发周期只交换一次并保存；4839:264 禁用/缺 RT/未到期零发送；4840:229 不返回新 RT 时保旧，第二账户不丢；4841:164 其他 provider 提交不令 pending Result 提早可路由或丢失；4842:4 策略变化旧路由退休，持久材料与在途锁不丢；4843:59 缓存故障 pending 保旧 expected CAS；4844:87 不覆写重授权；4845:209 临时/终态错误不空转、不改材料；4846:123 无关 provider 修改与轮换同时保留。

**`token_refresh/tests/`：产品生命周期与 Worker**

- `lobsterai_lifecycle.rs`：4847:5 只有有效当前绑定的 401 触发，持久 receipt/发布且无伪造到期；4848:67 单飞，替换账户后迟到结果不应用；4849:113 两本地 runtime 只发送一次并可重开；4850:47 相同 token 推进 generation，旧/新 material 的 Published 历史均保留。
- `lobsterai_material.rs`：4851:93 拒 expiry、目标和绑定漂移；4852:44 无扩展保旧 JSON/result wire；4853:5 没 receipt 不接 result，精确 generation，expiry 不造值。
- `lobsterai_reauthorization.rs`：4854:4 新授权独立 family，旧 Sending/Published 记录仍在，新 family 可正常发布。
- `lobsterai_recovery.rs`：4855:158 权威 revision 改变后旧 receipt 不跨过去；4856:62 无效后继保 receipt、不产 result，禁止重试；4857:123 迟到 receipt 仍持久化，但已变更账户不覆写；4858:92 ACK 失败时不应用、不允许第二交换，仅补磁盘；4859:45 无 receipt 的 Sending 重启保栅栏；4860:5 重启从 receipt/Result 恢复，无新网络/401/期限。
- `../tests.rs`：4861:209 本地刷新轮换持久化、非 Redis 重启；4885:235 writer lock 冲突仅补写，不提早路由，不重用已轮换 token。
- `nous_cache.rs`：4862:7 context/凭据/base/到期精确匹配，修复保 quota；4863:67 预先 drift 不写，合法写保 quota。
- `nous_config.rs`：4864:6 混材料或改变有效传输的声明拒绝。
- `nous_lifecycle.rs`：4865:5 一次发送后 receipt/精确后继 Published。
- `nous_material.rs`：4866:70 无扩展保旧 hash 和历史可读；4867:41 access 到期不符/其他产品 context 不允；4868:97 精确 context 参与授权同一性和刷新投影；4869:120 真实本地权威重新打开仍保 receipt/result/消费记录；4870:7 必须先 receipt，Result 继承原 Welcome 目标并拒不匹配 context。
- `nous_probe/inflight/cancellation.rs`：4871:5 在途旧 probe 遇轮换后取消，释放持有的 body、不重放且无用量/上游状态。
- `nous_probe/inflight.rs`：4872:227、4873:223 共享 `rotated_inflight`（:106）；旧目标 401 如实 failed 不惩罚新绑定、旧目标 200 如实 completed 但不治愈新绑定；新目标对照能发并恢复健康，发送/审计数量正确且不泄密。
- `nous_probe.rs`：4874:145 禁用后捕获目标不发送，记录精确失败；4875:65 轮换后旧目标不发、新目标凭据/Subscription 生效。
- `nous_recovery.rs`：4876:155 历史 receipt 保原绝对到期，后续只刷新其 successor；4877:64 无效后继保 receipt、不发布、不重发；4878:7 receipt 写失败保 raw 并重试磁盘；4879:31 重启零 HTTP 解释真实 durable receipt；4880:128 两独立本地 runtime 一次发送；4881:112 重启仍不重复未知发送。
- `nous_server.rs`：4882:12 Worker shutdown flush 持久化未确认 receipt，权威和 cache 一次发布。
- `nous_target.rs`：4883:94 比对旧目标、仅写精确新目标、保 quota；4884:12 轮换及重启更新凭据 runtime 投影，保 pool 默认。
- `server_authority.rs`：4886:130 权威先成、缓存 outage 留 pending，重试仅缓存；4887:186 writer 冲突不写 cache、不重换；4888:57 正常权威/cache 保存新 token 和缩 scope，重复 stale bootstrap 仍恢复正确；4889:229 重新授权丢弃旧 pending cache 写，不重发。
- `server_authority_recovery_owner.rs`：4890:113 共锁等待计入预算且不清其他 owner；4891:34 旧 pending 被替代仍留下跨 clone 的 journal 恢复义务。
- `server_authority_timeout.rs`：4892:83 load stall 留 ticket，恢复亦有界；4893:185 shutdown 返回 pending，最终 flush 能补；4894:136 激活以后超时，恢复同 revision/cache；4895:109 激活前超时，恢复 YAML 和原轮换。
- `server_persistence.rs`：4896:196 保存轮换推进 document anchor 但保授权 owner；4897:38 cache outage/策略交换只补持久化且保 scope 上限；4898:159 删后同材料重加不继承 pending；4899:110 缓存轮换后策略变动，下一次用 runtime expected material。
- `server_policy.rs`：4900:169 错误退避/终态归授权，策略不重置；4901:130 新 owner 保最后材料/期限/scope；4902:76 策略改动或禁用仍保存已轮换材料及 pending；4903:200 真重授权/删除丢弃旧迟到结果/pending。
- `transport.rs`：4904:5 Antigravity 自定义目标拒绝且零发送、不终止账号；4905:34 `invalid_grant` terminal、429/503 可重试；4906:16 四种坏响应 non-terminal、错误码脱敏；4907:68 重定向目标零发送；4908:55 不安全 endpoint 返回错误。
- `vertex_cache.rs`：4909:7 cache repair 保存可变 context、拒 audience drift，保 quota；4910:85 writeback 精确原 context CAS。
- `vertex_lifecycle.rs`：4911:115 durable Result 零 HTTP 重放可变 context/绝对期限；4912:7 scheduler 单飞，轮换 context 后重启；4913:82 目标改动不应用迟到结果，保消费 evidence；4914:62 ACK 丢失仅磁盘重试。
- `vertex_material.rs`：4915:60 refresh deadline 过期时零网络、无存档 Sending；4916:6 目标/client/scope/deadline 不扩张、family 保留；4917:36 absent 扩展保旧 hash/JSON。
- `worker_authority.rs`：4918:91 权威已成且 cache outage 补同一轮换；4919:34 无普通写权但精确 refresh 可以保存 authority/cache。
- `worker_projection.rs`：4920:7 合法 token 投影成功，拒非 token 编辑、scope 扩大、材料删除。
- `worker_recovery.rs`：4921:225 损坏/错 identity proof 不结算；4922:257 authority 不在时 journal/YAML 原样；4923:282 非法旋转明确失败、无激活/缓存；4924:198 缺权威或半 journal 不 bootstrap；4925:131 旧管理/自动化 journal 在 fence/grant 前拒绝；4926:99 Worker 重开仅恢复自己的 accepted tx；4927:73 激活前/后超时均无重复交换；4928:167 先验证全部 pending，否则不能提前结算。
- `worker_scheduler.rs`：4929:11 真实 scheduler 共享 route_config、私有权威写，shutdown 补缓存；4930:53 中断 commit 的 shutdown flush 补权威，不仅补缓存。

**`upstream/`：请求计划和提供方合同**

- `accio/body_auth_tests.rs`：4931:125 legacy 别名冲突精确拒绝；4932:225 不透传凭据副本/刷新材料但保常规 extras；4933:168 当前 access 忽略坏旧副本；4934:41 多 ingress/流模式用当前 access，模型和流字段准确；4935:109 同值别名可用且只发规范字段；4936:98 legacy access alias 映射规范 token；4937:91 旧 token-only 有效；4938:215 `x-utdid` 旧 alias 有效；4939:139 现存但无效的 alias 精确报错；4940:195 缺/坏可信 device 不从 caller 借；4941:155 无可信 access 不借 caller；4942:245 实际路由 runtime override 达上游 body，不需重写旧副本；4943:179 可信 device 胜 caller/过时 extras。
- `accio/request_plan.rs`：4944:191 默认 endpoint、有效模型/contents/request ID；4945:214 自定义 path 保留。
- `aistudio/common/capture_contract.rs`：4946:106 去 `models/`；4947:118 请求头大小写不敏感；4948:92 storage-state object key 在正反斜杠兼容。
- `aistudio/common/pure_http_material.rs`：4949:391 合成签名、捕获 API key 和 cookie；4950:344 合同头与 runtime fallback/authuser/visit ID 和会话。
- `aistudio/common/text_replay/tests.rs`：4951:115 离线请求 slot 布局；4952:66 deterministic roundtrip owner/最终正文；4953:22 deterministic tool owner 和函数名/参数；4954:4 模型/提示抽取、无虚构 deterministic response；4955:132 generation ID/app ID 精确数组；4956:98 首数组字符串提取 generation ID；4957:106 最后模型文本提取。
- `aistudio/web_reverse/execution/http.rs`：4958:146 不明 generation 结果不得 retry/reroute；4959:156 只有 canonical/legacy 根 origin 通过。
- `aistudio/web_reverse/execution/images.rs`：4960:79 单图允许，不支持 batch/mask 拒绝。
- `aistudio/web_reverse/execution/speech.rs`：4961:87 默认速度可用，其余速度或不支持 instructions 拒绝。
- `aistudio/web_reverse/execution/transcription.rs`：4962:161 不支持选项和重复 files 拒绝；4963:149 原生 ASR 一段 audio/wav、通用模型追加提示。
- `aistudio_web.rs`：4964:107 adapter predicate 只收 surface adapter；4965:234 构建浏览器输入必须有 runtime state；4966:116 非文本 JSON 路由枚举与支持边界；4967:163 缺 runtime state 精确 400/码/消息；4968:150 binary passthrough 只支持 speech；4969:177 unsupported JSON endpoint 精确 400/供应商/码。
- `anthropic_messages.rs`：4970:146 默认 Messages URL；4971:170 OpenAI Completions 桥接共同 Messages plan；4972:158 原生 Messages 同合同，后二者都经 `assert_anthropic_messages_plan`。
- `antigravity/tests.rs`：4973:12 CloudCode envelope 用真实 project、忽略 caller 私有 session、保 tool NONE；4974:115 catalog 解析排序、拒非法形状/自定义 origin/缺 project；4975:54 合成 HTTP 实收专属 UA、鉴权、压缩头；4976:143 拒 partial/empty/blocked/unterminated，合法对照可解码；4977:32 JSON/SSE 保 text、工具及用量；4978:172 后续帧不能替换失败或既有终态。
- `azure_openai.rs`：4979:135 保 legacy deployment path；4980:118 v1 POST 路径。
- `basispoints/tests.rs`：4981:64 合成 HTTP 检查专属 OAuth 头、错误 MIME 下仍聚合 SSE；4982:105 重定向和半流不成功，缺契约不发送。
- `bedrock_converse_official_api_common.rs`：4983:154 默认 Converse URL；4984:169 公共 surface 计划委派 `assert_bedrock_converse_surface_plan` 核 URL/body。
- `bedrock_auth_tests.rs`：4985:106 finalize 清陈旧签名与 session token；4986:30 key 转 Bearer 而非原样写；4987:61 非绑定目标/region 拒签；4988:41 模式不完整或冲突拒绝，错误不泄密；4989:84 长期/临时 SigV4 材料区分，只有临时附 session token。
- `bedrock_target_tests.rs`：4990:105 alias 冲突/无效字段/缺 region 拒签且不泄密；4991:29 ARN 为一个编码标签、非法 model 拒绝；4992:143 显式材料不能改 adapter/model path；4993:171 legacy IAM 保 region 推断；4994:129 legacy 自定义鉴权头不被重新解释；4995:51 验证过的公开 runtime host 才支持显式模式。
- `bedrock_runtime_helpers.rs`：4996:215 SigV4 Authorization、日期及 session token；4997:249 无 runtime region 时从 base 推断用于签名。

**`upstream/`：浏览器服务响应与 worker**

- `browser_executor_helpers.rs`：4998:266 message → challenge/timed_out/crashed 等；4999:274 媒体/研究 endpoint key；5000:214 bool/u64 读值、非法/缺失 None；5001:228 cookie/auth/UA/device 保留；5002:168 local 健康；5003:188 remote override 健康/URL；5004:493 challenge 失败响应；5005:457 失败保 Gateway error 合同；5006:531 成功保 `Some(Null)`；5007:506 成功封装 result；5008:428 challenge 不 retry 且 Abort；5009:381 优先采用 error 合同；5010:395 executor message 脱敏；5011:415 无 error 时使用顶层 503/ServerError；5012:445 普通 rate limit 仍 Retry；5013:369 缺 result 返回 None；5014:352 提取 result；5015:290 缺字段 400/码/消息；5016:323 JSON 成功解析；5017:342 坏 JSON EOF；5018:309 未支持 provider 精确诊断。
- `browser_executor_response.rs`：5019:234 坏 JSON 按 local fallback 返回 None；5020:184 非成功 fail-closed 且不泄漏 body；5021:208 超大声明的响应安全拒绝；5022:165 正常保 result。
- `browser_executor_udio_tests.rs`：5023:77 Udio chunked metadata 128 KiB 边界、普通 provider 对照；5024:89 gzip 按解码后字节预算；5025:100 坏 UTF-8/HTML 精确通用错误，不泄漏 body。
- `browser_worker_runtime_helpers.rs`：5026:471 AI Studio worker 路径存在；5027:359 pool 日志打开错误的 500/供应商/码/路径/原因；5028:479 pool worker 路径存在；5029:380 spawn 错误的路径/原因及精确合同；5030:455 两次 start mutex 指针相同；5031:401 pool 启动超时精确码和日志路径；5032:241 replay worker 空输出区分 stderr 与空；5033:302 输入序列化失败；5034:265 输出解析失败保精确合成 stdout 与原因；5035:487 replay worker 路径存在。

## 记录 91

静态核对根库 `gateway` 基线 JSON 原始键序 **第 5036–5315 项，共 280 项**。当前 `HEAD=c4a385c5`，本批 `src/upstream` 无工作树差异。未改文件、运行测试或构建。以下路径相对于 `src/upstream/`；同一组内 `:行号` 沿用该组文件。测试覆盖的是所列可观察断言，不等同于当前通过，更不等同于供应商实网资格验收。

### 浏览器 worker、Canonical SSE 与 ChatAIBot：5036–5090

- `browser_worker_runtime_helpers.rs`：**5036** `:338` spawn 失败以 500 报 worker 脚本路径和 cause；**5037** `:320` stdin 写失败以 500 保留 cause；**5038** `:284` worker timeout 维持固定 500 错误合同；**5039** `:223` wait 失败以 500 报 cause；**5040** `:463` Luma 脚本文件存在；**5041** `:421` 开启调试目录后只写一个 `-image_edit-response.json`、内容精确 `{"ok":true}`；**5042** `:495` Producer 脚本存在；**5043** `:503` Suno 脚本存在；**5044** `:526` Udio 请求最低预算 600 秒；**5045** `:519` Udio 较长等待情形预算 840 秒；**5046** `:511` Udio 脚本存在。脚本存在项共享 `:218`，不执行 Node/浏览器。
- `browser_worker_types/tests.rs`：**5047** `:35` executor invocation request 的 camelCase JSON；**5048** `:63` 解出 `ok=false/status=502/result=None` 与 error；**5049** `:114` service health 的 camelCase JSON；**5050** `:91` invocation request 解出 `suno`、账户、`music_generations`、`browser_owned`；**5051** `:144` service 错误响应序列化形状；**5052** `:176` Canvas HTTP replay worker 输入结构；**5053** `:216` Canvas worker 正常响应为 200、`application/json` 与原 body，无 error；**5054** `:256` Luma 错误结果不产生 signed URL，并解析错误字段；**5055** `:282` Producer 请求 camelCase 契约；**5056** `:235` Suno 200 完成结果、内容信息及无 error；**5057** `:325` Udio 空可选字段不输出。
- `canonical_sse_test.rs`：**5058** `:46` caller model 覆盖上游模型，`hello`、usage/stop 与终止 `[DONE]` 均断言；**5059** `:85` 回退模型下分阶段送工具 `call_1`、参数、工具终止和 DONE；**5060** `:133` `"答案 [1]"` 不变，`gateway_sources` 不跟正文分片而在终止处输出；**5061** `:157` Perplexity 最终来源到达 Responses 聚合，不捏造 model 声明或 usage、不投影私有字段。
- `chataibot/boundary_tests.rs`：**5062** `:108` 拒不安全 URL、MIME 不符、截断及解码大小超限，错误不可重试且不泄私值；**5063** `:75` 非法 format/count/MIME/base64 先于 legacy settings，零请求；**5064** `:154` metadata 解码超限、未知 job 状态都只发一次且 abort；**5065** `:23` 材料固定 origin、绑定原 token，仅 cookie 认证，无 `Authorization`，错材料拒绝。
- `chataibot/contract_tests.rs`：**5066** `:62` pending job 轮询原 job、不再提交；**5067** `:37` 不支持的编辑在写 settings 前拒绝；**5068** `:7` 仅有下载 URL 不足以成功，取得的 bytes 必须是有效图像。
- `chataibot/pipeline_failures.rs`：**5069** `:140` 不合认证/模型/选项零网络，消息余额 2；**5070** `:117` submit/poll/asset 任一步 caller drop，审计 `cancelled`、无 token，退款；**5071** `:11` 有两个候选仍 `fallbackEligible=false`，无效结果审计失败、退款；**5072** `:92` 三阶段共享总 deadline，`chataibot_timeout` 后释放并恢复余额 2；**5073** `:171` 未知 usage 不制造图片 token，保留 token 预授权而不是伪报已知用量。
- `chataibot/pipeline_tests.rs`：**5074** `:43` generate/edit/merge 命中当前 owner 并只结算一次，成功 bytes 可解为图像、审计无 token；**5075** `:119` 公共 multipart 上传经投影仍到达，返回 `ASSET` 且完成审计。
- `chataibot/probe_failures.rs`：**5076** `:135` 三阶段 drop 保精确模型/身份审计，取消不损健康；**5077** `:98` 三阶段超时关闭来源，probe 失败、不扣 access key；**5078** `:12` HTTP/非法图像不恢复健康、不重试、不泄内容，不存伪造图片或 usage。
- `chataibot/probe_management_tests.rs`：**5079** `:12` 精确凭据 `exact` 的图像探测通过，保 alias 和审计，无文本 assessment；**5080** `:66` 外来 grant/origin/account/model/参数与费用要求局部拒绝或 `unsupported`，零网络；**5081** `:102` 保存、临时、命名、自动文本计划均 `unsupported`，不触发生成。
- `chataibot/probe_tests.rs`：**5082** `:100` 默认/文本 probe 不生成、不读 quota，`Unsupported`；**5083** `:23` 精确 generate/edit/merge 验可解图像，probe 无文本 answer、不扣 key、明确“扣额未知”，可恢复健康。
- `chataibot/tests.rs`：**5084** `:122` 空 2xx 为 `chataibot_empty_response`；**5085** `:132` 非 JSON 2xx 为 `chataibot_invalid_response`、保 MIME 不泄正文秘密；**5086** `:107` 明文 401 在 JSON 前按 `Authentication/Unauthorized` 分类；**5087** `:70` 不支持 plan 返回 400 `unsupported_chataibot_endpoint`；**5088** `:147` 有效成功 JSON 保留；**5089** `:88` mask 编辑发送前 400 `unsupported_chataibot_mask`；**5090** `:78` chat 不走图像入口，本地 400。

### ChatGPT Web 与 Official/Codex：5091–5192

- `chatgpt/bootstrap.rs`：**5091** `:212` 现有站点缓存不能压掉当次 challenge；**5092** `:244` 命中缓存仍处理 `session=fresh`；**5093** `:301` challenge HTML 有对应分类；**5094** `:327` 会话非法 HTML 归会话失败；**5095** `:183` HTML 不完整时合并 payload 缓存的 bootstrap 材料；**5096** `:159` HTML 提取一条 PoW script 与 `c/foo/_` build 标记。
- `chatgpt/catalog/tests.rs`：**5097** `:40` 选定端点仅收预期 Web Bearer、cookie、UA；不带 Codex account id，坏响应拒绝；**5100** `:10` 模型列表保有界且唯一 slug，不以展示名/Codex 标志推导，origin 必须合法。`chatgpt/catalog/tests/session_compat.rs`：**5098** `:76` bootstrap 失败只访问 `/`，报 `stage=bootstrap`，不吐私文；**5099** `:6` 同会话先 bootstrap 再查模型，保 `gpt-5.6-sol` 和认证材料边界。
- `chatgpt/execution/requirements/exchange.rs`：**5101** `:116` required token 不得空/超限，optional 空 `so_token` 可兼容。`chatgpt/execution/requirements/solver/lifecycle_tests.rs`：**5102** `:77` 取消排队任务不调 solver，permit 恢复；**5103** `:24` 取消 caller 后已运行 solver 仍持原输入和 slot，真实结束才释放。
- `chatgpt/execution/requirements/solver/tests.rs`：**5104** `:57` legacy payload 18 项，索引 4 保 UA；**5105** `:70` proof 正例保 `gAAAAAB`，协议错误脱敏；**5106** `:6` saturated/closed 先拒，准备闭包不调用，报 `chatgpt_web_solver_busy`；**5107** `:38` panic 固定 server error，permit 回收；**5108** `:27` worker 不在 Tokio 核心 executor；**5109** `:88` Turnstile 空 key 及 legacy fallback，畸形输入不产 token。
- `chatgpt/execution/tests/body_limits.rs`：以下拒绝用例分别以同一 held-body 夹具证明早于 EOF，不是六条将同一生产分支重复命名。**5110** `:58` bootstrap chunked；**5111** `:33` bootstrap 声明超限；**5112** `:103` 缓冲 conversation 保 HTTP charset；**5113** `:70` conversation chunked；**5114** `:45` conversation 声明超限；**5115** `:122` 上游未释放时已收到 `Paris`，释放后恰一个 DONE；**5116** `:83` prepare 精确字节边界可过；**5117** `:66` prepare chunked；**5118** `:41` prepare 声明超限；**5119** `:62` requirements chunked；**5120** `:37` requirements 声明超限；**5121** `:74` 非成功 stream chunked；**5122** `:49` 非成功 stream 声明超限；**5123** `:78` 2xx 非 SSE chunked；**5124** `:53` 2xx 非 SSE 声明超限。
- `chatgpt/execution/tests.rs`：**5125** `:220` browserless `/f/conversation` 先走 prepare，`Paris`，requirements 不带 conversation 的内部 token；**5126** `:321` 有缓存 Sentinel 即无 preflight，conversation 不添 cookie/origin；**5127** `:420` 动态模式走 backend conversation 保 `Paris`，不带错误阶段的 `x-oai-is` / `x-conduit-token`。
- `chatgpt/execution/tests/failure_context.rs`：**5128** `:57` 403 保 stage/status，到失败路径止，不暴露私有 marker。`chatgpt/execution/tests/requirements_flow.rs`：**5129** `:117` 默认 `PREPARE→FINALIZE→CONVERSATION`，校验阶段 token 和最终 `fixture-so`；**5130** `:210` 显式 legacy `LEGACY→CONVERSATION`；**5131** `:223` 无效 mode 零网络且不回显；**5132** `:180` 缺/坏阶段 token，固定 code 并在原阶段停止，不回显私文；**5133** `:148` 拒绝的阶段不降级、不重试、不进后续阶段。
- `chatgpt/execution/tests/session_compat.rs`：**5134** `:71` bootstrap、requirements、conversation 四次同账户链传播 cookie/device ID；**5135** `:135` bootstrap redirect 报 stage，目标零命中且不泄响应。
- `chatgpt/execution/tests/stream.rs`：**5136** `:129` HTTP 200 challenge 仍 `ServiceUnavailable`、保 provider；**5137** `:141` invalid session 保认证 401；**5138** `:241` MIME 逗号列表拒；**5139** `:251` OWS/quoted 参数仍视为合法 SSE；**5140** `:230` 非法 MIME 参数 token 拒；**5141** `:212` 非法 subtype 后缀拒；**5142** `:223` MIME type 伪前缀拒；**5143** `:107` 200 无 content-type 不 panic，按 non-SSE 错误；**5144** `:112` 204 同样不冒充 SSE；**5145** `:117` non-SSE 诊断不发布上游私文；**5146** `:97` 成功 JSON 对流入口报错；**5147** `:102` 成功纯文本对流入口报错；**5148** `:166` 真 SSE 产生 canonical stream；**5149** `:158` 503 保 server error 与正确 provider。
- `chatgpt/execution/tests/text_compat.rs`：**5150** `:6` buffered/stream 默认走 plain conversation，保正文 `Paris` 和请求模型；**5151** `:67` 显式或缓存 legacy 材料仍可选旧路径。
- `chatgpt/official_api/execution/tests/body_limits.rs`（统一 `assert_limit` 在 `:10`）：**5152** `:65` forced error 超限仍归 Codex provider；**5153** `:52` forced error chunked 超限早拒；**5154** `:48` forced error 声明超限早拒；**5155** `:36` JSON chunked 超限早拒；**5156** `:32` JSON 声明超限早拒；**5157** `:44` nonstream 错误 body chunked 超限早拒；**5158** `:40` 同分支声明超限早拒；**5159** `:60` stream 错误 body chunked 超限；**5160** `:56` stream 错误 body 声明超限。
- `chatgpt/official_api/execution/tests/body_preservation.rs`：**5161** `:64` forced error 保 charset 解析、重试语义；**5162** `:76` forced error body 不可读用既定回退；**5163** `:85` JSON 精确累计边界可读，保 `Paris/fixture-model/stop`；**5164** `:102` JSON 以 UTF-8 解码而不服从冲突 HTTP charset；**5165** `:125` 坏 UTF-8 或 JSON 归固定网络解析错误并标对 provider；**5166** `:215` 真流在 body 结束前可读，保 201、SSE 类型及 `x-fixture-origin`；**5167** `:60` nonstream error 保 charset/retry；**5168** `:72` nonstream error body 不可读保回退；**5169** `:178` Responses JSON 保 `Paris`、usage 与 `call-fixture` 函数调用；**5170** `:68` stream error 保 charset/retry；**5171** `:80` stream error body 不可读保回退；**5172** `:158` 截断 JSON 保 transport 错误而不假装解析成功。
- `chatgpt/official_api/execution/tests/call_flow.rs`：**5173** `:6` 继续应用通用 body 合并，扩展为 7，但模型和 `stream=false` 不被覆盖；**5174** `:23` 父进程验证 child 精确命中一项，child 在 retired CPA 下逐项调 buffered/stream/forced 三路，全部 `cpa_transport_configuration`、listener 零连接。
- `chatgpt/official_api/execution.rs`：**5175** `:363` forced-stream 聚合为 canonical `"Hello there"`；**5176** `:324` 普通非流为 `"Hello there!"`、`gpt-4o`、`stop`；**5177** `:399` streaming 返回可读 HTTP body `"hi"`；**5178** `:290` official context 的 provider、计划和 fixture header；**5179** `:309` Codex context 用 Codex provider 与 backend URL；**5180** `:273` forced accumulate 仅拥有的 payload 可选。
- `chatgpt/official_api/request_plan.rs`：**5181** `:156` Messages ingress 桥到 `https://api.openai.com/v1/responses`；**5182** `:142` Codex 维持 `/backend-api/codex/responses`；**5183** `:132` official chat 为 POST `/v1/chat/completions`；**5184** `:123` ownership 接 official/Codex，拒 DeepSeek。
- `chatgpt/official_api/response.rs`：**5185** `:46` chat 用 OpenAI shape，保文本/stop；**5186** `:63` 不接受只适配 Accio 的结构；**5187** `:25` Responses 优先其独立 shape，保 `"Hello"/gpt-4o`。
- `chatgpt/session/tests.rs`：**5188** `:110` cookie request-local，A/B 不混，更新和上限不截断原保存材料；**5189** `:173` 导入前缀在 HTTPS 才可用，超 header 数不改原 cookie；**5190** `:64` 异 origin/domain 或非法前缀拒且脱敏；**5191** `:43` 同名按 path 分身份，最长优先且 `/backend-apix` 不误中；**5192** `:23` 更新/删除不使持久种子复活，Debug 不泄密。

### Bedrock、通用 call flow 与 Canvas：5193–5252

- `client/bedrock_wire_tests.rs`：**5193** `:142` buffered 发送最终字节才签，剥离私有 body 字段；**5194** `:152` 首个服务收到签名请求，redirect 不携 STS 凭据访问目标；**5195** `:147` streaming 同样校验最终签名字节和字段清理。
- `client/call_flow_tests.rs`：**5196** `:14` 先定格式再构建计划，选 `Messages` 与 `/v1/messages`。`client/call_flow_wire_tests.rs`：**5197** `:143` 非法组合报 `Invalid call_flow`，不到网络或 session 工作；**5198** `:45` buffered/stream passthrough 与 native shortcut 保预期认证 header、请求模型/stream 及正文。
- `client/canvas_browser_part_1.rs`：**5199** `:282` 所有拆分点增量 UTF-8 与整段 lossy 解码相等，尾部缓冲最多 3。`client/canvas_completion_part_3/music_result_tests.rs`：**5200** `:32` legacy 选择仍允许 `video`；**5201** `:19` 普通 Web 音乐拒封面视频和假 audio/video MIME，只拿音频产物。
- `client/canvas_host_generation/http_wire_limits.rs`：**5202** `:75` JSON 转义、form 扩容在写入中限住，正常引号/`&` 可精确回解。`client/canvas_host_generation/http_wire_tests.rs`：**5203** `:61` 外层 2xx 内的 RPC 错误仍失败并脱敏；**5204** `:17` request 保模型及内联 contents、不含 API key，冲突模型拒；**5205** `:40` 必须恰配 RPC 及可解的 generate 内容，错、重复或畸形帧拒。
- `client/canvas_host_generation/http_contract_tests.rs`：**5206** `:86` 浏览器禁用时旧浏览器账户也走宿主 HTTP，两次请求、RPC `q4uTj`、不转私值；**5207** `:123` 宿主 HTTP 错误不可重试，不启动小号浏览器，限定两次；**5208** `:203` bootstrap redirect 后停在第一次请求；**5209** `:230` 全 exchange 共享 deadline，短预算下 <1 秒退出、不重发；**5210** `:156` 不跟 redirect，索引 2 保 `/u/2` 与 `authuser=2`；**5211** `:185` 未知模型或已到期均零请求。
- `client/canvas_host_generation/inputs/tests.rs`：**5212** `:109` OpenAI files/Google PDF 转换内联，不据文件名读取；**5213** `:126` 远程 ID、歧义和无效文档拒；**5214** `:31` 数据 URI 图像保原字节，不转远程文件；**5215** `:82` 限内联媒体数量与编码总字节；**5216** `:12` 音频转 Google inline 而非原样透传 OpenAI；**5217** `:63` 畸形/远程/未支持媒体送出前失败；**5218** `:46` canonical `inlineData` 唯一，保 MIME、bytes 和 video `fps`。
- `client/canvas_host_generation/tests.rs`：**5219** `:212` music/video 不支持时 503，不降级 Web composer 或远端执行器；**5220** `:255` Google PCM 原字节入 WAV/raw，不误用标准 L16 交换端序；**5221** `:184` 保原诊断/code/status，但显式禁止自动 retry/account fallback；**5222** `:95` 只有正确 MIME、非空完整媒体才成功；**5223** `:33` 编辑保内联原始 bytes，无 `fileData` 或 JPEG 重编码；**5224** `:15` 请求保 `"one red square"` 和图像 shape，不夹 API key/model；**5225** `:69` 畸形内联编辑和远程引用不能静默省略；**5226** `:169` 拒不合法模型路径/query，已知 model 可过；**5227** `:125` speech 格式前置校验，PCM 只作 PCM，WAV 有 `RIFF`；**5228** `:47` 不支持的图像模型、选项和 shape 局部拒绝。
- `client/canvas_host_generation/transcription_tests.rs`：**5229** `:38` multipart 标量与 MIME fallback 可用，bytes 不重编；**5230** `:100` 音频大小、远程或非音频输入拒；**5231** `:18` 精确上传 bytes 入内联，保 zh/提示词，不用文件名或 API key；**5232** `:155` 无效输入在浏览器池启动之前失败；**5233** `:66` 拒未实现/歧义选项和不支持模型；**5234** `:124` 必须是最终非思考正文，截断不返回部分文本，且不可重试。
- `client/canvas_official_part_2/http_replay_native.rs`：**5235** `:336` 缺必要 URL 报 `missing url`；**5236** `:279` native replay 替换 query 和 cookie，保图像 artifact 响应并停止，不带旧 SID。
- `client/canvas_stream_generate/image_send_once_tests.rs`：**5237** `:34` 重型生成/edit 每次一发，失败不重试 XSRF 或回浏览器 fetch。`client/canvas_stream_generate/image_once_tests.rs`：**5238** `:57` 已派发状态下任何 fixture 响应均只一发，错误无私密 prompt/token；**5239** `:127` 异 origin 先拒再决定是否送会话材料。
- `client/canvas_stream_generate/image_recovery_tests.rs`：**5240** `:82` accepted 后只读回同 candidate，核 `hNvQHb` 参数与 XSRF，不再次生成。
- `client/canvas_stream_generate/image_recovery_cookie_tests.rs`：**5241** `:134` readback 不复活 deleted seed；**5242** `:139` readback 按 path 且不纳外域 cookie；**5243** `:124` bootstrap 返回的新 cookie 供 readback；**5244** `:129` pending poll 的旋转继续供下一次 readback。
- `client/canvas_stream_generate/image_recovery_failure_tests.rs`：**5245** `:195` 主响应完整时 recovery GET/read 都是 0；**5246** `:139` 缺绑定时同样零 bootstrap/read；**5247** `:175` pending/错 candidate 不成功且共享期限，一次 GET/一次 read 后 `gemini_web_image_read_timeout`；**5248** `:185` 固定上限六次 read；**5249** `:151` 读错不刷新、不跳转、不重试，计数及脱敏断言。
- `client/canvas_stream_generate/image_generation_cookie_tests.rs`：**5250** `:165` generation 删除 cookie 后不重种 seed；**5251** `:172` generation 的 path/异域 cookie 隔离；**5252** `:158` generation cookie rotation 对两种 readback sender 都生效。

### CommandCode、DeepSeek、Grok、Kiro 与 Mistral：5253–5315

- `client/commandcode_fixture.rs`：**5253** `:48` fixture 仅接受合成 key 与精确合成推理目标组合，普通 key 或目标变体不接管。
- `client/deepseek_contract_tests.rs`：**5254** `:24` 拒旧 preset，官方 `/chat/completions` 固定、thinking disabled，stream 位匹配；**5255** `:86` loopback JSON/SSE 正例 `"OK"`/DONE，余额不足为失败。
- `client/grok_oauth_wire_tests.rs`：**5256** `:80` buffered/stream 均一发，固定 Grok OAuth wire、当前 Bearer 与 Gateway UA；**5257** `:135` 307 不跟，后期改计划/认证头在发送边界拒。
- `client/grok_web_pipeline_tests/browser_host.rs`：**5258** `:17` 人工 UI host；保存阶段只允许选中材料/模型 metadata 改动，`save-exit` 验零模型/audit 后写 `saved.json`；完整探针分支另核一次身份 GET、一次 WS、精确模型及审计。
- `client/grok_web_pipeline_tests.rs`：**5259** `:193` buffered 和已见增量的流式失败都不能标 completed；**5260** `:147` Chat/Responses、buffered/SSE 保精确账号、目标模型和未知 usage；**5261** `:227` caller drop 关闭 WS 且只结算取消一次。
- `client/grok_web_pipeline_tests/prepaid/admission.rs`：**5262** `:44` 两个请求竞争只有一个进入，另一 429 `token_balance_exhausted`，已进入者取消只退一次；**5263** `:8` 恰好足够的 token 预授权可进，未知 usage 不伪造，剩余可为 0。
- `client/grok_web_pipeline_tests/prepaid.rs`：**5264** `:16` 已输出 delta 后取消仍退 message 预算，保持请求身份和上游 wire。
- `client/grok_web_pipeline_tests/prepaid/public_tcp.rs`：**5265** `:91` 真 TCP client 断连退 message/token，未出现成功终止；**5266** `:7` 真 TCP 成功产生合成正文与正确终止或 `usage:null`，两种余额各按规则结算；**5267** `:55` TCP 截断不造 DONE/`response.completed`，消息或 token 恢复。
- `client/grok_web_pipeline_tests/prepaid/tokens.rs`：**5268** `:5` buffered 已知用量为 5、未知为 null，真实余额按已知结算或保预留；**5269** `:126` token prepaid 收到增量后取消，余额回 10,000，无伪成功终止；**5270** `:41` 余额不足 429，无 upstream dispatch，失败审计无 token；**5271** `:88` 流式成功按报告用量结算，未知保 reservation。
- `client/grok_web_pipeline_tests/tcp.rs`：**5272** `:121` 真公共 TCP buffered/SSE 成功保未知 usage 与精确账户，WS 三事件形状也有 helper 断言；**5273** `:153` 关闭、畸形和未知 terminal 不标成功或重放；**5274** `:201` 增量后断开可关闭上游，只一次取消且无成功终止。
- `client_debug.rs`：**5275** `:27` Debug 可说明 executor 已配置及 timeout，但不输出其地址/token 或 HTTP client；**5276** `:49` 复制 client 不触发专用 HTTP pool，实际使用后才初始化对应池。
- `client/kiro_api_key_local_tests/browser_fixture.rs`：**5277** `:8` 人工 UI host；必须两个 runtime rebuild，证明保存后存在、清除后消失，精确两次 synthetic 生成，再写 `completed.json`。`client/kiro_api_key_local_tests.rs`：**5278** `:75` 自动本地 TCP 路径保存 key、调用、重启，保 ID/revision/余额及脱敏。
- `client/kiro_api_key_pipeline_failures.rs`：**5279** `:5` 空 eventstream 不产 completed，审计失败/无 token；**5280** `:39` HTTP 失败不重试、不 refresh 或 fallback，保原失败审计；**5281** `:87` 错公网 key 401，attempts=0 且不吐合成 key；**5282** `:108` 未支持 controls 返回 400、零 attempt。
- `client/kiro_api_key_pipeline_integrity.rs`：**5283** `:102` 有损工具历史或远程图像返回 400，零 attempt、不泄结果；**5284** `:5` 畸形/未闭合工具事件不成功，失败审计无 token，仍只走预期 wire。
- `client/kiro_api_key_pipeline_tests.rs`：**5285** `:199` 三种公共入口 × JSON/SSE 通过真 pipeline 对合成 eventstream，检查正文、审计身份/终止和 wire。`client/kiro_api_key_pipeline_streams.rs`：**5286** `:58` SSE drop 释放连接、`cancelled`，账户失败计数仍 0；**5287** `:5` 晚到坏帧不能出成功终止/usage，失败审计无 token。`client/kiro_api_key_pipeline_tools.rs`：**5288** `:33` 工具、图像及下一轮 tool results 在真实 sender wire 和回包中检查，不只 pack 单测。
- `client/kiro_api_key_tests.rs`：**5289** `:90` 函数工具和图像复用有界 pack，原生图片 bytes 保留，`KIRO_CLI` 非 IDE；**5290** `:31` 转发身份不能覆盖 key header，固定 content type，无 cookie/KiroIDE UA；**5291** `:16` 官方 us-east-1 target、`KIRO_CLI`、精确模型，无 `profileArn`；**5292** `:51` 产品绑定拒 legacy/generic executor；**5293** `:69` 未知 wire、reasoning/forced tools 及超长模型直接拒。
- `client/kiro_api_key_wire_tests.rs`：**5294** `:144` Messages/Responses 输出保 `claude-opus-contract` 不换成兼容别名；**5295** `:123` 最后 sender 拒迟改计划；**5296** `:8` buffered/stream 使用 static key、CLI wire、精确 model，每次只一请求；**5297** `:82` redirect、JSON 伪成功、认证错误都只有一次且失败。
- `client/kiro_oauth_local_tests/browser_fixture.rs`：**5298** `:7` 人工 UI host，经两次 runtime rebuild 对比同 credential/profile 与材料清除，合成 OIDC 恰 3 次、上游生成恰 2 次。
- `client/kiro_oauth_local_tests/failures.rs`：**5299** `:6` 真 TCP HTTP/晚流错误只有一次 wire、不泄密，审计 failed/无 token，余额恢复 10；**5300** `:91` 丢已见增量的流，审计 cancelled/无 token，余额恢复 10，账号健康失败数不变。
- `client/kiro_oauth_local_tests/flow.rs`：**5301** `:5` 合成登录后走三协议、两种响应模式；重启 keep 保 ID 和旧材料，clear 后不再发且 ID 不改。
- `client/kiro_oauth_local_tests/integrity.rs`：**5302** `:83` 三入口 JSON/SSE 共六次，两个空参数工具均一致为 `{}`，校验 ID、arguments 与终止；**5303** `:6` 畸形 eventstream 公共入口均失败、无终止/replay，余额恢复 10。
- `client/kiro_transport_tests.rs`：**5304** `:67` final profiled sender 按原 307 返回，redirect 目标零命中。
- `client/mistral_contract_tests.rs`：**5305** `:224` 只部署可供 CLI 比对的 loopback host，写 `gateway-address`，**本体无请求断言且忽略 100 秒 timeout/server 结果**；**5306** `:26` registry 拒旧 preset，固定官方 chat URL、模型/stream/token；**5307** `:188` 读取外部捕获请求，经 IPv4 loopback proxy 和专用 CA 回放，要求 stream 和 `[DONE]`；**5308** `:113` affinity 从有效 root/child session 声明选取，不误用于其他目标；**5309** `:78` 原样保显式 `stream_options`；**5310** `:90` Vibe Responses 转官方 Chat 结构，不转发 Responses-only 参数；**5311** `:262` 非官方 base 不附 Vibe UA；**5312** `:317` loopback JSON/SSE 成功保 `"OK"`/DONE，认证错误不算成功。
- `client/native_compact_tests.rs`：**5313** `:12` opaque items 保留，目标 `/v1/responses/compact`，按约定映射模型/说明/service tier，不注入生成字段；**5314** `:55` 真 TCP 保 raw body、重复 query `x=1&x=2`，只换选中认证，响应扩展保留；**5315** `:100` 无 call ID 的孤立 `function_call_output` 归一成 user message。

### 门槛、假绿与优化候选

- **人工 fixture 共 5 项。** 5258、5277、5298 是需要独立 UI 会话和显式 root 的 `#[ignore]`；5305、5307 是 Mistral 人工 CLI 比对，依赖 `MISTRAL_WIRE_*`。均不能从默认基线“通过”推断已手测。5258 的 `save-exit` 明确只出 `saved.json`，零网络及零审计，不能冒充精确探针通过；其 `stop` 明确 panic（`browser_host.rs:144–170`）。5277、5298 的完成路径有两次重启及调用计数，不是缺环境空返回。
- **5305 是最明确的假绿风险。** `client/mistral_contract_tests.rs:224–258` 将 `timeout(... axum::serve(...))` 结果丢弃；CLI 没接入、零请求或启动后服务错误都不足以令它失败。它应归为“手测宿主”，不能当独立通过项；若仍希望它作为验收，用显式完成握手加请求/结果计数。5307 只在客户端校验使用 loopback proxy（`:206–218`），不自动证明代理本身不转发，更不代替 5312 固定回归。
- **两个容易误报的 `return`。** 5174 是父子同测试的环境隔离，父进程检查退出码和 `"1 passed; 0 failed"` 后才返回（`call_flow.rs:23–64`）。5115 的 `return` 在内部 future 找到 `Paris` 后才走，找不到会 panic，随后还验恰一个 DONE（`body_limits.rs:153–178`）。两者不是环境缺失假绿。
- **编译 cfg 与 loopback 分开统计。** `client.rs:460` 是 Grok Web feature 门；`:491–501` 多个 Kiro 官方线路模块带 `line-kiro-official-vendor-api`，按模块实际声明区分，不能一律归入默认测试。`:506` 是 Mistral 官方线路 feature 门。Bedrock、Canvas 宿主 HTTP、ChatGPT body/stream、Grok/Kiro 公共 TCP 均有本地协议夹具；不把“真的跑 sender/router”改写成“真实供应商实网调用”。
- **可以改进维护性，未证明可删或提速。** 5040/5042/5043/5046 是文件存在断言，可选共享表驱动，但不能代替脚本执行。5110–5124、5152–5172 已复用 helper，声明长度、累计长度、charset、错误体、真实未 EOF 的语义各异；不建议只凭相似名称减覆盖。Grok 5264/5269/5274 区别在 message/token 和 router 调用/真实公共 TCP 边界，留相同断言 helper 比合并语义更稳妥。本批未找到证据足以判定某个自动生产合同已废弃。

## 记录 90

静态核阅 Rust 根库 `gateway` 基线 #5316–5595。编号按基线 JSON 的原始键序；以下路径相对于 `src/upstream/`，Suno 迁移部分另标。`编号@行` 指测试入口；对仅调用异步 helper 的入口，以下同时说明实际断言所在的位置或已核范围。本轮未运行测试、浏览器、构建或真实上游请求。

## 门槛与优化候选

- 明确 `#[ignore]` 的浏览器 fixture：#5370 `client/qwen_web_pipeline_tests/browser_host.rs:15`，#5446 `client/tests/lumalabs_probe/browser_host.rs:6`，#5480 `client/tests/suno_probe/browser_host.rs:7`，#5501 `client/tests/udio_probe/browser_host.rs:6`，#5519 `client/vertex_express_local_tests/browser_fixture.rs:7`，#5545 `client/vertex_oauth_local_tests/browser_fixture.rs:5`。需新 fixture 根及独立浏览器；这些隔离 host 不代表真实供应商通过。#5451 `client/tests/provider_input.rs:46–59` 是需 `OPENAI_API_KEY`、会发真请求的 opt-in；#5585 `flow_web/live_tests.rs:10–19` 要 `FLOW_WEB_LIVE_READONLY=1`、明确临时根与 Google 手工登录。
- **明确固定耗时，尚无等价替代证明：** #5323 `client/qwen_workspace_tests.rs:101` 等 300 ms 未收到 redirect trap 连接；#5324 `client/native_codex_recovery_tests.rs:44` 等 150 ms 未接受重放；#5366 `client/qwen_pipeline_stream_tests.rs:124` 等 150 ms 证明真实 HTTP 响应仍未提前终结。前两项可评估在已确认生产任务退出、transport 已退休后以连接计数替代，但仅缩短窗口不等价；第三项另有 HTTP EOF 契约，不应拿纯 in-process 取消用例替掉。
- **可比较重复 fixture，而非重复契约：** #5355/#5356 共用 `qwen_pipeline_tests.rs:153–197`，共同命中同一 Chat 上游 wire，但公开 Chat 与 Responses 的对象、终态和 cache 字段不同；#5375/#5376 共用 `prepaid/overage.rs:18–96`，只有负债分支验证二次拒绝与余额仍 `-1`；#5387–5389 与 #5390–5392 有相似账务断言，但后组有真实公开 TCP 的分块、断连和 EOF 行为。未证任何一例可直接删除或跳过。15–30 分钟等 host timeout 是 opt-in 上限，不是默认固定耗时。

## #5316–5412：原生传输、Perplexity、Qwen、执行器策略

| 来源 | 逐例证据 |
|---|---|
| `client/native_compact_tests.rs`；`client/native_codex_profile_tests.rs` | 5316@44 compact 拒不兼容 transport/stream；5317@65 SDK stream 转 `text/event-stream`，保留选中 Bearer/调用会话 ID；5318@91 保留 native 或 operator 显式 `Accept`；5319@109 SDK envelope 须显式，不隐式生成 session header；5320@73 校验 SDK identity 的实际头顺序。 |
| `client/qwen_workspace_tests.rs`；`client/native_codex_recovery_tests.rs` | 5321@38 compact 返回 `Compact requires`；5322@13 不符合 native Codex 资格、compact plan 拒绝；5323@67 真 sender 用 Bearer/Chat，redirect trap 在 300ms 窗内无连接；5324@33 发送失败标 `phase=delivery_unknown`，在等待窗内无第二次 accept，不重放业务请求。 |
| `client/native_codex_tests.rs` | 5325@8 Agnes 错派不能进 native network；5326@44 plan body 对照含角色/session 的完整 `raw`；5327@24 虽声明强制 streaming 偏好，native 流不落 aggregation；5328@295 实际请求有可选 Codex metadata 和选中 Bearer，不把内部 controls 前传；5329@172 对照真实字节/query/identity/header order、保留 `future_reply`；5330@97 create/compact 捕获请求中重放 arguments 字符串化，并保留 `future_reply`。 |
| `client/native_websocket_proxy_tests.rs`；`client/native_websocket_handshake.rs`；`client/native_websocket_transport_tests.rs`；`client/native_session_bootstrap.rs`；`client/native_session.rs` | 5331@5 精确 `CONNECT [::1]:443`、代理认证及后续 `next` 字节；5332@28 拒代理拒绝/超长 header；5333@51 `NO_PROXY` 及代理 URI/认证；5334@56 握手接管 authority、nonce，保持 application 头顺序及选中 Bearer；5335@19 压缩上下文跨消息仍可还原原文；5336@41 压缩超限或未协商压缩均失败；5337@91 仅完整 2xx settings 可用；5338@140 仅 Bearer account 符合 session 资格。 |
| `client/perplexity_contract_tests.rs`；`client/perplexity_web_dispatch_tests.rs`；`client/perplexity_web_snapshot_tests.rs` | 5339@24 official preset/profile 与 `/v1/sonar`；5340@85 实际 JSON/SSE 与 unauthorized；5341@63 聚合保留来源、不造 usage、不泄私有 followup；5342@86 原始/非支持入口返回专用 code；5343@28 alias 走解析后的 `turbo`，不信任 caller auth，返回合成答案/一项来源；5344@5 终态前可见 native snapshot，不先发标准 text。 |
| `client/perplexity_web_pipeline_failure_tests.rs`；`client/perplexity_web_live_pipeline_tests.rs`；`client/perplexity_web_pipeline_tests.rs`；`client/perplexity_web_workflow_pipeline_tests.rs` | 5345@5→8 无授权/不支持入口不访问上游；5346@49→52 auth/限流/不完整分别固定 code、脱敏、单 audit/无重试；5347@75→78 buffered/aggregation 取消前 permit 活跃、源未关，取消后释放并记 cancelled；5348@192→195 HTTP headers 已发后失败中断 body，保留临时文本、不出标准成功；5349@113→116 四个有序 snapshot，可重写/清空，标准输出只投影最终答案及来源；5350@254→257 终态前可见 snapshot，drop 后关源/释放 permit/审计 cancelled；5351@6→9 schematized 不待 socket EOF 可完成；5352@167→170 Chat/Responses 缓冲或聚合皆保留答案、来源和各自终帧，不泄 followup；5353@6→10 workflow 不待 socket EOF，输出 `蓝色纸船`。 |
| `client/qwen_pipeline_cancellation_tests.rs`；`client/qwen_pipeline_tests.rs`；`client/qwen_pipeline_response_tests.rs` | 5354@5→8 buffered 最外层 drop 后释放活跃 permit，准确 audit 不伪造 usage/health；5355@147、5356@140→153–197 共用一次准确 workspace-B/Bearer/chat wire，公开 Chat vs Responses 各核自己的 cache 字段，审计 prompt 8/completion 2/cache 3，仅 exact 模型健康有变；5357@34→40–62 chunked oversize 专用 `upstream_body_too_large`；5358@4→40–62 200 body 含 `error` 不成功；5359@82→85 本地代理能拦缺 seam 的 HTTPS CONNECT（1 次尝试，0 inference calls），是夹具护栏；5360@25→40–62 空 message 无效；5361@68→71 401/零上游尝试；5362@155→158 无效 UTF-8/JSON 无 body 回显、固定 code、不完成；5363@13→40–62 缺 `finish_reason` 不成功；5364@98→101 tools/length/filter 正常终态语义，核工具输出与 usage。 |
| `client/qwen_pipeline_stream_tests.rs` | 5365@8→11 两种入口保中文 UTF-8、终帧及缓存 usage；5366@99→102 150ms 确认真实响应仍开放，drop 前无完成/`[DONE]`，后审计 cancelled；5367@168→171 首帧错脱敏、准确 failed audit/无重试；5368@199→202 tool/length/filter 保完整输出及正确 finish reason；5369@49→52 已发 `VISIBLE` 不丢，截断/后置错误不泄私密、不得完成。 |
| `client/qwen_web_pipeline_tests/browser_host.rs`；`prepaid/admission.rs`；`prepaid/concurrent_usage.rs`；`prepaid/mixed_outcome.rs`；`prepaid/overage.rs` | 5370@16 opt-in 专用浏览器 host；5371@45→48 并发只准一笔、另一笔 429 `token_balance_exhausted`，取消仅退款一次；5372@8→11 刚好可预留时允许，即使实际 usage 未知且输出 usage null；5373@5→8 两个正常 200 同时预留，后累计超额为 `-10002` 并挡下一次；5374@6→9 成功与取消两种完成顺序均保留成功 usage；5375@12→18–96 实际 10001、余额 `-1`，下一次 429、failed audit 无 token、无额外上游；5376@5→18–67 实际 101 高于估计，仍按实际扣，核 rail/模型/完整 usage。 |
| `client/qwen_web_pipeline_tests/prepaid/public_tcp.rs`；`prepaid.rs`；`prepaid/recovery.rs`；`prepaid/tokens.rs` | 5377@85→88 真实 TCP 增量后断连，消息或 token 退款，不产生完成；5378@7→10 TCP 成功，消息或按 5 tokens 结算，余额 9995；5379@49→52 TCP 截断不成功、不发终帧，token 回到 10000；5380@67→70 in-process 增量后取消、只退款；5381@22→25 有/无 usage 均扣一条消息，无 usage 保 null；5382@6→9 补额先还债再恢复准入，终有 completed 2/failed 3、实际 10001 token 审计；5383@5→8 buffered token 有实际 5 或未知，核预留及结算；5384@130→133 token 流增量取消，先预留、后退款；5385@44→47 余额不足 429、零上游且余额不变；5386@91→94 stream 成功按已知实用量或保留未知预留。 |
| `client/qwen_web_pipeline_tests.rs`；`client/qwen_web_pipeline_tests/tcp.rs` | 5387@207→210 缓冲/部分流失败不出终态、单审计未完成；5388@147→150 两种协议、输出模式及 known/unknown usage，准确账户；5389@241→244 caller drop 单结算、关 body、不记 completed；5390@107→110 TCP 各模式成功并按准确账户/usage；5391@191→194 TCP 增量后断连关上游、结算一次；5392@151→154 TCP 真实截断非 200/no terminal/no replay。 |
| `client/sensenova_fixture.rs`；`client/streaming/cline_fingerprint.rs`；`client/streaming/mistral_vibe_wire.rs` | 5393@147 只准专用 fixture DB/Redis、拒服务默认端口；5394@126 只准字面 loopback 及限定标识合成 key；5395@95 指纹按最终 target/显式选择，验证 `x-task-id`；5396@137 仅四个出站头、保 `x-affinity`/编码；5397@157 精确紧凑、有序 ASCII JSON，Unicode 转义后可无损解回。 |
| `client/tests/browser_executor.rs`；`client/tests/browser_executor_media.rs` | 5398@194 disabled 配远端坏 JSON→503 `browser_executor_required_failed`；5399@140 同 policy 非成功 HTTP→同 code；5400@88 同 policy 无法连接→`browser_executor_required_unavailable`；5401@45 disabled 无远端地址→`request_time_browser_forbidden`；5402@143 Gemini media 连接失败 abort/nonretry；5403@105 Gemini media 远端失败 abort/nonretry、不泄原始响应；5404@164 redirect 只命中一次；5405@210 Gemini text/其他 provider 仍可回落本地；5406@13 明示不兼容 media 策略本地拒绝 `gemini_web_media_execution_policy_unsupported`；5407@48 普通 web image 解码失败不换账号；5408@30 timeout 计算覆盖 worker budget，默认 120 秒输入对应 140 秒，**不是等待 140 秒**；5409@169 remote-only 坏 JSON→503 failed；5410@111 remote-only 非成功 HTTP→503 failed；5411@65 remote-only 无法连接→503 unavailable；5412@7 remote-only 未配 base URL→503 unavailable。 |

## #5413–5517：供应商实际 wire、媒体与探测

| 来源 | 逐例证据 |
|---|---|
| `client/cloudflare_wire_tests.rs`；`client/cloudflare_wire_tests/guarded_chat.rs`；`client/cloudflare_wire_tests/public_route.rs` | 5413@74 实际 Chat/SSE/Responses/embeddings 走选中账号 token；5414@124 拒不支持的 Responses stream/model 与后置 destination mutation；5415@272 保 HTTP status 与 `upstream_retry_after_ms=3000`；5416@232 guard denial 专用 code/零 inference；5417@134 native tool JSON/分片 SSE 两轮，`tool_calls` finish；5418@263→170–241 明示授权 backup 时才调用备份，核各级次数、响应与 audit 账户；5419@274 discovery 不构成 fallback 授权，三个拒绝分支 503 `provider_fallback_not_authorized`；5420@252 WorkersOnly 低用量正常，其余保暂停/无数据/限流语义，不跑 backup。 |
| `client/tests/continuation.rs`；`client/tests/fallback.rs`；`client/tests/kiro_oauth_runtime.rs` | 5421@4 video 只在 locator 点 handoff、music 不交接；5422@21 image/edit 保持原 owner 待资产；5423@38 读已完成 locator 的 conversation/续接字段；5424@81 缺字段或不安全路径为 400 `invalid_gemini_canvas_video_continuation`；5425@57 auth/session/followup 缺失可图像回落浏览器；5426@39 legacy direct HTTP 仅 payload 有 key 才保留；5427@4 优先 harvested keys、核候选顺序；5428@10 真 sender 保准确 model/profile，不附 key type；5429@124 最终发送前挡后置 profile/destination/body 篡改；5430@90 HTTP 失败 terminal/abort、不泄 provider body。 |
| `client/tests/lumalabs_executor.rs`；`client/tests/lumalabs_pipeline.rs` | 5431@129 远端成功后的解析错误仍是 `lumalabs_task_result_invalid`/原 provider/abort；5432@48 未配远端保明示 local；5433@16 不确定远端失败 abort、不可本地生成；5434@161 chunked metadata 边界 128 KiB；5435@66 连接失败 abort；5436@84 redirect 仅一次；5437@163 asset 读取消后 cancelled、消息余额 1→2、源释放；5438@83 HTML/损坏/MIME/HTTP/体积失败脱敏且退款、不重放；5439@185 格式非法 400、远端零调用；5440@133 不安全目标返回 `lumalabs_asset_target`、不下载/不重放；5441@38 URL/base64 对照验证的真实字节、仅一次结算；5442@13 task 公共取回要原完成上下文，否则失败、不碰资产。 |
| `client/tests/lumalabs_probe/boundaries.rs`；`client/tests/lumalabs_probe/browser_host.rs`；`client/tests/lumalabs_probe.rs`；`client/tests/lumalabs_probe/management.rs` | 5443@78 asset wait 取消关源、审计 cancelled、model state 空且余额 2；5444@5 隐式探测/参数覆盖 unsupported；5445@43 成败均保持既有模型状态，失败 `FailureNotPenalized`、不泄私密；5446@7 opt-in 正常主 UI 供测试 host；5447@80 已验 1 图仍因模型绑定未知/扣额未知标 unsupported，非健康成功；5448@10 管理 exact 账号、成功中立、失败不罚；5449@63 未确认/外来/批量按权限返回，远端零调用。 |
| `client/mimo_wire_tests.rs`；`client/tests/provider_input.rs`；`client/river_wire_tests.rs` | 5450@11 MiMo 上游模型、选中 `x-api-key`、`anthropic-version=2023-06-01`；5451@47 真实 OpenAI 成功（明确忽略，未执行）；5452@5 Suno image input 400 `unsupported_suno_image_inputs`；5453@24 Suno 多输出 400 `unsupported_suno_video_count`；5454@38 River Chat/Responses JSON/SSE 新流及准确 key；5455@121 精确注册/feature 归属、不凭品牌子串；5456@151 同目的地 `keep` 成功、换目的地拒绝。 |
| `client/tests/suno_executor.rs` | 5457@151 未知模型/未实现 options 不 dispatch；5458@100 旧 endpoint 或 redirect abort，legacy 调用 0；5459@79 binding receipt 缺失或错位 `suno_browser_model_mismatch`、单次；5460@52 精确 `/v1/internal/browser-executor/suno-bound-v1/execute`、`chirp-auk`；5461@23 不确定发送和远端返回均不许本地重放。 |
| **`src/provider_runtime/suno_media_probe/failure_tests.rs`；`management_tests.rs`；`tests.rs`** | **基线仍用旧 upstream 模块键，当前已迁到这三份文件。** 5462@5 asset/challenge/不完整音频 failed、无答/不泄密、不恢复健康、额度 2；5463@109 分别在 challenge/generation/audio drop，仅已开始阶段调用，cancelled/无惩罚；5464@129 原 deadline 504、仅三次调用、failed、无扣费/脱离生成；5465@85 操作参数/模型/legacy flow 不支持、peer 零请求；5466@47 grant/origin/account/成本/参数越界被拒、余额不变且零网络；5467@8 管理 exact 账号 passed、assessment null、closed 音乐审计；5468@80 保存/临时/命名/默认/自动 text 计划均 unsupported、零调用；5469@138 默认及显式 text 不生成/不取资产；5470@88 exact 账号验证两首 MP3、扣额未知、completed 审计；5471@165 音乐请求新增契约要求显式临时成本与准确账号，拒不合法配置。 |
| `client/tests/suno_pipeline/remote.rs`；`client/tests/suno_pipeline.rs`；`client/tests/suno_probe/browser_failures.rs`；`client/tests/suno_probe/browser_host.rs`；`client/tests/suno_probe.rs` | 5472@8 远端浏览器结果须过同音频 gate，不合格 `suno_asset_type`；5473@13 真音频 completed 和明示 pending 正常，不伪造 usage、一次结算；5474@69 读音频期间 drop 取消归原 owner、退原预留；5475@36 第二资产失败 `suno_asset_http`、整笔退款不返回部分成功；5476@31 所有 MP3 均验证才成功或恢复健康；5477@64 executor 或各 MP3 阶段 drop cancelled、无 failure count、返额度；5478@84 grant/origin/成本保护仍在，零上游；5479@7 缺 binding/pending/远端错一律 failed、无资产下载/重放；5480@8 opt-in 主 UI host；5481@153 exact alias/账号、两首验证通过，扣额未知。 |
| `client/together_wire_tests.rs`；`client/tests/udio_assets.rs` | 5482@57 Together Bearer、无默认 model、Chat native tools/SSE、严格 origin；5483@152 拒非法 target/后置 policy 变更、错误 400 不露 key；5484@144 base64 确认 PNG/JPEG 的实际 MIME/字节，匿名一次 fetch；5485@223 chunked 解码大小受限、单次；5486@204 502 远端 HTTP/redirect 不跟随不重新生成；5487@180 坏内容不伪造 JPEG；5488@103 private target 不读取/发布，零 asset calls；5489@238 拒不安全 scheme/port/userinfo；5490@129 URL 模式保 metadata 不下载。 |
| `client/tests/udio_executor.rs`；`client/tests/udio_pipeline.rs` | 5491@133 成功响应后的解析错误保持 Udio owner/code/abort；5492@158 远端不确定不本地回放；5493@49 连接失败不本地回退；5494@18 各 media 的 HTTP/decode/business 均 abort；5495@68 redirect 仅一次；5496@114 没远端地址才保留允许的 local 策略；5497@107 caller drop cancelled、关源、额度 1→2；5498@18 completed/pending metadata 各保同一模型，按契约一次结算且不捏造 usage；5499@49 model override 400、不外露 foreign 值、不 submit/换账号/fallback；5500@82 不确定/不合法结果 failed、无私密、退款及 no replay。 |
| `client/tests/udio_probe/browser_host.rs`；`client/tests/udio_probe/management.rs`；`client/tests/udio_probe.rs` | 5501@7 opt-in UI host；5502@46 未获授权/扣额未确认/外部账号提交前拒绝；5503@8 exact 账号只返回中性 task summary、无 audio assessment；5504@91 终态已确认但未验音频/扣额未知，unsupported 而非健康成功；5505@178 cancelled、模型状态空、余额 2/no replay；5506@137 默认 text/参数覆盖 unsupported、零生成；5507@159 partial/pending/uncertain failed、不泄密/不取音频/不回放；5508@194 正常 task 不修复既有受保护健康状态；5509@243 错 audience/flow/model 均不支持、零调用。 |
| `client/tests/udio_results.rs`；`client/zenmux_wire_tests.rs` | 5510@8 取回只用保存的 cookie/UA/origin，caller 头不能换账号；5511@109 根据提交顺序还原 `one,two`、不 fetch 资产；5512@98 no-wait 即使缺歌也保原 ID/pending；5513@86 默认等待拒 pending；5514@72 拒 finished 但 failed song；5515@60 拒 foreign song；5516@48 拒 partial 假 complete；5517@44 ZenMux 合同、无默认 model/Responses，核 Chat JSON/tools/SSE 及错误映射。 |

## #5518–5595：Vertex Express/OAuth 与其他边界

| 来源 | 逐例证据 |
|---|---|
| `client/vertex_express_future_tests.rs`；`client/vertex_express_local_tests/browser_fixture.rs`；`client/vertex_express_local_tests.rs` | 5518@7 buffered/streaming future 尺寸均不超过两个 `usize`；5519@8 opt-in 浏览器 fixture；5520@58 TCP save/call/rebuild 保留 key 身份/余额，上限 90 秒，并非固定等待。 |
| `client/vertex_express_pipeline_failures.rs`；`client/vertex_express_pipeline_preview.rs` | 5521@163 已报告 5 tokens 正常预付结算；5522@116 聚合未结束时 drop 关闭源、cancelled 并返预留；5523@71 HTTP 错、redirect/私密 body 不透传、failed/退款；5524@5 截断/畸形不出三协议成功终态，不泄 key/body、不计费；5525@80 preview 分片参数 drop，cancelled，余额 1→2、一次；5526@54 不完整/冲突参数 502、无私密/终帧、不扣；5527@142 选项非法 400、failed、无网络/扣款；5528@28 三协议显式 preview 开关正确传递、成功审计；5529@103 三协议完整工具调用往返、两个不同 ID 并结算。 |
| `client/vertex_express_pipeline_signed_failures.rs`；`client/vertex_express_pipeline_signed.rs`；`client/vertex_express_pipeline_tools.rs` | 5530@199 filtered 仍可记真实 5 tokens，却不暴露可执行 tool/状态；5531@54 历史错配 400 `vertex_express_invalid_signed_history`、无私料/no send；5532@176 非法上游状态 502，无秘密/终帧、failed、余额 2；5533@3 raw state 不能绕 typed history、400；5534@137 Responses 被忽略内容不能替换 typed history，合法对照 200/合成答案；5535@69 三协议 JSON/SSE typed turn 有六 parts，往返并结算；5536@162 filtered 不透 blocked text/tool，输出合适 refusal 而非自然结束；5537@229 非法生成 502、无终帧/泄漏/no replay/不扣；5538@112 三协议 JSON/SSE 两工具及往返、无 key；5539@254 未知 tool result 400 `vertex_express_invalid_tool_history`，发送前 failed/退款。 |
| `client/vertex_express_pipeline_tests.rs`；`client/vertex_express_wire_tests.rs` | 5540@229 三协议真实 tool seam/合成上游中，核答案、各自终态、预付扣减与实际 usage 持久化；5541@107 媒体 JSON/二进制/非法 model 前置拒绝，另核 `invalid_vertex_express_api_key`；5542@155 多 candidate 在配额消耗前拒绝、peer 零调用；5543@19 buffered/aggregation 共用准确 key/path/body，真实 usage；5544@80 真 sender 不跟随 redirect 或自行重试，源恰一次。 |
| `client/vertex_oauth_local_tests/browser_fixture.rs`；`client/vertex_oauth_local_tests/flow.rs`；`client/vertex_oauth_pipeline_tests/failures.rs`；`preview.rs` | 5545@6 opt-in UI host；5546@6 localhost authorize/refresh/reauthorize/rebuild，timeout 上限 120 秒；5547@85 即使曾见 finish 也要验证 EOF，body timeout 无假答案、failed/no replay；5548@48 HTTP 错分级、不泄 ACCESS/PRIVATE、failed/退款；5549@4 坏 stream 无各协议终帧不计费、脱敏；5550@85 preview 部分源取消，余额 1→2、单次；5551@56 选项错 400、failed、无网络/扣款；5552@29 三协议验证 `streamFunctionCallArguments` 连同 `allowedFunctionNames:["lookup"]`、两个不同 ID 和结算。 |
| `client/vertex_oauth_pipeline_tests/settlement.rs`；`signed/failures.rs`；`signed.rs`；`tools.rs`；`client/vertex_oauth_pipeline_tests.rs` | 5553@82 三协议 drop 关源/退款/审计 cancelled；5554@39 缺 total 保未知而非人工计 0；5555@4 保供应商报告 total=0 与 cache；5556@118 filtered 不出可执行调用和签名状态，但保真实 5 tokens；5557@94 坏上游状态/tool 502，私料/终帧不出、余额 2、准确一次 wire；5558@4 错/跨产品历史 400 正确 code、失败且不扣；5559@72 raw state 400 且 peer 零访问；5560@85 三协议 JSON/SSE 核 typed material 顺序和状态/账务、不露 ACCESS；5561@96 两轮两个 `call_vertex_oauth_` 独特 ID 与原 Unicode/nested args、结算；5562@125 未知 tool result 400 `vertex_oauth_invalid_tool_history`、发送前拒且退款；5563@77 三协议答案/终态、消息余额及 usage 审计。 |
| `client/vertex_oauth_wire_tests.rs`；`client/xai_contract_tests.rs` | 5564@15 所有 target class 的 buffered/SSE 使用当前 Bearer 与对应 quota，单次调用；5565@83 legacy auth token/切协议在网络前拒，零调用；5566@37 xAI 只认合规 preset/profile 与官方 URL；5567@123 Chat/Responses JSON/SSE 和 auth error 的实际 wire。 |
| `cloudflare_neuron_guard/tests.rs`；`cohere_chat_official_api_common.rs` | 5568@59 同 account 跨 token 共用阈值 cache、窗口以 UTC 午夜计；5569@6 坏/缺数据 `None`，明确空 totals 才 `Some(0.0)`；5570@28 阈值在 UTC reset 前继续拒，local/nonretry；5571@164 默认 `/v2/chat` 及 surface plan；5572@184 Responses 长度归 `max_tokens:32`，不发 `max_output_tokens`，保持 stream；5573@54 原生 SSE 聚合 `OK`、嵌套 token/stop；5574@176 Cohere compatible URL/body、长度字段标准化。 |
| `common.rs`；`console_browser_interaction.rs`；`console_browser_workspace_tests.rs`；`cpa_transport.rs`；`custom_http_request_plan.rs` | 5575@198 raw body 优先，仍保 POST/path；5576@151 保 query/header/JSON body；5577@237 分辨真实 SSE 与缓冲 plan；5578@63 只有 pending 阶段接受一次明确验证；5579@85 拒未知/超长 worker metadata，workspace 可清；5580@99 并发 consent/cleanup 不重建目录；5581@40 early return 后 drop 回收文件，25ms polling/6s 上限；5582@4 唯一 owned temp、不碰邻居；5583@35 默认 Rust，拒 retired `go` 和未知 mode；5584@90 base URL 原样。 |
| `flow_web/live_tests.rs`；`flow_web/tests.rs`；`flowmusic_session.rs`；`gemini/api/execution.rs` | 5585@11 真实只读认证 opt-in，未执行；5586@116 bootstrap/credits 匹配本 RPC，核 sid/at/form；5587@13 cookie 指定范围、大小及错误脱敏；5588@59 轮换保 path/deletion；5589@168 缺 fresh proof 在网络/浏览器前 fail closed，`flow_web_fresh_proof_unavailable`/abort/no retry；5590@210 一般 flags 保留但 transport 仍 HTTPS-only；5591@199 外部 origin 在装载凭证前拒 `flow_web_origin_invalid`；5592@123 管理材料按 provider/schema/限定大小，不等价 browser state；5593@215 fake SSE bridge 只准 official adapter/支持 endpoint；5594@208 识别 legacy/modular official、拒 generic；5595@235 构出 stream/nonstream 两套 context，stream 用 `:streamGenerateContent`。 |

上表按入口和主要断言记录，不是逐个 fixture 参数的穷举；#5325、#5489 及部分管理/browser helper 的完整分支未展开到每个字段。以上只能作覆盖归属与优化预筛，不能据此宣布等价、提速或验收通过。
