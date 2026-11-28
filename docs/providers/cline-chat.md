# Cline Chat：三路请求数据核对

对照点是 Cline 上游 `POST /api/v1/chat/completions` 的 JSON 请求体，而不是比较两个客户端的入站协议。桌面模板使用官方地址、显式账号和账号模型，不默认启用付费路由。Gateway 用所选上游账号认证，不转发客户端密钥；保留模板的 `X-Response-Format: openai`，使非流式响应使用标准 Chat 格式。

- **原生基准**：Cline CLI `3.0.76` 的 `@cline/llms@0.2.2` handler。隔离 fetch 截获正常流式语言请求，包含工具定义、一次工具调用与结果、推理等级、输出上限。夹具保存完整 JSON，不含账号信息。
- **Gateway 出站**：对官方 Chat 目标使用同一构造路径处理 Chat、Responses。路由选择的模型、Gateway 对历史与工具的修改始终优先；不会为了相等而伪造 Cline 工具或删掉 Codex 的指令。比较完整 JSON 值，不把键顺序、HTTP 头或 TLS 等同于请求内容。
- **真实客户端输入**：两个 CLI 使用同一模型和提示时，仍会产生不同的系统提示、环境信息和工具。隔离捕获区分 Cline 内建 provider、Cline 的 `openai-compatible` provider、Codex Responses 三种输入；不能用 compatible 模式冒充原生 Cline。Codex 的 namespace 工具不是普通 Chat function；本地保留声明不证明远端支持或工具续轮成功。

## 本地复跑（不请求模型）

当实际发送目标为 Cline 官方 Chat 且指纹配置为默认 `auto` 时，Gateway 使用从 Cline CLI `3.0.76` 回环采集的软件身份头，而非按入口客户端或模型选 Codex／Claude 身份。任务头 `x-task-id` 与软件指纹分开处理：沿用符合实测格式的入站任务 ID，否则生成“毫秒时间戳 + 下划线 + 5 位小写字母或数字”的请求级 ID；无客户端任务 ID 时不推定不同轮次属于同一任务。显式选择其他软件指纹不取消任务头。不生成工作区状态，也不表示 TLS 指纹相同。

1. 在本机临时 npm 目录安装 `@cline/llms@0.2.2`，执行 `node tools/capture-cline-chat-contract.mjs <npm目录>`。脚本注入 fetch，只检查官方 handler 与 `tests/fixtures/cline/chat-language.json` 是否一致。
2. `node tools/capture-cline-cli-inputs.mjs <cline.exe绝对路径> <codex.exe绝对路径>`。脚本不读取日常账号，使用独立配置、空工作区、合成 key 和回环 HTTP；收到首个请求后返回 400，不执行工具。原始 JSON 只写入脚本打印的 `linshi` 子目录。
3. 将该目录赋给 `GATEWAY_CLINE_CLI_CAPTURES`，运行：

   ```powershell
   cargo nextest run --locked --offline --lib --no-default-features --features runtime-defaults --run-ignored all -E 'test(cline_)'
   ```

这里的验证止于真实 CLI 入站、Gateway 的上游请求计划和 SDK 对照；不会向 Cline 发送请求，不验证额度、真实回复、HTTP 字节顺序或所有模型的工具支持。
