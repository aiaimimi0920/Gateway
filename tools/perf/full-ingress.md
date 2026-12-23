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
python3 -B responses_ingress.py diagnose /work/base /work/candidate --samples 256 > /work/diagnose.jsonl
python3 -B responses_ingress.py matrix /work/base /work/candidate --samples 96 > /work/matrix.jsonl
python3 -B responses_ingress.py soak /work/base /work/candidate --samples 512 > /work/soak.jsonl
python3 -B -c 'from ingress_fairness import verify; from ingress_instance import SCRATCH_ROOT, Path; print(verify(Path("/work/candidate"), SCRATCH_ROOT, check_isolation=True, desktop=False))'
```

- `check_isolation=True`：在发健康请求前确认模拟 429 对应的模型已冷却，并在重试后再次检查全局网络事件序号仍为零。旧版会误启动出口探测，负对照只在断外网容器中执行。`desktop=False` 用于 API 版。
- `pairs`：先 A/A，再 AB、BA、AB、BA、AB。每轮 8 条冷请求全部停在上游已读完、尚未发头时，测 `(held[0].RssAnon - start.RssAnon)/8`（KiB/在途，含冷连接和固定开销）。此轮冷延迟含人为屏障，不做延迟对比。释放后复用客户端连接测暖波次。`matrix` 无停顿，另看自然冷请求、开环积压、混合 Chat、长流慢读及 `compaction_trigger` 合成透传。640000/840000 字节仅按 4 字节/token 近似，不代表分词或真实缓存命中。上游逐字节比较请求，客户端检查每条流的正文、终态和 usage，退出后对账预付余额和审计。
- `diagnose`：阶段只导出固定标签的累计桶、count 和 sum。分位数取首个覆盖对应秩的桶上界，不能对不同阶段的分位数相减。`native_json_decode` 不含收包；`pipeline_to_send` 从规范化后的 pipeline 起点至开始发出，包含鉴权等子阶段；`first_content` 是首条非空正文而非 TTFT；`audit_finalize_pool_and_lock` 合并池等待和 `BEGIN IMMEDIATE`，`audit_finalize_commit` 只测提交。只在另一个私有计数库、计时结束后执行一次被动 checkpoint。触发器统计逻辑行操作，不等于落盘次数。
- `cpu_ms_per_success` 只计 Gateway 进程（含冷请求和收尾采样窗口）；`VmHWM` 为进程高水位，`VmRSS`/`RssAnon` 为瞬时 KiB。cgroup 字节含 Python 驱动、模拟上游及文件缓存，50 ms 采样峰不等于内核峰值。`syscw`/`write_bytes` 是进程 I/O 计数，不限于 SQLite，WAL 文件大小可因复用保持不变。上游端口去重近似 TCP 连接数；`soak` 同一进程连续 32 波，观察内存、FD 与主库增长，不把短期平台当作无泄漏证明。

独立 Windows 对照使用 64 位 Python，可加 `--windows-affinity 0x14` 将驱动及子进程固定在逻辑 CPU 2、4，校验继承结果，不改其他进程。此时 `VmRSS`/`VmHWM` 分别记录工作集及其高水位，`private_kib` 是私有提交量，`handles` 是 Windows 句柄数，不等同 Linux 匿名 RSS、FD 或 cgroup。不要用 Windows 数据推算 Linux 容量。
