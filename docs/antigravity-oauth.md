# Antigravity OAuth 登录与原生指纹对齐

本实现通过 Google 官方 OAuth PKCE 获取授权并直接调用 Google Cloud Code `v1internal` HTTP 接口，使用 Gateway 自有凭据存储与 `cpa-http-transport` 独立传输池，不依赖运行本机 Antigravity 客户端、浏览器或第三方代理进程。

---

## 1. 授权导入与刷新生命周期

1. **登录与导入**：在已保存的 `antigravity-oauth` 服务商下点击「通过 Antigravity 登录」，完成 Google OAuth（随机 `state` + `PKCE S256` + `offline` refresh token；本机 loopback 接收或远程粘贴完整回调 URL）。点击「保存到凭证池」后，网关查询 Google `userinfo` 去重账号身份，调用 `loadCodeAssist` 确认真实项目（缺失项目明确返回 `antigravity_project_missing`），并通过 `fetchAvailableModels` 同步模型目录。
2. **OAuth 客户端覆盖**：默认内置公开 desktop installed-client 应用标识（非用户密钥）；需要自定义时按优先级在授权/刷新阶段读取 `GATEWAY_ANTIGRAVITY_OAUTH_CLIENT_ID` + `GATEWAY_ANTIGRAVITY_OAUTH_CLIENT_SECRET` 环境变量对，或 `GATEWAY_ANTIGRAVITY_OAUTH_CLIENT_FILE`（≤8 KiB JSON），半套配置直接报错不静默回退。
3. **自动续期**：复用通用 `token_refresh` 调度器（每 60 秒检查、到期前 5 分钟 single-flight 刷新并持久化轮换 token），仅对匹配的 Google token endpoint 与保存的同一 `client_id` 附加 `client_secret`。

---

## 2. 调用转换与原生传输指纹（Hub 2.15.0 对齐）

- **协议包装（`antigravity_oauth_compatible`）**：Canonical 文本与工具请求转换为 Gemini 内层请求，外包可信 `project / requestId / model / userAgent / requestType / request`（`requestId` 形如 `agent/<uuid>/<unix_ms>/<trajectory_uuid>/1`），统一请求 `streamGenerateContent?alt=sse`（HTTP/1.1 `Transfer-Encoding: chunked` 单 JSON 块），有界聚合后解开 `response` 外层返回下游 JSON 或 Canonical SSE（缺终态 candidate 按失败处理，请求上限 16 MiB、响应上限 32 MiB）。
- **独立传输指纹（`fingerprint_adapter=antigravity`）**：绑定专属 `AntigravityHub215` TLS/HTTP1.1 配置（对照 Windows 原生 `language_server.exe` hub `2.15.0` / CL `983516863` 实测首航校准）：
  - **TLS**：不广告 ALPN（原生走 HTTP/1.1），对齐 cipher 列表与扩展顺序 `0,11,65281,23,18,5,10,13,50,43,51`（每次连接重新生成随机密钥材料，保持系统根证书与域名校验，可选通过 `GATEWAY_ANTIGRAVITY_CA_CERTIFICATE` 添加 ≤1 MiB 私有测试 CA）；失败绝不回退 Chrome/wreq 默认指纹。
  - **HTTP 头顺序**：固定 `Host` → `User-Agent`（`antigravity/hub/2.15.0 (aidev_client; os_type=windows; arch=amd64; cl=983516863)`）→ `Content-Length / Transfer-Encoding` → `Authorization` → `Content-Type` → `Accept-Encoding: gzip`，不发送通用 `Accept` 头。
- **诚实边界**：仅对齐新连接 ClientHello 首航与 HTTP 头形状，不伪造原生客户端完整系统提示词、checkpoint 工作流或遥测设备标识；多轮复杂工具签名与真实生产额度按 [服务商接入路线图](providers/roadmap.md) 独立核验。

## 定向验证入口

```powershell
cargo test --manifest-path crates/cpa-http-transport/Cargo.toml --locked --offline
cargo test --locked --no-default-features --features runtime-defaults --test suite_provider_contracts antigravity
```
