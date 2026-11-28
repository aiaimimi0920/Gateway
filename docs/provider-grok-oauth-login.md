# Grok Build OAuth 管理登录合同

更新时间：2026-11-28

本文规定 `preset: grok-oauth`（业务地址固定 `https://cli-chat-proxy.grok.com/v1`）的管理端 OAuth 登录会话、三种授权流与安全保存边界。该渠道与官方 `xai-api` API Key 及消费端 `grok-web` Cookie 会话完全独立，不共用凭据或配额。

---

## 1. 前置条件与管理鉴权

- **自带获准客户端身份**：操作者必须显式提供合法获准的 `clientId` 与 `scopes`；网关不内置、不借用官方闭源 CLI 客户端标识，也不读取本机其他工具的登录文件。当前因公开第三方客户端注册资格未开放，渠道在 [服务商接入路线图](providers/roadmap.md) 中标记为 `资格受阻`（管理与协议底座已完成合成验证）。
- **权限绑定**：`/v1/internal/gateway/console/grok-auth-sessions` 下所有创建与变更动作均要求有效管理身份、`x-secret-grant`、匹配的活动路由 `expectedRevision` 与 `Cache-Control: no-store`，绝不向前端返回原始 token 或回调串。

---

## 2. 三种授权模式与会话生命周期

创建请求（`POST /v1/internal/gateway/console/grok-auth-sessions`，上限 16 KiB，单实例最多 16 个活动会话、TTL 600 秒）支持三种 `authorizationFlow`（授权页白名单仅允许 `https://auth.x.ai/oauth2/authorize`）：

1. **`code`（默认手动回调）**：校验显式端口的 HTTP loopback `/callback` 地址，用户在浏览器授权后粘贴完整回调 URL 至 `POST /:session_id/complete` 完成单次 state/PKCE 交换。
2. **`loopback`（本机自动回调）**：仅在运行 Gateway 的机器绑定显式 `127.0.0.1` 或 `[::1]` 非零端口监听一次回调（拒绝 `localhost` 歧义，端口占用直接报错不自动换端口），交换成功后停在 `ready` 等待人工确认保存。
3. **`device`（设备码授权）**：返回验证链接、用户码与轮询间隔；仅在操作者点击检查时调用 `POST /:session_id/poll` 执行单次轮询（严格遵守上游间隔与 `slow_down`，`GET /:session_id` 纯只读不触发外网请求；device 模式无 nonce，标记 `identityVerified: false`）。

可选 `principalSelection`（consent 预选）与 `requiredPrincipal`（强制匹配约束）严格区分。

---

## 3. 服务端原子保存与未确认保护

- `POST /:session_id/import` 在服务端基于原 `expectedRevision` 组装 `SecretPatch` 与 `grok_oauth` 上下文（保留原绝对 `expiresAt`；无新 `refresh_token` 时显式清理旧值；重授权保留稳定 `credentialId`、模型与策略）并提交 `commit_document`（20 秒异步保存预算，关停时等待已接纳保存完成）。
- 状态严格区分 `succeeded`（返回 `credentialId` 与 `savedRevision`）与 `save_unconfirmed`（提交超时或错误，前端保留原会话定位记录并锁死自动重投，防止产生重复账号）。
