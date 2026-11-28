# Kilo AI Gateway Free

**接入状态（2026-11-28）：已接受，可接入。** 匿名免费文本路由已实测通过；工具续轮因上游 429 未验，不阻塞本次接入。

从服务商目录选择 **`kilo-free`**，不需要添加账号或填写 API Key。
仅暴露 `kilo-auto/free`，固定使用官方匿名 Chat Completions；支持普通 JSON
和 SSE，不导入付费目录，不因失败改选 Kilo 付费模型。
手动配置见 [路由示例](examples/kilo-free.routes.sample.json)。

按 [Kilo 官方说明](https://kilo.ai/docs/gateway/usage-and-billing)，免费模型按
出口 IP 共享每小时 200 次。Neuro Gateway 不把它拆成各本地调用者的配额，
也不猜测剩余额度或准确重置时间。上游返回 429 时保留 `Retry-After` 的内部
冷却依据；当前请求立即返回，不重试、不切换候选。

2026-11-28 使用上述路由示例，在隔离 API 手测包中验证了真实上游：
普通 Chat 和 `codex exec`（Responses 流式入口）均准确返回各自的随机标记。
两条审计均为 `kilo-free`、HTTP 200、`completed`，无账号凭据引用。
这验证的是单轮文本；不是 Kilo CLI 请求格式对照，也不证明工具调用续轮可用。

工具续轮可用 `python tools/kilo_tool_acceptance.py --gateway <gateway.exe> --kilo <kilo.exe> --codex <codex.exe>` 单独验收。
脚本为三路分别创建随机文件名与答案，只认可两次按序读取、最终答复匹配；经网关的两路另核请求审计。
2026-11-28 使用 Kilo CLI 7.8.40 直连收到 HTTP 429；两种 CLI 经网关也记录了 `kilo-free` 上游 429。
本次三路均未完成读取，不是工具协议通过或失败的证据。未切换出口或付费模型；额度恢复后可用 `--lanes` 选择复验路径。
