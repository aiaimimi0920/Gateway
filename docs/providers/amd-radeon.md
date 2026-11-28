# AMD Radeon Cloud Token Factory (`amd-radeon-api`)

实现线：`line-amd-radeon-official-api`，preset：`amd-radeon-api`，profile：`amd_radeon`，auth mode：`amd_radeon_api_key`。

> **使用条款提醒**：AMD Radeon Cloud [Token Factory 官方条款](https://amd-aim.github.io/radeon-cloud-docs/api/terms/) 适用于试用与开发用途（非生产 SLA），规定一人一 Key、禁止向未授权第三方转售/代理/建池、且上游会短窗口记录提示词与输出用于运维与风控。本接入按标准 Gateway 服务商实现，部署与访问控制由操作者自行按条款边界管理。

## 已实现范围与协议边界

1. **固定官方地址与凭据校验**：
   - 官方基址固定为 `https://developer.amd.com.cn/radeon/api/v1`。
   - 仅接受 `rc-` 开头的 Token Factory API Key；CLI `rcc_` 令牌与自建 GPU 实例 `sk-` 密钥会在配置校验与发包前拒绝（`400 invalid_amd_radeon_api`）。
2. **官方模型目录（`GET /v1/models`）**：
   - 管理接口：`POST /v1/internal/gateway/console/amd-radeon-model-catalog`。
   - 解析 AMD 裸 `{"data": [...]}` 目录（兼容无 `object` / `owned_by` / `created` 字段），自动过滤非聊天专用模型（`MinerU2.5-Pro`、`OmniVoice`、`Clef`、`d3`、`d3-flash`）及 `architecture.output_modalities` 不含 `"text"` 的条目。
3. **推理协议面**：
   - **`POST /v1/chat/completions`**：原生 JSON / SSE、`function` 工具调用、`reasoning` / `reasoning_effort`（保留 `choices[*].message.reasoning`，禁止同时混用 `reasoning_effort` 与 `reasoning`）。
   - **`POST /v1/responses`（无状态桥接）**：将无状态 Responses 请求桥接至 `/v1/chat/completions`；带 `store: true`、`background: true`、`previous_response_id` 或 `conversation` 的请求在发包前拒绝（`400`）。
   - **`POST /v1/messages`（Anthropic 原生）**：同时发送 `Authorization: Bearer <rc-...>`、`x-api-key: <rc-...>` 与 `anthropic-version: 2023-06-01`，支持 JSON / SSE（含无签名 `thinking` 增量）及 `output_config.effort`。对上游会静默丢弃或直接拒绝的参数在**发包前返回 `400` 零发送拒绝**：`top_p`、`top_k`、`stop_sequences`、`thinking.budget_tokens`（含 `thinking.type: "enabled"`）、越界 `temperature`（非 `0..=1`）及未列入官方白名单的字段。
4. **只读积分用量查询（`pts`，非现金 USD）**：
   - 管理接口：`POST /v1/internal/gateway/console/amd-radeon-usage`（需管理令牌 + `x-secret-grant`）。
   - 调用 `GET /v1/usage?include_recent=false`，将上游 `daily_cost_*_usd` 字段原口径映射为 `unit: "pts"` 的 `dailyLimitPts` / `dailyUsedPts` / `dailyRemainingPts`；缺值或 5xx 时返回 `503`，不伪造 `0` 余额。

## 配置示例与本地验证

- 无秘密路由示例：[amd-radeon.routes.sample.json](examples/amd-radeon.routes.sample.json)
- 定向验证：

```powershell
cargo nextest run --locked --offline --lib --no-default-features --features runtime-defaults -E "test(amd_radeon)"
npx --prefix apps/desktop vitest run src/features/console/amdRadeonCatalog.test.tsx
```
