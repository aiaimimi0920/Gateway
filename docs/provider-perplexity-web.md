# Perplexity Web 会话渠道合同

更新时间：2026-11-28

本文定义消费端 `preset: perplexity-web`（`adapter: perplexity_web_compatible`，特性开关 `line-perplexity-web-reverse-api`）的会话材料边界、单轮问答执行、实时可替换快照扩展与来源输出规则。该渠道与官方 `perplexity-api`（Sonar）及 `perplexity-search` 完全隔离，不共用密钥或额度；样例材料见 [`provider-perplexity-web-material.sample.json`](provider-perplexity-web-material.sample.json)。

---

## 1. 会话材料格式与受众保护

仅接受 `product: "perplexity-web"`、原始会话 `userAgent`（≤1,024 可打印 ASCII）及以下任一认证材料（文件 ≤128 KiB，单 token ≤16 KiB）：

- 显式未分片 `__Secure-next-auth.session-token` 值（`token`）与可选 `cfClearance`，或一致的 `cookieHeader`；
- Playwright `storageState`：仅提取精确匹配 `www.perplexity.ai` / `.perplexity.ai`、`path="/"`、`secure=true` 的主认证 Cookie（支持 `.0` 起连续最多 16 片按序拼接）与可选 `cf_clearance`，取已知最早到期时间写入 `session_auth.expiresAt`。

**安全隔离**：同一服务商池禁止混入 API/OAuth 账号或继承池级共享凭据；`SecretPatch Keep` 绑定产品、固定目标 `POST https://www.perplexity.ai/rest/sse/perplexity_ask`、原始 `userAgent` 与绝对到期时间，过期材料禁止外发，禁止重定向与透传调用方请求头。开源协议观察参考许可保留于 `src/protocol/perplexity_web/REFERENCE-LICENSE.txt`。

---

## 2. 请求限制与三类入站响应解析器

- **单轮纯文本输入**：仅支持公共 `/v1/chat/completions` 与 `/v1/responses` 的单条 `user` 纯文本消息（≤64 KiB UTF-8），路由后固定映射至 `turbo`（`concise` profile）；多轮历史、Messages、工具、推理控制与附件在发包前明确 `4xx` 拒绝。
- **严格有界解码（总限时 ≤120s、总响应 ≤4 MiB、单事件 ≤512 KiB / 4,096 事件、单答案 ≤256 KiB）**：
  1. **`auto / legacy`**：提取 `ask_text.markdown_block.answer` 或嵌套 `FINAL.content.answer`，仅在收到合法空数据 `event: end_of_stream` 且最终答案非空时完成并立即释放 HTTP 连接。
  2. **`schematized markdown`（`ask_text_0_markdown`）**：支持 `markdown_block` 根替换与连续 `/chunks/N` 追加，仅在 `COMPLETED` 同事件具备非空完整文本时完成。
  3. **`workflow`（`workflow_root` v1.0）**：仅接受顶层 `COMPLETED`、全部步骤 `WORKFLOW_COMPLETED` 且唯一 `WORKFLOW_ITEM_TEXT`（`variant: "answer"`、`is_streaming: false`）非空的终态。

所有 401/403/429/HTML 挑战/提前断流均标记为不可重试 `Abort`，单请求最多发送一次；不伪造 token 用量或后端模型名。

---

## 3. 实时可替换快照与最终来源（`gateway_sources`）

由于上游中间答案为整体替换而非单调追加，流式接口通过显式扩展事件提前推送可撤回快照，而将标准 `delta.content` / `response.output_text.delta` 留待最终确认答案一次性发出：

- **Chat SSE 命名事件 `gateway.perplexity.snapshot`**：
  `{"gateway_perplexity_snapshot":{"version":1,"sequence":1,"answer":{"text":"...","sources":[]}},"choices":[]}`
- **Responses SSE 同名事件**：携带 `response_id` 与上述 `snapshot` 对象。
- **最终来源列表**：仅提取最终完成帧内的直接 `web_result_block.web_results`（最多 64 项 HTTP(S) `name/url/snippet`），通过网关统一的 `gateway_sources` 扩展输出（详见 [调用框架与来源扩展](provider-call-flow.md#3-公共响应来源列表扩展gateway_sources)）。
