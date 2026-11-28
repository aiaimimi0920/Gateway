# SAP AI Core 服务商接入合同（Azure OpenAI / Responses / Orchestration v2 / Bedrock）

更新时间：2026-11-28

本文统一定义 `preset: sap-aicore-chat` 的 Service Key 认证（`clientsecret` 与 `X.509` mTLS）、只读部署发现、Azure OpenAI Chat、原生无状态与受控持久化 Responses、Orchestration v2 以及 SAP 托管 Bedrock Converse 合同。无秘密路由示例见 [`examples/sap-aicore-chat.routes.sample.json`](examples/sap-aicore-chat.routes.sample.json)。

---

## 1. 认证材料、受众白名单与只读部署发现

- **Service Key 双模式（存于账号 `api_key` 秘密槽，上限 64 KiB）**：
  1. **`clientsecret` 模式**：包含 `clientid`、`clientsecret`、`url`（严格限定 `https://<tenant>.authentication.<region>.hana.ondemand.com`）与 `serviceurls.AI_API_URL`，通过 HTTP Basic + `grant_type=client_credentials` 交换短期 Bearer token。
  2. **`X.509` 模式**：包含 `clientid`、`certurl`/`certUrl`（严格限定 `https://<tenant>.authentication.cert.<region>.hana.ondemand.com`）、PEM 证书链 `certificate`、明文 PKCS#1/PKCS#8 私钥 `key` 与 `serviceurls.AI_API_URL`，通过直连单次 mTLS + `grant_type=client_credentials` 交换短期 Bearer token（证书与私钥绝不转发给推理端点）。
- **部署 Origin 约束**：`base_url` 形如 `https://<host>/v2/inference/deployments/<id>`，`host` 须匹配 `api.ai.prod.<region>.aws.ml.hana.ondemand.com` 或精确等于 `api.ai.prod-eu20.westeurope.azure.ml.hana.ondemand.com`，且与 Service Key 内 `AI_API_URL` 同源。
- **Token 缓存与探测隔离**：进程内 `UpstreamClient` 最多缓存 256 条短期令牌（按完整密钥修订、部署与 `AI-Resource-Group` 隔离，单飞交换、15 秒预算、到期前 30 秒刷新，不落盘）。拒绝通用协议发现；管理端提供专用单点 prompt 测试（Server 模式探测审计依赖 `007` + `012-gateway-sap-probe-evidence.sql`）。
- **只读部署目录查询**：`POST /v1/internal/gateway/console/sap-aicore-deployments`（需 `x-secret-grant`）支持按 `protocol = azure | bedrock | orchestration` 查询同源 `RUNNING` 部署，临时粘贴的 Service Key 不写入路由草稿。

---

## 2. 模式配置开关总览（服务商级 `extra_body`，在推理前剥离）

一个 SAP 服务商池固定绑定一个部署 URL 与 `headers.AI-Resource-Group`；下述能力开关仅在服务商层声明（账号层禁止覆盖，修改部署地址/资源组/版本时自动清除）：

| 模式与可选开关 | 适用协议与关键约束 |
| --- | --- |
| `sap_api_version`（默认 Azure Chat 模式） | 必填日期版本（如 `2024-10-21`）；公共 Chat / Messages / Responses 文本与 `function` 工具统一转换为 `<deploymentUrl>/chat/completions?api-version=...`（发送前剥离本地模型别名，支持 JSON 与 `[DONE]` SSE） |
| `sap_image_input: true` | 要求 `sap_api_version: "2024-10-21"`；允许公共三协议用户消息携带内嵌 PNG/JPEG Base64（≤10 张、合计 ≤4 MiB Base64，禁远程 URL） |
| `sap_o3_mini: true` | 要求 `sap_api_version: "2024-12-01-preview"`；公共 Chat 支持 `reasoning_effort`（`low | medium | high`）并将单一输出上限映射为 `max_completion_tokens` |
| `sap_native_responses: true` | 仅公共 `/v1/responses` 直通 `POST <deploymentUrl>/responses`（默认强制 `store: false`），支持文本、`function` 工具及带 `encrypted_content` 的无状态推理历史 |
| `sap_native_responses_image_input: true` | 依赖 `sap_native_responses`；允许 `/v1/responses` 用户消息携带 `input_image` 内嵌 PNG/JPEG Base64（≤10 张、≤4 MiB） |
| `sap_stored_responses: true` | 依赖 `sap_native_responses`；开启受控持久化 Responses 生命周期（见第 4 节） |
| `sap_orchestration_model: "<模型名>"` | Orchestration v2 模式（调用 `<deploymentUrl>/v2/completion`，与 `sap_api_version` 互斥）；支持 `/v1/chat/completions` 文本、JSON/`final_result` SSE、`function` 工具，以及可选 `sap_orchestration_image_input: true` 与 `sap_orchestration_reasoning: true`（`none..xhigh`） |
| `sap_bedrock_converse: true` | SAP 托管 `aws-bedrock` 部署（调用 `/converse` 与 `/converse-stream`，互斥于 Azure/Orchestration）；支持公共 Chat 文本、`function` 工具（`auto | required | 指定函数`，不支持 `none`）及可选 `sap_bedrock_image_input: true` |

---

## 3. 受控持久化 Stored Responses 合同（默认关闭）

仅在显式同时开启 `sap_native_responses` 与 `sap_stored_responses` 的部署上，对显式传入 `store: true` 的 `POST /v1/responses` 生效（Hosted 模式须预先应用加法迁移 `008`–`011`，并配置一致的 `GATEWAY_API_KEY_SECRET`）：

- **对象标识与续接入口**：对外发布网关受管 ID `resp_gw_<32位hex>`，开放 `GET /v1/responses/{id}`（含后台流 `?stream=true&starting_after=N` 续接）、`POST /v1/responses/{id}/cancel`、`DELETE /v1/responses/{id}` 以及同主体/同模型/同部署绑定的 `previous_response_id` 续轮（绝不允许客户端直接传入裸 SAP 响应 ID）。
- **先落盘后外发与幂等账务**：外发前持久化 Gateway ID、归属 HMAC、路由锁定与唯一预扣（不含密钥或正文）；前台/后台 SSE 收到首个有效 `response.created` 先持久绑定上游 ID 再对外发布，断连不取消后台落账，最终按权威终态用量幂等结算（不支持现金 tariff，未知用量绝不填 `0`）。
- **后台对账与待处理查询**：每个运行实例启动 10 秒周期的有界恢复 worker，自动消费已落库的完整终态用量、匹配修订的未发送退款证明及已确认单条 `message_prepaid` 结算；未知提交与未确认的 `cancel/delete` 保留互斥屏障（可通过管理接口 `GET /v1/internal/gateway/console/sap-aicore-responses/pending` 只读排查，绝不盲目重放生成 POST）。
