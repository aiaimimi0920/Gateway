# 账号协议发现、模型选择、默认分组与声明观测

本文统一规定自定义 API 账号的后台协议发现、双栏模型选择（`model_selection`）、默认账号分组（`default`）派生规则，以及管理端上游模型自报观测（`modelObservations`）。

---

## 1. 自定义账号协议与目录自动发现

在「自定义 API 服务商」中填写根地址或带前缀地址与 API Key 后，保存账号会同步登记后台识别任务（`discovery_job`），推理热路径只读取编译后的 `discovery` 快照，绝不在用户请求时试探协议。也可在账号编辑弹窗点击「刷新协议」执行编辑期 dry-run，保存后生效。

- **十二项探测协议**：同源去重探测 `Chat Completions`、`Responses`、`Anthropic Messages`、`Gemini GenerateContent`、`Gemini Interactions`、`Ollama Chat`、`Ollama Generate`、`Cohere Chat v2`、`Bedrock Converse`（Bearer）、`Legacy Completions`、`DashScope 文本`、`DashScope 多模态`，并合并标准及 `/openai`、`/claude`、`/anthropic`、`/gemini` 别名模型目录（分页最多 4 页、总目录 ≤2,048 项）。
- **发现与自动路由分离**：`protocols` 记录真实生成通过的端点与样本模型；`probes[].routing_ready` 标识通用自动出口已接通的协议（当前为 `Chat`、`Responses`、`Messages` 及两类 `DashScope`）。同协议优先直通并保留未知扩展字段，有损状态参数（如 `previous_response_id`、非 function 工具）禁止跨协议静默降级。
- **流式验证**：Chat Completions、Responses 和 Anthropic Messages 优先进行非流式验证；遇到参数/内容协商拒绝（400/406/415/422）或 2xx 非有效生成响应，可尝试同端点标准 SSE。每协议共最多 24 次请求，单流不超过 1 MiB、单帧不超过 64 KiB。成功须收到真实文本和协议终态；HTTP 200、部分文本、错误事件或截断流不代表可用。尝试记录通过可选 `streaming` 字段标注；401/403/429 不触发流式回退，明确客户端限制仍按拒绝处理。
- **请求兼容性与真实调用一致性**：遇到明确的 `request_too_small` 时，在原候选请求的保留预算之外有界尝试正常、有实际语义的验证请求；重试仍受每协议 24 次上限约束，不把请求大小拒绝判定为协议不支持。已保存的通用直连账号由实际调用的协议归一化、适配器、请求规划和认证头构建逻辑准备探测请求；禁止跨源、跨协议冒认和替代尚无探测支持的专用执行器，保持访问限制与原配置不变。
- **安全与生命周期**：`POST /v1/internal/gateway/console/account-discovery` 与按需查看密钥接口 `/credential-api-key` 均要求有效管理会话、`x-secret-grant` 与 `no-store`；探测禁重定向、单请求上限 600s / 1 MiB，写回绑定服务商 ID、账号 ID、任务 ID 与地址/密钥摘要。

---

## 2. 账号模型双栏编辑（`model_selection`）

账号编辑面板的「支持模型」拆分为独立持久化的左栏「拉取模型（`fetched`）」与右栏「手动模型（`manual`）」，有效 `supported_models` 为两栏去重并集（每栏最多 2,048 项，单 ID ≤256 字节，禁通配符与空白控制字符）：

```json
{
  "model_selection": {
    "fetched": ["directory-model"],
    "manual": ["custom-model"]
  },
  "supported_models": ["custom-model", "directory-model"]
}
```

- **拉取模型**：仅对已接入只读目录读取的渠道（如 ChatGPT、NVIDIA、OpenRouter、Poe、Groq、Cohere、Qwen Workspace 等）开放，刷新仅更新 `fetched` 栏而保留 `manual` 栏；失败不清空上次结果。
- **显式空集语义**：保存双栏皆空明确表示该账号不提供任何模型，不再走历史「空列表继承池默认模型」回退。旧配置无 `model_selection` 时保持原读取兼容。

---

## 3. 默认账号分组（`default`）

`default` 为未加入其他显式分组账号的自动归属组，管理端目录、分组筛选、访问 Key 分组授权与计费倍率共用同一派生规则：

- 所有未加入其他分组的显式账号及服务商继承账号自动归入 `default`（停用账号虽归属该组但仍不参与调度；已选停用分组的账号算有明确分组，不会退回 `default` 绕过限制）。
- 首次出现时默认启用、计费倍率 `1`；选择其他分组即自动退出 `default`，移除全部其他分组后自动回到 `default`。
- `GET /v1/internal/gateway/account-groups` 返回当前路由快照的修订、分组有效倍率、成员关系与脱敏服务商摘要。分组授权与扣费详见 [本地访问密钥](local-access-keys.md)。

---

## 4. 上游模型声明观测（`modelObservations`）

管理接口 `GET /v1/internal/gateway/operations/summary` 的 `summary.modelObservations` 返回当前进程内存最近最多 100 条上游响应自报模型观测记录（重启清空，不写数据库，不影响路由、授权或计费）：

- 对比调用方 `requestedModel`、网关实际发送 `upstreamModel` 与转换前原始上游 JSON / SSE 包络中的 `declaredModel`（`model`、`message.model` 或 `response.model`），标记 `declared_matches`、`declared_differs` 或 `unknown`，`verified` 恒为 `false`（自报字符串不等于密码学身份证明）。
- SSE 观察预算限制单帧 ≤64 KiB、单流观察前 8 MiB（超限仅将观测降为 `observation_limit`，不截断正常业务流）；`observationEnd: "source_dropped"` 仅表示转换器在合法终态后主动释放源流，不代表请求失败。

## 定向验证入口

```powershell
cargo test --locked --no-default-features --features runtime-defaults --test suite_routing_and_console
cargo test --locked --no-default-features --features runtime-defaults --test suite_provider_contracts
```
