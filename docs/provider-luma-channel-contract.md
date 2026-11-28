# Luma 四渠道协议合同：App Web、OAuth/MCP、Agents REST 与 LLM Inference

更新时间：2026-11-28

本文冻结 LumaLabs 在 Gateway 内的四条独立执行渠道身份、认证边界与已实现协议范围。各渠道开发完成度与额度豁免收口状态见 [Luma 当前状态与验收边界](providers/luma-development-status.md)，可复跑脚本见 [`tools/luma/README.md`](../tools/luma/README.md)，归档合同快照见 [`docs/evidence/luma/README.md`](evidence/luma/README.md)。

---

## 1. 四条不可混同的执行渠道

四条渠道的认证材料、受众域名、计费口径与健康状态严格隔离，严禁跨池自动回退或共用密钥：

| 渠道模板 | 预设 / 存储身份 | 目标受众与认证材料 | 官方计费关系 |
| --- | --- | --- | --- |
| **App Board Web** (`lumalabs-web`) | `lumalabs` / `lumalabs_compatible` | `https://app.lumalabs.ai`；`wos-session` Cookie + `realmId` + 原始 `userAgent` | App 团队额度；与开发者 REST 关系未知 |
| **官方 OAuth / MCP** (`lumalabs-mcp`) | `lumalabs_mcp_readonly` + `luma_oauth` | `https://agents.lumalabs.ai/mcp`（授权 `auth.lumalabs.ai/oauth2/*`）；OAuth `S256` PKCE | 官方确认与所选团队 App 共享同一 credits 池，无独立套餐 |
| **Agents REST API** (`lumalabs-api`) | `lumalabs-agents-official-api` | `https://agents.lumalabs.ai/v1`；`luma-api-*` Bearer Key | 同一开发者 client 下多 Key 共享 Agents credits |
| **LLM Inference API** (`lumalabs-inference-api`) | `lumalabs-inference` | `https://inference.lumalabs.ai/v1`；独立销售开通 Bearer Key | 独立按 token 后付费，不使用 Agents / App credits（详见 [LLM Inference 合同](providers/lumalabs-inference-contract.md)） |

---

## 2. 官方 OAuth / MCP 渠道合同（`lumalabs-mcp`）

### 授权、动态客户端注册与显式刷新
- **OAuth Discovery 锚点**：受保护资源 `https://agents.lumalabs.ai/mcp`，issuer `https://agents.lumalabs.ai`，授权端点 `/mcp/oauth/authorize`，令牌端点 `https://auth.lumalabs.ai/oauth2/token`，动态注册端点 `https://auth.lumalabs.ai/oauth2/register`（支持 public client `none` + `S256` + `openid` / 可选显式 `offline_access`）。
- **管理会话与持久化**：
  - 动态 public-client 注册在发包前将 owner 绑定的未确认回执原子写入 `console/luma-client-registrations.json`，防止超时或重启重复注册；
  - `/v1/internal/gateway/console/luma-auth-sessions` 管理 loopback 回调、单次 code 交换与经 `x-secret-grant` + 修订 CAS 批准的显式保存，`AuthorizationContext`（含 `client_id`、`redirect_uri`、绝对 `expires_at`）纳入 `Keep` 完整绑定；
  - 采用**显式刷新**策略（`RefreshGrant` 单次消费并持久化轮换 `refresh_token`），不启用后台静默轮询；MCP 凭据禁止进入通用 HTTP 推理或通用探测池。

### 目录读取与 18 模型受控创作
- **只读工具与模型目录**：协商 MCP `2025-03-26` 执行 `initialize` → `tools/list`（已归档完整 26 项工具 schema，读取结束后发送 best-effort session `DELETE`），支持导出脱敏目录快照 JSON 及读取全部 18 个官方目录模型详情（15 个图像模型含 UNI-1、GPT Image 1.5/2/2.5、Seedream、Nano Banana、Ideogram；3 个视频模型含 Ray 3.2、Ray 3.14、HDR）。
- **受控创作、素材复用与审阅交互**：
  - 每次创作要求管理员逐次确认费用，使用独立工作区/会话 `idempotency_key`，持久化任务日志（Local SQLite 与 Server PostgreSQL `006-gateway-luma-mcp-creation.sql` 租约表，跨无关配置修订及已发布 token 轮换可安全恢复查询/取消，未知提交绝不自动重放）；
  - 支持 UNI-1 编辑/参考图、GPT Image 参数、Ray 3.2 重绘/扩画/关键帧、同工作区已就绪素材跨任务复用，以及 `session_await.waiting` 下带明确 `answer_format` 的 `approve / confirm / text_input / select` 显式审阅答复；
  - MCP 图像分层（Layering，官方最低 75 credits）因缺输出布局真实样本且受额度限制，当前暂缓未开放。

---

## 3. Agents REST 渠道合同（`lumalabs-api`）

- **支持操作**：公共图像/视频入口及单账号逐次费用确认探测支持 `image`、`image_edit`、`video`、`video_reframe`（单源视频 + 目标比例 + 可选 `source_position`）与 `video_edit`（Ray 3.2 单源视频 + 自动/九档重绘强度 + 五类 conditioning + 至多 64 对 guide frames + 720p/1080p HDR；明确拒绝 EXR 与未开放 `duration`）以及图片分层（`layering`）。
- **Files 上传与管理**：已保存账号内支持 ≤8 MiB 内联上传、≤64 MiB 预签名 `presign → PUT → complete` 上传，以及最高 **5 GiB** 有背压流式签名上传（含 `TTL` / `user_id`、分页列表、状态查询、确认删除与 ready 文件 ID 复制；无断点续传）。
- **费用审计与自动补账**：成功、正常失败及取消/超时终态均保留已验证原生任务 UUID、`mediaVerified` 与实际 `credits`（`null` 保持未知，绝不伪造 `0` 或折算现金 USD）；对晚到计费任务提供绑定原账号/密钥签名的有界后台 GET 追账（最多 12 次，SQLite / PostgreSQL CAS 回填原审计行，不改本地预扣结论、不重提生成）。

---

## 4. App Board Web 渠道合同（`lumalabs-web`）

- **身份与会话续期**：绑定 `wos-session` Cookie、`realmId` 与原始 `userAgent`（`Keep` 完整核对归属，Rust 至本地/远端 browser worker 全链路透传 UA）；支持通过认证 GET 维护连接并在成功或失败响应中持久化轮换后的 `wos-session` Cookie，跨重启复用。
- **执行与失败边界**：创作 POST 禁用重定向跟随（遇 `opaqueredirect` 返回 `lumalabs_action_redirect` 不重发），严格绑定提交输出 ID 与完成 SSE 事件，并对返回的图像/音视频签名 URL 执行无凭据公网 HTTPS 有界读取与解码校验；遇上游 `HTTP 402`（`Not enough credits`）精确归类为 `InsufficientQuota` 硬停止，不重试、不切号。
