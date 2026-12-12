# 重试等待预算、容量短退避与请求恢复等待

本文统一规定单候选重试等待预算（`WaitBudget`）、上游明确容量不足的秒级短退避（`ModelCapacity`）以及外层请求恢复等待队列（`request_wait`）。逻辑请求跨候选总次数与回退授权见 [请求预算](request-budget.md)。

---

## 1. 上游等待提示与重试等待预算（`WaitBudget`）

共用 HTTP 错误分类器在消费响应体前按以下固定优先级提取规范化等待毫秒数：

1. `retry-after-ms`：非负整数毫秒。
2. `x-ms-retry-after-ms`：非负整数毫秒。
3. `Retry-After`：非负整数秒或标准 HTTP-date（过去日期视为 0 ms，小数毫秒向上取整）。
4. 错误分类器从 429 JSON 正文（顶层或 `error` 内 `retry_after` / `retryAfter`，按十进制精确向上取整）提取的 `FallbackHint::Retry`，或类别默认延迟（`RateLimit` 5s、`ServiceUnavailable` 2s、`Timeout` 1s）。
5. 无 `Retry` 提示时才回退本地指数退避与 jitter（`max_delay` 仅限制本地指数退避，不截断上游显式等待要求）。

**预算与生命周期**：
- `RetryPolicy.max_total_wait` 默认 **15 秒**。每次睡眠前从剩余预算扣除完整等待时长；超出预算时立即返回最后一次真实上游错误，绝不裁短上游要求的等待时间提前重发。
- 普通 `400/401/403/404` 硬拒绝重试（唯一 400 例外为下节经严格匹配的 `ModelCapacity`）。
- 请求 future 取消或丢弃时同步释放睡眠与准入等待，不遗留后台定时器。
- 模型健康分类为 `RateLimited` 时，无明确提示默认软冷却 30 秒，有明确提示时按 `upstream_retry_after_ms` 向上取整为秒覆盖软冷却。

---

## 2. 明确容量拒绝的秒级短退避（`ModelCapacity`）

仅识别上游明确表达「暂时无模型容量」的结构化拒绝，不将普通 429 或参数错误泛化为容量问题：

- HTTP `400/429/503` 携带显式错误码 `model_capacity_exhausted`、`model_at_capacity`、`model_is_at_capacity`，或无冲突码时消息以供应商明确容量短语开头；
- HTTP `429` 同时携带 `turn_rate_limit_exceeded` 与固定前缀 `Codex is at capacity`。

**退避行为**：
- 作用域精确到 `provider + 具体 credential + 映射后 upstream model`（进程内最多 8,192 个身份，不含密钥明文）。
- 连续容量拒绝默认退避 **2s → 4s → 8s → 15s（封顶 15s）**；上游显式 `Retry-After` 更长时以之为下限。
- 不禁用账号、不触发分钟级硬熔断、不写持久化冷却、不扣减 AIMD 或可用性分；仅在真实发包前拦截且不从路由表剔除候选，避免误报 `authorized_candidates_unavailable`。一次完整响应/流成功即清零该退避等级。
- 未开启外层 `request_wait` 时，安全且未移交响应的请求最多获得整个逻辑请求 **1 次**容量自动重试许可。

---

## 3. 请求恢复等待（`request_wait`）

`request_wait` 为可信服务商路由配置（仅对 `ChatCompletions`、`Responses`、`Messages` 生效；搜索、抓取与媒体创建不重放）：

```yaml
providers:
  - id: example
    preset: openai
    request_wait:
      mode: bounded # bounded | client_connected | disabled
      total_timeout_seconds: 900
```

- **模式**：`bounded` 默认 300 秒（可配 1–900 秒）；`client_connected` 在无显式截止时随客户端连接保持等待（官方 OpenAI / Codex OAuth 预设自动模式默认启用，其他服务商默认 `bounded`）；`disabled` 关闭外层恢复等待。
- **触发范围**：仅保留明确的 `ModelCapacity` 拒绝、发送前临时熔断、网关出口网络波动窗口与 OAuth 刷新等待；裸 503、未知传输中断、鉴权/余额/参数错误与手工禁用不进入等待。
- **锁定身份与安全边界**：进入等待后锁定已授权的精确 `provider + credential + upstream model`，不再重跑 `stage_route`、不重复预扣配额、不换模型。每轮重查最新路由快照、Key 分组权限与 OAuth 刷新材料；明确容量拒绝每次只补发 1 个重新准入资格（允许携带工具声明的尚未发出请求等待，SSE 一旦移交绝不重入或拼接）。
- **队列与内存界限**：外层轮询间隔 `2/4/8/15/30/60s`（封顶 60s），睡眠前释放发送 permit，恢复发送走每 provider FIFO 锁。进程内队列上限：**全局 64 个请求、每 Key 16 个根会话名额（同 Key 下共享显式 `session-id` 的主/子任务共用 1 个名额）、每 provider 32 个请求、估算保留请求体 1 GiB（1,073,741,824 字节）**，超限返回 `recovery_wait_queue_full`。流审计精确区分 `cancelled`（客户端断连 / 关停）与 `failed`（截止到期 / 上游中断）。
