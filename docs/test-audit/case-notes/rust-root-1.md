# rust-root-1：用例断言索引

未标记改动的契约默认保留。这里记录静态审阅的实际断言和改进候选；最终采用的改动与运行状态见上一级台账。局部旧行号按审阅基线定位，不能据此认定候选已落盘或用例已在运行环境执行。

## 记录 110

以下是 Rust 根库清单缺失的 **236 例源码静态回执**。编号对应 `target/test-audit/rust-workspace-baseline.json` 中 `rust-suites.gateway.testcases` 原始 JSON 键顺序，从 1 起算；`@` 后是本轮工作树的函数声明行。已有旧回执的 61 例不重复。未改文件、未执行测试或构建；本地替身断言不代表真实上游联调。

### #1–67（略过已有的 #50–53）

- `src/access_balance/quota_tests.rs`：#1@35 切额度模式不清历史用量/周期，剩余消息 16，状态 `suspended`；#2@12 拒非法模式、限额和溢出，合法零消息与最大安全整数可验证；#3@54 拒未跟踪用量时直接切付费模式，保留允许的初始化及退出路径。
- `src/account_concurrency/tests.rs`：#4@54 取消的等待者不抢槽，重试正常、退出后活跃数归零；#5@74 第四请求在前三槽满时不达假上游，释放后才到达；#6@9 未配置返回 `None`、合法值保留、非法拒绝；#7@178 PG 协调辅助过滤本地持有 key，通道关闭后释放本地容量；#8@214 共享获取后接收者取消，精确发一次匹配 epoch/key 的释放；#9@136 stream drop 与耗尽各释放账号及 AIMD permit，后续 drop 不再释放；#10@32 三槽满阻塞第四，另一账号独立，释放后两者归零；#11@114 等待超时保留 `deadline`，不提前释放持有者、不泄漏等待槽。
- `src/auth/adapter.rs`：#12@321 名称 `static_key`；#13@220 从 Authorization 取 Bearer 内容；#14@232 非 Bearer 不取；#15@226 无头不取；#16@244 无 API key 则用 Bearer；#17@238 两者共存优先 API key；#18@250 两者都无返回 `None`；#19@301 凭据缺失 401；#20@312 拒绝映射 `Authentication`；#21@290 未知 key 401；#22@258 合法 API key 给出项目、租户、权限及 key ID；#23@276 合法 Bearer 给出相应项目及权限。
- `src/auth/session.rs`：#24@101 空 scopes 不授 `inference:chat`；#25@95 未授权 `admin:write` 返回 false；#26@88 已授权 chat/embed 均可用；#27@114 session 读出项目、租户、普通 access key，未设置用户/用户凭据保持空；#28@107 两种 synthetic key ID 命中，普通 key 不命中。
- `src/browser_executor_runtime/lease_release/tests.rs`：#29@103 槽变化首次提交不覆盖新 heartbeat，重读后正确释放；#30@152 缺槽快照不能覆盖随后出现的槽；#31@162 所有权重新取得也须新快照，旧提交不动存储；#32@132 快照之后的替换 owner 及其存储保留。四例均 `#[ignore]`，要求有防误用保护的隔离 Redis，不是默认通过。
- `src/browser_executor_runtime/tests.rs`：#33@51 challenge 由降级原因识别，普通原因不误命中；#34@31 失败释放分类为 cooling；#35@43 正常释放分类为 warm。
- `tests/gemini_canvas_host_ingress_contract/documents.rs`：#36@14 公开 HTTP 文件输入保留选定身份，成功只发送规定文档内容且不泄漏私有字段/`apiKey`，非法输入生成前拒绝。
- `tests/gemini_canvas_host_ingress_contract/transcription_transport.rs`：#37@13 JSON/纯文本分别返回规定合成回执，同一选定身份收到逐字节 MP3/`audio/mpeg`、无 `apiKey`；失败为不可重试 `Abort`，捕获次数证明不重放。
- `src/cash_billing/amount_tests.rs`：#38@76 多方言 cached input 不重复计费，固定报价结果 70；#39@25 拒负数、不可表示精度、溢出，合法倍率精确；#40@4 三层倍率用微单位只做一次舍入；#41@53 占额不算花费，结算后降限仍保留已花 2400、余额 −400；#42@66 上游超额完整记 1200 债务、余额 −200，拒下一次占额。
- `src/cash_billing/ledger_tests.rs`：#43@188 派发前释放不收费，非法额度更新连同元数据一起回滚；#44@88 并发仅两笔占额成功，总占额 2000，完成幂等；#45@133 未知用量、换 key、重启和改上限仍对应同一账户账本，保留占额/欠额。
- `src/cash_billing/usage_tests.rs`：#46@64 未配置/缺必要项的价格不借展示目录补齐；#47@79 合规记录可读，多种损坏值失败关闭；#48@9 OpenAI/Anthropic/Responses 不完整缓冲用量不当已知；#49@46 流前段快照未结算，完整报告才得到输入 100、输出 50。
- `src/console/accio_oauth/save_tests.rs`：#54@94 等发布锁计入保存时限，不延期、不重做材料、不报成功；#55@65 已获准但未 poll 的保存 drop 变为未确认，不重新开放保存。
- `src/console/accio_oauth/tests.rs`：#56@56 过期清理、不外发，视图无 device/PKCE；#57@106 缺失或非法设备与标识在输入边界拒绝；#58@78 无效 callback 消耗尝试，错误/debug 不回显；#59@21 校验 owner/容量，取消和关闭隔离不同 registry；#60@123 runtime 自有清理 worker 响应 shutdown 并 join。
- `src/console/antigravity_oauth/callback.rs`：#61@95 callback 拒错误来源及重复字段歧义。
- `src/console/antigravity_oauth/material.rs`：#62@131 可信 userinfo 决定身份，保留原生 refresh 字段。
- `src/console/antigravity_oauth/persistence.rs`：#63@144 重授保留账户 ID、禁用策略及其他 provider。
- `src/console/antigravity_oauth/tests.rs`：#64@76 提交跨授权 TTL 后仍有可读、期限有界的回执；#65@29 安装客户端绑定 PKCE 和 offline 授权；#66@62 会话绑定 owner 并过期；#67@48 state 单用，取消销毁暂存材料。

### #90–119、#127–130

- `src/console/chatgpt_oauth/lifecycle_tests.rs`：#90@64 拒错误回调端点及参数歧义；#91@83 取消后 loopback 端口可重绑；#92@35 隔离 owner、执行过期限制，公开视图无材料；#93@24 错 state 不消耗正确会话，正确 state 单用。
- `src/console/chatgpt_oauth/material.rs`：#94@143 可信 token 响应转保存材料，不回显秘密。
- `src/console/chatgpt_oauth/token_transport_tests.rs`：#95@48 已到 HTTP 拒绝或对端关连接后不重放 code；#96@22 code 尚未送达时的连接失败允许一次重试；#97@77 两次连失败后结束且错误不带请求私密字段。
- `src/console/chatgpt_oauth/model_routes.rs`：#98@58 导入不启用禁用路由；#99@70 新发现模型恰建一条精确路由；#100@45 仅补缺失候选，不替换现有路由政策。
- `src/console/chatgpt_oauth/mod.rs`：#101@314 PKCE 符合 RFC 7636 测试向量，多次生成的 state 不同。
- `src/console/cursor_import/tests/boundaries.rs`：#102@6 提交后 Cursor 账户切换与管理摘要同一份记录；#103@67 继续携带旧 token 时，通用 validate 和 commit 均拒产品类型改写。
- `src/console/cursor_import/tests/flow.rs`：#104@5 浏览器/手输导入均持久、脱敏、不可路由；#105@151 探测到的身份不覆盖也不复制已存 subject；#106@187 可选邮箱保持旧账户约束并绑定当次尝试；#107@106 重授保留稳定 ID，错误身份不得写回；#108@239 捕获到无效材料不会报成未登录；#109@261 保存冲突仍保留材料已接收、身份已匹配两项事实。
- `src/console/cursor_import/tests/lifecycle.rs`：#110@50 取消已排队的权限恢复，释放 grant 槽；#111@5 grant 过期仍保留已验证材料，恢复无需新登录；#112@131 等 grant 时取消丢材料、不保存。
- `src/console/cursor_import/tests/manual_probes.rs`：#113@98 手工探测守 grant、组成员边界及未知 ID 错误；#114@53 报告已存账户，不实际执行。
- `src/console/cursor_import/tests/safety.rs`：#115@7 邮箱显式非法时不创建授权；#116@147 不能用通用 secret patch 绕过已验证导入；#117@71 立即取消/关闭无 poll 或身份请求；#118@172 import-only 配置拒自动化，读取不删过期材料；#119@32 导入要求管理授权、secret grant、来源及当前 revision。
- `src/console/dim_oauth/listener.rs`：#127@81 管理 listener 拒 Host、目标及请求分帧歧义。
- `src/console/dim_oauth/registry/tests.rs`：#128@109 discovery 有界、关闭 join 并释放所有固定端口；#129@191 过期和关闭中断半截 callback headers；#130@169 注册端口已占时既不换随机端口，也不触发 discovery。

### #133–178

- `src/console/freebuff_login/local_tests/browser_fixture.rs`：#133@6 专用 UI fixture 检查设备值一致、稳定 ID、保存代际 2、上游本地计数 `(2,2)`、SQLite 存在及公开概要 200。`#[ignore]`，需独立新夹具目录和专用浏览器。
- `src/console/freebuff_login/local_tests/business.rs`：#134@6 本地 TCP Business 登录需明确同意才提交，重建后仍有该记录。
- `src/console/freebuff_login/local_tests/flow.rs`：#135@5 本地 TCP SAVE、Keep、重授及重建验证现有账户与私有材料合同。
- `src/console/freebuff_login/tests.rs`：#136@75 body 读取中取消完成 join 并销毁批准材料；#137@113 过期及 drop registry 清除自有材料，不依赖外部 owner；#138@126 owner、revision、容量约束发生在下一次发送以前；#139@41 保存含等发布锁的时限，超时不报成功；#140@9 未 poll 保存或 future drop 关闭准入且不重试。
- `src/console/aistudio_auth.rs`：#141@200 导入仅选支持的模型，返回不带 Cookie secret edit；#142@210 拒其他 provider、完整浏览器状态和未知模型。
- `src/console/gemini_auth_session_capture.rs`：#143@48 账号 label 应用但不改 secret edits；#144@38 登录 family 必须匹配已持久化 preset。
- `src/console/flow_auth.rs`：#145@158 Flow bundle 必须有安全 PSID、排除无关域。
- `src/console/flowmusic_auth.rs`：#146@351 拼接、解码分块 Base64URL Supabase Cookie；#147@340 拒外来状态注入和超长 JSON；#148@325 会话秘密单独存放，模型只有手工音乐。
- `src/console/gemini_web_capture_parsing_tests.rs`：#149@19 parse 错误不泄漏原始捕获材料；#150@33 Cookie header 拒 CRLF/超长；#151@11 合法 stdout 不受 stderr 诊断干扰；#152@46 worker 已失败则 stdout 合法 JSON 也不算成功。
- `src/console/stitch_auth.rs`：#153@163 Stitch bundle 按域、Partitioned 及 Cookie 前缀规则过滤。
- `src/console/gemini_auth_session_tests.rs`：#154@139 Business JWT 留在 secret edits；#155@84 Canvas 生成草稿保留 profile-dir 专用 browser override；#156@55 官方 API key 不进程序管理的 Canvas 草稿；#157@31 两个 Canvas family 共用 runtime 材料；#158@158 Web 两份 Cookie 都是 secret edit；#159@104 Canvas 导入只改精确 provider，不混装另一 family key；#160@209 创建 Business 会话进入等待手工捕获。
- `src/console/gemini_auth_session_tests.rs`（续）：#161@332 无显示 Linux 已配 remote helper 时优先用它；#162@324 没有 remote helper 则要求 host executor；#163@16 helper 日志后提取最后 JSON 对象；#164@269 远端 Business payload 解出规定私密字段；#165@242 远端 Canvas payload 解出 runtime state；#166@288 远端 Gemini Web payload 必须有成功验证响应；#167@345 手工完成把等待的 Canvas 会话置为相应状态并写 signal 文件；#168@224 补充 Cookie 进入 secret patch 而非公开 headers。
- `src/console/google_web_json/flow_tests.rs`：#169@11 Flow 属独立 Web 导入、不声称生成模型；#170@73 保留非前缀 Cookie 的 flags，发送限 HTTPS；#171@37 排除其他 Google 产品、拒第二账号声称。
- `src/console/google_web_json/stitch_tests.rs`：#172@11 按 Stitch 产品落草稿，只声明设计操作别名；#173@36 拒把 Cookie 扩到其他产品，拒多账号声称。
- `src/console/google_web_json/tests.rs`：#174@22 三种格式各建精确目标草稿，不声称在线校验；#175@149 只允许指定 Web 元数据，不启实验 family；#176@117 拒超限、重复及有歧义的 Cookie scope；#177@64 拒错误 provider、浏览器状态、OAuth path 和陌生 Cookie 字段；#178@95 必要认证 Cookie 未过期且能到选定产品。

### #179–234

- `src/console/grok_oauth/device_tests.rs`：#179@163 取消及 drop 在途 poll 失败关闭、不重放；#180@136 先占设备容量再联网，code 会话不能 poll；#181@227 poll 间隔过长立即返回，无外发、不消耗 challenge；#182@74 pending/slowdown 与回执保留同一 grant，不冒充签名身份；#183@199 明确拒绝和关闭均不留可导入回执。
- `src/console/grok_oauth/save_tests.rs`：#184@39 未 poll 保存 drop 后未确认，不报成功；#185@65 prepare 不延长回执的绝对过期点、不消耗材料。
- `src/console/grok_oauth/tests.rs`：#186@161 callback 和领取材料一次性，错误 revision 不消耗；#187@210 cancel 和 future drop 都释放连接，不遗留 exchange；#188@237 首个 exchange 持有 code 时第二 callback 拒绝；#189@291 无状态查询也会由 worker 清过期会话；#190@270 shutdown 取消在途登录并 join registry worker；#191@125 registry 实例隔离/有界，绑定操作人、provider、revision；#192@254 会话时限先于 transport deadline 中止卡住的 exchange；#193@189 错 state 不消耗合法登录。
- `src/console/kiro_oauth/runtime_tests.rs`：#194@9 设备保存走普通 secret patch 并持久化显式 profile；#195@13 重授仍尊重当前 credential 的有效 profile override。
- `src/console/kiro_oauth/save_tests.rs`：#196@73 发布等待算保存时限，不重试、不报成功；#197@48 未 poll 保存 drop 清除可提交材料，保留目标未确认事实。
- `src/console/kiro_oauth/tests.rs`：#198@58 注册中取消后迟到设备或材料不得发布；#199@97 poll 已发时取消，禁止回放及迟结果复活；#200@22 满容量/关闭前置拒绝，不留未追踪网络操作；#201@146 终态 poll 错误清理注册材料且不回放；#202@125 TTL/shutdown 关闭能力并 join 自有清理任务；#203@77 未 poll 注册及 poll drop 均关闭且不重复用设备。
- `src/console/luma_oauth/tests/lifecycle.rs`：#204@53 exchange 中止终结会话，code 不可重放；#205@161 限定容量，注册端口被占时不任意换端口；#206@10 owner 隔离，过期/取消/关闭释放监听；#207@124 保存等发布不延长授权；#208@91 未 poll 保存成为未确认，不重放。
- `src/console/luma_oauth/tests/management.rs`：#209@153 完成授权后目标 revision 被改则拒导入；#210@8 loopback 交换后须显式导入，验证新建/已有账户各自落点。
- `src/console/luma_oauth/tests/offline_management.rs`：#211@9 只有显式 offline opt-in 才准备 consent scope；#212@140 已知仅支持 code 的 client 换 owner 也不能进入 offline；#213@36 offline 保存成对材料，随后普通重授清 refresh。
- `src/console/luma_oauth/tests/offline_storage.rs`：#214@10 offline 存储要求绑定 context，禁用 refresh 的各门仍保持。
- `src/console/luma_oauth/tests/refresh_management.rs`：#215@11 显式刷新只轮转原账户一次。
- `src/console/luma_oauth/tests/refresh_recovery.rs`：#216@90 已提交但未发布的修复仅本地、独立于时间；#217@153 策略变化或权威被替换时拒投影；#218@27 重启恢复 received/result，不重发发送结论未知的记录。
- `src/console/luma_oauth/tests/refresh_save_retry.rs`：#219@59 取消 prepared 后可重新准备，未发生发送；#220@26 保存失败保回执，resume 不再次发送。
- `src/console/luma_oauth/tests/registration.rs`：#221@131 管理注册要求明确确认且只有一个尝试；#222@70 从未启动的过期回执允许重做 prepare；#223@26 重启恢复未知结果但不再次注册；#224@270 shutdown join 进行中尝试及释放预留端口；#225@229 结果未知或 owner 不匹配不能回放。
- `src/console/luma_oauth/tests/registration_offline.rs`：#226@15 offline 注册保存 capability，仍可走普通授权。
- `src/console/luma_oauth/tests/registration_recovery.rs`：#227@140 durable marker 必须先于远端发送，且保过 shutdown；#228@79 重启还原 public client 和 owner 隔离；#229@191 写存储失败时没有远端请求；#230@23 receipt 写失败不发布成功；#231@224 两个 runtime 候选只有一次发送。
- `src/console/luma_oauth/tests/registration_store.rs`：#232@96 损坏存储不当成空 registry；#233@20 重启恢复的 unknown 可观测稍晚落盘的成功；#234@61 存储保留身份和永久容量占用。

### #251–262、#272–273、#275–297

- `src/console/refresh_grants/luma_material_tests.rs`：#251@47 Luma context 绑定不改 legacy identity；#252@16 拒 authority 混淆及畸形秘密；#253@87 result 必须有回执，不接受通用 lifetime。
- `src/console/refresh_grants/luma_receipt_binding_tests.rs`：#254@118 最大允许 body 装得进现有记录预算；#255@7 received 回执不可再绑到别的 context/refresh/recovery identity；#256@79 有合法 successor 也不能把 received 直接充作 result 或发布。
- `src/console/refresh_grants/luma_receipt_storage_tests.rs`：#257@9 authority 改变后重开仍可读回执，不释放 grant。
- `src/console/refresh_grants/luma_receipt_tests.rs`：#258@6 received 是独立存储变体，不可发布。
- `src/console/refresh_grants/luma_storage_tests.rs`：#259@8 重开保留单次领取，阻拦改过的材料。
- `src/console/refresh_grants/luma_tests.rs`：#260@33 offline context 推导固定的请求 authority。
- `src/console/refresh_grants/receipt_tests.rs`：#261@59 Nous receipt 是向后兼容的可选增量字段，不是新 grant phase；#262@24 保永久定位符及精确授权绑定。
- `src/console/secrets/dim_oauth_tests.rs`：#272@35 Keep 允许改模型，拒 authority/目的地变化；#273@16 redaction 往返保留非秘密 context，不暴露 token。
- `src/console/secrets/freebuff_session_tests.rs`：#275@207 Business consent 随稳定账户，不随模型或数组位置；#276@29 凭据 redaction/Keep 保私有回执；#277@49 嵌入回执需要 secret patch 与 grant；#278@193 换身份、未知 schema 不得继承秘密；#279@68 Keep 绑定完整解析回执及 Business 目标；#280@112 元数据修改及稳定 ID 重排不串秘密；#281@139 Replace、Clear、删容器沿既有 secret 语义。
- `src/console/secrets/keep_bindings.rs`：#282@13 MiMo Keep 不能跨到另一产品。
- `src/console/secrets/lobsterai_tests.rs`：#283@5 Keep 不得重绑授权 context，允许编辑模型。
- `src/console/secrets/luma_web_tests.rs`：#284@81 不靠 preset 也能识别 adapter/origin 变更；#285@51 编辑模型保秘密，新消费者不能继承；#286@23 拒目的地与 board 变更。
- `src/console/secrets/nous_portal_tests.rs`：#287@6 Keep 绑定 client、目标、access digest、subject hint 与 expiry。
- `src/console/secrets/quick_oauth_tests.rs`：#288@7 Quick OAuth 凭据脱敏，Keep 只恢复到原绑定目标。
- `src/console/secrets/vertex_oauth_tests.rs`：#289@54 嵌入 private client 需 grant+patch；#290@69 Keep 绑定 client、scope、完整目标；#291@90 模型编辑不构成新的授权 audience；#292@28 redaction 保 context 并描述 private client，不公开秘密；#293@104 schema 拒陌生 context 字段。
- `src/console/vertex_oauth/listener.rs`：#294@124 技术性拒绝目标、Host、请求分帧歧义。
- `src/console/vertex_oauth/registry/tests.rs`：#295@130 过期关闭半截 header，shutdown join listeners；#296@91 操作上限时仍幂等查询已接受导入；#297@53 会话容量属 runtime 实例，取消后回收。

## 记录 46

只读审完 `target/test-audit/rust-workspace-baseline.json` 的 `rust-suites.gateway.testcases` **原始连续位置 #458–632**（1-based，原 JSON 键顺序，共 175 个位置）。其中 **96 例属于通用 DB/管理路径**，**79 例 provider 专属路径跳过**（#502–568、#612–623）。另外单列相邻职责的 config #50–53，**本轮实际审阅 100 例**。没有构建、运行测试或改文件。未审 `tests/`、`apps/desktop`、`crates`。

**原始下一位置 #633**：`http::debug_protocol::tests::no_header_is_inert_and_release_or_default_build_is_closed`。如果下一轮继续优先通用 console 而不进入 HTTP，尚未审的 console 原始起点是 **#68** `console::auth::tests::expired_secret_grant_is_rejected`；console 段需继续跳过 provider 专属入口。

### 需要补强的三处

- **#632 `route_policy_filters_provider_and_protocol` 只有全匹配正例。** `src/db/routing/tests.rs:75–94` 提供的 provider 和 protocol 都在允许列表，只有一次 `assert!(...)`。忽略任一个维度的实现仍可能过。补“provider 错、protocol 对”和相反两个拒绝例。
- **#608 `catalog_admission_project_repeated_directory_reads_do_not_select_a_route` 未直接观测路由选择。** `src/db/routing/catalog_selection/tests.rs:142–157` 验首次结果为 `["alias"]`、重复读结果相等；这只能证明该夹具的返回值稳定，不能排除选择器被调用但结果不变。宜收窄名称，或断言路由选择调用次数为零。
- **#467–469 是 ignored 的 PostgreSQL 测试，不计默认运行通过。** 清单三例均 `ignored=true`；夹具读取 `GATEWAY_ACCESS_TEST_DATABASE_URL` 和 `GATEWAY_ACCESS_TEST_REDIS_URL`（`src/db/access/tests/integration_fixtures.rs:6–17`）。它们是投影隔离、轮换关系保持和事务回滚的实际数据库合同，不应被 Python 源码守卫替代。

### 逐例账与文件名单

`#` 是上述固定清单中的唯一位置，`:<行号>` 指测试定义；组标题即本轮读取并审阅的测试文件名单。未另标“强化”的断言建议保留，标注“可合并”的保留各输入及预期。

**配置**
- `src/config/management.rs`：#50 `:22` 保留默认 token、已有管理员时不补默认、显式值优先及空白禁用四个语义；不是实际管理员认证。
- `src/config/storage.rs`：#51 `:51` 保留显式模式、旧调用方式、冲突和未知值的接受/拒绝矩阵。
- `src/config.rs`：#52 `:417` blank key 映射 `None`；#53 `:432` 非空 key 去两端空白，保留两个 env 边界，可参数化。

**授权投影与目录准入**
- `src/db/access/tests.rs`：#458 `:293` 相符 scope/version 命中，异域或旧版本拒绝；#462 `:370` 有 alias 时隐藏 upstream 名；#463 `:349` alias-only 结果排序；#464 `:335` 凭据模型列表匹配和异值拒绝；#465 `:308` 加入 alias 并保留原始投影；#466 `:322` provider 不匹配不扩展 alias；#467 `:49` PostgreSQL 投影排除跨项目 bundle；#468 `:103` 轮换保留余额、成员关系与投影版本；#469 `:238` 强制关系复制失败后旧 key 仍 active、无替代 key 残留。#465/466 可共用数据，#467–469 保留数据库门禁。
- `src/db/access/tests/catalog_admission.rs`：#459 `:5` 拒绝的 alias 不遮蔽原模型且不改投影；#460 `:26` 准入按 provider 身份而非全局模型名；#461 `:45` 同一个可见模型有任一授权健康行就保留。
- `src/db/model_catalog_admission/tests.rs`：#488 `:28` account-only witness 传 `None` 并尊重拒绝；#489 `:77` 健康的其他 provider 不救同名行；#490 `:40` 禁用/归档池不能回退 account；#491 `:63` 健康但模型被屏蔽的凭据不是 witness；#492 `:48` 判断使用真实上游模型与具体凭据。与 access/project 目录测试相似，但这里保护通用 witness，不能用列表输出替代。

**分析导出与事件**
- `src/db/analysis_exports/export/text_mode_tests.rs`：#470 `:153` full/preview 对多字节安全截断；#471 `:131` full 保留文本及元数据、截断标记为假；#472 `:71` none 隐藏平铺和结构化文本但保留消息结构；#473 `:192` preview 先脱敏再应用预算；#474 `:97` JSON/JSONL 的每条消息都脱敏；#475 `:170` 零预算清空文本不丢元数据。分别保护编码、字段形状和隐私。
- `src/db/analysis_exports/tests.rs`：#476 `:128` 统计 active、pinned、过期和 24h 内到期；#477 `:22` none 在 helper 层不返回文本且非截断；#478 `:40` manifest 带 manifest 与 dataset JSONL 两个记录；#479 `:29` 标签小写去重；#480 `:88` 持久化导出按 label/tag/时间窗匹配；#481 `:11` 检查指定类型的脱敏标记。#477 和 #472 分属 helper/序列化，若去重应保留 wire 形状；#481 不能宣传成任意秘密保证。
- `src/db/anomaly_incidents/tests.rs`：#482 `:106` ad-hoc export 指纹含 text mode；#483 `:149` export 升级含告警阈值、owner、后续状态；#484 `:93` policy 指纹有确切键形状；#485 `:77` routing ad-hoc 指纹形状；#486 `:122` routing warning/critical 的升级边界；#487 `:12` routing incident tag 形状。`matches_ts_*` 是 Rust 对固定预期，未调用 TS 对拍。

**管理视图、限流、修复计划**
- `src/db/operator/tests.rs`：#493 `:111` 管理报价默认 registry 的 OpenAI-family 固定样例；#494 `:188` fallback 顺序渲染 `Alpha(P0) -> Beta(P1)`；#495 `:301` 区分服务商数量与入口/账户面数量；#496 `:56` model pricing map 统计覆盖；#497 `:29` prompt/completion 两费率参与观察成本；#498 `:234` 显式 payload hide flag 生效；#499 `:268` fixture 的默认模型特殊隐藏；#500 `:11` 读取直接字段和 extra-body 定价；#501 `:156` 缺 source kind 标成 `unknown`/`derived`。#493 是显示报价，不是结算合同；#498/499 不证明全部库存组装。
- `src/db/rate_limit_hotspots/tests.rs`：#569 `:237` 区分 spike 与 key hotspot；#570 `:303` 持久快照 bucket 汇总；#571 `:343` 快照趋势 latest/previous；#572 `:155` 只把限流行计入统计；#573 `:187` 原始请求趋势按真实小时桶排序。#571/#573 的输入层不同。
- `src/db/remediation/tests/actions.rs`：#574 `:35` hotspot fallback 保持 dry-run-first、先告警、单次 apply；#575 `:4` routing 计划含预期动作；#576 `:85` endpoint 限流键规范化；#577 `:51` 项目限流 patch 收紧并保留必要字段。均非动作真正执行验收。
- `src/db/remediation/tests/effectiveness.rs`：#578 `:44` delta/ratio 的四位精度；#579 `:127` 规范化 profile key 匹配；#580 `:141` 不匹配 profile 拒绝；#581 `:51` 改善和不可用分别统计；#582 `:4` 应用、incident 和 route policy 的实际变化计数。#579/580 可参数化。
- `src/db/remediation/tests/scheduling.rs`：#583 `:75` critical → 级别 3 / `danger`；#584 `:18` 未尝试告警立即到期；#585 `:36` 从上次尝试起守间隔；#586 `:57` 未升级或禁用不调度；#587 `:4` 上次同步超过间隔即 due；#588 `:106` dry-run 等满间隔后转 apply；#589 `:82` 首次 apply 没有告警则 `alert_pending`。保留前置条件和时间边界，不等同于通知发出。
- `src/db/remediation/tests/sync.rs`：#590 `:39` ad-hoc export 默认 `active`；#591 `:20` tag 解析与显式过滤覆盖；#592 `:58` 没有 request-audit hints 默认 analysis export；#593 `:82` balanced 的分析异常默认阈值；#594 `:4` 分辨 routing 与 hotspot sync tag。

**审计、持久总计与通用路由**
- `src/db/request_audits/summary_tests.rs`：#595 `:54` provider/credential/model 按真实半小时边界聚合；#596 `:17` 区分凭据与账户、保留未归属历史及 wire `credentialRef`；#597 `:106` 坏时间戳不造窗口、但不丢总计。
- `src/db/request_audits/tests.rs`：#598 `:155` 区分 client-marked、auto-applied 与 cache coverage；#599 `:95` 低 routing score 与 breaker 异常；#600 `:74` 平均数及 P50/P95 固定排名；#601 `:33` 只按 selected candidate 归属且保留降级/熔断；#602 `:83` balanced score/breaker warning/critical 固定默认。
- `src/db/request_model_totals_tests.rs`：#603 `:33` 未采样持久总计、归属、旧记录兼容，和只保留 1000 条 recent 明细独立；#604 `:116` model fallback 后的总计归属，新增 `retainedModelTotals` 不改变旧 `totalRequests`。保留持久化与 wire 向后兼容两个观察点。
- `src/db/routing/catalog_selection/tests.rs`：#605 `:80` project 拒绝 alias 不遮蔽 native；#606 `:44` capability/default model 过滤使用实际模型；#607 `:125` 模型策略优先于健康与遮蔽；#608 `:142` 重读结果稳定，不能据此证明没触发选路；#609 `:109` 其他 provider 的健康同名行不能救本行；#610 `:93` 遮蔽仅在 provider scope；#611 `:60` 未授权或 inactive alias 不泄漏。#605–611 属 project 入口，不与上述 access/witness 一并删。
- `src/db/routing/tests.rs`：#624 `:98` allow-list 对 alias/upstream 匹配并拒绝其他模型；#625 `:115` block-list 覆盖 allow-list；#626 `:49` 畸形策略报 `route_policy_config_invalid`，不静默给默认；#627 `:209` 缺 platform model code 才退到 provider default；#628 `:166` platform alias 隐藏上游 capability 名；#629 `:128` 有平台模型名时优先于上游默认名；#630 `:37` 保留默认策略（含 `weighted_random`、breaker threshold 3）；#631 `:59` 模型 allow/deny 正反分支；#632 `:75` 仅验证 provider 和 protocol 同时允许的正例，补任一维度单独不匹配的拒绝证据。

## 记录 50

只读审完根 lib 清单 **155 例**。编号沿用 `target/test-audit/rust-workspace-baseline.json` 的 `rust-suites.gateway.testcases` 原始 1-based 键顺序：console 通用 **57**、metrics **23**、object storage **29**、Redis 通用基础设施 **46**。没有构建、运行测试、连接 Redis 或修改文件。Redis 通用缓存/用量解析按 owning module 纳入；其协议样例不当作 provider 专属验收。

**Console 边界：**审了 #68–89、#120–126、#131–132、#235–250、#263–271、#274。跳过 provider 专属 **#90–119、#127–130、#133–234、#251–262、#272–273、#275–297**；#54–67 同样是此前跳过的 provider 专属范围，未计入。Console 通用分片已到末尾；**下一原始位置 #298** 是 `credential_pool_automation::archive_scope_tests::shared_archive_purge_preserves_other_providers_and_material_json`。另补审的三个根模块位置是 #1124–1146、#1152–1180、#4322–4367；中间模块没有被本轮跨段记账。

### 可复核的验收缺口

- **#1167 的子进程可零命中假绿。** `src/object_storage/tests.rs:325–335` 以当前测试二进制加硬编码 `--exact` 重入；`:352–364` 只查进程在 5 秒内成功退出，没有检查子测试确实执行。若测试改名/移动但字符串未更新，零测试的成功退出可漏掉真正的 Junction 环路检查。建议让子分支在完成对象断言后发固定标记，父分支同时断言标记和退出状态。
- **#4338、#4349 的删除计数不足，且不能直接并入默认执行。** `src/redis/provider_sync.rs:249–260` 和 `src/redis/response_cache.rs:388–410` 均标记 ignored，写入固定夹具后只断言 `deleted >= 1`；没有精确复读确认刚写的键已消失。两者连接 `127.0.0.1:6379`，调用全类失效，不应在日用实例补跑；宜使用隔离 Redis，并断言目标键消失、对照键保留。本批共有 **10 个 ignored Redis 用例**，详见逐例账。
- **#131 接受后的序列化断言只验组数量。** `src/console/document/account_groups_tests.rs:204–226` 提供显式成员和 `provider::default` 成员，校验通过后只断言 `groups.len() == 1`；如果只丢掉其中一个成员仍可绿。保留接受性，补验两个 ID 原样序列化。

### 逐例账与文件名单

编号为固定清单 ID；`:<行号>` 为测试定义。除明确建议加强的项，以下断言边界建议保留。

**Console：认证、备份、日志和文档**

- `src/console/auth/tests.rs`：#68 `:186` 已过期 secret grant 拒绝；#69 `:107` bootstrapped token 允许内部管理选择器；#70 `:89` env token 亦允许；#81 `:70` 默认 loopback-only 在远端拒绝；#82 `:54` 显式远端开关允许认证但不授 secret access；#83 `:127` grant 精确绑定 actor、origin 和 client IP。正反远端例可共用 fixture，不删 grant 边界。
- `src/console/auth/key_ring_edit_tests.rs`：#71 `:153` 显示存储损坏时揭示失败，但 hash 认证不受影响；#72 `:14` 编辑保持 key ID、重启后旧 token 仍失效；#73 `:58` 初始和旧 hash-only key 均可编辑，不锁死最后管理员；#74 `:102` 非法编辑/揭示不得修改或披露；#75 `:182` 唯一 env key 原子替换并持久化，旧值重启后仍无效。
- `src/console/auth/key_ring_tests.rs`：#76 `:4` 并发撤销后至少留一个 key；#77 `:65` env key 可持久增删 token、不落明文；#78 `:42` 无效 keyring 不回退 env token；#79 `:166` 无认证远端和失败修改不写存储；#80 `:123` 升级保留 legacy admin、撤销使认证缓存和 grant 失效。
- `src/console/backup/remote/github.rs`：#84 `:134` 下载固定到版本，更新带 SHA/branch 条件；验证 fixture 请求，不是 GitHub 实服。
- `src/console/backup/remote/tests.rs`：#85 `:4` destination 拒绝不安全/歧义 URL 和路径并接受规范值；#86 `:21` 仅版本化加密 envelope 入传输；#87 `:73` WebDAV/S3 传输加密字节，使用条件写并核次数。
- `src/console/backup/tests.rs`：#88 `:17` 错密码、篡改、未知版本及短包失败；#89 `:4` 往返保留凭据，同时 salt/nonce 不复用、包中没有夹具明文。和 Python 备份/还原测试是不同的加密、传输与实际文件边界。
- `src/console/diagnostics/redaction.rs`：#120 `:59` 覆盖非 HTTP URL 和转义 JSON 值；#121 `:41` 重复文本/引号/URL 中指定夹具秘密全部移除，不能外推为全面脱敏。
- `src/console/diagnostics/tests.rs`：#122 `:104` 活跃 writer 的文件不删；#123 `:74` 保留 current 和非本 owner 的内容、合适的历史文件才删；#124 `:52` 只导出日志，截断不带出部分敏感记录；#125 `:137` 拒绝硬链接指向不相关文件；#126 `:32` 设置可往返，损坏文件只读失败、不默默覆盖。文件内 Unix 专用 `:148` 不在本 Windows 基线，未算第六例。
- `src/console/document/account_groups_tests.rs`：#131 `:11` 接受显式与 fallback 成员，建议补确切 wire ID；#132 `:230` 拒绝未知组成员。

**Console：浏览器本地边界、事务和秘密**

- `src/console/manual_browser_cdp/cdp_client.rs`：#235 `:285` 只接受要求的 loopback ws 及端口，拒异端口、域名和错误 scheme；#236 `:293` SameSite 规范化只保留支持值，拒绝 `Extended` 等变体。
- `src/console/manual_browser_cdp.rs`：#237 `:237` 验证和清理 owned profile 都受 canonical root 约束；不是启动真实浏览器。
- `src/console/persistence_lock_contract.rs`：#238 `:90` 已写 transaction JSON 后 append journal 失败，进入 `console_recovery_required`/只读；#239 `:18` 同一写入 guard 覆盖 prepared、replace 与 phase persistence。
- `src/console/redis_store.rs`：#240 `:491` 激活回复区分成功与 revision conflict；#241 `:472` active document 不匹配报 `console_redis_invalid_state`；#242 `:425` 嵌套对象排序、数组顺序不动；#243 `:485` 按 Redis INFO 判定 cluster 开关；#244 `:441` JSON 等价只忽略对象键顺序，坏 JSON 不等价；#245 `:404` canonical revision 字节经往返稳定；#246 `:454` digest 错拒绝；#247 `:392` 正常 revision JSON 往返。#243 不代表部署过 Redis Cluster。
- `src/console/redis_store/transaction_fence_tests.rs`：#248 `:58` gate 只接受确切 pending/activated/canonical tombstone；#249 `:89` 拒绝身份改动、未知字段、损坏和非规范 abort；#250 `:32` prepared identity/tombstone 不因 phase 或重试时间改变。
- `src/console/runtime/transaction_fence_tests.rs`：#263 `:167` fence 后权威推进时不动本地 mirror；#264 `:137` settlement 回复丢失，直到重试证实 tombstone 才可回滚；#265 `:206` 常规 commit gate 不符时保留 successor authority；#266 `:34` caller 已消失时也先 fence 已接受 activation，再决定回滚；#267 `:91` 恢复能完成 settlement 前实际生效的 activation；#268 `:64` recovery tombstone 阻止 caller drop 前已接受的 prepared 命令；#269 `:108` successor 恰好同 revision，也不能冒记为已撤销事务的成功。
- `src/console/runtime/transaction_fence_unsupported_tests.rs`：#270 `:36` backend 不支持 fence 时明确恢复错误，报告前不擅自回滚。事务 fence 各例保护不同时序；不能用解析器测试或实际 Redis smoke 相互替代。
- `src/console/secrets/descriptors.rs`：#271 `:170` 同进程值有稳定 `hmac1:` 描述，不给明文 digest；不是跨进程稳定保证。
- `src/console/secrets/discovery_binding.rs`：#274 `:84` redacted discovery 只恢复同一账户和证据；draft 不暴露 binding，并校验 keep 与 secret grant 的边界。

**Metrics**

- `src/metrics/model_evidence/tests.rs`：#1124 `:55` alias 生效和 provider 对照是否 verified 独立；#1125 `:74` 并发 writer 共享上限 100 的 ring；#1126 `:21` 无效标签返回 unknown/null，不截断或回显；#1127 `:5` ring 丢最老样本，且不向 Prometheus 生成逐模型 series。#1125 的容量断言不证明无写入丢失，#1127 另验顺序及标签边界。
- `src/metrics/sliding_window.rs`：#1128 `:337` 均值计算；#1129 `:282` 空 recent latency 为 0；#1130 `:276` 空 recent success 为 0；#1131 `:266` 空 summary 计数/比率/均值为 0，TTFT 为 `None`；#1132 `:300` 满窗不超容量；#1133 `:451` `Send + Sync` 编译期合同；#1134 `:347` 10 样本 P50/P95/P99；#1135 `:254` 已知输入插值；#1136 `:247` P0/P100 端点；#1137 `:234` 单样本；#1138 `:240` 两样本中点；#1139 `:437` recent latency 只取末 N；#1140 `:421` recent success 只取末 N；#1141 `:290` record 递增长度；#1142 `:314` 全成功率；#1143 `:324` 一半成功率；#1144 `:378` summary 只用窗口内数据；#1145 `:404` TTFT 均值不把缺失值计入分母；#1146 `:396` 没有 streaming 项时 TTFT 为 `None`。数学样例可表驱动，但保留端点、空值及驱逐边界。

**Object storage**

- `src/object_storage/body_limit.rs`：#1152 `:161` 恰达读取上限成功且字节完整；#1153 `:183` 按真实流累计字节重新限额；#1154 `:171` 已知超上限长度早拒绝；#1155 `:195` 本地文件 metadata 超限拒绝；#1156 `:118` 大额度仅给 dataset；#1157 `:150` exact limit 放行、超额失败。各覆盖层不同，不只保留通用大小比较。
- `src/object_storage/listing/tests.rs`：#1158 `:180` 最后一页即使带 token 也不再请求；#1159 `:129` 保持 opaque token、prefix 并排序；#1160 `:163` truncated 带空 token 停止；#1161 `:158` truncated 缺 token 停止；#1162 `:168` truncated 重复 token 停止。后三例可共享表驱动，保留请求次数；均是本地 S3 fixture。
- `src/object_storage/tests.rs`：#1163 `:8` 调用方限额不改变默认读取；#1164 `:41` 小 payload inline；#1165 `:50` 大数组走 `r2`；#1166 `:224` 空 prefix 可列嵌套键；#1167 `:288` Windows Junction 环路应终止并只返回真实对象，但需补子进程命中证据；#1168 `:249` Junction 逃逸报 `object_storage_path_escape`，外目录没副作用；#1169 `:178` 不安全对象键拒绝、不写外部；#1170 `:106` 相同 root 的本地操作串行；#1171 `:59` 本地 account object JSON 可写、读、替换；#1172 `:160` readiness 不把普通文件当目录；#1173 `:140` 正常 readiness 往返并删探针文件。
- `src/object_storage/tests/s3.rs`：#1174 `:197` GET 停滞 body 受 deadline；#1175 `:217` LIST 停滞响应受 deadline；#1176 `:139` account object JSON 通过 fixture 写/读/删及请求台账；#1177 `:182` PUT 停滞受 deadline；#1178 `:265` 目录 HEAD 停滞明确 timeout；#1179 `:251` denied bucket 不 ready，且不误判为 timeout；#1180 `:232` readiness 只发 HEAD bucket，不读取对象。方法/阶段可共用 fixture，不能合成只测一个 timeout。

**Redis**

- `src/redis/credential_cache/tests.rs`：#4322 `:195` account runtime 平台 camelCase 能恢复；#4323 `:240` browser metadata 接受 snake/camel；#4324 `:135` extra-body 保留布尔和数字；#4325 `:114` preset 名提取；#4326 `:160` session auth/keepalive 两个字段族独立提取；#4327 `:101` 空模型列表允许任意；#4328 `:84` exact 模型匹配；#4329 `:92` glob 允许和拒绝；#4330 `:15` 未来到期返回正 TTL；#4331 `:4` 无到期无 TTL；#4332 `:9` 已过期无正 TTL；#4333 `:31` JSON 往返保留 ID/kind/key；#4334 `:23` credential kind 优先级完整有序；#4335 `:270` **ignored**，真实 Redis set/get/delete，删除后复读为空。
- `src/redis/keys.rs`：#4336 `:151` folder sync 状态键共享 cluster hash tag，未运行 cluster。
- `src/redis/provider_sync.rs`：#4337 `:183` 默认 TTL 固定 600；#4338 `:251` **ignored**，全类失效目前只验 `deleted >= 1`；#4339 `:188` JSON 样本保留 key/provider 字段；#4340 `:176` payload key 含命名空间和 provider ID；#4341 `:204` **ignored**，单 payload set/get/delete；#4342 `:231` **ignored**，batch 写两项并验证读取。
- `src/redis/response_cache.rs`：#4343 `:296` 同输入 key 稳定；#4344 `:304` 模型变化 key 变化；#4345 `:312` temperature 变化 key 变化；#4346 `:320` key 带 `gw:rcache:`；#4347 `:327` 缺值与显式 null 同 key；#4348 `:339` 时间戳验 `Z` 和长度，不是完整 RFC3339 parser；#4349 `:390` **ignored**，失效只断言删除数，缺精确复读；#4350 `:349` 默认启用、TTL 300/3600、512 KiB 限额；#4351 `:361` **ignored**，实际缓存写后读取模型等字段。
- `src/redis/usage_tracking.rs`：#4352 `:518` **ignored**，usage report 入队/出队；#4353 `:457` 5 字符计数向上取整为 2；#4354 `:447` 空为 0；#4355 `:452` 4 字符为 1；#4356 `:463` 大样本为 25；#4357 `:473` **ignored**，quota 初始化、检查、扣减；#4358 `:424` Anthropic 适配标识大小写不敏感；#4359 `:406` 解析输入/输出/总量和 cache creation；#4360 `:371` OpenAI 读取 cached tokens；#4361 `:344` OpenAI 基本 usage；#4362 `:359` 缺 total 由输入输出推导；#4363 `:387` Responses 形状含 cached tokens；#4364 `:433` 缺 usage 返回 `None`；#4365 `:439` null 返回 `None`；#4366 `:493` **ignored**，quota refund；#4367 `:504` **ignored**，实际 usage settle 后额度正确。估算与协议 fixture 可分别表驱动，不能当供应商真实计费。

## 记录 56

本轮只读审阅根 lib **205 例**，按同一清单 `target/test-audit/rust-workspace-baseline.json` 的 `rust-suites.gateway.testcases` 原始键顺序编号（1-based）。未运行、未构建、未改文件；这 205 项在清单中均未标 `ignored`，不等于本轮通过。

- **已审**：#298–457、#633–651、#664、#666–680、#684–693。
- **未重复计数**：#458–632 不纳入本轮，沿用此前的通用 DB 已审及 provider 留档。
- **本轮暂留**：#652–663（native 入口/会话、CPA/OpenCode 专项）、#665（CPA hint）、#681–683（WorkBuddy）。这些编号不计入 205；其中通用部分可另拆回通用分片。
- **下一原始位置 #694**：`http::routes::completions::cursor_publication::tests::cursor_remote_chat_http_terminal_requires_clean_eof_and_live_guard`；若继续仅审通用，先留 Cursor #694–697，从 **#698** `http::routes::credentials::tests::checkout_query_deserializes_empty` 续接。

### 可以明确补强的断言

1. **#644 名称声称覆盖 unsafe 和 oversized，其实只构造 oversized。** `src/http/middleware.rs:282–288` 只传 `"a".repeat(256)`，随后查生成 ID 不同且够长。建议增加长度合格、但字符不满足 request-ID 策略的输入；不要把现有方法算作两种拒绝证据。
2. **#684 的 “winning” 没有竞争者。** `src/http/route_proof.rs:141–148` 只 `record_route_proof` 一次并读回同一 `provider_line`。它保护 scope 中的单次 capture，不证明失败候选或早先记录不能盖过最终胜出者。建议收窄名称，或补实际多候选边界；#686 已另验不输出敏感字段。
3. **#453 证明过期条目不返回，不证明已移除。** `src/credential_store.rs:313–320` 只有 `get(...).is_none()`；若实现只隐藏过期项而不释放缓存条目仍能过。可在同例补 `entry_count()`，与 #456 的主动 prune 路径保持独立。两例均靠 1 ms 实时等待，并非确定性时间夹具。
4. **#633 单次运行只进入一个编译分支。** `src/http/debug_protocol.rs:45–59` 用 `cfg!(all(feature = "dev-protocol-override", debug_assertions))` 选择断言。基线的一次枚举不能证明 debug opt-in 与默认/Release 两种构建形态皆已验。

### 逐例账与源文件

每个 `#` 是唯一清单位置；`:行` 为方法定义，组标题给出可直接定位的仓库相对完整文件路径。除上面标明需补强的项目，下列观测合同建议保留。

**自动化、容量及 transport**

- `src/credential_pool_automation/archive_scope_tests.rs`：#298 `:9` 共享归档清理保留其他 provider 与 material JSON。
- `src/credential_pool_automation/archive_snapshot.rs`：#299 `:98` 本地清理仅处理冻结的 UUID 文件集合，不扩到其后新增内容。
- `src/credential_pool_automation/availability.rs`：#300 `:90` 活跃模型健康可以计入，但凭据级故障不能被单模型健康掩盖。
- `src/credential_pool_automation/capacity.rs`：#301 `:93` 默认 min/max 与 legacy max 兼容；#302 `:132` 自动周期可跨重启续接、禁用会清除；#303 `:150` 待验证暂停但保留周期，降低 max 能停止；#304 `:104` 严格低于 min 才开新周期，已开始则向 max 补；#305 `:166` 验证容量关系和安全边界，不另设任意业务上限。
- `src/credential_pool_automation/driver/http_contract.rs`：#306 `:62` exact-limit JSON 不截断；#307 `:82` 有限超限仍报大小错误；#308 `:90` 畸形 JSON 保留 parse 错；#309 `:101` 非成功状态不等 body；#310 `:72` 普通 chunked 能返回正确草稿；#311 `:56` chunked 一旦超限无需等流结束；#312 `:48` 声明长度超限无需等 body 到达；#313 `:114` 截断响应保留 read 错。体积负例可共享 fixture，不能合并丢掉 early-stop 或错误归类。
- `src/credential_pool_automation/driver/script_contract.rs`：#314 `:64` stdout 恰达 2 MiB 合同；#315 `:156` 取消实际阻塞子进程并回收；#316 `:145` stdin 已关闭保留输入错误；#317 `:107` 大输入同时消化 stderr 不挂死；#318 `:102` 大输入同时排空 stdout；#319 `:112` stdout 非 JSON 保持原错误；#320 `:123` 子进程非零退出保持原错误；#321 `:69` 有限超大 stdout 给原错误；#322 `:80` stdout 开着且超限时不等退出；#323 `:59` 正常请求/响应业务字段；#324 `:91` blocked stdin 计入超时；#325 `:134` 等退出超时会回收子进程。共享 helper 还核了真实 child 启动和退出观测，不只是错误字符串。
- `src/credential_pool_automation/inventory.rs`：#326 `:49` 旧 prune 证据不得删同 ID 已修复凭据。
- `src/credential_pool_automation/maintenance/blocking_tests.rs`：#327 `:5` 取消异步等待不提前释放仍在 blocking write 的进程/file admission。
- `src/credential_pool_automation/reconciliation_cloud_archive_tests.rs`：#328 `:20` 归档中 revision 变化保留来源；#329 `:25` 独立 durable writer 赢后 stale CAS 不覆盖新 routes；#330 `:30` 恰当读回验证后才持久 prune。三例共享 helper，从盘重读结果而非只查内存。
- `src/credential_pool_automation/reconciliation_tests.rs`：#331 `:15` 空交付后即使健康回升超过 min，已有周期仍持久化。
- `src/credential_pool_automation/maintenance_tests.rs`：#332 `:139` 部分远端归档失败只移除已验证子集；#333 `:18` preview 到选择性归档持久化、响应不含夹具秘密；#334 `:47` 不可信访问、无效选择和过大请求被拒；#335 `:112` apply 重新校验分类并拒绝异常 driver 输出。
- `src/credential_pool_automation/maintenance_race_tests.rs`：#336 `:6` revision 变化后零删除，所选来源均留存；#337 `:11` 独立修复造成 durable CAS 失败记 `commit_unconfirmed` 而非假成功；#338 `:72` 复查期间 routes 更新，保留已修复来源且不生成归档。
- `src/credential_pool_automation/purge_race_tests.rs`：#339 `:28` 晚到删除不移走新 revision 的恢复副本；#340 `:36` 部分删除失败仍保留已提交 barrier；#341 `:20` purge 先 fence 正在归档的操作再考虑移除来源；#342 `:32` 另一个 barrier 后旧本地快照不能删除；#343 `:24` 权威变化后 stale replica 不能删除。
- `src/credential_pool_automation/storage_paths.rs`：#344 `:117` Windows canonical 路径不误查询 drive prefix；#345 `:106` 拒绝远端协议和相对穿越。
- `src/credential_pool_automation/tests.rs`：#346 `:131` prune 产生归档，purge 只删除 archive JSON；#347 `:101` driver 只接受永久 prune 分类；#348 `:238` HTTP driver 收到固定 reconcile context、返回草稿；#349 `:199` 身份类别不能突破 provider max；#350 `:180` 永久删除默认关闭且须显式打开；#351 `:116` legacy 凭据可按 synthetic ID 精确移除；#352 `:6` tagged transport 文档合同，拒绝未知字段；#353 `:39` 非 loopback 明文 HTTP 拒绝；#354 `:55` 明文 localhost 域名不当作可接受 loopback；#355 `:71` 只给 allowlisted provider 解析 driver。

**凭据存储、条件写及 WebDAV/S3**

- `src/credential_pool_storage/archive_tests.rs`：#356 `:387` 不覆盖、不承认冲突的非 owned 归档；#357 `:226` count/purge 仅自有 envelope，条件删除失败安全；#358 `:351` 竞争创建者获胜，重试读回不覆盖；#359 `:189` 被拒/非 owned 归档不得证明来源可删；#360 `:289` 远程 refill 限 provider、限量且拒重复选择；#361 `:329` 删除前 revision 变化保留归档；#362 `:163` PUT 结果未知时读回核实，不重复生成归档。
- `src/credential_pool_storage/capabilities.rs`：#363 `:133` capability 仅承认确切官方 HTTPS endpoint，不接受相似后缀/明文。
- `src/credential_pool_storage/tests.rs`：#364 `:55` archive key 稳定且要求确切 envelope owner；#365 `:95` revision key 不复用 legacy/其他 revision 对象；#366 `:82` Debug 不打印 auth 或 endpoint；#367 `:29` prefix/key/provider 名不得出界或碰撞；#380 `:11` TLS、目的地及认证验证显式，特定 loopback 明文须 opt-in。
- `src/credential_pool_storage/tests/s3_mutation_tests.rs`：#368 `:57` 条件创建不覆盖既有对象；#369 `:26` missing-read 后别的 writer 先赢时仍不覆盖；#370 `:5` 未确认条件语义的 endpoint 不发送创建/删除，即使 mock 会忽略条件。
- `src/credential_pool_storage/tests/s3_tests.rs`：#371 `:304` 非法配置/key 在发请求前失败；#372 `:408` auth 按连接隔离，不回退环境凭据；#373 `:450` deadline 覆盖停滞 header/body/list；#374 `:267` typed missing 与 denied 区分且安全诊断；#375 `:220` 翻页并过滤非直接 JSON 子项；#376 `:284` 不带凭据或 payload 跟随重定向；#377 `:247` 逃逸、重复 cursor、超大列表拒绝；#378 `:196` 签名与 scoped CRUD 往返；#379 `:349` 删除需确切字节、强 ETag 和服务端匹配。这些是 fixture，不是 AWS 实服验收。
- `src/credential_pool_storage/webdav_tests.rs`：#381 `:139` 认证 CRUD 限 provider namespace；#382 `:265` gzip 解码后独立限制大小；#383 `:281` 非法 key/auth 在网络前拒绝；#384 `:176` 缺归档目录时有界创建子目录再 PUT；#385 `:233` 网络超时有界且不回显秘密；#386 `:200` 404/403 不合并；#387 `:219` 不跟重定向且只有原请求；#388 `:248` 读流和写入分别限体积；#389 `:335` 未确认条件能力的 DELETE 不发送；#390 `:315` 缺/弱 ETag 或 payload 已变，删除拒绝；#391 `:298` 确切 `If-Match`，冲突时不降级；#392 `:347` 条件创建冲突后不无条件重试。
- `src/credential_pool_storage/webdav_xml_tests.rs`：#393 `:151` 限 XML 字节、条目和值；#394 `:188` endpoint/namespace 先验后规范化；#395 `:82` 外域和非直接子项失败不污染 namespace；#396 `:122` 不接受伪造 namespace；#397 `:19` 只列合法 namespace 成功且直接的 JSON；#398 `:102` 一个成功 propstat 不遮蔽失败 propstat；#399 `:129` DTD/entity/畸形和过深 XML 拒绝；#400 `:160` href 穿越、双重编码或出 origin 拒绝；#401 `:68` 目标 collection 失败不受尾 `/` 变体影响；#402 `:51` resource 失败不冒充空或部分成功；#403 `:108` 支持合法默认 namespace 和字面 entity。保留 parser 自身边界，不能用一条 HTTP 测试替代。

**Refill、库存与内存缓存**

- `src/credential_refill/capacity_tests.rs`：#404 `:87` 交付时复查降低后的 max；#405 `:62` 禁用凭据不能造成不收敛补货；#406 `:49` 达 max 时重复交付仍幂等；#407 `:22` 关自动化后手工 delivery 也受 max；#408 `:96` 历史已观测 invalid 不吃新容量；#409 `:38` overflow 整批拒绝无部分变更；#410 `:71` 并发序列化后仅一个使用最后 slot。
- `src/credential_refill/folder_delivery.rs`：#411 `:194` 只读 provider JSON，文件及批量各限额；#412 `:177` 路径拒绝逃逸和其他协议。
- `src/credential_refill/local_tests.rs`：#413 `:87` 本地 claim/renew/terminal/restart，错误 token 拒绝；#414 `:65` 跨实例并发创建去重且 key 分 scope；#415 `:24` 长 lease 存活超过短 task TTL 并保护 delivery lock。
- `src/credential_refill/tests.rs`：#416 `:89` caller idempotency key 对 provider 隔离；#417 `:107` 交付输入 camelCase wire；#418 `:63` 直接交付按 credential ID 幂等；#419 `:83` parent escape 在入口表现 400；#420 `:8` 身份分类 target 不突破总容量；#421 `:143` namespaced provider ID 兼容而非法 task ID 拒绝；#422 `:98` provider ID 编作单个路径 segment；#423 `:31` task view 不序列化 claim token 或 idempotency key。
- `src/credential_stock/signals/cooldown_contract.rs`：#424 `:79` 不同信号绕过溢出 cooldown；#425 `:55` 到期即放行；#426 `:42` 有限但超历法表示范围仍抑制同信号；#427 `:73` 坏 timestamp 不抑制；#428 `:36` 最大 cooldown 安全抑制；#429 `:67` 缺 timestamp 不抑制；#430 `:61` 负值按零处理；#431 `:49` 可表示的未来截止继续抑制。可表驱动但保留溢出、坏数据、不同 key 的区分。
- `src/credential_stock/tests.rs`：#432 `:55` overstock 不补；#433 `:36` 目标缺口触发 Critical；#434 `:107` count metric 不要求 quota snapshot，token window 要求；#435 `:121` material kind 支持 wildcard；#436 `:162` 空 optional key 保持 absent；#437 `:154` 非空非法 optional key 报 400；#438 `:113` 必需 key 规范化后为空报 400；#439 `:252` view 保持 canonical metric 和 legacy alias；#440 `:244` 冲突双字段拒绝；#441 `:95` 同缺口 bucket key 稳定、改变 bucket 时可区分；#442 `:74` 平均 token 缺口触发补货；#443 `:127` token window 无缺口不抹掉 count 缺口；#444 `:174` canonical 字段接受；#445 `:220` canonical 与 legacy 相等可接受往返；#446 `:197` 单独 legacy 字段继续兼容。
- `src/credential_store.rs`：#447 `:222` 模型缓存隔离；#448 `:269` 满容量驱逐最旧并保留后两项；#449 `:211` hit 返回两条；#450 `:205` miss 返回 `None`；#451 `:258` clone 共享失效；#452 `:283` 并发 put 后容量仍受限；#453 `:313` 过期读取返回 miss，需补实际释放断言；#454 `:246` 全局 invalidate 清不同项目；#455 `:231` 项目 invalidate 清其全部模型、不动另一个项目；#456 `:302` 未读前主动 prune 使实际条目数为零。
- `src/credential_test_policy/tests.rs`：#457 `:11` 有界明确选择通过、无界或歧义/未选择输入拒绝。

**通用 HTTP 边界**

- `src/http/debug_protocol.rs`：#633 `:45` 无 header 惰性；当前构建形态下验受支持 dev override 或明确拒绝，单次不覆盖两种构建。
- `src/http/extractors.rs`：#634 `:153` required Bearer 提取；#635 `:161` 缺头 required 失败；#636 `:168` 非 Bearer scheme 失败；#637 `:183` optional 缺失返回 `None`；#638 `:175` optional 有效返回 token。
- `src/http/management_ui.rs`：#639 `:32` UI capability/设置的组合不禁用管理 API，同时关闭时 UI 路径应不可用。
- `src/http/middleware.rs`：#640 `:245` 遮蔽保留 Bearer 前缀；#641 `:252` 17 字符遮蔽边界；#642 `:236` 长值只露前 8 后 4、不保完整；#643 `:229` 短或空值全遮；#644 `:282` oversized request ID 替换，unsafe 短值未测；#645 `:275` 合法 request ID 复用；#646 `:259` 只保留所需 auth 头并遮蔽、不重新归一化名字；#647 `:299` 多字节边界完整才可预览；#648 `:292` 切到半字符时全遮。#648 同名还存在于 provider 模块，本轮**只计**清单对应的 middleware 实例。
- `src/http/native_json_tests.rs`：#649 `:26` 标准 JSON media type 接受且传输保持原字节；#650 `:79` 外层流体积限制保留 413 / `request_too_large`；#651 `:46` 歧义、无效、超大、缺类型请求逐项给固定结果。
- `src/http/request_headers/session_hints.rs`：#664 `:64` 冲突、无效或重复 root alias 整体丢弃；#666 `:109` 独立子线程 ID 不覆盖共享 root session label。
- `src/http/request_headers/tests.rs`：#667 `:313` bootstrap 管理 token 允许账户组 selector，专用头不泛转发；#668 `:298` env 管理 token 同合同；#669 `:156` 规范化 API key，不信任未授权 forwarded headers；#670 `:253` `x-goog-api-key` 入口归一；#671 `:268` 转发 request/trace context；#672 `:229` 错管理 token 不转发受信头；#673 `:190` 账户组选头不进通用转发集合；#674 `:347` 错 token + 显式 selector 返回 401；#675 `:328` 缺 token + 显式 selector 返回 401；#676 `:120` 支持 `api-key`；#677 `:144` 支持自定义 alias；#678 `:132` 支持 `x-goog-api-key` 提取；#679 `:385` 公开 routing order 不需要管理 token、也不设置账户组；#680 `:367` 不带账户组 selector 的旧请求保持兼容。#670/#678 是规范化与提取两个层次。
- `src/http/route_proof.rs`：#684 `:141` 单次 capture 读回 `provider_line`，没有多候选；#685 `:195` 无效身份不得输出部分 proof；#686 `:152` `v1` proof 不暴露 credential/adapter/profile 等字段；#687 `:121` 服务端和请求两处必须同时 opt-in；#688 `:133` 服务端 flag 缺失/false 关闭，true/1 打开；#689 `:170` 注入前清除不可信响应 proof 头。与 Python canary 的消费端 proof 检验不同。
- `src/http/routes/browser_executor.rs`：#690 `:149` 接受专用 header 或 Bearer；#691 `:141` 未配置 token 只有显式覆盖可放行；#692 `:128` 默认缺配置失败关闭；#693 `:168` 错 token 拒绝。四例保护入口认证，不证明浏览器已经被启动。

## 记录 61

本轮只读审阅根 lib **228 例**。编号仍是 `target/test-audit/rust-workspace-baseline.json` → `rust-suites.gateway.testcases` 的原始 1-based 顺序。未运行、未构建、未改文件；不重复计入此前分片。

- **本轮已审**：#698–700、#708–722、#847、#861–862、#880–889、#895–897、#902–930、#934–945、#960–980、#1047–1055、#1058–1072、#1085–1109、#1181、#1191–1233、#1235–1237、#1240–1241、#1243–1260、#1262–1277。
- **本轮跨度内完整排除区间**：#701–707、#723–846、#848–860、#863–879、#890–894、#898–901、#931–933、#946–959、#981–1046、#1056–1057、#1073–1084、#1110–1180、#1182–1190、#1234、#1238–1239、#1242、#1261。主要是 provider 专项、实施线/keepalive 留待独立分片。特别地，#1110–1180 不是一概未审：其中 #1124–1146、#1152–1180 此前已审，#1110–1123 和 #1147–1151 未计入本轮或前述已审段。
- **下一起点 #1278** `pipeline::stage_route::tests::commandcode_zdr::commandcode_zdr_eligibility_skip_cannot_downgrade_the_next_candidate`；若仍只做通用，留 #1278–1279，从 **#1280** `pipeline::stage_route::tests::egress::egress_outage_does_not_authorize_unknown_groups_or_create_missing_routes` 接续。

### 可以明确补强的地方

1. **#1245 的名称与断言相反。** `src/pipeline/stage_finalize/tests.rs:98–100` 的 `extract_usage_missing_returns_zeros` 断言 `.is_none()`，实际合同是“缺失用量保持未知”，不是零。宜更名，避免将未知用量当零。
2. **#1219 没有直接观测 Redis 连接次数。** `src/pipeline/stage_route_health_redis_tests.rs:53–63` 建到 `127.0.0.1:1` 的 lazy pool，只断言两种空批次返回空。实际如果连接尝试失败但被吞掉，部分路径仍可能给空结果；尤其 breaker 路径只查 `.is_empty()`。宜用可观测连接哨兵，或者收窄名称。真正以 Redis 命令数证明 batching 的 #1217 是 `#[ignore]`，需 `GATEWAY_ROUTE_HEALTH_TEST_REDIS_URL` 指向可丢弃 Redis（`:67–73`、`:153–164`）。
3. **#913 是编译期签名检查，不是 metrics endpoint smoke。** `src/http/routes/metrics.rs:153–162` 只把 `handle_metrics` 传给 `_assert_handler_signature`；不调用 handler。保留类型约束即可，不据此宣称响应内容或指标已验。

### 逐例账与文件名单

`#` 为清单 ID，`:行` 为方法定义；各组标题是仓库相对完整源码路径。以下均为静态看过的断言合同，不是运行结果。

**HTTP 路由、管理认证和状态**

- `src/http/routes/credentials.rs`：#698 `:119` 空 checkout query 两字段均缺省；#699 `:126` 显式 provider/model 解码；#700 `:134` response 序列化 `unlimited_refill` 及凭据 provider 字段。三个都是 wire 合同，不证明 checkout 业务成功。
- `src/http/routes/health.rs`：#708 `:222` `/healthz` 200 与 JSON；#709 `:252` 依赖探针共享整体时间预算；#710 `:239` 查询挂起报告 timeout、不 ready；#711 `:407` standalone 本地 routes 有效时允许 Redis 不可用；#712 `:445` standalone 无本地 routes 时仍要求 Redis；#713 `:428` worker 即使有本地 routes 仍要求 Redis。角色矩阵适合共享 fixture，不能去掉反例。
- `src/http/routes/images.rs`：#714 `:392` 无管理令牌不转发受信头；#715 `:353` 准许的 producer 图片头转发。两个断言约束不同 header 边界。
- `src/http/routes/internal_access/tests.rs`：#716 `:13` 音频语音端点解析；#717 `:21` embeddings；#718 `:5` legacy completions。可作为端点表，但不删旧协议项。
- `src/http/routes/internal_account_groups/tests.rs`：#719 `:233` bootstrapped token 可读 summary；#720 `:221` 禁止缓存该响应；#721 `:270` 输出实际生效的账单倍率及成员；#722 `:187` URL 清理敏感片段、仍保留明确安全参数。
- `src/http/routes/internal_console/naccount.rs`：#847 `:88` callback 仅接受已验证 loopback peer，缺 peer 不放行。
- `src/http/routes/internal_console/route_config.rs`：#861 `:298` 强/弱及逗号分隔 ETag 匹配；#862 `:317` 匹配后真正构成 304，保留 ETag 响应合同。
- `src/http/routes/internal_gateway/tests.rs`：#880 `:11` 管理 key 头候选优先级兼容；#881 `:70` Bearer 正例和错 token 拒绝；#882 `:51` 支持配置的管理头；#883 `:46` 未配置时仅显式 override 可放行；#884 `:34` 默认缺配置失败关闭。与此前 browser executor 的入口并非同一路由。
- `src/http/routes/internal_provider_accounts/contract_tests.rs`：#885 `:48` model-price patch 保留其他模型并支持显式移除；#886 `:81` 负或不安全价格拒绝，不降至免费；#887 `:9` 递归遮蔽凭据，保留非秘密传输元数据；#888 `:91` source kind 不接受其他来源的 mode。
- `src/http/routes/internal_provider_accounts/model_catalog.rs`：#889 `:201` 通用网页模型身份采用 slug，不用 display name 发请求。
- `src/http/routes/internal_provider_accounts/redaction.rs`：#895 `:152` 完整 ASCII/Unicode 边界可保留有限预览；#896 `:137` 不完整 Unicode 切点全遮蔽。
- `src/http/routes/internal_provider_accounts/tests.rs`：#897 `:9` model-tiering 解码旧 payload 时补缺少的 transport 字段。
- `src/http/routes/internal_provider_credentials/credential_payload.rs`：#902 `:138` credential string 的完整 Unicode 与 ASCII 预览；#903 `:123` Unicode 切半时针对 key、授权头等全遮蔽。与 #895/896、先前 middleware 同名，分别按 owning module 计，不混记。
- `src/http/routes/internal_provider_credentials/metadata_contract_tests.rs`：#904 `:9` material grouping 不因模型变更改变，但秘密不同须区分；#905 `:39` 显示元数据保持 alias 优先级及模型顺序。
- `src/http/routes/internal_provider_credentials/tests.rs`：#906 `:41` storage normalization 删除空的顶层 override，不把空值当有效覆盖。
- `src/http/routes/internal_requests/query_contract_tests.rs`：#907 `:60` actor 按非空 operator、user、management 取值；#908 `:11` audit query 保留不同 access identity 及显式 `false`；#909 `:37` incident 与 remediation queue 使用同一 owner 边界。
- `src/http/routes/internal_runtime.rs`：#910 `:464` provider stats 普通错误标 PostgreSQL 不 ready，但不是 timeout；#911 `:477` timeout 必须保留分类；#912 `:490` readiness probes 共享一个总预算。
- `src/http/routes/metrics.rs`：#913 `:153` handler 类型签名；#914 `:166` prompt-cache 查询有上限，超时不产出结果。
- `src/http/routes/music.rs`：#915 `:179` 无 management token 不转发受信头；#916 `:141` 合法音乐请求相关头转发。
- `src/http/routes/provider_credential_quota_batch.rs`：#917 `:26` quota reads 有界并发，返回与输入顺序一致。
- `src/http/routes/provider_deletion/tests.rs`：#918 `:109` busy 在准备前拒绝，其他状态独立；#919 `:75` caller drop 不破坏 file→database→Redis 顺序和 admission；#920 `:12` 独立 owner 不等共享 blocking pool；#923 `:55` native 工作不阻断 executor heartbeat；#924 `:139` 原错误码/状态保留且容量释放；#925 `:155` panic 固定安全诊断并释放容量。
- `src/http/routes/provider_deletion/tests/lifetime.rs`：#921 `:43` 排队工作越过 caller drop，仍保持 busy；#922 `:5` runtime teardown 释放纯内存等待，随后能重新拿到 admission。
- `src/http/routes/realtime/session_contract_tests.rs`：#926 `:90` 文本次序和结构化 tool output；#927 `:6` 无 user turn 时 instructions 补充；#928 `:69` 未提供 tools 继承、显式空数组清除；#929 `:34` response overrides 不破坏 session 状态与历史。
- `src/http/routes/realtime/tests.rs`：#930 `:6` 支持 Responses 风格 function tool 解码。
- `src/http/routes/search.rs`：#934 `:409` 余额接受数值；#935 `:417` 接受数值字符串；#936 `:425` 缺值拒绝，不暗造余额。
- `src/http/routes/videos.rs`：#937 `:188` 无 management token 不转发受信头；#938 `:146` 合法视频头转发。images/music/videos 同形用例可共享夹具，但应保持三个实际入口。
- `src/http/sse_error_tests.rs`：#939 `:11` 保留两种域错误、终止后 source 只清一次；#940 `:63` keepalive 不进业务指标，取消释放 typed source。
- `src/http/sse.rs`：#941 `:170` `Cache-Control: no-cache`；#942 `:155` `text/event-stream`；#943 `:148` HTTP 200；#944 `:182` 活跃 chunk 延后 ping，idle 才发；#945 `:210` ping 不切开分片事件。前三例可聚合响应合同，两条时序应独立。

**客户端 cookie 与代理**

- `src/http_client/native_cookie_sessions.rs`：#960 `:200` 容量上限和 idle 回收；#961 `:181` identity 隔离、不换凭据；#962 `:103` 初始化共享 gate 且绑定凭据；#963 `:156` waiters 在场时 pin entry，释放后可容量复用；#964 `:114` single-flight 在初始化失败及取消时仍可收敛。
- `src/http_client/native_cookie_store_tests.rs`：#965 `:58` 容量拒绝不丢旧 cookie；#966 `:27` 替换、删除、到期和路径约束；#967 `:8` settings cookie 发往适当 scope，遵守 Secure；#968 `:43` 外 parent domain/超大值拒绝，合法值仍能入 jar。
- `src/http_client/proxy_policy/native.rs`：#969 `:58` native matcher 保留按协议的代理来源与 bypass。
- `src/http_client/proxy_policy_tests.rs`：#970 `:57` CGI 只禁 HTTP env 两别名，ALL/HTTPS 仍有效；#971 `:112` 代理认证与无 scheme 主机兼容；#972 `:71` system fallback 需显式开启，按整图处理不偷偷补单协议；#973 `:128` system-only 的空/缺/显式 bypass 有实际请求观测；#974 `:17` 大写、再小写、再 ALL 的覆盖顺序；#975 `:91` Windows 按协议配置保留旧校验和 scope。
- `src/http_client/proxy_settings_tests.rs`：#976 `:118` 两类 client 都经过选定代理；#977 `:4` disabled 与自定义 loopback bypass 走直连；#978 `:98` 保存 pending 要重启，当前 client policy 不热替换；#979 `:59` 校验并规范 draft，不持久化无用配置。不是运维机器系统代理实测。
- `src/implementation_lines/tests/compile_checks.rs`：#980 `:71` compiled-out 分支固定错误码和 409；测试本身不是各 provider feature 的构建证明。

**本地运行时、访问 key 与持久化**

- `src/local_runtime/access_keys/editing_tests.rs`：#1047 `:57` legacy hash-only key 只在实际验证通过后捕获可管理材料，不轮换；#1048 `:17` copy 重启后可恢复，catalog/数据库无明文；#1049 `:93` 缺封装 key 时揭示失败关闭，原 token 认证及恢复不被破坏；#1050 `:127` 调换 sealed payload 不能揭示别的 key；#1051 `:144` 调总额保留已花费、hold 和轮换语义，失败原子。
- `src/local_runtime/access_keys/importing.rs`：#1052 `:109` sealing 失败整批回滚，原 key/余额不动；#1053 `:40` import 保留限制，拒重复或非法 token。
- `src/local_runtime/access_keys/lifecycle_tests.rs`：#1054 `:9` disable/enable 不改身份和额度，跨重启保持；#1055 `:69` enable 不延长原 expiry。
- `src/local_runtime/access_keys/provider_identity_tests.rs`：#1058 `:134` absent/empty/unrelated restriction 不混同；#1059 `:70` alias 的 discovery/请求/fallback 一致，无需重写 key；#1060 `:213` registry 畸形时 discovery/auth 同时失败关闭；#1061 `:180` alias 不突破 group/admission/revocation；#1062 `:42` 等待中的 identity snapshot 不变，可拒损坏 registry。
- `src/local_runtime/access_keys/secret_compatibility_tests.rs`：#1063 `:5` 旧封装固定向量及容量限制兼容。
- `src/local_runtime/access_keys/tests.rs`：#1064 `:193` expiry、scope、无效 policy 全失败关闭；#1065 `:227` 轮换失败回滚 revoke；#1066 `:244` provider/model 限制同时过滤 discovery 和 routing；#1067 `:78` Responses scope 只准确切 lifecycle methods；#1068 `:154` 轮换单赢家，之后 revoke/delete 都拒绝；#1069 `:110` schema 1 升级保留主体和凭据，无明文落库；#1070 `:37` zero deduction 不排队等 writer，不修改 `updated_at`。
- `src/local_runtime/audit_rollups_tests.rs`：#1071 `:259` 旧成本 coercion 与删除后最新有效 key；#1072 `:38` 路由更新、删除、backfill 后 rollup 与 summary 一致。
- `src/local_runtime/maintenance/storage_tests.rs`：#1085 `:44` 有界 slimming 保 payload/rollup 并回收页；#1086 `:4` 非 incremental 旧库不隐式改模式；#1087 `:87` 仅老 completed trace 瘦身，不扰动 rollup。
- `src/local_runtime/model_identity/guards_tests.rs`：#1088 `:57` 空状态 rename 首个旧请求仍解析到新身份；#1089 `:6` failure 字段无损、过期撤销不能还原旧身份；#1090 `:69` 库存/alias 超容量时无写入。
- `src/local_runtime/model_identity/tests.rs`：#1091 `:160` blocked 健康状态保持，旧 ID reset 同行；#1092 `:127` collision、chain、cycle、retarget 无部分更新；#1093 `:76` 新旧并发 completion 收敛且重开可读；#1094 `:29` rename 后旧完成不得重建旧行。
- `src/local_runtime/model_states/recovery_tests.rs`：#1095 `:41` 时钟回拨不破坏严格 token 递增、不用 schema 迁移；#1096 `:66` 最大可持久时间戳失败关闭不 panic。
- `src/local_runtime/refill_lock/tests.rs`：#1097 `:52` owner cancel 释放 admission；#1098 `:21` 跨实例同 provider 互斥、drop 释放；#1099 `:4` 同 task stripe 的其他 provider 不被错误阻塞。
- `src/local_runtime/tests.rs`：#1100 `:290` schema 1 加维护索引且 retention 有界；#1101 `:405` 分页总数稳定、切片不重叠；#1102 `:122` 重启后 stream terminal 幂等及过滤；#1103 `:184` 只对有证据的取消记录断连，first terminal wins；#1104 `:216` 费用使用已持久 token 和共享费率；#1105 `:258` crash recovery 只退休 stale 实例；#1106 `:354` 模型成功/失败状态持久；#1107 `:32` 压力统计全量 running，超过列表上限仍计；#1108 `:55` 拒绝更高 schema 但不重写；#1109 `:4` shutdown 等 detached stream finalizer 完成。

**管线授权、生命周期与预算**

- `src/pipeline/attempt_audit.rs`：#1181 `:97` 最近实发 attempt 不是赢家；重访 provider 时审计归属更新。
- `src/pipeline/fallback_authorization.rs`：#1191 `:113` refresh alias 不推断其他 provider 权限；#1192 `:87` refresh 只重置 key 授权，不清 route grant；#1193 `:134` rename 不是跨 provider fallback，已有 attempt ID 不重写；#1194 `:148` send/fallback 只扩展同 principal；#1195 `:169` 无约束 route 也不是显式 fallback 授权；#1196 `:101` unrestricted 或 empty key grant 不准任意 fallback。
- `src/pipeline/lifecycle_cash_tests.rs`：#1197 `:11` cash admission 输出未被领取时，已尝试与未尝试的 durable receipt、金额、pending 数区分；不把未知送达当零结算。
- `src/pipeline/lifecycle_handoff_tests.rs`：#1198 `:148` handoff 前取消保留真正观察到的 upstream 状态；#1199 `:16` route error 无论被领或未领只 refund 一次；#1200 `:69` SSE handoff 后马上 drop，只有 stream owner refund。
- `src/pipeline/lifecycle_tests.rs`：#1201 `:8` 未领 admission 输出取消并还一次额度；#1202 `:148` 排队服从 caller deadline/shutdown 且不落存储；#1203 `:78` waiter drop 不抹已提交成功/失败，不重复 refund。
- `src/pipeline/pre_model_mapping.rs`：#1204 `:65` enable flag、组优先级、映射不递归。
- `src/pipeline/request_budget_capacity.rs`：#1205 `:37` tool fallback 被拒不授同账户 capacity replay。
- `src/pipeline/request_budget_closeout_tests.rs`：#1206 `:4` 最后一格已 admit 后还能 close in-flight，不延长截止；#1207 `:76` 普通/已释放 owner 保持原 deadline；#1208 `:32` paid closeout 保留原错误、不准新 generation；#1209 `:96` drop 不会产生自主 finalizer；#1210 `:56` closeout 有界，迟到成功不会覆盖。
- `src/pipeline/request_budget_stream_tests.rs`：#1211 `:25` stream 不复活取消，也不切到另一 attempt；#1212 `:5` stream 保持 handoff fence 和原 deadline。
- `src/pipeline/request_budget_wait.rs`：#1213 `:60` 保留首个取消原因，区分 shutdown 与 caller；#1214 `:81` 已完成拒绝至多一次 readmission，送达未知无重试；#1215 `:115` 显式可信 deadline 约束长等待及 stream；#1216 `:102` 长等待可超 15 分钟但不能复活取消 owner。
- `src/pipeline/stage_route_health_redis_tests.rs`：#1217 `:68` **ignored**，真实 Redis quota/breaker 正好两次 MGET；#1218 `:41` credential-scoped key 优先于 account；#1219 `:53` 空批结果为空，未直接证明连接零次。

**管线入口、终结及重试**

- `src/pipeline/stage_auth.rs`：#1220 `:313` required key 缺 Bearer 拒绝；#1221 `:292` 正确 Bearer 成 session；#1222 `:321` `x-api-key` 成 session；#1223 `:305` 错 Bearer 拒绝；#1224 `:332` 平台 key 写入路由元数据；#1225 `:370` 无效 adapter key 拒绝；#1226 `:252` 本地 key 不绕到 dev auth；#1227 `:279` 无 adapter/key 的明确开发模式继续可用；#1228 `:352` adapter 的 valid key 成 session。
- `src/pipeline/stage_filter.rs`：#1229 `:310` blocked 内容给 `ContentFilter`；#1230 `:302` clean 通过默认链；#1231 `:328` 禁用链不拦截；#1232 `:320` 空消息放行；#1233 `:294` 无配置放行。可表驱动，但需保留明确的错误类型。
- `src/pipeline/stage_finalize/buffered.rs`：#1235 `:223` embeddings 的 input-only usage 不充作 chat fallback；#1236 `:205` embeddings 保持 legacy alias 和推导总量。
- `src/pipeline/stage_finalize/credential_model_failure_tests.rs`：#1237 `:5` native 网络诊断和预算取消不持久化为模型故障。
- `src/pipeline/stage_finalize/stream_failure.rs`：#1240 `:47` stream 取消不算 upstream failure，不捏造断连。
- `src/pipeline/stage_finalize/tests.rs`：#1241 `:189` stream completion 语义写入 route trace；#1243 `:125` 解顶层 response ID；#1244 `:80` Anthropic usage 字段；#1245 `:98` 缺 usage 实际是 `None`，需改名；#1246 `:104` OpenAI 缺 total 时推导；#1247 `:63` OpenAI 基本 usage；#1248 `:116` UTC timestamp 外形验证，不是完整日期语义；#1249 `:182` embeddings 映射独立协议族；#1250 `:134` trace 保留一等协议字段；#1251 `:170` retry count 与实际 provider 列表不同维度；#1252 `:39` 成功/失败的 stream snapshot 都拥有 rejected candidates，不伪增 attempt。
- `src/pipeline/stage_rate_limit/connect_proxy_tests.rs`：#1253 `:10` proxy 重启后同 gate 恢复原 tool 请求，受信 connect evidence 且诊断不带夹具秘密。
- `src/pipeline/stage_rate_limit/connect_recovery.rs`：#1254 `:19` 没有请求 deadline 仍有独立 recovery admission window。
- `src/pipeline/stage_rate_limit/connect_recovery_tests.rs`：#1255 `:103` 休眠等待中 drop 停止后续发送，attempt 计数保留；#1256 `:162` connect allowance 不能延长原 deadline；#1257 `:74` 持续故障恰五次实发且不污染下一请求；#1258 `:139` 连通恢复后不继承 30 秒模型响应时限；#1259 `:46` 安全 connect failure 恢复 tools、不惩罚账户；#1260 `:91` 未知送达/伪造 provider code 不能绕过 tool replay guard。
- `src/pipeline/stage_rate_limit/attempt_budget.rs`：#1262 `:308` diagnostic HTML 错误只计分一次并释放 sticky；#1263 `:361` 请求侧错误不降 availability。
- `src/pipeline/stage_rate_limit/capacity_tests.rs`：#1264 `:146` eligibility recheck 不扣限流或 attempt；#1265 `:21` 首 stream capacity 可重试一次，其他错误不行；#1266 `:136` 已 handoff owner 不得重试；#1267 `:69` 重复 capacity 跨 clone/recovery 合计只重试一次；#1268 `:99` 不安全 deadline 或过大提示不重试，也不裁短 delay 偷跑。
- `src/pipeline/stage_rate_limit/quota_send_tests.rs`：#1269 `:15` 实发 402 算 attempt，本地 pause 留备选的一次发送机会。
- `src/pipeline/stage_route/candidate_policy/call_flow_tests.rs`：#1270 `:45` candidate pairs 保映射行对齐和 route policy；#1271 `:90` 未准备或不兼容 candidate 在 send admission 被拒。
- `src/pipeline/stage_route/prefix_affinity.rs`：#1272 `:170` 单消息无隐式 session，多轮附加保持前缀 token。
- `src/pipeline/stage_route/tests/account_groups.rs`：#1273 `:142` 目录筛组后 candidate/投影行不失配；#1274 `:84` 未知组报 `account_group_not_found`；#1275 `:192` Redis cached candidates 在 queue 前先筛组；#1276 `:4` YAML 路径也筛组；#1277 `:236` 不回退组外 cached credential。两种来源的筛选和禁止组外 fallback 是独立保护。

## 记录 66

静态逐例审阅覆盖 Rust 根 lib 基线 **#1278–1454，共 177 例**，包含 provider 专项，没有内部跳号。编号沿用 `target/test-audit/rust-workspace-baseline.json` → `rust-suites.gateway.testcases` 的原始键顺序。下一起点为 **#1455** `preset::tests::api_presets::bedrock_and_cohere_profile_presets_use_native_adapters`。

以下路径均相对 `src/pipeline/`，`@` 后为测试定义行。**建议默认保留**，例外单独标注。仅核对源码与基线，未修改、未运行测试；FreeBuff 的合成 peer 与忽略型浏览器夹具均不代表真实上游或人工桌面验收。

### 路由与健康：#1278–1299

- `stage_route/tests/commandcode_zdr.rs`：#1278 @67 eligibility skip 后保留 `x-cmd-zdr=1`、返回 `invalid_commandcode_zdr`、零 attempt；#1279 @72 policy-denied 不锁存 header、返回 `provider_not_authorized`、零 attempt。共用断言在 @45–63。
- `stage_route/tests/egress.rs`：#1280 @189 未知组仍报 `account_group_not_found`，缺路由不伪装成 `gateway_network_unstable`，无候选、零 attempt；#1281 @91 恢复持久 checkpoint 基线、保留真实认证拒绝；#1282 @161 有候选但等待退出仍报 `gateway_network_unstable`，不发送；#1283 @371 checkpoint 捕获时尚无记录，随后插入的认证失败受写入 CAS 保护；#1284 @236 手动 reset 丢弃旧请求反馈且不改其他 provider；#1285 @210 较新的认证失败恢复后仍为 `blocked`；#1286 @395 没有 HTTP status 的额度拒绝仍为 `cooling` / `quota_exhausted`；#1287 @290 已恢复的 egress 丢弃迟到传输反馈、sweep `due_count=0`，但真实认证失败仍被记录；#1288 @346 恢复 CAS 不覆盖更新的外部失败。
- `stage_route/tests/identity_wait.rs`：#1289 @20 所有权冲突时保留旧候选、零 attempt；#1290 @15 零 attempt 时刷新到 `new-api`，延续授权和原 attempt 身份、不产生 projected 候选，网络错误仍为 `gateway_network_unstable`。共用断言 @87–113。
- `stage_route/tests/latency.rs`：#1291 @7 仅延迟变化不能打破本地亲和；候选失去资格后不再保留。
- `stage_route/tests/resolution.rs`：#1292 @74 Redis 空结果后使用 YAML；#1293 @4 无候选只验 `is_err()`，**建议加强为确认确切错误与无候选副作用**；#1294 @13 配置路由能产生候选并成功完成 route stage。
- `stage_route/tests/session_accounts.rs`：#1295 @100 三账户池经 Codex session header 持续选中同一账户；#1296 @141 排除 cooling 旧账户、随后固定新获准账户；#1297 @95 八账户池经显式 session 持续选中同一账户；#1298 @105 scope 区分已认证主体而不取决于 request ID 或 user label，缺失/无效身份不造 scope，兼容 alias 同 scope。#1295/#1297 共用 @78–91。
- `stage_route_health.rs`：#1299 @221 输出保持 `0..8` 输入顺序，观测并发峰值严格大于 1、至多 3。

### FreeBuff：#1300–1356

下列路径均相对 `src/pipeline/stage_send/freebuff_catalog/`。

- `live/chat/tests.rs`：#1300 @21 帧成本累计覆盖晚到的终止 framing；#1301 @4 首帧保留 `reasoning_details`/`cost=0.125`、没有 `stop`，尾部有 `[DONE]`/`stop`/空 delta、不重复 reasoning。
- `live/projected/tests.rs`：#1302 @107 转义及终止帧一起计费，恰好预算通过且余额 0，越界失败；#1303 @26 迟到 tool ID、稀疏索引仍正确关联，Responses 保留 `"{ \"x\":1 }"` 与两个原 call ID，Messages 正确结束为 `tool_use`／`message_stop`，不造 usage；#1304 @83 保留原生元数据与原始 frame，不编造 thinking 或 token，sequence number 连续；#1305 @133 拒绝多 choice，数组工具输入 Messages 错而 Responses 可接受。
- `live/source/tests.rs`：#1306 @51 预读不确认 terminal consumption，以实际消费决定确认且回调一次；#1307 @91 已排队 delta 先于分类错误，随后流 fused；#1308 @12 有界轮询，释放时直接 drop 原 future，不后台继续。
- `protocol/request/tests.rs`：#1309 @28 完整展开分配前拒绝超限消息；#1310 @4 未改请求可恢复 raw，政策编辑后拒绝；#1311 @21 序列化转义后的准确字节上限通过，少一字节失败。
- `tests/boundaries.rs`：#1312 @16 排队后重新检查 grant，不能沿用排队前权限；#1313 @46 两项并发审批不能共享第一个 claim；#1314 @4 缺现有设备登记返回 409，无 peer hit、无 claim。
- `tests/cancellation/edges.rs`：#1315 @50 admission/headers 阶段取消报 `caller_cancelled`，不猜 run 或费用、不发 FINISH；#1316 @26 report 后 drop 任务确实取消且无 detached FINISH/END；#1317 @116 函数工具响应 200、原 completion，FINISH 一次、13 credits、attempt `[1]`；#1318 @4 经本地 HTTP shutdown 返回 503 前只执行一次 `cancelled` FINISH，保留 13 credits；#1319 @87 START 未确认与 FINISH 拒绝均不重放或换供应商，前者 502 `freebuff_business_run_unconfirmed`。
- `tests/cancellation.rs`：#1320 @150 report 后取消对原 `synthetic-run` 发一次取消 FINISH，1 step、direct/total 均 13，不发 END，不将成本写零。
- `tests/cancellation/journal.rs`：#1321 @10 各不确定阶段 drop 后重开仍保留 claim/阶段与 run ID 已知性，totals 仍未知，不重放；#1322 @90 START 未知和 FINISH 被拒均为 502，但 journal 不混淆其费用、阶段或 FINISH HTTP 状态。
- `tests/cancellation/phases.rs`：#1323 @52 FINISH 中取消等待同一 ACK，仅一次 FINISH；#1324 @27 START 中取消先等真正的 `synthetic-run`，然后仅一次 `cancelled`、0 step/credit FINISH；#1325 @4 已取消且成本未知时零 FINISH，不伪造零成本。
- `tests.rs`：#1326 @101 主动取消/调用方 drop 不购买、不占 permit、不留待审/claim，后续审批 409；#1327 @164 完成数据无效或未知均 502，admission/chat 各一次，已知成本可记 `failed`，未知不发 FINISH，后续不重买；#1328 @128 不支持的 intent 字段在报价/购买前 400；#1329 @60 等待不占有购买资格，审批后一次 admission/chat/FINISH，原 completion、1 step、13 credits。
- `tests/protocol_json/boundaries.rs`：#1330 @83 pending 取消返回 409，admission/chat/FINISH 与 claim 均无；#1331 @4 有损字段在 catalog/quote/purchase 前返回 400。
- `tests/protocol_json.rs`：#1332 @113 Messages 为 `message` / `end_turn`，保留 `native answer`、工具输入结构、usage 3/4，一次 chat/原 owner 完成 13 credits；#1333 @109 Responses 为 `response` / `completed`，保留文本、原生数据、`reasoning_effort=high`、usage 3/4，同一 owner 一次 finish，审批前无 admission。共用 `success` @25–103。
- `tests/protocol_json/projection.rs`：#1334 @91 input tokens=3、缺 output/details 仍缺，保留原始 `cost=0.1` 并完成结算；#1335 @33 字面 `<tool_calls>` 不执行，`lookup`/`out-1` 保留，参数词法及 `&amp;` 不做破坏性改写；#1336 @74 无法投影的原生结果返回 502、FINISH 标失败，不重放。
- `tests/protocol_sse/controls.rs`：#1337 @5 调用方关闭、shutdown、deadline、普通 drop 和 terminal drop 分别验证成功帧不能伪造、未知成本不 FINISH、已知成本最多一次 FINISH，取消路径保留 13 credits 且无第二次支付/attempt。
- `tests/protocol_sse/failures.rs`：#1338 @154 Messages 数组工具输入导致 502，一次 chat，原账以 `failed`、13 credits FINISH；#1339 @16 坏尾部、费用未知、FINISH 拒绝不发成功末帧，也不重放；未知无 FINISH、已知走原 13 credits；#1340 @108 JSON fallback 与 cost-only 都可结束，保留原 tool/reason，不造 thinking/signature，未知 token 不出现；#1341 @70 工具在 EOF 前增量暴露原 `tool-1` 与 `extra_content`，无提前 terminal/FINISH，原 attempt `[1]`、26 credits。
- `tests/protocol_sse.rs`：#1342 @37 partial/reasoning/gateway delta 在 EOF 前可见，无伪造 thinking/signature，原 FINISH 13 credits 完成后才有 terminal；只发一次流请求。
- `tests/protocol_sse/semantics.rs`：#1343 @4 `length`、`content_filter` 在原审计中可区别；HTTP 200，FINISH 为 `completed`，chat 一次。
- `tests/public_sse/controls.rs`：#1344 @5 Chat SSE 先出 partial，关闭/shutdown/deadline 不伪造 `[DONE]` 或成功计数；按阶段无 FINISH 或原 FINISH 一次，已知取消成本 13，无二次发送。
- `tests/public_sse/failures.rs`：#1345 @20 坏尾、未知成本、拒绝 FINISH 时无 `[DONE]`/`stop`、无重放，未知无 FINISH、已知 13；#1346 @79 JSON fallback 中 answer、`[DONE]` 各一次，保留 reason/扩展及实际 total tokens=7，FINISH 一次 13；#1347 @159 已知 13 credits 仍完成，但不输出 prompt/completion token，账本 total tokens `None`；#1348 @110 原生 tool fragments 增量透传，不启动第二 attempt。
- `tests/public_sse.rs`：#1349 @108 200 SSE 先发 partial/native thought，原 FINISH ACK 前不发 `stop`/`[DONE]`。
- `tests/purchase_cycle.rs`：#1350 @144 当前 claim 未 END 时下一次购买 409 `freebuff_public_existing_claim` 且不新建 pending；原 END 后计数正确递进。
- `tests/run_journal.rs`：#1351 @12 保存/归档 `finish_accepted`，run ID 已记录、1 step、13 credits、成本 0.1、上游估算 0.02、FINISH `completed`/200；#1352 @59 存储失败返回 503，拦截后续 wire、无 FINISH/重试，仍只有一次 admission/claim。
- `tests/send_fences.rs`：#1353 @69 报价变化 409，admission、claim、outbound attempt 均为 0；#1354 @88 inspect 后、START 后复查健康，返回 503 `upstream_credential_unavailable`、不会发送 chat；仅 START 已成立时取消 FINISH，0 step/credit，attempt 与是否已 START 一致。
- `tests/ui.rs`：#1355 @19 合成 Chat 购买周期 fixture，验重复购买 409、显式 END 前后计数、不同 claim ID、路由 revision 不变、终态 `(0,2)`；基线 `ignored=true`。**保留忽略型手测入口，不计常规执行通过。**
- `tests/ui_sse.rs`：#1356 @29 合成三协议浏览器 SSE 生命周期 fixture，验固定动作序列、文档和检查点；基线 `ignored=true`，需 `GATEWAY_FREEBUFF_PUBLIC_SSE_UI_ROOT`、新 synthetic root 和专用 normal-main 浏览器，有 1800 秒上界。**同样单列，不计常规或真实上游验收。**

### Fallback、等待与流：#1357–1386

- `stage_send/model_fallback.rs`：#1357 @388 JSON、Responses 嵌套对象和流暴露请求别名而非 `gpt-5.4`；Messages 使用请求的 Claude 模型名，raw 审计保留实际 snapshot。
- `stage_send/recovery_wait/identity/tests.rs`：#1358 @119 无 alias、旧新并存、隐式账户均 fail closed；#1359 @134 账户/模型/协议/组变动均不是 rename；#1360 @88 同显式账户可重复刷新，保留 credential/model/adapter，零 attempt 且不加 projected 候选；#1361 @156 staged mapping 保留旧路由，外部 projected 账户拒绝重写。
- `stage_send/recovery_wait/identity/tests/wait_policy.rs`：#1362 @72 拒绝歧义、projected 与隐式归属；#1363 @13 旧候选查新 policy 后仍按更严模式和 20 秒；#1364 @40 原/现任一 disabled 都不能经 rename 复活；#1365 @55 staged mapping 维持 `Bounded`/30 秒，缺失映射不猜。
- `stage_send/recovery_wait/memory_tests.rs`：#1366 @41 identity reservation 占用队列容量、释放后可重新入队；#1367 @26 本地增加 `ProviderAliases::WAIT_SNAPSHOT_BYTES`，远端计量不变化。
- `stage_send/recovery_wait/session.rs`：#1368 @98 缺失/非法/冲突 root 均不推导任务树；#1369 @64 子线程共享同 root，另一个 main 独立；#1370 @45 请求 ID 不同但兼容 root alias 同身份，不同 root 不同；#1371 @128 16 个 main 已满仍可接子线程，新 main 被拒，释放后可接新的 main。
- `stage_send/responses_bridge_stream_tests.rs`：#1372 @73 cancellation 释放底层流，一次 poll/一次 drop；#1373 @15 缓冲保留 `Hello`、`test-model`、usage、`completed`，一次 drop；#1374 @51 返回原 `ServerError`，交反馈前释放底层，一次 poll/drop。
- `stage_send/early_stream_tests.rs`：#1375 @100 混合 CRLF、空 chunk 后重播无空块、拼回字节不变；#1376 @11 不同 chunk 合并方式均报 `Upstream stream failed before output`；#1377 @119 恰 `PREFIX_LIMIT` 时 EOF 报 `Upstream stream ended before output`，有 tail 时原序重播；#1378 @67 跨块 BOM 后早错仍拒绝，有输出时完整原样重播；#1379 @140 preflight pending 时未 drop，取消后立即单次 drop；#1380 @27 同块先有可见输出则保留原 chunk，不以随后错误覆盖；#1381 @171 首输出前能力拒绝可 fallback，且被判为显式 admission rejection；#1382 @187 TTFT 超时 drop 一次，`upstream_stream_ttft_timeout`、504、不可 retry、可 fallback；#1383 @46 超检查预算不继续解析，交接完整且不重排。
- `stage_send/stream_diagnostics.rs`：#1384 @163 巨帧与碎片 BOM 后仍取得错误帧证据；#1385 @136 嵌套错误只描述 `connection reset by peer`，不重复包装；#1386 @142 普通 delta 不入错误候选，显式 error event 等仍入候选。

### 发送门、指标与包装：#1387–1401

- `stage_send/tests/admission.rs`：#1387 @95 请求级 stop 不借前 provider 的错误身份，不插 rejected candidate；#1388 @74 success/stop/已发送 next 保存各自观察值，`Some(None)` 不变，无 rejected candidate；#1389 @18 未发送 next 恢复原三态、不增既有 attempt，安全诊断保留 `cred-1`/`gpt-4o`/`upstream_credential_unavailable`，不含密钥，记录限 100；#1390 @54 未发额度拒绝也保留跨 provider 授权门，零 attempt，有一条 rejection。
- `stage_send/tests/dispatch.rs`：#1391 @4 空候选只验 `is_err()`。**建议加确切错误与零 send/attempt 断言。**
- `stage_send/tests/metrics.rs`：#1392 @137 direct cancellation guard 只给 pending attempt 计一次 `cancelled`；#1393 @23 用已解析模型与 attempt 耗时记指标，非 `unknown_model`，请求只计一次；#1394 @4 success 与失败分别记录，失败类 `rate_limited`；#1395 @66 真实首 token 前不填 TTFT，出现后记录延迟，terminal reason 只记一次。
- `stage_send/tests/packing.rs`：#1396 @14 Messages 为 `message`、内容 `Hello!`；#1397 @23 legacy 为 `text_completion`、`Hello!`/`gpt-4o`；#1398 @4 chat 为 `chat.completion`、`Hello!`/`gpt-4o`；#1399 @33 请求模型 `gpt-4o` 优先于 upstream 模型；#1400 @42 buffered sources 往返保持列表与 `Hello!`，不凭空加入 usage；#1401 @65 空 sources 时两种旧格式均没有 `gateway_sources`，仍有文本。#1396–1398 可参数化，但需保留各协议独立断言。

### 重试与选择：#1402–1447

- `stage_send/tests/policy.rs`：#1402 @74 Canvas host generation 不重放；#1403 @483 capability memo 只允许跳到明确授权的 provider；#1404 @353 capability refusal 可继续工具会话、跳过同 provider sibling，不记 provider failure；#1405 @96 capacity 不惩罚账户健康或 AIMD；#1406 @215 禁浏览器 fallback 的错误明确包含 `pure HTTP`；#1407 @228 禁用浏览器仍保留 `upstream_status=403`、requirements 与 `original_code=chatgpt_web_browser_challenge_required`；#1408 @252 无 stage metadata 也保留 `upstream_status=401`；#1409 @279 无 runtime seed 不升级稳定服务端错误；#1410 @167 仅 access token 也可按规则升级；#1411 @263 仅 cookie 也可升级；#1412 @185 布尔 flag 禁 request-time browser；#1413 @200 mode flag 同样禁用；#1414 @178 默认允许。
- `stage_send/tests/policy.rs`（续）：#1415 @118 rate limit → `FailureKind::RateLimited`；#1416 @124 server error → `FailureKind::General`；#1417 @156 不确定限流 admission 不反馈为 provider 失败，真实 server error 仍反馈；#1418 @464 模型 fallback 的 account grant 不跨 hop；#1419 @428 只有已发送的结构化 model-not-found 能推进下一 hop；#1420 @46 普通 Web media 单 attempt、chat 不变；#1421 @343 Gemini Canvas browser video 不重试 429；#1422 @312 image edit `max_retries=0`；#1423 @322 program chat `max_retries=0`；#1424 @332 program video 排除 429、保留 500；#1425 @302 标准 chat 保留 429；#1426 @291 Udio media 排除 429、保留 500；#1427 @136 auth error 不换候选；#1428 @142 bad request 不换；#1429 @148 不确定限流 admission 不换；#1430 @130 server error 可换；#1431 @4 对话流允许、非流入口的非法 `stream` 按规则 400。#1415–1416、#1421–1430 中的同构分支可表驱动，不能合并掉协议例外。
- `stage_send/tests/selection.rs`：#1432 @234 规范化终止语义映射 `content_filter`；#1433 @61 跟踪 LumaLabs video family、无对话 family；#1434 @27 跟踪原生 modality family、无对话/tool family；#1435 @4 跟踪 OpenAI Responses bridge 的 protocol/conversation/tool 语义；#1436 @44 跟踪 Producer image family、无对话 family；#1437 @112 工具注入后跟踪 prompt-only、`xml_fallback` 与规范化 tool choice；#1438 @78 Suno 媒体 family、无对话 family；#1439 @95 Udio 媒体 family、无对话 family；#1440 @139 XML 转一个工具调用、清除 XML 文本并以 `tool_calls` 结束；#1441 @188 已有 native tool call 不升级 XML，仍仅原一条。#1433/#1436/#1438/#1439 可表驱动但保留各 family 预期值。
- `stage_send/tool_bridge.rs`：#1442 @183 Together namespaced 模型不走 text-only bridge，保留 OpenAI native tools。
- `stage_send/tool_stream.rs`：#1443 @134 Anthropic 不在 raw 检测、只在 normalization 后；#1444 @92 未注入 tools 时关闭检测；#1445 @125 endpoint translation 只在 normalization 后检测；#1446 @107 原生 OpenAI chat/completions 只在 raw 检测；#1447 @116 Responses upstream 只在 normalization 后检测。

### `PipelineContext`：#1448–1454

- `mod.rs`：#1448 @511 直接存入 bearer 字段后可读回 `"my-token"`；#1449 @476 新建 context 的 session、路由、凭据、provider/语义、评分等字段为空，预扣 0、无注入工具；#1450 @461 两个 context 的 request ID 不同；#1451 @517 query params / request headers 默认空；#1452 @524 直接赋值后读回 provider ID/label/adapter/模型/协议及分数 `0.91` 等；#1453 @560 直接填充后的头字段可读回；#1454 @468 请求开启 stream 时 context 保持 `true`。**#1448/#1452/#1453 主要校验字段赋值，建议在有真实入口传播契约覆盖后再考虑替换；不把它们记作认证、provider dispatch 或 header 传播已验。**

## 记录 69

只读完成 **144 个编号**：#701–707、#723–846、#848–860。未重复审 #708–722；#847 不在委派范围。编号取自 `target/test-audit/rust-workspace-baseline.json` 的 `rust-suites.gateway.testcases` 原顺序。下列 `:行` 是对应源码测试入口；同一组路径以前缀 `src/http/routes/` 为基准。未运行测试，不把清单登记算通过。

## Gemini / Gemini Live

| 编号 | 源码与实际检查 |
|---|---|
| 701 | `gemini_stream_error_tests.rs:53`，drop pending 响应后 source drop 一次、completion 回调一次且非成功。 |
| 702 | 同文件 `:11`，两类错误穿过 HTTP 200 流体后仍保留错误种类与来源，流终止，失败回调和 source 清理归唯一 owner。 |
| 703 | `gemini_live/tests.rs:5`，setup 保留 model、空 contents/tools，省略未配置的三个可选字段。 |
| 704 | 同文件 `:26`，turn 保留 model/contents，省略空的 toolConfig、thinkingConfig、system_instruction、tools。 |
| 705 | `:84`，精确比较多模态 contents 与独立 system_instruction，不把 system 历史当会话轮次。 |
| 706 | `:134`，精确比较 tool call/response ID 和顺序，覆盖错误参数的 fallback。 |
| 707 | `:55`，显式 toolConfig 优先于 fallback，thinkingConfig 中 `false` 等值保留，system 拼写转换。 |

## Accio、ChatGPT、Dim

| 编号 | 源码与实际检查 |
|---|---|
| 723 | `internal_console/accio_oauth/tests.rs:170`，仍可用 refresh 的已过期 access 被保存，原绝对 expiry/refresh 保留。 |
| 724 | `accio_oauth/tests/failures.rs:173`，已受理 import 输给原 CAS 后 `SaveUnconfirmed`，无 saved revision/credential，重复请求不写第二次。 |
| 725 | 同文件 `:5`，动作核 secret grant、管理 owner、原 revision；轮询 no-store；过期目标不消耗 Ready。 |
| 726 | `:130`，手动 cancel 丢弃迟到交换材料，drop waiter 走 Failed，两路均不写 credential。 |
| 727 | `:228`，refresh context 改变时不静默沿用/清除未知辅助 secret，Ready 和原文档仍在。 |
| 728 | `:70`，额外字段、外产品覆盖、缺失或歧义设备均被拒。 |
| 729 | `accio_oauth/tests.rs:20`，交换不可重放，已接收保存不归 HTTP waiter，保存完整材料并防重复。 |
| 730 | 同文件 `:123`，重授保留 stable ID、禁用状态、标签、模型及设备；替换认证副本。 |
| 731 | `chatgpt_oauth.rs:94`，无 Referer 的浏览器 GET/POST 对同一 Host 得相同 session host，换 Host 则不同。 |
| 732 | `chatgpt_web_browser.rs:289`，session 读取失败映射指定诊断和错误码，不回显私有 worker 文本。 |
| 733 | 同文件 `:320`，显式本地 capture 的字段与操作校验拒绝 OAuth/任意远程 host；也检查 `host` 为未知输入字段。 |
| 734 | `chatgpt_web_login.rs:84`，注册和取消按 owner/scope，其他 owner 查不到；drop guard 清注册，覆盖早期 cancel。 |
| 735 | `dim_oauth/tests/catalog.rs:152`，失败 503、迟到结果冲突 409，无外来 catalog 或 revision 更新；不触发推理。 |
| 736 | 同文件 `:54`，catalog 读 no-store、绑原 provider/credential/revision；正常 CAS 保留 secret 和精确协议请求。 |
| 737 | `:188`，I/O 后撤销 consent，回 403/no-store，文档不变。 |
| 738 | `dim_oauth/tests/flow.rs:6`，错 state 400、不消耗；正确 callback 进入 Ready、仅一次交换而不保存。 |
| 739 | 同文件 `:132`，手动与 listener 回调共享单次消费门，只有一次交换。 |
| 740 | `dim_oauth/tests/safety.rs:79`，取消挂起 token body 后交换失败、Cancelled、任务 join、无保存。 |
| 741 | 同文件 `:105`，drop 手动交换后 Failed，不可重用 code，peer 一次。 |
| 742 | `:132`，错误 state 保持 WaitingUser；匹配 state 的拒绝进入 Failed，无 token 请求。 |
| 743 | `:38`，过时 revision 在 exchange/save 两阶段返回 409，未产生额外网络或写入。 |
| 744 | `:6`，站点、未知字段、陈旧 revision 分别拒绝，响应 no-store，peer 零命中。 |
| 745 | `dim_oauth/tests/saving.rs:70`，已受理保存 CAS 失败，不 rebase、不二次交换或写入。 |
| 746 | 同文件 `:6`，目录读取失败报 `dim_catalog_read_failed`/SaveUnconfirmed，无部分发布。 |
| 747 | `:163`，重授 subject 不匹配 400，原账户保留。 |
| 748 | `:111`，重授原 ID、禁用状态、标签、人工模型/其他 secret 保留，更新认证及四条 catalog。 |
| 749 | `:31`，目录读取后等 publication 时 token 到期，不提交，也不通过第二次 import 补写。 |

上表省略的 `accio_oauth/...`、`dim_oauth/...` 等短路径均位于 `internal_console/`。

## Freebuff 设备、catalog、claim、inspection

| 编号 | `internal_console/` 下源码与实际检查 |
|---|---|
| 750 | `freebuff_device_tests.rs:60`，读不生成 key；显式注册封存材料、重建可签精确 catalog，回复 no-store/不含合成私料。 |
| 751 | 同文件 `:208`，commit 后 fence 失败返回冲突但保留已知 ready receipt，不重做远程注册。 |
| 752 | `:177`，POST 后 revision 变化留下 1 条 pending，不标 ready。 |
| 753 | `:17`，无本地 secret owner 的 Server 返回 409 和结构化原因。 |
| 754 | `:10`，无 grant 返回 403。 |
| 755 | `:136`，POST 未确认只能拿原 attempt 精确确认、单次重试，两个 POST 绑定同一材料。 |
| 756 | `freebuff_device_state_tests.rs:21`，空状态不生成设备、不联系 peer；未确认状态有 attempt ID，离线读取/协调不额外联网。 |
| 757 | 同文件 `:63`，foreign revision/origin/product 不能读状态，DB 无 key、peer 零请求。 |
| 758 | `:6`，状态入口无 grant 返回 403，非支持 owner 409。 |
| 759 | `:110`，已存 receipt 在不完整确认或远端拒绝时保持；显式确认后才替换。 |
| 760 | `:207`，不精确/不完整确认不越过网络边界，peer 空。 |
| 761 | `freebuff_catalog_tests.rs:223`，slot 忙返回 409，取消 pending future 后 permit 恢复。 |
| 762 | 同文件 `:41`，读明确选中的禁用账户 `b`，返回同 revision/client/origin 与两个模型；不发布 wire secret。 |
| 763 | `:164`，读后 grant 撤销/改 revision 各返回 403/409，使用原 `synthetic-b`。 |
| 764 | `:96`，拒 foreign target 和额外材料，避免进行 fetch。 |
| 765 | `:133`，拒其他产品及 login audience，400。 |
| 766 | `:31`，旧 revision 409。 |
| 767 | `:25`，无 grant 403。 |
| 768 | `:197`，上游失败转 503，不回显 token 或诊断 body。 |
| 769 | `freebuff_claim/tests/browser.rs:5–6,48–100`，**显式 `#[ignore]`** 的 normal-main 外部浏览器 fixture；按 checkpoint 核 cancel 后 `(1,0)`/零 peer、end 后 `(0,1)`/精确 wire、重启后原 revision/历史与 grant 边界。Rust 单测入口本身不等同已完成外部点击。 |
| 770 | `freebuff_claim/tests/finish.rs:3`，已从模型目录移除仍能结束原 claim，签名 DELETE 精确，已解除且进入历史、退款/脱敏正确。 |
| 771 | 同文件 `:98`，非终态或失败结束保留活动义务 `(1,0)`，不凭非终态回执释放。 |
| 772 | `:132`，真 grant/revision 在 DELETE 后撤销时原记录仍在，未发布历史。 |
| 773 | `freebuff_claim/tests/history.rs:3`，21 条历史分页 20+1；结束旧项读历史而不改新活动 claim。 |
| 774 | 同文件 `:57`，离线重开保留 journal；sealed 字段破坏报 503 而非当作不存在，DB 仍 1 条。 |
| 775 | `freebuff_claim/tests/preflight.rs:118`，权限改变后原 claim 不伪装不存在，记录保留，不打 peer。 |
| 776 | 同文件 `:54`，本地读取不生成 key、fetch 或接管外来 session，结果 no-store。 |
| 777 | `:143`，读不拿执行 guard；end 不能夺走已占 guard，只允许 GET 检查，不删义务。 |
| 778 | `:87`，提交 authority secret 422/no-store，非法 attempt 400。 |
| 779 | `:3`，核普通 grant、revision、本地 owner；拒绝路径无活动/历史新增。 |
| 780 | `freebuff_claim/tests/tcp/roundtrip.rs:4–67`，真实 loopback TCP 的本地读→精确签名结束→同 port/root 重建→历史还原；原 grant 不可继续使用，重新授权后重复 end 来自历史，不再 DELETE。 |
| 781 | `freebuff_inspection_tests.rs:98`，准确账户 `b` 与已存模型、签名 GET、强类型 session/meter，核无 claim/purchase 和敏感字段。 |
| 782 | 同文件 `:249`，非成功/畸形响应 503、不泄漏，peer 命中数固定、不重试。 |
| 783 | `:209`，已 fetch 后撤 grant/换 revision，拒绝迟到显示。 |
| 784 | `:28`，过期 revision 409。 |
| 785 | `:174`，拒未存模型、目标、origin 与自带 secrets。 |
| 786 | `:22`，无 grant 403。 |
| 787 | `:38`，无注册本地设备不可 inspection，报 409/结构化原因，不 bootstrap 或 purchase。 |
| 788 | `:154`，未注册返回 409；peer 零请求，DB 无新设备 key。 |

## Freebuff 登录 / pending

| 编号 | `internal_console/` 下源码与实际检查 |
|---|---|
| 789 | `freebuff_login/tests/flow.rs:151`，提交 CAS 冲突为 SaveUnconfirmed，无凭据；重导入不重放已准备保存，mock 计数 2。 |
| 790 | 同文件 `:4`，普通路由区分等待/poll，保留节奏，受理保存不依赖 waiter，服务端材料只落一次。 |
| 791 | `freebuff_login/tests/reauthorization.rs:58`，设备改变/账号错误在初始化前 400/no-store，mock 零。 |
| 792 | 同文件 `:16`，重授重用 `original`、设备/模型/agent，兄弟账号 token 不变。 |
| 793 | `freebuff_login/tests/safety.rs:80`，管理 owner/grant/revision 检查在 poll/save 前，正常 cancel 仍有效。 |
| 794 | 同文件 `:129`，自定义业务 origin/path/shared auth 400/no-store，mock 零。 |
| 795 | `:4`，authority/grant/origin 和 extractor 失败都保持 no-store，mock 零。 |
| 796 | `freebuff_pending_tests/admission.rs:76`，drop、变价、迟到 grant 均不建义务或购买。 |
| 797 | 同文件 `:23`，approve 仅 `{"delivered":true}`，此时零 DB 义务；仅原请求消费后建 1 行、购买 1 次。 |
| 798 | `:138`，receipt 跨原请求/caller/body bytes 无效，无义务和购买。 |
| 799 | `freebuff_pending_tests/authority.rs:120`，已交付批准遇 grant/revision 变化无效，购买零。 |
| 800 | 同文件 `:86`，消费前重认证管理 key，失败购买零。 |
| 801 | `:4`，缺 grant、错误 origin、陈旧 quote、注入 authority 被拒，异常仍 no-store。 |
| 802 | `freebuff_pending_tests/binding.rs:3`，binding 忽略调用方 identity hint、使用精确本地账户；替换候选材料纳入拒绝检查。 |
| 803 | `freebuff_pending_tests/boundaries.rs:68`，16 个有界 slot；approved 未消费仍占 slot，释放后可继续，购买零。 |
| 804 | 同文件 `:3`，展示 request ID/报价但不泄漏；cancel/drop/expiry 后迟到决定不可再次使用。 |
| 805 | `:124`，drain 关闭 waiter、使已交付批准不能兑现，购买零。 |
| 806 | `:161`，同一原始请求只能一条等待 quote。 |
| 807 | `freebuff_pending_tests.rs:56`，管理读取返回 `pending: []`，不是购买入口。 |

## Grok、Kiro 与 LobsterAI

| 编号 | `internal_console/` 下源码与实际检查 |
|---|---|
| 808 | `grok_oauth/device_tests.rs:68`，设备码流需 grant/revision，公共 view 不暴露私料，显式 import 才落盘。 |
| 809 | `grok_oauth/loopback_tests.rs:62`，验证 grant 与显式数字 loopback port，失败不分配 session。 |
| 810 | 同文件 `:154`，浏览器断开仍完成一次交换；止于 Ready、无导入，公共 view 不泄漏。 |
| 811 | `:125`，shutdown join 等待中 header 并释放端口，关闭后不接新会话。 |
| 812 | `:88`，错 state 不关闭 listener，匹配的拒绝关闭且不保存；400 不泄密/no-store。 |
| 813 | `grok_oauth/tests.rs:230`，重授保留 stable ID、operator policy，若新响应无 refresh 则清旧值。 |
| 814 | `grok_oauth/tests/failures.rs:90`，commit 失败为 `save_unconfirmed`，不提高 revision，状态可不用新 secret grant 查询。 |
| 815 | 同文件 `:36`，受理后并发 revision 改动，`console_revision_conflict`、无凭据、不重试。 |
| 816 | `:141`，过期/错误 grant 403、错误动作 revision 409，不消费 Ready receipt。 |
| 817 | `:216`，等待 publication 到期报 `grok_oauth_expired`/SaveUnconfirmed，无凭据。 |
| 818 | `:180`，限时等 publication 报 `grok_login_save_timeout`，释放锁后仍无假成功。 |
| 819 | `:245`，shutdown 后拒新保存，受理前材料仍 Ready，join 收口后 Cancelled。 |
| 820 | `:5`，导入前旧 revision 409，不消费 receipt、不 rebase。 |
| 821 | `grok_oauth/tests.rs:152`，受理保存不被 HTTP cancel/第二 caller 夺走，保存原 expiry/context/secrets，一条凭据及幂等结果。 |
| 822 | `kiro_oauth/tests/directory.rs:4`，显式 Identity Center directory；business URL 与 token endpoint/region 分离，保存对应 auth method/start URL。 |
| 823 | `kiro_oauth/tests/legacy.rs:200`，旧格式会话 cancel 后原文档逐值不变。 |
| 824 | 同文件 `:115`，冻结 effective extra refresh hash、root-only zero device 来源，保存所选机器和新 refresh。 |
| 825 | `:24`，旧 UUID device 保留，只替换目标认证；错误机器在网络前被拒。 |
| 826 | `:221`，继承和凭据 machine alias 相同可规范化，两处写预期 machine 值。 |
| 827 | `:151`，拒歧义 machine 或继承的认证，mock 零，文档不改。 |
| 828 | `kiro_oauth/tests.rs:98`，逐步 poll 节奏及去重，公开 view 脱敏；受理保存一次且不依赖 HTTP waiter。 |
| 829 | 同文件 `:256`，重授保留稳定设备、ID/operator metadata，不沿用旧 refresh/expiry。 |
| 830 | `kiro_oauth/tests/safety.rs:170`，CAS 失败保留 target ID、不生成 saved revision 或 credential，不能重新打开材料。 |
| 831 | 同文件 `:137`，`builder_id` 最小值可解析，`startUrl` / `directoryRegion` / `tokenEndpoint` 额外字段逐个拒绝。 |
| 832 | `:80`，错误目标/机器/scope/directory/未知字段前置拒绝、mock 零；另检查不支持 owner 503。 |
| 833 | `:5`，device user code 与管理 owner/origin/grant 分离，公共 view no-store；外主体/缺 grant 不能动作。 |
| 834 | `:150`，stale revision 拦住 poll 和保存；保持 WaitingUser，mock 维持原两次。 |
| 835 | `lobsterai_oauth/tests/flow.rs:3`，错误回调不打 peer；正常 callback 仅 Ready，显式授权 import 读目录、保存、再打开验证。 |
| 836 | 同文件 `:92`，同一 identity 重授保稳定 ID/标签/禁用状态/人工模型、generation 前进；不同主体被拒。 |
| 837 | `lobsterai_oauth/tests/safety.rs:30`，cancel/shutdown/capacity 路径释放 listener，无 token 交换。 |
| 838 | 同文件 `:75`，目标变化后停止交换，终态仍可轮询，no-store/脱敏、peer 空。 |
| 839 | `:3`，需 consent、本地存储、精确 revision，拒绝时 no-store。 |
| 840 | `lobsterai_oauth/tests/saving.rs:32`，已受理保存不因 cancel 夺权；CAS 冲突不 rebase，peer 命中 2。 |
| 841 | 同文件 `:83`，route document validator 拒无效或不可访问 catalog 声明。 |
| 842 | `:3`，目录失败不发布、不二次保存，revision 不动，peer 命中 2。 |

## Luma、Nous、Qwen

| 编号 | `internal_console/` 下源码与实际检查 |
|---|---|
| 843 | `luma_files/upload/ingress.rs:69`，超界 multipart headers 在接纳文件前 `next_field` 报错。 |
| 844 | `luma_files/upload/streaming/tests.rs:71`，大且精确长度 body 全读成功；声明不符、尾部畸形失败。 |
| 845 | 同文件 `:93`，背压时 producer pending、首次只读 `1..=4`，drop 后计数不再涨。 |
| 846 | `luma_mcp/creation/store.rs:237`，stale save 拒绝并不改版本；资产缺失不能进成功态，原存储仍 pending、无 `resolvedModel`。 |
| 848 | `nous_oauth/tests/catalog.rs:3`，grant 后只读 no-store catalog，revision 不动；正常 CAS 区分手工/抓取模型并保留秘密。 |
| 849 | `nous_oauth/tests/flow.rs:3`，明确 device→poll→save，未授权 poll 被拒，收到 receipt 不自动保存；重复 import 幂等。 |
| 850 | 同文件 `:86`，重授需已知相关 subject；保留 ID、禁用状态和 operator label。 |
| 851 | `nous_oauth/tests/lifetime.rs:34`，受理前或等 publication 到期保留已收 receipt，不发布、不二次 grant。 |
| 852 | 同文件 `:4`，shutdown 等已发请求的结果，保留 Cancelled receipt，不导入，peer 命中一次。 |
| 853 | `nous_oauth/tests/safety.rs:93`，已受理 CAS 冲突不 rebase、不二次 grant，receipt 保留，无凭据落盘。 |
| 854 | 同文件 `:3`，收到响应后，非法 access/scope、目标变更和取消不产生 Ready/save，不能再 poll，peer 一次。 |
| 855 | `:69`，拒未知字段、陈旧目标、节奏等待期间取消，reply no-store，peer 零。 |
| 856 | `qwen_catalog_tests.rs:258,261–322`，无 grant 403；slot 忙 409；取消挂起 fetch 后 permit 还原，下次成功。 |
| 857 | 同文件 `:161,164–189`，新 key 只用显式验证的 draft base 与 `synthetic-new`，返回对应 source URL。 |
| 858 | `:193,196–217`，fetch 期间撤销 grant，最终 403。 |
| 859 | `:221,224–254`，fetch 后旧 revision 409，shared source binding 不符 503。 |
| 860 | `:63,66–154`，选中 `b` 的精确 workspace override/key，no-store、无 token 泄漏、revision 不动且不写 catalog 元数据。 |

**证据边界：** #769 为 opt-in fixture，不能按普通 baseline 通过处理；#780 的真实 TCP 仍是合成 peer。`Gemini Live` 这五个测试验证 payload 构造，不证明实际 WebSocket/上游质量。多家 OAuth/目录看似重复，但所锁定的实际契约不同（callback vs device flow、需保留还是清除 refresh、不同原始 identity/device 绑定），不宜仅因为都检查 4xx/CAS 就合并计作单覆盖。部分无网络用例只断言 HTTP 拒绝码，没有逐例独立的 peer hit 计数（例如 #754、#766–767、#784、#786）；不要把测试名中的“before network”全部当实际独立零调用断言。

## 记录 75

只读完成 **123 条**：#863–879、#890–894、#898–901、#931–933、#946–959、#981–1046、#1056–1057、#1073–1084。按要求跳过 #1047–1055、#1058–1072、#1085–1109。首个较大的完结边界为 `local_runtime` 末尾 #1109；续点 **#1110 `luma_reconciliation::postgres_tests::luma_reconciliation_postgres_preserves_finalization_and_fences_competing_claims`**，未在本轮重复审。未改文件，未运行测试。

### Vertex OAuth（路径相对于 `src/http/routes/internal_console/vertex_oauth/`）

| 编号 | 源码与核对点 |
|---|---|
| 863 | `tests/competition.rs:8`：listener 已取得交换权，手动竞争不产生第二次 token 请求，mock 计数 1。 |
| 864 | 同文件 `:46–69`：真实 loopback 半截 header 卡住，手动完成后 Ready，2 秒内 socket EOF 或读错误，mock 一次。 |
| 865 | `tests/failures.rs:48`：activation 失败后可轮询 `save_unconfirmed`；再导入不写凭据、不改原 revision。 |
| 866 | 同文件 `:11`：已受理保存输掉 CAS，报 `console_revision_conflict`，仅保 target ID，无 credential/saved revision，mock 一次。 |
| 867 | `:127`：callback 客户端断连不取消已加入的 token exchange，仍只交换一次、不自动保存。 |
| 868 | `:156`：callback exchange 中取消，迟到结果不能恢复 Ready；授权 URL 清除。 |
| 869 | `:190`：丢弃手动 complete 后 Failed / `vertex_login_exchange_unconfirmed`；重用 code 被拒，mock 一次。 |
| 870 | `:92`：保存预算包括 publication 锁等待；超时报 `vertex_login_save_timeout`，解锁再 import 仍未确认，无凭据发布。 |
| 871 | `tests/flow.rs:8`：真实 listener 回调 200/no-store/不泄漏，止于 Ready；explicit import 经正常 secret CAS，保存后幂等，重复 import/cancel 不夺取保存权。 |
| 872 | 同文件 `:145`：重授保留 `stable-id`、禁用、operator label/model；清旧 client secret，更新 access/refresh，wire 不发旧 client secret。 |
| 873 | `tests/safety.rs:231`：非法 callback 消费尝试并关闭 listener；缺 refresh 的交换不能保存，区分零请求与一次请求。 |
| 874 | 同文件 `:111`：错误 client/product/target 和未知字段在交换前拒绝，no-store、mock 零；另核不支持的 owner。 |
| 875 | `:11`：新 account 拒绝原始父级 quota 输入，400、mock 零。 |
| 876 | `:32`：管理 owner/Host/IP/origin/grant 与 callback 分离，缺/错 grant 403，错 revision 不推进，mock 零。 |
| 877 | `:168`：旧目标分别挡住手动和 listener exchange，并挡住已 Ready 的保存，不写凭据。 |
| 878 | `tests.rs:36`：创建真实可连接 listener，cancel 释放端口、不保存；公开 view 不含私有 client。 |
| 879 | 同文件 `:75`：无 secret grant 返回 403，非法输入 422，均 no-store。 |

### Catalog、Cursor WebSocket 与原生传输

以下前三组路由路径相对于 `src/http/routes/`；传输路径相对于 `src/http_client/`。

| 编号 | 源码与核对点 |
|---|---|
| 890 | `internal_provider_accounts/model_discovery.rs:225`：CommandCode 不允许通用 catalog 默认或绝对 URL，报 `invalid_commandcode_chat`。 |
| 891 | 同文件 `:255`：Grok OAuth 不为默认或覆盖模型路径构造 authenticated URL。 |
| 892 | `:272`：Kiro OAuth runtime 不归 Kiro API key owner；默认及覆盖形式都拒。 |
| 893 | `:239`：SAP AI Core 不接受通用默认或绝对模型 URL。 |
| 894 | `:206`：Luma MCP 模型 path override 报 `luma_mcp_management_only`。 |
| 898 | `internal_provider_accounts/tests.rs:122`：提取 Accio catalog 模型名，再以精确列表核禁用项过滤。 |
| 899 | 同文件 `:83`：Accio 推断为 `web_reverse_api` / `direct_http_replay`。 |
| 900 | `:47`：Codex backend 推断为 `official_vendor_api`，无 reverse access mode。 |
| 901 | `internal_provider_credentials/credential_payload.rs:109`：Accio `accioSgcookie`、归档 `rawSource` 及 `extraBody` 副本均 `syn***kie`，整体不含原 secret。 |
| 931 | `responses/cursor_websocket.rs:128`：只投影 Cursor 请求，移除 `type`、置 `stream=true`；其他 provider 的 `type` 及未知字段原样。 |
| 932 | 同文件 `:140`：terminal 必须唯一且成功；先扣住 completed，再 `prepare`/`finish`；缺 guard、未知或尾随帧不能放行。 |
| 933 | `responses/websocket_delivery_tests.rs:130–215`：真实 loopback WebSocket，clean 才见一次 `response.completed`；缺 guard/ID、closed guard、尾帧、非法 UTF-8、截断均不发 terminal；保留 prior created/delta，核 pause 回收、join。 |
| 946 | `native_claude.rs:45`：原生 TLS profile 固定 HTTP/1 ALPN、cipher/曲线、OCSP/SCT；关闭 ECH GREASE、无 ALPS；构造 BoringSSL client 验证配置，不是真实握手。 |
| 947 | `native_codex_ca.rs:162`：空、非证书、超过 `MAX_CA_BYTES` 均失败。 |
| 948 | 同文件 `:149`：显式 CA path 优先；空显式值回退；空 fallback 设为无。 |
| 949 | `native_codex_pool_tests.rs:24`：clone 共享、独立 owner 不共享，惰性填充、普通/session/recovery 策略隔离，最后 owner drop 后释放。 |
| 950 | 同文件 `:74`：退休 generation 后新 client 加一，但既有未结束的响应仍可读 `b"x"`。 |
| 951 | `:53`：仅可信且匹配 generation 的失败能退休；旧 generation、伪造 GatewayError 不能；可信错误也不自动获得 safe-connect replay。 |
| 952 | `native_connect_tests.rs:23`：可信预连接 `connection_refused` 可得 retry 资格；不可信形态无资格，诊断不含 host/query。 |
| 953 | 同文件 `:69`：服务器确已读请求后，header timeout 或 disconnect 均不授予 connect replay。 |
| 954 | `:101`：代理 407 分类为 `proxy_authentication`，不可 transient retry，不泄漏代理或 query secret。 |
| 955 | `:38`：服务器已收起始 POST 后给同源 redirect，再 connector 失败归 `delivery_unknown`，不再授予重送。 |
| 956 | `native_codex_redirect.rs:57`：同源 redirect 保留 POST 原 body；跨源不送，redirect loop 失败。 |
| 957 | `native_codex_timeout_tests.rs:25`：持续有进度的 body 完整收到 10 bytes。 |
| 958 | 同文件 `:38`：闲置 body 仍能触发 timeout。 |
| 959 | `:57`：recovery-managed pool 不继承普通 idle timeout，迟到 1 byte 仍可读。 |

### Implementation lines

`src/implementation_lines/tests/compile_checks.rs`：

- **#981 `:223`**：Grok `grok_web`、`grok`、`grok-web` 在对应 feature 下 `is_protocol_profile_compiled_in` 与 `ensure_protocol_profile_compiled` 均为正。
- **#982 `:4` / #983 `:31`**：分别验证 Suno/Udio/Luma Web feature 已开或已关时的三个 profile 别名；负例要求 `gateway_provider_line_compiled_out`，消息含 line 和 feature。**这两个是常驻注册、内部跳过：三条全关时 #982 可零断言通过；三条全开时 #983 可零断言通过。**
- **#984 `:182`**：NVIDIA `nvidia` / `nvidia-openai` / `nvidia_nim` 正向 gate。
- **#985 `:98`**：Qwen official `qwen_coding_plan_openai` / `qwen_coding_plan_anthropic` / `qwen_official_api` 正向 gate。
- **#986 `:144`**：Qwen Web `qwen_web_chat` / `qwen_web` / `qwen-web` / `qwen-webui` / `qwen-webui-replay` / `qwen-webui-replay-live` 正向 gate。

`src/implementation_lines/tests/feature_profiles.rs:3–37` 为宏 owner。以下每一条都是独立 feature 正向 gate：feature 在时，**逐别名**核 `is_protocol_profile_compiled_in` 和 `ensure_protocol_profile_compiled`；disabled 对应测试由反向 `cfg` 注册，不是本表正例自动验证的覆盖。

| 编号 | 宏调用点 | 精确 profile |
|---|---:|---|
| 987 | `:55` | `exa`, `exa-search` |
| 988 | `:139` | `freebuff`, `freebuff-compatible`, `codebuff` |
| 989 | `:71` | `jina_reader`, `jina-reader` |
| 990 | `:63` | `jina_search`, `jina-search` |
| 991 | `:79` | `linkup`, `linkup-search`, `linkup_search` |
| 992 | `:160` | `lumalabs_inference`, `lumalabs-inference-api` |
| 993 | `:111` | `perplexity_chat`, `perplexity-chat` |
| 994 | `:39` | `perplexity_search`, `perplexity-search` |
| 995 | `:147` | `producer`, `producer-images`, `producer-music`, `producer-videos` |
| 996 | `:47` | `tavily`, `tavily-search` |
| 997 | `:95` | `websearchapi`, `websearchapi-search`, `websearchapi_search` |
| 998 | `:103` | `xai`, `xai-api`, `xai_openai` |
| 999 | `:127` | `xfyun_native_websocket`, `xfyun-native-websocket`, `xfyun_websocket` |
| 1000 | `:119` | `xfyun_openai`, `xfyun-openai`, `xfyun` |
| 1001 | `:87` | `you_search`, `you-search`, `you` |

`src/implementation_lines/tests/` 下映射用例，分别钉住 payload、adapter 或 profile 入口，不是线路真实调用：

| 编号 | 源码与断言范围 |
|---|---|
| 1002 | `payloads.rs:307`：Suno/Udio/Luma 的 adapter 与 payload 双入口指向各自媒体 reverse line。 |
| 1003 | `payloads.rs:4`：同 Gemini API adapter 按 endpoint 区分 AI Studio 与 Agent Platform 官方线路。 |
| 1004 | `payloads.rs:263`：按 adapter/base URL 精确区分 Azure OpenAI、Anthropic、AWS Bedrock、Cohere。 |
| 1005 | `payloads.rs:22`：ChatGPT official、Codex backend、Web reverse 各归不同 line。 |
| 1006 | `payloads.rs:144`：区分 Gemini chat、Canvas 和 Canvas Program lanes。 |
| 1007 | `payloads.rs:292`：NVIDIA OpenAI 和 Grok reverse 分类不同。 |
| 1008 | `payloads.rs:47`：Qwen 多种官方 endpoint 与 Web reverse 分类不同。 |
| 1009 | `payloads.rs:169`：xAI、Perplexity Chat、Freebuff、两类 Xfyun、Producer 的输入归各自 line。 |
| 1010 | `payloads.rs:212`：Perplexity Search、Tavily、Exa、Jina Search/Reader、Linkup、You 与 WebSearchAPI 依 base URL 分流。 |
| 1011 | `payloads.rs:76`：同 OpenAI-compatible adapter 的 wave4 多个 base URL 各归对应 provider/aggregator。 |
| 1012 | `profiles.rs:4`：Groq/Together/OpenRouter/DeepSeek/Mistral 五个 profile 分类。 |
| 1013 | `profiles.rs:124`：Suno/Udio/Luma 媒体 profile 与其别名分类。 |
| 1014 | `profiles.rs:76`：`nvidia` 与 `grok_web` 映射各自 line。 |
| 1015 | `profiles.rs:28`：xAI、Perplexity Chat、Freebuff、Xfyun 两线、Producer 六类 profile 分类。 |
| 1016 | `profiles.rs:88`：八类 search family profile 分类。 |
| 1017 | `profiles.rs:56`：Azure OpenAI、Anthropic、AWS Bedrock、Cohere 的官方 profile 分类。 |

### Keepalive（路径相对于 `src/keepalive/`）

| 编号 | 源码与核对点 |
|---|---|
| 1018 | `chatgpt_web/types.rs:199`：未设则省略 `requirementsMode`，显式 legacy 则精确序列化 `legacy`。 |
| 1019 | `tests/chatgpt.rs:97`：真实 loopback 收一条 refresh form，核 `grant_type`、旧 refresh/client ID；新 access、rotated refresh、ID token、expiry 返回。 |
| 1020 | 同文件 `:57`：request-time browser 全局禁/限制优先于 provider 允许，正向允许分支也被覆盖。 |
| 1021 | `:81`：即使 local policy 放行，provider disable 仍禁止 fallback。 |
| 1022 | `:162`：header 合并删内部 selector，保 `Accept` 与 Cookie。 |
| 1023 | `tests/gemini.rs:44`：modular Canvas browser/program ready 且返回各自完整 object key。 |
| 1024 | 同文件 `:73`：modular Program 缺 runtime state 不 ready、无 key、有原因。 |
| 1025 | `:24`：Gemini modular official/chat/canvas/program 对应正确 keepalive family。 |
| 1026 | `tests/headers.rs:54`：probe auth 不能重新引入 `x-account-group-id`。 |
| 1027 | 同文件 `:29`：probe headers 删除两种内部 selector，`x-provider-runtime` 保留。 |
| 1028 | `:71`：raw request builder 也删除两种 selector，保允许 header。 |
| 1029 | `:4`：Disabled、RemoteOnly 映射各自拦截错误，LocalAllowed 的 Qwen case 不报阻断。 |
| 1030 | `tests/probes.rs:106`：表驱动核早错与成功 fallthrough、request 路径和 Bearer，以及保留 runtime state/session metadata。 |
| 1031 | 同文件 `:194`：过期材料不 ready，保留原 expiry，loopback 请求为空。 |
| 1032 | `:219`：ChatAIBot 缺 `leftAnswersCount` 传播错误，loopback 恰一次。 |
| 1033 | `:208`：Luma 缺 `extraBody.realmId` 不 ready，loopback 请求为空。 |
| 1034 | `tests/qwen.rs:50`：过期强制 refresh。 |
| 1035 | 同文件 `:68`：合并 `Accept`/`Cookie: token=abc`，去内部 selector。 |
| 1036 | `:56`：fresh session 不 refresh。 |
| 1037 | `:62`：有有效 token 但无 expiry metadata 不 refresh。 |
| 1038 | `:84`：signin headers 去两种内部 selector，保外部 runtime header。 |
| 1039 | `:129`：尝试序列精确为原密码和 SHA256，各一次。 |
| 1040 | `:112`：从嵌套 auth seed 读取 email 和 password，hash 未提供时为空。 |
| 1041 | `tests/suno.rs:265`：session token 过期但两个合成探针均通过仍为 ready。 |
| 1042 | 同文件 `:97`：从 cookie derive Bearer/API key、expiry/transport，核两条请求头及 path/origin。 |
| 1043 | `:7`：`__session`、`__client` 精确取值，缺键为 `None`。 |
| 1044 | `:70`：显式 Cookie header 优先。 |
| 1045 | `:21`：storage state 只读 Suno cookie，保 session/device，不混入无关域。 |
| 1046 | `:37`：舍弃过期和重复 `__session`，仅一个当前 session。 |

### Local runtime 剩余例（路径相对于 `src/local_runtime/`）

| 编号 | 源码与核对点 |
|---|---|
| 1056 | `access_keys/policy/cursor.rs:98–179`：验证 literal、大小写敏感 account/model、scope 及当前 token；rotate 后旧 ID/token 和混搭失败，新 ID + token 成功；缺任一授权条件仍拒。 |
| 1057 | 同文件 `:183–226`：仅 `responses` 通过，`chat.completions`/`messages` 不跨 scope，轮换后原令牌连原 scope 也失败。 |
| 1073 | `freebuff_devices/tests.rs:261`：foreign completion 与写入故障后仍有 unconfirmed marker，不能伪装普通缺失或重复注册。 |
| 1074 | 同文件 `:48`：删 seal 后不补造、不改 DB 行，报 `freebuff_device_secret_unavailable`；恢复原 seal 才能得到同一 public key。 |
| 1075 | `:163`：receipt 绑 provider/credential/上下文，sealed 副本不能跨上下文交换；不回退生成 key。 |
| 1076 | `:89`：两个实例同一 key，DB 约束拒第二 key，OS 注册 fence 与 retry 保持 key/marker。 |
| 1077 | `freebuff_devices/recovery_tests.rs:147`：replacement promotion 失败时保旧 receipt 与 unconfirmed marker。 |
| 1078 | 同文件 `:63`：重建后 ready 保留；replacement/retry 绑定精确 receipt，旧确认不可重用，只有成功 promotion 换记录。 |
| 1079 | `:164`：旧 replacement completion 不覆盖旧 receipt；sealed 损坏后状态/重试均失败。 |
| 1080 | `:35`：Absent 与过时确认不会生成 key，DB key 数为零。 |
| 1081 | `freebuff_sessions/run_store/tests.rs:88`：stale CAS 和原 claim sealed 变化都阻止 update，现有值不动。 |
| 1082 | 同文件 `:117`：已有 run 行且 seal 缺失时不重建替代 seal；新 seal 操作报错。 |
| 1083 | `:48`：fixture IDs 不以明文出现在 sealed payload；重开恢复原 run/client，seal 字节不变、错误上下文不能打开。 |
| 1084 | `freebuff_sessions/tests.rs:5`：为 v1 初始化 durable journal，不改旧 payload、schema version 或 seal，不虚构 run/费用记录。 |

除了 #982/#983 的可空跑分支，本批最需要避免误记的是：**feature gate 测试不是外部线路验收，原生 TLS 构造不是真实握手，loopback OAuth/WebSocket/HTTP 不等同真实供应商联调。**

## 记录 99

#569–850 共 282 例。`target/test-audit/recovered-agent-reviews.json` 数组索引 45、55、60、68 的既审区间合计覆盖其中 250 例；确切差集 **32 例**，已补审如下。32 例基线均为 `ignored=false`，未见用例级平台或 feature 门槛。仅静态核查，未改文件、运行测试或构建；Hosted 和 Cursor 均为本地夹具，不代表真实上游验收。

### DB：`src/db/routing/providers/`

| 编号 | 源码定义与关键断言 |
|---|---|
| 612 | `call_flow_tests.rs:22`：有效 adapter 先变为 `anthropic_compatible`，候选只支持 `anthropic_messages`、使用 `DirectHttp`；不匹配的模型规则无候选。 |
| 613 | `call_flow_tests.rs:105`：合并所选凭据时保留 adapter、凭据 ID 和对应 secret；覆盖项可选 `CodexCli` 和覆盖 secret；策略阻止时无候选。 |
| 614 | `call_flow_tests.rs:95`：非法特殊执行器返回错误，消息以 `Invalid call_flow:` 开头。 |
| 615 | `call_flow_tests.rs:74`：Together 隐式 bearer 恢复为 `fixture`；无效行返回 `None`，不把整批变成错误。 |
| 616 | `commandcode_tests.rs:101`：缓存候选恢复 CommandCode 所有权、secret 和 Anthropic family；阻止配置不能转成候选。 |
| 617 | `commandcode_tests.rs:220`：`/messages`、`/responses` 各遍历全局 allow/block 与按模型的 alias、上游名、glob 规则，逐行核对候选存在性。 |
| 618 | `commandcode_tests.rs:261`：外来目录 source、非结构化 catalog 和原始 `extra_body` 覆盖均被拒绝。 |
| 619 | `commandcode_tests.rs:180`：为目标 family 选定唯一候选并生成原生 `BASE + path`；保留 provider secret，线上 body 不带两种目录元数据字段。 |
| 620 | `commandcode_tests.rs:43`：精确凭据 `exact` 的 secret、Anthropic family 成套选中，`extra_body` 不混入 `old-account-model`。 |
| 621 | `commandcode_tests.rs:138`：身份冲突和重复 alias 不能经反序列化或 catalog hydrate 被静默清洗成合法配置。 |
| 622 | `commandcode_tests.rs:281`：无 catalog 的旧配置、以及有 catalog 但手工指定的模型，都只保留 `OPENAI_CHAT_FAMILY`。 |
| 623 | `commandcode_tests.rs:7`：共享读取器与缓存准备阶段恢复同一 Anthropic family、相同 `extra_body`，再次准备也不改变。 |

### HTTP：`src/http/`

| 编号 | 源码定义与关键断言 |
|---|---|
| 652 | `native_json_tests.rs:103`：五个可选 Codex 元数据头按确切顺序保留，`content-type` 在最后。 |
| 653 | `native_json_decode.rs:74`：重复键报 `duplicate JSON object key`；正常 JSON 与 `serde_json` 结果一致，尾随垃圾拒绝。 |
| 654 | `native_session_alias.rs:42`：同值 `session_id` / `session-id` 去重，仅留 canonical `session-id=dsh-session`。 |
| 655 | `native_session_alias.rs:82`：缺失时不发明 identity，canonical-only 值 `native` 不变。 |
| 656 | `native_session_alias.rs:56`：冲突、重复、非法 identity 的各组输入都拒绝规范化。 |
| 657 | `native_session.rs:207`：接受 `f74b3a-gpt-6-sol`，路径样式及 129 字符 label 拒绝。 |
| 658 | `native_session.rs:215`：缺失、任意不同及双空 bearer 均拒绝，只有匹配 owner 才返回 `owner`。 |
| 659 | `request_headers.rs:183`：CPA IPC 头归为 Gateway 内部头，而不是 account-group denylist 中的 aliases。 |
| 660 | `request_headers/opencode_session_tests.rs:79`：Codex header 与 prompt cache key 生成同一 `4 + 64` 长度 affinity，不暴露 Codex 明文、不转发该 UA、无身份则不生成。 |
| 661 | `request_headers/opencode_session_tests.rs:101`：新 ID 为 `ses_` 加 26 字符，前 12 十六进制、尾部字母数字，两个 ID 不同且后生成 ID 的时间段倒序。 |
| 662 | `request_headers/opencode_session_tests.rs:25`：CLI context、session、parent、UA、client、project、B3、traceparent 原样保留，输出键遵循允许范围。 |
| 663 | `request_headers/opencode_session_tests.rs:57`：可构造头的桌面 OpenCode 与 Codex UA 不被当作 OpenCode CLI，UA/B3 不捕获；带控制字符的第三行有 `continue`，不能算已走到 `capture`。 |
| 665 | `request_headers/session_hints.rs:50`：`x-session-id` 仅进 `client_session_hints`，不上送 `request_headers`，也不建立认证 session。 |
| 681 | `request_headers/workbuddy.rs:78`：不发明或采集其他客户端的上下文，输出头为空。 |
| 682 | `request_headers/workbuddy.rs:60`：只保留两个真实 context 头：`x-conversation-id=real-session`、`x-private-data=false`，不带身份或凭据。 |
| 683 | `request_headers/workbuddy.rs:69`：重复 context 与超长 context 两种输入分别拒绝。 |
| 694 | `routes/completions/cursor_publication_tests.rs:82`：仅 clean SSE 以 `[DONE]` 终止且保留 Run；截断、尾随帧、非法 UTF-8、流错误、缺 DONE、命名事件伪 DONE、超限、guard 关闭均不发布成功终态。失败后等待 idle/join。 |
| 695 | `routes/completions/cursor_publication_tests.rs:185`：合法 JSON 语法但 `choices` 为空；body 给一个错误并结束，drop 后等待 idle/join。 |
| 696 | `routes/completions/cursor_publication_tests.rs:146`：一帧后永久 pending，第一次 poll 不返回完整 body；drop 后能 idle/join，验证部分读取情况下的取消所有权。 |
| 697 | `routes/completions/cursor_publication_tests.rs:167`：有效 custom tool 成功；把 finish reason 改成 `stop`、类型改为 `unknown` 或把 ID 清空，均拒绝。 |

### 优化候选

- **#663 分清两个边界。** `opencode_session_tests.rs:58–65` 的带控制字符 UA 若无法构造 `HeaderValue` 会直接 `continue`；可独立断言 HTTP 头层拒绝，再保留能到达 capture 的两种客户端不一致反例。
- **#618、#621、#683 锁定各自失败原因。** 目前主断言是 `is_err()`，另一种意外失败也可通过；若 owner 有稳定错误分类，按输入逐项断言。#614 同理，当前只查 `Invalid call_flow:` 前缀。
- **#617 矩阵不能只剩候选存在性。** 可在正例顺手断言选中 family 与本行路径匹配，在负例保留全局／alias／上游名／glob 各自条件；#619 已单独保护最终 wire，不宜作为冗余删除。
- **#694/#696 不直接删 30 ms 等待。** 它们分别证明成功发布后 Run 仍存活、部分读取不会提前产出；若要消除墙钟等待，可改成可观察的同步状态或明确的 poll 断言，同时保留 drop 后 `idle`/`join`。

## 记录 100

核对 `target/test-audit/recovered-agent-reviews.json` 后，确认 #1110–1277 中 **135 条已有逐例回执，33 条需要补审**。本轮补齐这 33 条；未修改文件，未运行测试或构建。

- 已覆盖：回执数组索引 `49` 的 `/root/python_contracts` 明确逐例覆盖 #1124–1146、#1152–1180；索引 `60` 明确覆盖 #1181、#1191–1233、#1235–1237、#1240–1241、#1243–1260、#1262–1277。
- 待补范围确认为 **#1110–1123、#1147–1151、#1182–1190、#1234、#1238–1239、#1242、#1261**。索引 `74` 只是把 #1110 列为下一续点并明说未审，不能算覆盖。

### Luma：#1110–1123

| ID | 源码与实际契约 |
|---|---|
| 1110 | `src/luma_reconciliation/postgres_tests.rs:27,52–99`：PostgreSQL 两个 claim 只有一个成功，竞争方无 due；只 GET 回填 `12.5`，原 `cancelled`、响应 ID、`queued` 保留，过时 claim 不能覆盖。另查仍 `running` 的记录亦可补记，不改结果。 |
| 1111 | `src/luma_reconciliation/recovery_tests.rs:6,66–88`：孤儿归 `cancelled`，仍保原响应 ID 和 `queued`，回填 `12.5`/`settled`；live owner 仍 `running`，余额仍 2，只有一次上游调用。 |
| 1112 | `src/luma_reconciliation/server_recovery_tests.rs:220–251`：**父例的精确子进程入口**，不是独立验收。重开 phase 核对 lease 到期前不可领取，到期后 reconciliation tick 完成，随后无 due。 |
| 1113 | `src/luma_reconciliation/server_recovery_tests.rs:23–32,36–155`：实际 loopback 请求在 PostgreSQL 已记 `running`/`pending`、首次 poll 卡住时被 OS kill；新 PID 重开后保同一 audit ID、原 `running`/`queued`、`mediaVerified=false`。直接和 hosted 账号补记 `12.5`/`settled`，轮换凭证分支保原 `0`/`blocked`。 |
| 1114 | `src/luma_reconciliation/tests.rs:25,42–74`：真实 credits 写回 `settled`，其他结果字段和余额不变；核最后一笔是准确 Bearer 的 `GET /v1/generations/{ID}`。 |
| 1115 | `src/luma_reconciliation/tests.rs:84,111–127`：未知/不合法 charge 不伪造数值；变更 revision 的分支不多发请求，按分支核终态及调用数。 |
| 1116 | `src/luma_reconciliation/tests.rs:137–177`：首次 claim 成功，旧值再次 CAS 被拒；重开后按 lease 判断可领取，旧 writer 仍不能覆写。 |
| 1117 | `src/luma_web_session/browser_tests.rs:73–146`：实际 Chromium 和 loopback fixture；浏览器维护后重开 Rust client，提交携轮换 cookie。合成 402 不重试、不露 secret；再开 store 读到拒绝响应带来的 `after-refusal`，`/actions` 仅一次。 |
| 1118 | `src/luma_web_session/tests.rs:129–154`：保存失败仍留一份 successor；只重试存储，恢复 `retained-successor` 并清 pending。 |
| 1119 | `src/luma_web_session/tests.rs:106–125`：检查身份键对普通变更保持一致，对账号/realm/UA/原始材料等边界变更分离，非法材料拒绝。 |
| 1120 | `src/luma_web_session/tests.rs:61–76`：独立 owner 仅一方获准发送；重开时未确认发送不能重放；更换原材料后可按新身份准入。 |
| 1121 | `src/luma_web_session/tests.rs:157–199`：Redis 独立 owner 竞争只有一次准入，重开读 `redis-successor`，再次轮换留下 `redis-final`。 |
| 1122 | `src/luma_web_session/tests.rs:25–58`：重开使用 `synthetic-next`，旧 receipt 写回被拒，最新 `synthetic-newest` 保留。 |
| 1123 | `src/luma_web_session/tests.rs:79–103`：错 audience/owner receipt 拒绝；真实登录拒绝状态映射 `lumalabs_session_login_required`。 |

实际门槛：#1110 需 `tools/luma/check-postgres.ps1`；#1113 用该脚本 `-ServerRestart`，涉及独立 PostgreSQL、Redis、子进程与明确测试根；#1112 仅由它精确调用；#1117 需已安装 Chromium，**只访问 loopback，不用真实账号**；#1121 需 `tools/luma/check-web-session-redis.ps1` 配置的 `GATEWAY_LUMA_TEST_REDIS_URL`。这五条均显式 `#[ignore]`，本轮未执行。

### NAccount：#1147–1151

| ID | 源码与实际契约 |
|---|---|
| 1147 | `src/naccount/callback.rs:180–229`：PKCE verifier 不进序列化视图；授权 URL 绑定 issuer `/login` 和 redirect；正常 code/合法 denial 可解析，过期、重复 code、错 state、code/error 并存拒绝。 |
| 1148 | `src/naccount/callback_tests.rs:19–36`：持有 session lock 时启动 loopback listener，`close()` 后 task 必须在 2 秒内结束；2 秒是上限，不是盲等。 |
| 1149 | `src/naccount/callback_tests.rs:133–318`：隔离 OIDC fixture 串起 discovery、RS256 验证、callback、refresh、撤销；公开 token 请求不用 Basic，refresh 保留旧 refresh token，撤销明确使用 Basic 和 `refresh_token` hint；最终只撤销一次并 `signed_out`。 |
| 1150 | `src/naccount/callback_tests.rs:40–74`：sealed 本地存储读回 access token、剔除超大头像；占住 writer lock 时清除报 `naccount_session_storage_unavailable`，解锁后清除且重新读取确实无记录。 |
| 1151 | `src/naccount/callback_tests.rs:324–417`：denial callback 只消费一次且不建立 session；userinfo subject 不一致为 `naccount_identity_changed`，也不建立 session。 |

### Pipeline 补审：#1182–1190、#1234、#1238–1239、#1242、#1261

| ID | 源码与实际契约 |
|---|---|
| 1182 | `src/pipeline/copilot_identity/tests.rs:10–31`：绑定认证所得 key、保存账号 `account`、`sdk-model`/prompt，准确取得合成 token；不绕 feature 启用路线，候选/启用状态与 `copilot-sdk-runtime` 一致，Debug 不露 token。 |
| 1183 | `src/pipeline/copilot_identity/tests.rs:132–159`：两个 key 版本各只允许部分范围，不能拼成完整授权；`token_for_send()` 拒绝。 |
| 1184 | `src/pipeline/copilot_identity/tests.rs:115–127`：已绑定后禁用拒绝，恢复启用可用，撤销再拒绝。 |
| 1185 | `src/pipeline/copilot_identity/tests.rs:73–111`：发送前重新核实时 key scope、模型、provider/group、expiry，不信任旧的绑定结论。 |
| 1186 | `src/pipeline/copilot_identity/tests.rs:37–69`：同 ID 轮换使旧身份失效，错误 nonretry/`Abort` 且不露 secret；重新绑定才拿新 token，删除/停用后拒绝。 |
| 1187 | `src/pipeline/copilot_identity/negative_tests.rs:34–59`：caller cancel、shutdown 和共享 deadline 不能被身份绑定或发送绕过。 |
| 1188 | `src/pipeline/copilot_identity/negative_tests.rs:63–74`：过期的保存 token 或陈旧冻结快照均不能 bind。 |
| 1189 | `src/pipeline/copilot_identity/negative_tests.rs:4–30`：不可信/不完整上下文负例分别拒 bind/send，不能由候选材料自行补成可信凭证。 |
| 1190 | `src/pipeline/cpa_scope.rs:102–115`：分桶使用认证实际选中的 key，不让 caller Bearer 替换；不同已选 key 分离，同一个 key 的合法呈现得到同 scope。 |
| 1234 | `src/pipeline/stage_finalize/archive.rs:10–25`：archive 的 status 三态为未观测→`Some(200)`，明确 HTTP 201→`Some(201)`，明确未知→`None`；`usage` 仍 null。 |
| 1238 | `src/pipeline/stage_finalize/luma_agents_audit.rs:34–49`：非 Luma adapter 的伪扩展、以及只有普通 ID 的 Luma body 都不能改 trace。 |
| 1239 | `src/pipeline/stage_finalize/luma_agents_audit.rs:9–30`：原生 credits 保 null、零和小数，保 `realCredentialRef:"exact"`，丢敏感字段，不冒充通用 `usage`。 |
| 1242 | `src/pipeline/stage_finalize/tests.rs:201–215`：Cursor delivery 三态在 direct/stream audit 一致，还保相同 route revision。 |
| 1261 | `src/pipeline/stage_rate_limit/attempt_budget.rs:284–305`：Cursor reserve 只吃一次 request budget，未写之前真实 outbound 计数 0、provider 歷史空；写出后才记实际 attempt/provider，request budget 仍 1。 |

**优化候选：** #1113 的 child readiness 和 crash checkpoint 分别以 25ms、20ms 轮询（`server_recovery_tests.rs:191–199,74–106`）；若要优化 opt-in，可评估用明确 ready 通知和 durable checkpoint 信号替代轮询，仍须保留实际 OS kill、PostgreSQL/Redis 重开及旧凭证阻断。本批没发现值得直接缩短的固定等待：Luma lease 以 `expires ± n` 等注入时间推进，并未真的等待租约；#1148 的 2 秒只是失败上限。#1120 与 #1121 可复用竞争断言，但 Redis CAS/重启是独立证据；#1234、#1242、#1261 分别覆盖 archive status、stream delivery 和真实 outbound 记账，不适合按“三态断言相似”合并。

## 记录 101

**#298–568 的实际缺口是 #502–568，共 67 例，已补齐静态审阅。** `target/test-audit/recovered-agent-reviews.json` 按 0-based 索引核对：`[55].review` 对 #298–457 逐编号给出文件、行号和断言；`[45].review` 对 #458–501 同样逐编号给出证据，并明确跳过 #502–568。用这 67 个完整函数名检索回执，没有命中其他逐例记录。因此没有重审前 204 例。

### 逐例证据

路径相对 `src/db/`，行号是测试函数入口。没有运行测试、构建或修改文件。

| 文件 | 编号、行号及断言 |
|---|---|
| `provider_accounts/qwen_tests.rs` | **502:4** 四种旧 WebUI/replay 别名归一到 `qwen_web_chat`；**503:44** 由 adapter/source/URL 推断 Qwen 官方通用、两种 Coding Plan 和 Web profile。 |
| `provider_accounts/tests.rs` | **504:17** legacy `codex` 配官方 API URL 归到 `chatgpt_official_api`；**505:4** legacy `openai` 配 Codex backend URL 归到 `chatgpt_codex_backend`。 |
| `provider_credential_model_states.rs` | **506:448** 持久错误保可读上下文，移除两种合成秘密，包含脱敏标记且最多 1000 字符。 |
| `provider_credentials/payload/accio_legacy_tests.rs` | **507:144** 显式清除 access 后，不从归档 body 回填，报 `accio_missing_body_token`；**508:113** access 或 refresh 已轮换就保当前字段/原 `rawSource`，不恢复旧材料；**509:227** 只规范化未变化的原绝对到期；**510:195** 部分清空或 context 已变时，其余字段也不能被归档补回；**511:164** 显式清空和新值原样保留，冲突别名不凭空补齐；**512:57** 旧记录读出完整 cookie/client/endpoint/绝对时间，保原来源及元数据，无需重导；**513:281** 坏原材料报 `accio_import_invalid_material`，错误不含合成私有值；**514:245** 缺文件夹来源或形态未知不投影，原 payload 保持。 |
| `provider_credentials/payload/call_flow_tests.rs` | **515:14** credential profile 仅覆盖继承 fingerprint，不改 adapter/key 或账户原 JSON；**516:79** 同层显式 fingerprint 胜旧式 profile 投影；**517:135** 坏 policy/同层重复别名仍拒，不被合并隐藏；**518:96** 无 credential 覆盖时保 provider 的 ClaudeCli；**519:110** 无 flow 与显式 null 分开处理，仍保 legacy CodexCli 合同；**520:44** policy 别名并为一个字段，并分别保 adapter/credential profile；**521:164** session owner 不接纳继承的 credential API profile，报 `Invalid call_flow:`。 |
| `provider_credentials/payload/dim_context_tests.rs` | **522:5** Dim context 完整采用 credential，父主体不渗入，非 context 的 base URL 仍继承。 |
| `provider_credentials/payload/freebuff_context_tests.rs` | **523:4** Freebuff session receipt 整体替换，不从父级拼出 hash/device。 |
| `provider_credentials/payload/grok_context_tests.rs` | **524:6** Grok context 只属于 credential、整体替换，保普通 base URL。 |
| `provider_credentials/payload/kiro_context_tests.rs` | **525:6** Kiro context 不递归从父级拼装，包括 shared secret。 |
| `provider_credentials/payload/sap_deployment_tests.rs` | **526:124** Bedrock 图片准入由部署拥有，凭据不能增删或带入 Azure；**527:98** Bedrock 模式归 hosted pool，非法凭据覆盖拒绝，Azure 不受改变；**528:46** 无关/legacy overlay 保持，合法部署版 `sap_api_version` 留存；**529:14** capability 跟部署、不随 credential flag 授权，保凭据密钥，拒错误 overlay；**530:64** 原生 Responses 要求 hosted 账户绑定，credential flag 不能打开；**531:150** orchestration 图片准入归部署，改资源组不能继承。 |
| `provider_credentials/payload/vertex_context_tests.rs` | **532:5** Vertex OAuth context 整体采用 credential，不拼父 client/project。 |
| `provider_credentials/refresh/database_tests.rs` | **533:8** 两并发只一个 `Reserved`，另一方读 `Existing`，跨重启仍保 `Sending` 并阻重复 reserve；**534:145** cooling 时不发布，恢复后发布同一个已确认 Result；**535:80** 健康变动不改权威，disable/restore/更新 payload 阻旧结果发布，旧记录留 `Result`；**536:182** inline 发布精确后继材料并保元数据，只接确切后继；**537:44** 删除后迟到 `Result` 仍可存，重建 incarnation 不可重放或接受旧发布。 |
| `provider_credentials/refresh/object_tests.rs` | **538:7** 人为回滚发布后保旧对象指针及原字节、留 `Result` 和已 staging 的精确对象；去注入故障后，原结果发布到 staged key，旧字节仍未覆盖。 |
| `provider_credentials/refresh/snapshot_tests.rs` | **539:37** generation 变化不改 family、但改 revision；incarnation 更换再改 revision；**540:21** 完整 DB grant 获准，实际 provider/credential、原始 payload、`inline` 模式和 64 字符 revision；**541:54** 父账户继承来的 grant 不可用、禁用账户不接纳；**542:64** 外目标或歧义 access alias 拒绝；**543:74** 显式清除不能由 extras 补足、外产品 context 和清除 endpoint 拒绝；**544:88** 1000 字符 refresh token 可接纳，不受短 DB ID 限制。 |
| `provider_credentials/refresh/steward_due_tests.rs` | **545:21** 已过期的绝对时间优先于保留的长寿命元数据；**546:50** 足够新的凭据未到窗口；**547:26** 刷新 margin 精确边界到期，晚 1ns 不到期；**548:55** `tick()` future 大小 ≤65,536 字节，future 不被 poll、无数据库连接；**549:36** 带偏移量的到期时间与 UTC 时间正确比较，两侧结果各一；没有实际重启。 |
| `provider_credentials/refresh/steward_flow_tests.rs` | **550:17** 到期扫描恰一 HTTP、计数 `(1,1,1,0)`、Published，普通 reader 读到精确新材料和纳秒到期；**551:99** keyset 第一批全新不发，第二批读到后面的 due 行并发一次；**552:134** 已存 Result 在 fresh 过滤前恢复，`due_count=0` 却发布一次，零 HTTP；**553:81** 两 worker 共享一个永久 sender，总共一次 HTTP、Published。 |
| `provider_credentials/refresh/steward_lifecycle_tests.rs` | **554:157** 实际观测 PG 锁等待后 drain，释放锁也不 reserve 或 HTTP；**555:75** 已发任务被 drop 仍留 Sending，新 worker 被栅栏拦截，合计一次 HTTP；**556:10** 正常 runtime drain 请求 worker 停止，首个 drain 原因不会被后来原因覆盖；**557:28** 事先 shutdown 零扫描、零 grant、零 HTTP；**558:97** reserve 后撤权拿不到 send lease，但消费证据仍是 Sending；**559:115** 观察真实 PG 撤权锁等待，lease 释放后撤权成功，迟到结果可存但不可发布；**560:48** shutdown 等原 HTTP 结束并持久化结果，重启不再交换。 |
| `provider_credentials/refresh/steward_recovery_tests.rs` | **561:31** publication 失败时留 Result、旧快照不变；重启从 Result 发布，无第二次 HTTP；**562:7** Result 写失败保内存收到的材料、落盘仅重试这份，初始 Sending 和一次 HTTP 不变；**563:53** 未确认发送留 Sending 且无已收结果，重启被锁，不重发。 |
| `provider_credentials/tests.rs` | **564:7** active/cooling/disabled 清 archived 时间；**565:16** archived 保旧时间，缺失则写 `now`；**566:70** credential 空 serde 默认不挤掉账户 base URL，保 token 与 Origin/Cookie；**567:40** overlay 空值不遮蔽账户非空 URL/key/headers/cookie transport；**568:24** 状态 trim 后使用，空或缺值走 fallback。 |

### 可行动候选与门槛

- **#549 名称证据偏宽。** `steward_due_tests.rs:8–17,36–46` 从合成 rows 重建快照查时区边界；没有重启或持久后重读。可收窄名称；真正的跨重启恢复由 #552、#561、#563 另行保护。
- **#540 可直接断实际授权材料。** 当前 `snapshot_tests.rs:29–33` 精确比较原始 `snapshot.payload`，却没直接锁 `snapshot.request.material.expires_at`；生产在 `snapshot.rs:120–129` 另组装 `GrantMaterial`。可断 exact access、refresh、cookie 和纳秒级绝对到期，避免 raw payload 正确但发送材料错误仍绿。
- **#544 只证下界样本。** `snapshot_tests.rs:88–91` 证 1000 字符 token 能接纳，不证明协议实际最大值的接受/拒绝成对边界。
- **19 例是专门验收，不是默认通过。** #533–538、#550–555、#557–563 显式 `#[ignore]`。`refresh/fixture.rs:23–39` 要求 `GATEWAY_DELETE_TEST_RUN_ID`、回环 `/gateway_delete_fixture`、数据库 guard 一致和独立 schema；测试要求串行。#538 还需 `AI_GATEWAY_OBJECT_STORAGE_DRIVER=local` 和隔离 `AI_GATEWAY_OBJECT_STORAGE_LOCAL_DIR`。本轮没有执行这些门槛。
