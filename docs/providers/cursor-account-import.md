# Cursor 账号凭据导入与诊断合同

更新时间：2026-11-28

本文规定 `cursor-remote` 渠道的本人访问令牌授权导入、手工 JWT 录入、存储边界及只读诊断工具用法。启用账号后的协议能力与编码验收边界见 [Cursor 远端协议与工具链路](cursor-responses-tools.md)。

---

## 1. 核心原则与安全边界

- **纯 Rust 独立导入**：授权会话、远端 `GetMe` 身份核验与持久化均由 `src/protocol/cursor_auth.rs` 完成，不依赖本机安装 Cursor 桌面端、CLI、Node 或 Docker，导入过程**零推理请求**。
- **默认停用与探测隔离**：新导入账号默认处于停用（暂停调度）状态，由账号列表调度开关显式控制（`GET /v1/internal/gateway/account-groups` 与 `route-config` 保持同一修订状态一致）；通用后台/手动「测试账号」不会向 Cursor 发送推理请求，对已保存账号固定返回 `status: "unsupported"`。
- **严格身份防覆盖**：以远端核验的令牌 `subject` 唯一绑定账号身份（免预填邮箱，自动读取远端邮箱；兼容旧客户端可选 `expectedEmail` 附加校验）。重新授权不同身份或重复导入同一身份时返回 `cursor_import_identity_conflict`，绝不静默覆盖原凭据，也不允许通用配置接口将 Cursor 令牌改投普通出站适配器。

---

## 2. 管理控制台导入流程

### 方式一：官方网页两步授权（推荐）
1. 在服务商目录选择 **Cursor 账号导入** 创建空服务商池，进入「添加账号」（无需填写邮箱）。
2. 完成敏感操作授权（`x-secret-grant`）后点击 **生成 Cursor 授权链接**（最多等待 10 分钟；桌面端原生浏览器白名单严格限定 `https://www.cursor.com/loginDeepControl` 的四个公开 PKCE/UUID 参数，同时提供只读链接供手动复制）。
3. 点击 **打开授权页面** 在官方网页批准本人账号后，Gateway 自动接收令牌、调用 `GetMe` 核验身份并通过修订 CAS 持久保存；界面同时显示 **材料已收到：是、令牌身份已核验：是、已保存：是** 即完成导入。
4. 若等待期间 `x-secret-grant` 先到期，已核验材料保留在原会话内，点击 **确认权限并继续保存** 即可完成落盘，无需重新登录网页。

### 方式二：手动导入已有访问令牌
勾选 **手动导入已有访问令牌**，在专用密码框粘贴本人三段式 JWT 原文（`<header>.<payload>.<signature>`，不含 `Bearer ` 前缀、Cookie 或 JSON 外壳，剩余有效期须 ≥60 秒）。提交后前端立即清空输入框，后端同样执行 `GetMe` 身份核验与 CAS 保存。

---

## 3. 存储与只读远端诊断工具

- **持久化兼容**：复用既有 `SecretPatch`、路由修订 CAS 与共享数据根规则（见 [本地数据存储](../local-data-storage.md)），普通管理响应全程脱敏；数据根包含敏感凭据材料，严禁入库或随包分发。
- **本机只读账号诊断（不发起登录或推理）**：

```powershell
node tools/cursor_remote/inspect_saved.mjs --data-root <本机数据根绝对路径> --revision <活动修订> --provider <服务商ID> --credential <账号ID> --proxy-port <回环代理端口>
```

该工具仅在进程内读取指定活动修订的已保存令牌，向官方固定端点查询身份与套餐账源摘要（不输出邮箱、令牌或模型列表，不修改任何配置）。

```powershell
# 定向回归入口
cargo nextest run --locked --offline --lib --no-default-features --features runtime-defaults -E "test(cursor_auth)"
```
