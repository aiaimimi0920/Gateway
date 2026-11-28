# 凭据池管理：容量补号、认证资格与失效号清理

本文统一规定凭据池的卡片控制、容量与自动补号滞回、OAuth 认证资格约束（`credential_pool_auth_policy`）以及人工预览清理流程。云端存储（AWS S3 / Cloudflare R2 / WebDAV）的条件写删细节见 [云存储合同](provider-pool-cloud-storage.md)；测试计划与显式单点探测见 [凭据测试策略](credential-test-policies.md)。

---

## 1. 凭据池卡片与模型映射

### 正面操作槽
凭据池卡片正面固定四个操作：调度总开关、测试、模型映射、删除池。单账号编辑位于账号库面板。

- **模型映射**：左侧为请求模型标识（按本地已观测调用排序，回退至发布审查静态目录顺序），右侧为当前池配置的上游模型能力。支持单目标 `model_map` 与多目标 `model_map_targets: { requested: [upstream-a, upstream-b] }`（最多 512 个源、每源最多 32 个目标，优先于同名 `model_map`）。路由在发包前从合规目标中均匀选定一个模型，不作为单次请求内的跨模型自动回退链。
- **删除凭据池**：二次确认后在单次配置事务内移除该服务商及其全部凭据，并原子清理关联的 `model_routes` 与 `account_groups` 引用；不删除磁盘归档或历史请求审计。

### 背面生命周期配置
卡片背面维护补号阈值、自动补号/自动清理开关、本地存储/归档路径及连接认证。阈值、开关与路径通过常规路由草稿自动保存；请求补号、清理失效号与清空归档要求配置已保存，且受管理会话与 `x-secret-grant` 保护。

---

## 2. 容量语义与补号滞回

路由配置使用以下加法式字段（缺省保持向后兼容）：

- `pool_min_size`：已验证绿色可用账号数**严格低于**该值时触发自动补号；默认 `1`，设为 `0` 关闭自动触发。
- `pool_target_size`：最大补号停止目标；默认 `100`，须满足 `0 <= pool_min_size <= pool_target_size` 且 `pool_target_size >= 1`。
- `pool_refill_in_progress`：后端持有的可选持久化滞回状态。自动补号启动后跨越 `pool_min_size` 仍继续补充，直至绿色可用数达到 `pool_target_size`；关闭自动补号或 `pool_min_size = 0` 时自动清除。

**计数与准入边界**：
- **绿色可用（Available）**：已启用、至少一个活跃模型且无账号级故障的凭据；未知（待验证）、冷却中或封禁账号不计入可用数，SQLite 与 PostgreSQL 采用一致聚合口径。
- **预留占位**：新导入待验证凭据与在途补号任务占用剩余容量，防止并发超额补号。
- **上限是停止补号阈值而非裁员指令**：冷却账号自然恢复导致可用数超过 `pool_target_size` 时，网关仅停止新增补号，绝不自动删除或禁用既有账号。
- **本地文件夹投递（`folder_sync`）**：`credential_storage_path` 为外部补号 worker 投递 `ProviderCredentialYaml` JSON 的服务商专属目录；`relativePaths` 仅允许目录内直接子文件（禁止符号链接与路径逃逸，单文件 ≤1 MiB、单次投递 ≤4 MiB / 128 项）。`credential_storage_password` 仅供外部 worker 鉴权，**不加密本地磁盘 JSON**。

---

## 3. 凭据池认证资格约束（`credential_pool_auth_policy`）

单个 route-config 服务商可配置 `credential_pool_auth_policy`：

- `any`（默认，规范化序列化时省略）：保持常规凭据池行为。
- `oauth_only`：业务路由仅选择当前进程持有活跃 refresh owner、且 `refresh_token` 与 `refresh_endpoint` 均非空白的凭据；未知枚举值拒绝反序列化。

**精确边界**：
- 不根据 token 字符前缀、`bearer`、`session_auth` 或套餐名猜测 OAuth 身份；缺少任一刷新字段、空白值、无 typed owner 的默认账号或未完成发现的凭据均排除。
- 轮询、`model_map`、`model_map_targets` 与公开模型目录均遵循该过滤；池内无合格 OAuth 账号时不回退同池普通 API Key。
- 显式管理 probe 仍测试管理员指定的精确凭据 ID，不因池级策略偷偷换号。该字段仅约束所属 route-config 池，不构成跨服务商全局禁用 API Key 的承诺。

---

## 4. 失效号人工预览与归档清理

账号库卡片的「删除失效号」采用两阶段 CAS 流程，复用既有凭据存储与归档 owner：

1. **预览（`POST /v1/internal/gateway/credential-pool-automation/providers/:providerId/prune/preview`）**：
   调用受信任驱动识别永久失效分类（`permanent_auth_failure`、`account_deleted`、`permanent_upstream_rejection`）；余额不足、配额耗尽与临时 429 不进入自动失效列表。返回 `{ providerId, revision, digest, archiveRequired: true, items }`，默认不勾选任何账号，不回显密钥或原始错误正文。
2. **执行（`POST .../prune/apply`）**：
   提交 `{ expectedRevision, previewDigest, credentialIds }`（单次 1–128 个唯一 ID，池检查上限 1024）。服务端重新运行可信分类并核对 `revision` 与 `previewDigest`，不信任客户端自报分类。

**归档与不确定性保护**：
- 人工清理始终**先写入并校验恢复归档**，仅归档确认成功的所选凭据才进入同一次路由修订 CAS 移除；归档失败、60 秒预算耗尽或配置修订变化时保留源凭据。
- 若路由 CAS 返回未确认错误，响应标记 `outcome: "commit_unconfirmed"`、`removedCount: null`，前端提示刷新核对并重新预览，禁止盲目自动重放。

---

## 5. 上游账号并发上限

账号库的单账号编辑框可选填 `max_concurrent_requests`（1–1000 的整数）。留空时不施加账号级硬上限，维持既有调度行为；该字段与 `pool_target_size`、服务商级 AIMD 并发控制互不替代。配置落在各自凭据上，不按模型、路由或 Gateway 访问 Key 分拆计数。没有显式凭据的服务商默认账号可在路由文档的服务商对象上设置同名字段。

例如希望 `zzz-api` 的**每个**上游账户最多同时进行 3 个推理请求，应在账号库中逐一编辑目标账号并填写 `3`，保存后重新打开各账号核对；不要将 `3` 写成平台总上限，也不要覆盖已有的人工上限值。这里仅说明安全配置入口，不会自动修改现存账号。满载请求等待该账号的在途请求结束，仍受调用方取消和请求预算约束；流式请求持续占用到流结束或断开。Server 模式使用共享 PostgreSQL 的会话级锁保持跨进程一致，不占用业务连接池中的长事务；若共享存储不可用则拒绝新请求，不绕过上限。
