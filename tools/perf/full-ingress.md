# 全入口环回基准

在仓库根执行（Python 3.11+，不需第三方包）：

```powershell
python tools/perf/full_ingress.py ../Release/Gateway/gateway-devtest-r2-perf-20261203-1236 --candidate target/devtest/gateway.exe --output target/perf-evidence/batch1-ab.json
```

目录输入按 manifest 核对 `gateway.exe` 大小和 SHA-256。显式 EXE 记录实测摘要。仅启动私有临时实例：环回、随机端口、独立数据根、关闭系统代理；不复用已运行服务。每次通过管理接口创建测试钥匙，校验请求数、上游计数、终态审计与余额后退出。`--prepaid` 切换到按次预付。非 2xx、无内容、缺少 SSE `[DONE]`、对账或 drain 失败均中止，不作为慢请求静默剔除。

默认先做一对 A/A，然后五对 AB/BA 交错；每格先让每条客户端连接完成一个冷请求，再测 32 个暖请求。闭环并发 1/4/8/16，另测固定到达 40 请求/秒的 JSON；开环延迟从计划到达时刻起算。direct 与 gateway 使用相同负载。记录响应头、首个 `ok` 内容和 EOF，p95 为最近秩，吞吐为完整暖波次请求数 / 墙钟时间。A/B 汇总是各轮指标的中位数，`paired_pct` 保留每对波动，不等同生产收益。

行操作与阶段时间在单独的 16 请求小样本中采集，避免观测写入影响延迟对比。`outbound_connect_send` 包含连接复用或建连到收到响应头，不能解读为 TCP 建连时间；`first_header`、`first_content`、`eof` 相对请求开始，其他为累计阶段耗时。创建及路由审计各贡献一个样本。历史 EXE 没有的计数保持缺失，不以零代替。公平性检查使用独立账户与预付钥匙，让慢流、主动中断和有界 429 与健康流重叠；不解读为 SLA。
