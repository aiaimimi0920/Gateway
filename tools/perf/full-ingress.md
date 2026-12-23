# 全入口环回基准

在仓库根执行（Python 3.11+，不需第三方包）：

```powershell
python tools/perf/full_ingress.py ../Release/Gateway/gateway-devtest-r2-perf-20261203-1236 --candidate target/devtest/gateway.exe --output target/perf-evidence/batch1-ab.json
```

目录输入按 manifest 核对 `gateway.exe` 大小和 SHA-256。显式 EXE 记录实测摘要。仅启动私有临时实例：环回、随机端口、独立数据根、关闭系统代理；不复用已运行服务。每次通过管理接口创建测试钥匙，校验请求数、上游计数、终态审计与余额后退出。`--prepaid` 切换到按次预付。非 2xx、无内容、缺少 SSE `[DONE]`、对账或 drain 失败均中止，不作为慢请求静默剔除。

默认先做一对 A/A，然后五对 AB/BA 交错；每格先让每条客户端连接完成一个冷请求，再测 32 个暖请求。闭环并发 1/4/8/16，另测固定到达 40 请求/秒的 JSON；开环延迟从计划到达时刻起算。direct 与 gateway 使用相同负载。记录响应头、首个 `ok` 内容和 EOF，p95 为最近秩，吞吐为完整暖波次请求数 / 墙钟时间。A/B 汇总是各轮指标的中位数，`paired_pct` 保留每对波动，不等同生产收益。

行操作与阶段时间在单独的 16 请求小样本中采集，避免观测写入影响延迟对比。`outbound_connect_send` 包含连接复用或建连到收到响应头，不能解读为 TCP 建连时间；`first_header`、`first_content`、`eof` 相对请求开始，其他为累计阶段耗时。创建及路由审计各贡献一个样本。历史 EXE 没有的计数保持缺失，不以零代替。公平性检查使用独立账户与预付钥匙，让慢流、主动中断和有界 429 与健康流重叠；不解读为 SLA。

## Linux 原生 Responses

在无外网的 Linux cgroup v2 容器中执行，`--network none --cpus=2 --memory=3g --memory-swap=3g`，只用本地合成数据。固定 CPU 集合、镜像、构建参数和依赖锁。`/work/base`、`/work/candidate` 是相同诊断接线下仅相差一个优化的 Linux 后端；不要把不同平台、功能集或 profile 的数据配对。每行 JSON 是一次独立进程/新库，出错中止；不要拿部分文件补齐配对。命令示例：

```bash
cd /work/src/tools/perf
python3 -B responses_ingress.py pairs /work/base /work/candidate --samples 384 > /work/pairs.jsonl
python3 -B responses_ingress.py reconnect /work/base /work/candidate --samples 128 > /work/reconnect.jsonl
python3 -B responses_ingress.py steady /work/base /work/candidate --samples 1024 > /work/steady.jsonl
python3 -B responses_ingress.py buffered /work/base /work/candidate --samples 1024 > /work/buffered.jsonl
python3 -B responses_ingress.py buffered /work/base /work/candidate --body-bytes 4194304 --samples 192 > /work/buffered-large.jsonl
python3 -B responses_ingress.py diagnose /work/base /work/candidate --samples 256 > /work/diagnose.jsonl
python3 -B responses_ingress.py ledger /work/db-base /work/db-candidate --samples 768 > /work/ledger.jsonl
python3 -B responses_ingress.py matrix /work/base /work/candidate --samples 96 > /work/matrix.jsonl
python3 -B responses_ingress.py soak /work/base /work/candidate --samples 512 > /work/soak.jsonl
python3 -B audit_maintenance.py /work/base /work/candidate > /work/maintenance.jsonl
python3 -B responses_faults.py /work/candidate
python3 -B -c 'from ingress_fairness import verify; from ingress_instance import SCRATCH_ROOT, Path; print(verify(Path("/work/candidate"), SCRATCH_ROOT, check_isolation=True, desktop=False))'
```

- `check_isolation=True`：在发健康请求前确认模拟 429 对应的模型已冷却，并在重试后再次检查全局网络事件序号仍为零。旧版会误启动出口探测，负对照只在断外网容器中执行。`desktop=False` 用于 API 版。
- `responses_faults.py`：分别在新库发送 840000 字节原生请求。非流式首发 429、重试 200，两次均须与客户端请求字节一致，审计两次尝试、只结算一次。流式等待客户端确认可见正文后，上游在终态帧中间断开，必须只发一次、终态失败、无虚构用量且预付全退。两组都检查占用归零与正常 drain。
- `pairs`：先 A/A，再 AB、BA、AB、BA、AB。每轮 8 条冷请求全部停在上游已读完、尚未发头时，测 `(held[0].RssAnon - start.RssAnon)/8`（KiB/在途，含冷连接和固定开销）。此轮冷延迟含人为屏障，不做延迟对比。释放后复用客户端连接测暖波次。`matrix` 无停顿，另看自然冷请求、开环积压、混合 Chat、长流慢读及 `compaction_trigger` 合成透传。640000/840000 字节仅按 4 字节/token 近似，不代表分词或真实缓存命中。上游逐字节比较请求，客户端检查每条流的正文、终态和 usage，退出后对账预付余额和审计。
- `reconnect`：与 `pairs` 同序，开阶段计时，不设上游屏障。并发 8，每次读完即关闭下游连接，下一次重新连接。`cold_ms` 为首波 8 次，`warm_ms` 是进程预热后的**全新连接**而非长连接。上游按每条已接受连接上的首条 Responses 计数，断言总数等于请求数；不允许通过共享 HTTP 池获得收益。阶段直方图含首波；`good_rps` 与 `warm_ms` 不含首波。
- `steady`：固定 840000 字节、并发 8，AA 后按 AB、BA、BA、AB 重复五组。每个新进程先跑 8 次冷请求，再用原连接预热 256 次，才计 `warm_ms` 与 `good_rps`，不加停顿或等头屏障；预热及测量期上游不得增加连接。CPU、使用量和对账均包含预热。Linux `rchar`、`syscr` 为进程读取字符数和读系统调用次数，包括命中页缓存的读取，不代表物理磁盘吞吐。
- `buffered`：与 `pairs` 同序、同屏障，改发 `stream:false`，逐字节核对上游请求，逐字段核对返回的整个 JSON。`content` 与 `eof` 均为收到并解码完整对象，不代表逐帧首正文。`pairs`、`buffered` 和 `reconnect` 支持 `--body-bytes`（512、640000、840000 默认值或 4194304），4 MiB 用于放大驻留差异，不是生产 token 估算。不同模式不能直接配对。
- `diagnose`：阶段只导出固定标签的累计桶、count 和 sum。分位数取首个覆盖对应秩的桶上界，不能对不同阶段的分位数相减。`native_json_decode` 不含收包；`pipeline_to_send` 从规范化后的 pipeline 起点至开始发出，包含鉴权等子阶段；`first_content` 是首条非空正文而非 TTFT；`audit_finalize_pool_and_lock` 合并池等待和 `BEGIN IMMEDIATE`，`audit_finalize_commit` 只测提交。只在另一个私有计数库、计时结束后执行一次被动 checkpoint。触发器统计逻辑行操作，不等于落盘次数。
- `ledger`：要求两版都有 SQLite 拆分计时。与 `pairs` 同序，每版每轮依次跑三个新库：512 字节无计时、840000 字节阶段计时、16 请求写计数。`audit_finalize_pool` 含写连接排队及检活；`audit_finalize_begin_immediate` 含执行、锁等待及调度，不是纯锁时间；`audit_finalize_transaction` 从 BEGIN 成功到提交返回。`audit_insert_sql` 和 `audit_route_sql` 不含取连接。`balance_write_transaction` 从 BEGIN 成功到提交返回，含初始化调额一次，按次预付另有每请求两次。`balance_identical` 是余额 UPDATE 中新旧 payload 相同的子集；占用表单列，drain 前检查 pending 归零，退出时清理零占用可再计一次 DELETE。计数触发器本身会写库，不用这个库比较正常 I/O。
- `cpu_ms_per_success` 只计 Gateway 进程（含冷请求和收尾采样窗口）；`VmHWM` 为进程高水位，`VmRSS`/`RssAnon` 为瞬时 KiB。cgroup 字节含 Python 驱动、模拟上游及文件缓存，50 ms 采样峰不等于内核峰值。`syscw`/`write_bytes` 是进程 I/O 计数，不限于 SQLite，WAL 文件大小可因复用保持不变。`soak` 同一进程连续 32 波，观察内存、FD 与主库增长，不把短期平台当作无泄漏证明。
- `sqlite_writer_voluntary_switches`：只在 Linux 新库负载前后各读一次 `/proc`，选取唯一 `write_bytes > 0` 的 SQLx SQLite 工作线程。无法唯一识别、线程更换、计数倒退或 Windows 返回 `null`，不能补零。除以 `calls` 得每次成功请求的写线程自愿上下文切换数（含冷请求和收尾）；不是 SQL 条数、ping 次数或节省的 CPU 时间。

独立 Windows 对照使用 64 位 Python，可加 `--windows-affinity 0x14` 将驱动及子进程固定在逻辑 CPU 2、4，校验继承结果，不改其他进程。此时 `VmRSS`/`VmHWM` 分别记录工作集及其高水位，`private_kib` 是私有提交量，`handles` 是 Windows 句柄数，不等同 Linux 匿名 RSS、FD 或 cgroup。不要用 Windows 数据推算 Linux 容量。

### Debian 默认 TLS 连接隔离

`responses_tls.py` 只在断网、系统证书目录是空白独立 tmpfs 的一次性 Docker 容器内运行。**不要挂载宿主证书、凭据或数据目录**。例如只读工作卷 `perf-fixture` 含 `/work/src/tools/perf` 和两个二进制，镜像已有 Python 3.11 和 openssl：

```bash
docker run --network none --read-only --cpus 2 --memory 3g --memory-swap 3g \
  --tmpfs /etc/ssl/certs:rw,noexec,nosuid,size=2m --tmpfs /work/src/.tmp:rw,noexec,nosuid,size=64m \
  -v perf-fixture:/work:ro -w /work/src/tools/perf rust:1.98.0-bookworm python3 -B responses_tls.py /work/candidate
```

每版独立执行。仅在内存盘生成两套一天有效的合成证书，检查同连接复用、不同连接不复用 TLS 会话、默认不协商 ALPN、主机名不匹配、进程内移除信任后新连接拒绝、全新进程拒绝不可信证书，以及失败审计与退款。此检查不是公网 HTTPS 性能测量；普通入口压测的上游为 HTTP 环回，不含真实 TLS 握手。

### SQLite 七天维护窗口（Linux）

`audit_maintenance.py` 只接受两个可执行文件，不接收外部数据库。先用基线跑 8 冷 + 1024 暖合成请求，核验上游、用量和预付余额。`layout.pages` 是 Python SQLite `dbstat` 的前 12 个对象，每项为名称、分配字节、有效载荷字节、页内未用字节。要求基线有重叠的显式空诊断和详细路由。随后将合成行写入新建空库，仅调整维护索引使用的 `created` 列到整秒，避免跨 SQLite 版本写入带亚毫秒日期的表达式索引。`traces` 另模拟已去除 `analysisProfile` 的行。严禁用线上库替代夹具。

每组用同一份已关闭、无 WAL 的种子库逐次复制到独立目录。`backlog` 全部八天前，`light` 仅 14 行八天前，`traces` 全部八天前且仅需精简路由，`fresh` 全部一天前。每次启动实际 Gateway 执行一次维护，核对完整审计列摘要与基线一致、汇总表与维护前一致、完整性检查通过。`pair=0` 为 AA，1–5 为交错 AB，6 为额外的触发器计数对，不混入计时。`ready_ms` 从复制完成至就绪探针成功，含约 2 ms 轮询间隔；`cpu_ms` 为子进程启动至 drain 退出的用户态和内核态 CPU 时间，均非纯写锁时间。`sample` 取就绪后、drain 前的快照。只比较同组数据，不将维护收益外推到请求吞吐或磁盘回收量。

## 单写连接周转微基准

在仓库根构建 `cargo build --locked --offline --profile devtest --no-default-features --features runtime-defaults --example sqlite_writer_checkout`。单独运行 `target/devtest/examples/sqlite_writer_checkout`，不要与编译或入口压测同时进行。两条 Tokio 工作线程，1 或 8 个任务竞争一个 SQLite 内存库写连接；每轮新库、128 次预热回滚，随后 8192 次 `BEGIN IMMEDIATE`、单行加一、提交并核对终值。每个并发先 AA，再 AB、BA、AB、BA、AB，A/B 分别为借出时检活开启/关闭，归还检活始终保留。CSV 分位数只计 `acquire` 的实际耗时（含等待前一借用者归还），吞吐按完整提交计，不代表文件库或 Gateway 请求吞吐。
