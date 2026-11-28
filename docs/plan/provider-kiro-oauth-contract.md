# Kiro 渠道合同：AWS Builder ID / IAM Identity Center OAuth 与订阅 API Key

更新时间：2026-11-28

本文统一规定 Kiro 在 Gateway 内的两条独立渠道：基于 AWS SSO OIDC 的设备码授权链路（`kiro_oauth`）与基于 Kiro CLI 订阅密钥的直连链路（`kiro-api-key`）。源码参考与开源许可声明见 `src/protocol/kiro_oauth/REFERENCE.md`、[运行时回执](../progress/2026-11-07-provider-channel-expansion-kiro-oauth-runtime.md) 及 `src/protocol/kiro_api_key/REFERENCE.md`。

---

## 1. AWS Builder ID / IAM Identity Center OAuth（`kiro_oauth`）

### 官方 OIDC JSON 协议与地域边界
- **独立目录地域**：严格区分 Identity Center 登录目录所在的 `directoryRegion`（准入 AWS 商业分区 34 个标准 `https://oidc.{region}.amazonaws.com` 端点，验证页仅允许匹配该地域的 `device.sso.{region}.amazonaws.com` / `.api.aws` 或 Builder ID 固定 `https://view.awsapps.com/start`）与 Kiro 业务推理 Region，绝不混用通用表单编码刷新器。
- **三步 JSON 交互**（单步超时 ≤15s、响应 ≤64 KiB、禁重定向）：
  1. `POST /client/register`：注册 `public` 客户端（操作者显式指定 Kiro `codewhisperer:*` scopes，不默认全选或借用闭源 CLI clientId），保存独立的 `clientSecretExpiresAt`；
  2. `POST /device_authorization` 与单步显式 `POST /token` 轮询：遵守 RFC 8628 间隔与 `authorization_pending` / `slow_down`（每次 +5s），无后台无界轮询；
  3. 一次性消费 `RefreshGrant` 刷新令牌：缺省 `expiresIn` 保持未知不编造默认寿命，`invalid_client` / `invalid_grant` 停止自动重试。

### 持久化、重授权与文件夹同步
- 账号级可选 `kiro_oauth` 完整保存注册上下文与稳定 64 位小写 hex `machineId`（仅 `clientSecret` 作为嵌套秘密经 `SecretPatch` 加密保护）；支持无 typed 上下文的存量账号从管理界面显式重新注册并保留原机器身份。
- `kiro-compatible` 文件夹导入（含对象存储懒加载 base 发现）严格校验字段大小写/连接符别名与单目标产品归属，防止与静态 Key 混池。

---

## 2. Kiro 订阅 API Key 直连渠道（`kiro-api-key` / 默认展示 `kiro-api`）

- **产品定位与计费关系**：对应 Pro/Pro+/Pro Max/Power 用户在 `app.kiro.dev` 创建的 CLI 自动化密钥（消耗同一用户订阅 credits，非按量通用云 API；HTTP wire 对照 `d-kuro/kirocc@7a2ba670` Apache-2.0 逆向兼容实现，不调用本机 `kiro-cli` 子进程）。
- **固定传输与严格解码**：
  - 固定发送至 `POST https://runtime.us-east-1.kiro.dev/`，携带 Bearer Key、`TokenType: API_KEY` 与 AWS JSON target，禁止 OAuth 刷新、重定向与请求头覆盖；
  - 模型须显式手工声明（不伪造无 profile 的目录拉取）；支持公共 Chat / Messages / Responses（JSON 与严格模式 AWS EventStream），校验工具参数完整性与内联 Base64 图片转换，帧异常或非 EventStream 200 立即判定 `Abort` 不合成伪完成事件；响应 token 计数为解码器估算值，不等同于订阅 credits 账单。

---

## 3. 当前验收状态（`已实现未实测`）

两条渠道的管理界面、SecretPatch/CAS 持久化、文件夹导入及公共三协议回环测试均已通过本地验证；待具备真实 Builder ID / Identity Center profile 或有效 Kiro 订阅 API Key 后，按 [服务商接入路线图](../providers/roadmap.md) 独立核验真实订阅资格、profile ARN 绑定与工具闭环。
