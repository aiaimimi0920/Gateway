# River 与 Cloudflare Workers AI 接入合同

更新时间：2026-11-28

本文定义 `river-api` 与 `cloudflare-workers-ai` 两条官方 API 渠道的网关配置、协议边界与安全用量门禁（无秘密路由示例见 [`examples/river.routes.sample.json`](examples/river.routes.sample.json) 与 [`examples/cloudflare-workers-ai.routes.sample.json`](examples/cloudflare-workers-ai.routes.sample.json)）。早期社区插件快照的全量去重与最新排期统一见 [服务商接入路线图](roadmap.md)。

---

## 1. River 官方 API（`river-api`）

- **身份与目录**：预设 `river-api`（profile `river`，特性 `line-river-official-api`），固定地址 `https://api.river.ai/v1`，使用标准 Bearer API Key 与 `SecretPatch` 保存。`GET /models` 仅执行只读目录同步（保留手工模型，不写入 `verified_models`，自动测试默认关闭）。
- **协议范围**：复用 OpenAI 兼容协议族支持 `/v1/chat/completions`（含图片输入、工具与 SSE）及无状态 `/v1/responses`（JSON / SSE）。根据 [River 官方推理控制文档](https://docs.river.ai/guides/inference-controls)，不支持 `store: true`、`background: true`、`previous_response_id` 与 `conversation` 状态续接。

---

## 2. Cloudflare Workers AI（`cloudflare-workers-ai`）

- **按账号派生地点**：预设 `cloudflare-workers-ai`（profile `cloudflare_workers_ai`，特性 `line-cloudflare-workers-ai`）。支持先创建空凭据池，添加账号时录入 32 位小写十六进制 Cloudflare `Account ID` 与 Workers AI API Token（不支持旧式 Global API Key + Email），由网关派生该账号专属官方地址；修改 `Account ID` 必须同步替换 Token。
- **UTC 9,000 Neurons 前置保护门禁**：
  - 推理令牌须同时具备 `Workers AI Write` 与目标账号 `Account Analytics: Read` 权限；
  - 发送推理前通过 Cloudflare GraphQL Analytics 查询该 `Account ID` 当日 UTC `sum.totalNeurons`（成功结果最多缓存复用 30 秒，空闲不轮询，重启重新查询）；
  - 当日用量达到 **9,000 Neurons**（官方免费层为每日 10,000 Neurons，UTC `00:00` 重置）时，网关将该 `Account ID` 下全部模型与令牌暂停至下一个 UTC `00:00`（若访问密钥未显式授权其他备选服务商则返回 `429/503` 零推理发送，不会静默跨服务商回退；分析权限不足或查询报错同样在发包前拒绝推理）。注意：统计数据可能存在延迟，Workers Paid 套餐超额仍由 Cloudflare 计费，本阈值不构成零账单承诺。
- **协议与目录边界**：
  - 模型目录从 `/ai/models/search?task=Text%20Generation&per_page=100` 只读分页导入文本生成模型（上限 21 页 / 2 MiB / 2,048 项）；Embeddings 模型按官方名称手工填入；
  - 支持 `/v1/chat/completions`（JSON / SSE / `function` 工具）与 `/v1/embeddings`；`/v1/responses` 仅放行 `@cf/openai/gpt-oss-120b` 与 `@cf/openai/gpt-oss-20b` 的 `stream: false` 调用，其余组合在发包前拒绝。

## 3. 定向验证入口

```powershell
cargo nextest run --locked --offline --lib --no-default-features --features runtime-defaults -E "test(river) | test(cloudflare)"
```
