# Together AI 官方 API（`together-api`）

在服务商目录选择 **`together-api`**（预设 `together-openai`，实现线 `line-together-openai-aggregator-api`）。支持在创建服务商时同步填写首个账号 API Key，或取消「同时添加首个账号」先建空池再录入账号。

## 协议与目录边界

- **官方目标地址**：默认 `https://api.together.ai/v1`（兼容 `https://api.together.xyz/v1`）；拒绝不带 `/v1` 的裸域名及任何非官方主机，`SecretPatch::keep` 禁止跨目标静默改绑已保存密钥。
- **鉴权与工具保真**：使用标准 `Authorization: Bearer <API_KEY>`；厂商命名空间模型（如 `meta-llama/*`、`Qwen/*`、`deepseek-ai/*`）保持原生 OpenAI `tools` 函数调用结构，不注入文本伪工具标签。
- **支持接口**：
  - `POST /v1/chat/completions`（普通 JSON、SSE 流式及原生 `function` 工具调用）；
  - 无状态 `POST /v1/responses` 与 `/v1/completions`（通过网关桥接至 `/chat/completions`）；
  - 不提供 Embeddings：Together 当前将 `/v1/embeddings` 标为 Dedicated only，当前模板固定公共 serverless API 地址。
- **模型目录同步与站点健康**：
  - 管理接口 `POST /v1/internal/gateway/console/together-model-catalog` 只读拉取 `GET https://api.together.ai/v1/models`，解析 JSON 数组或 `{data: [...]}`，仅导入 `chat`、`language`、`code` 文本模型；兼容读取旧 `.xyz/v1/models` 混合目录快照，其中旧 Embedding 元数据不赋予调用能力，刷新后移除对应托管路由。Embedding 属于专用推理端点，不纳入此公共 API 模板。目录仅代表公开列表，不代表免费额度或生成可用证明，自动测试默认关闭。
  - 默认绑定官方状态页探针 `together-status`（`https://status.together.ai/index.json`）。

## 无秘密示例与离线验证

- 路由配置示例：[together.routes.sample.json](examples/together.routes.sample.json)
- 当前证据等级：**已实现未实测**（已完成本地回环协议、目录解析与控制台契约测试；待填入真实 API Key 执行在线实测）。
- 定向验证过滤词：`together`。
