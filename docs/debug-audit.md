# 完整上下文 Debug 审计

基础审计仍由 `request_audits` 负责。Debug 是可选的、按实例隔离的证据库，不是供应商缓存，也不改变缓存 key、请求内容、重试决策或路由。**正文按原样留存**，可能包含源代码、工具输出、图片、业务数据和写在正文里的秘密。只在有权观察目标数据时启用，不把原文、数据库或密钥发到工单、聊天或外部存储。

## 一次观察

1. 直连目标 Gateway 的本机管理端，使用持久管理令牌登录并取得敏感访问授权。远程运维时使用经授权的私有管理通道，确保进程实际看到回环对端；容器端口映射不一定是回环。不要把管理路径加入公网反代。API 调用密钥、免密模式、转发来源都不能代替授权。
2. **运维 → 请求日志 → 审计设置**，检查目录、已占容量、在途数和异常计数。首次访问设置会初始化独立库，不会开启捕获。空条件表示全量；筛选项之间取交集，字符串精确匹配。模型是入口模型；服务商是参与尝试的服务商 ID 或适配器，不是账号密码。密钥填审计中的 ID，不能填密钥本身。会话优先取会话头，其次取协议显式会话标识。无显式会话不按时间猜测关联。
3. 建议先选目标模型、协议、密钥 ID，再点 **预填观察 1 小时 → 保存设置**。日期输入用浏览器本地时区，服务端按入口时间判断 `[startMs, endMs)`；点击预填时计算结束时间。刷新确认显示「正在留存」。命中、未命中、失败请求使用一致的范围，不按缓存结果抽样。关闭开关同样需要保存。重启后始终关闭，保留上次范围与资源限制。
4. 展开基础审计行 → **上下文对比**。默认与同密钥 ID、同显式会话的上一条已留存请求比较，也可对比下一条或填写其他基础审计 ID（不是 `response_id`）。并发请求按开始毫秒、审计 ID 排序，不代表父子关系。先看 `state`、`issues`、路由、尝试数和用量，再看首个变化段。主动点击读取原文才会解密且逐附件校验 SHA-256；按序号查看。非 UTF-8 分片用 base64，重建时按事件顺序分别解码、拼接字节，不要在分片间补换行。刷新、关闭或授权失效时收起原文。
5. 结束后确认 `active=false`、等待 `pending=0`，检查 `warning`、`dropped` 是否增加。**关闭不清空**，但保留期仍生效。清理前刷新数量和密文字节，点击 **清空全部已留存的上下文… → 确认永久清空**。范围为本实例全部 Debug 记录而非当前筛选。预览后新增的旧代记录也会清除；在途/排队任务被代际屏障挡住，不能在清理后写回。开关仍开时新代请求照常写入。若要保持空库请先关闭。清理不会撤回已读到其他窗口的数据。

## 证据解释

`traceId` 取自 Gateway 请求，`auditId` 是基础审计行 ID。`events` 保留顺序、毫秒时间、尝试编号、状态与附件引用。`entry` 是客户端应用层原始正文，`plan` 是适配后发送计划的 JSON，`wire` 是提交给发送器的正文，`upstream`、`client` 是上下游应用层响应分片。正文不做脱敏、截短或语义改写。HTTP 分片不等于 SSE 事件。WS 记录应用文本消息，排除自动生成的头、控制帧、帧压缩和 TLS 开销。发送尝试无法证明供应商已接收。连接复用时不伪造新的 WS 握手。`pipeline` 记录映射、自动缓存控制和尝试数，`settlement_usage` 是网关结算使用的规范化用量，`stream_terminal` 和 `interruption` 补充终止证据。

启用 HTTP 请求 Zstd 后，`entry` 或 `wire` 可以是编码后的二进制实体。不要把二进制与 `plan` 的哈希差异或 JSON 对比缺口解释为上下文丢失。日常归因使用[运维 → 网络流量](responses-transport.md)，无需打开完整审计或解密任何正文。

- `retained` 表示记录器观察到所需阶段且未检测到缺口；`partial` 必须看 `issues`，包括无法观察的发送、超限、解析失败、未消费完/中断、缺终止帧。`not_retained` 可能未匹配、仍在写、未绑定基础审计或写入失败；`cleared` / `expired` 分别表示手动清理 / 到期。不能把缺失解释成零。未通过认证且没有审计 ID 的输入不持久化。绕过公共 HTTP 发送器的专用 SDK、浏览器侧和非 Responses 实时通道不保证全阶段覆盖。
- `stages` 对原始聚合字节另算 SHA-256。分析副本按固定字段序列拆出 system/instructions、工具和 schema、按索引的消息及工具结果、前序响应、缓存/会话控制，余下参数按名排序。对象递归按键排序，数组保序，使用紧凑 UTF-8 JSON。每段记录名称、字节长度、段哈希和累计 SHA-256，累计输入为每段 `u64be(name长度) || name || u64be(value长度) || value`。`serialization_only` 只是此规范下相等，不保证上游分词相等；`append` 指仅新增有序消息且后续参数相同。首个变化不是首个未命中 token。
- 对照 `entryToPlan`、`planToWire`、`entryToWire` 和跨请求 `entry` / `plan` / `wire`。入口不变、发送计划改变才有直接转换差异证据；检查账号、模式、协议、缓存头、前序 ID 和压缩事件。`routeChanged` 不等于账号一定切换；鉴权指纹变化也可能是令牌续期。末次发送无响应时不沿用上一次用量。
- 用量 `fields` 保留原字段，`read` / `creation` 分别为 `missing`、`invalid`、`zero`、`positive`。先分清上游零、未报和网关转换差异。短输入或冷启动只有明确供应商原因字段才列为候选。看到压缩项不证明此次刚发生压缩。`cause=unknown` 表示没有足够证据宣称因果。对于北京时间 2026 年 12 月 23 日 00:48:31 的历史样本，136,324 输入与先前 214,280 输入、212,828 缓存读的差异不能补出缺失的原文，不能据此断言根因。

## 存储、迁移与恢复

- 仅本地独立目录，默认管理状态文件旁的 `debug-audit`，可在启动前用 `GATEWAY_DEBUG_AUDIT_DIR` 指向专用绝对路径。Windows 用本机 C:，不接受 Junction / 符号链接；Unix 目录须为服务用户所有且为私有权限（建议 `0700`），密钥 `0600`。避免共享目录、自动同步和备份，尤其不要挂入静态站点。一个目录只支持一个写者，实例之间不共享开关。
- 首次打开按 [schema.sql](../src/debug_audit/schema.sql) 事务初始化 `audit.sqlite3` v1；不升级业务 SQLite / PostgreSQL，不需要人工执行 SQL。`writer.lock` 用于独占。`seal.key` 是独立随机密钥，Windows 使用当前用户 DPAPI 封装。设置、清单及正文分别使用 AES-256-GCM 随机 nonce、绑定用途和记录 ID。鉴权头、Cookie、非白名单头、查询值和可比较身份使用独立 HMAC-SHA256。库中可见审计 ID、时间、密文大小、分组指纹及移除状态。丢失密钥不自动重置；不可读取时停止额外捕获，检查账户、权限、磁盘和实例冲突，不要覆盖原目录。
- 不将新正文放入普通 `request_artifact_object_key` / `response_artifact_object_key` 或对象存储。旧 `ops_forced_full` 自动归档写入已停止；历史对象和旧读取接口保留，不由本按钮删除。回退旧版本前先关闭并等待写完；旧程序不会读取新库，但旧版归档行为也会恢复。
- 默认保留 24 小时、密文上限 1,024 MiB、磁盘预留 1,024 MiB。每 60 秒按开始时间轮转；手动清空事务只保留审计 ID 与移除原因，不保留正文、会话索引、附件或前缀。显示字节是清单与正文密文之和，非数据库实际大小；索引、页、状态行、事务日志另占空间。`capacity_reached`、`disk_reserve`、读写故障暂停，释放空间或调整上限后重新保存，清理也会解除暂停。清理需要事务空间，失败时确认状态再重试。重复使用已失效的预览代号会被拒绝，以免删除新数据。
- 64 个在途/排队名额，128 MiB 捕获预算，单记录 64 MiB（含事件计费）、最多 65,536 个事件。捕获随业务读取旁路进行，不主动把流读到末尾、不重发、不等待磁盘。单消费者后台分析、加密、写入；JSON 解码、加密和管理读取另占内存，预算不是进程 RSS 上限。超过分析复杂度或 16,384 段时标记不完整，不用摘要代替原文。队列满会跳过整条并计数，超出字节预算时标记 `capture_budget_exhausted`。进程异常退出可能丢失未提交的记录。

## 管理协议

本机 `POST /v1/internal/gateway/console/debug-audit`，`application/json`，请求上限 16 KiB。使用 `x-management-token`；除 `status` 外还要同身份和请求环境的 `x-secret-grant`。成功响应 `no-store`。不要把令牌写入 URL、终端历史或示例文件。

```json
{"action":"status"}
```

`configure` 提交 `status.settings` 的完整副本，时间是 Unix 毫秒或 `null`，保留期 1–8760 小时；容量 1–1048576 MiB，预留 16–1048576 MiB。示例保持关闭：

```json
{"action":"configure","settings":{"enabled":false,"model":"","provider":"","protocol":"responses","keyId":"","session":"","startMs":null,"endMs":null,"retentionHours":24,"maxMib":1024,"reserveMib":1024}}
```

`detail` 指定 `id`、可选 `baseline`、必要的 `raw` 布尔值。`clear` 必须带刚刚预览得到的 `generation` 和精确确认串 `CLEAR_DEBUG_CONTEXTS`。管理 API 不提供自动导出或公网读取。

## 本地诊断样例（合成流量）

`pipeline::lifecycle::lifecycle_debug::debug_audit_router` 使用真实 Gateway Router、认证、路由、本地 SQLite 基础审计和回环 HTTP 上游。对同一 `session-id: lab` 和同一密钥，保持 `instructions`、模型和路由，先发送 `input: "hit"`，再发 `input: "zero"`。mock 对两次都报告 2,048 个输入 token，缓存读分别为 1,024 和 0。以下是后一次 `DEBUG_SAMPLE` 的字段摘录：

```json
{
  "entryToPlan": {"kind":"changed","sharedSegments":2,"firstBefore":"parameter.model","firstAfter":"parameter.include"},
  "planToWire": {"kind":"identical","sharedSegments":7,"firstBefore":null,"firstAfter":null},
  "entry": {"kind":"changed","sharedSegments":1,"firstBefore":"input","firstAfter":"input"},
  "firstChangedStage":"entry",
  "routeChanged":false, "sessionChanged":false, "authenticationChanged":false, "cacheHeadersChanged":false,
  "finalUpstreamRead":"zero", "finalClientRead":"zero",
  "candidates":["entry_prefix_changed","upstream_reported_zero"], "cause":"unknown"
}
```

两种比较不能混用。**同一条请求内**入口到计划出现了 `include` 等参数变化，计划与提交正文逐字节一致。**与上一条相比**，入口已经从 `input` 开始不同；上游明确报告 0，客户端也收到 0。这能排除本例中「把缺失字段显示为零」的解释，但不是供应商内部缓存失效的证明。

重试时按顺序检查 `route`（准备候选）、`send_start`（计入尝试）、`wire`（观测到提交正文）、`status` / `ws_upgrade`、`attempt_result`（重试器的结果、延时与错误分类）。`attempts` 包含已计入但未观测到正文的尝试，`observedSends` 只统计观察到的提交；一次流式交接成功不代表随后流正常结束。`attempt_without_wire`、`attempt_without_response` 时不能借用上一次的结果。

## 复验方法

在项目根目录，先把临时目录设为本机可丢弃目录。Rust 测试使用与 CI 相同的测试线程栈；不改服务线程栈。下面的命令不调用真实供应商。

```powershell
$env:RUST_MIN_STACK='8388608'
cargo nextest run --locked --offline --lib --no-default-features --features runtime-defaults -E 'test(debug_audit) | test(lifecycle_debug)'
npm --prefix apps/desktop run typecheck
npm --prefix apps/desktop test -- run DebugAuditDialog OperationsWorkspace OperationsRequestAttribution
```

Windows 基准单独运行：把 `$exe` 指向刚才构建的、包含 `lifecycle_debug` 的 `neuro_gateway-*.exe` 测试二进制。先用 `& $exe 'lifecycle_debug::debug_audit_router' --nocapture` 查看样例，再依次运行：

```powershell
foreach ($mode in 'off','on','on','off') {
  $env:DEBUG_AUDIT_BENCH=$mode
  & $exe 'lifecycle_debug::bench::debug_audit_benchmark' --ignored --nocapture
  if ($LASTEXITCODE) { throw 'benchmark failed' }
}
```

### Windows 本地测量与覆盖范围

`runtime-defaults` 未优化测试二进制，四个独立进程，顺序为关、开、开、关。每轮先预热 4 次，再串行请求 80 次，输入为 16 KiB 重复字符；Router 进程内调用，上游为本机回环 SSE mock。首段延迟从调用开始到收到含 `mock` 的文本，吞吐截至客户端完成；CPU 和进程写入量包含最后的排空。工作集是在每次请求结束时采样，非瞬时峰值。

|轮次|进程 CPU ms|工作集采样最大 B|进程写入 B|Debug 库增长 B|首段 p50 / p95 ms|请求/s|排空 ms|
|---|---:|---:|---:|---:|---:|---:|---:|
|关 1|843|63,754,240|8,342,120|0|8.593 / 11.459|106.19|1|
|开 1|1,484|69,595,136|18,071,856|4,939,776|9.813 / 13.581|90.00|368|
|开 2|1,484|69,955,584|18,075,976|4,939,776|10.249 / 13.746|88.23|338|
|关 2|765|63,250,432|8,342,120|0|8.683 / 10.508|103.12|1|

开时每轮 80 条全部落库，密文共 4,782,880 B；关时 0 条。`GetProcessIoCounters` 包含非文件写入，库增长是 `audit.sqlite3` 文件的实际大小差，二者均非设备物理写入量。同时采集 Windows 逻辑盘 `C:` 写入计数差，依次为 13,766,656、32,600,576、29,024,256、281,886,720 B，包含其他进程和初始化，末轮波动很大，不能据此估算 Gateway 独占的磁盘带宽。此负载下开启有明显 CPU、吞吐和尾延迟成本，不能外推到 VPS 的 13 万 token 请求。生产观察需先估算容量，检查排队、告警、磁盘和接口延迟，必要时提前关闭。

本地覆盖：Responses 非流与 SSE、Chat、Claude、Gemini 原生、两轮真实回环 Responses WebSocket（第二轮复用），入口/提交/返回字节及顺序校验；客户端弃读、并发命中与零值、容量触顶后继续推理、拒绝公网对端/代理头/普通密钥/无敏感授权读取；另有合成重试、前缀变化、清理屏障、轮转、重启关闭及加密检查。清理前后比较完整基础审计行；不连接真实供应商，不声称实测了供应商私有缓存或实际 VPS 计费系统。Windows 的 DPAPI 路径经过本地测试，Linux 部署、真人桌面操作和线上一小时观察不在这次测量内。
