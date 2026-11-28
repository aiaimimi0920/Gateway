# 首批三家企业/订阅服务商交付边界（Command Code / SenseNova / SAP AI Core）

更新时间：2026-11-28

本文汇总 **Command Code**、**SenseNova Token Plan** 与 **SAP AI Core** 三条主干渠道的已交付实现范围、隔离包级验证结论与待补真实验收边界。全局排期与证据分级统一见 [服务商接入路线图](roadmap.md)。

---

## 1. Command Code（`commandcode-api`）

- **已交付范围**：Studio 手工创建 API Key，按 `supported_endpoints` 声明接入原生 Chat / Messages / Responses（JSON / SSE）、System One (`jev`)、ZDR、模型目录拉取及独立自动探测（Server 探测审计见 [Server 探测审计合同](commandcode-server-probe-audit-contract.md)）；原生 Chat 支持内联用户图片输入。完整协议见 [Command Code 合同](commandcode-chat-contract-2026-11-10.md)。
- **已验证基线**：隔离 Hosted 双进程三协议/System One 推理、双后端自动探测周期及原生桌面窗口保存/重启读回均已通过合成包级验证（`已实现未实测`）。
- **边界与待验项**：待具备真实 Studio 订阅 Key 时按「聊天/编码可用」补真实请求验收；OAuth 自动签发、远端 Responses 对象管理与 System One 现金预付不纳入当前范围。

---

## 2. SenseNova Token Plan（`sensenova-token-plan`）

- **已交付范围**：`https://api.token.sensenova.cn/v1` 独立订阅 Key（与大装置按量 API 严格隔离）、目录拉取、原生 Chat / Messages / Responses（JSON / SSE）、合同允许的内嵌图片与推理历史保真，以及发包前内容块准入校验。完整协议见 [SenseNova Token Plan 合同](sensenova-token-plan-contract-2026-11-10.md)。
- **已验证基线**：隔离 Hosted 双进程推理、自动探测调度、桌面目录保存/重启及媒体准入负例零发送均已通过包级合成验证（`已实现未实测`）。
- **边界与待验项**：待具备真实 Token Plan 订阅 Key 时补真实文本/流式验收；视频输入与第三方控制台 OAuth/积分池暂不立项。

---

## 3. SAP AI Core（`sap-aicore-chat`）

- **已交付范围**：Service Key（`clientsecret` 与 `X.509` mTLS）、只读部署目录发现、Azure OpenAI Chat（含 GPT-4o 内嵌图片与 o3-mini 推理参数）、原生无状态与受控持久化 Stored Responses（默认关闭，含 `starting_after` 后台流续接与本地幂等结算恢复 worker）、Orchestration v2 及 SAP 托管 Bedrock Converse。完整协议见 [SAP AI Core 接入合同](sap-aicore-chat-contract-2026-11-10.md)。
- **已验证基线**：隔离 Hosted 双进程工具续轮/媒体矩阵（48/48）、双实例 PostgreSQL/Redis 持久化 Responses 跨进程恢复及桌面 Orchestration 查询保存均已通过合成验证（`已实现未实测`）。
- **边界与待验项**：待具备真实 SAP BTP AI Core 租户与运行中部署时按需补真实请求验收；未知网络提交的人工外部对账工具与现金 tariff 不纳入当前范围。
