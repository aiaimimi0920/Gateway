# 服务器模式统一存储架构与 VPS 迁移指南

本文说明 Gateway 在服务器模式（`GATEWAY_STORAGE_MODE=server`）下如何以 PostgreSQL 作为单一权威数据源，彻底消除 `/data/routes.yaml`、Redis 与 PostgreSQL 访问目录之间的双存储分叉，并提供存量 VPS 分叉数据的安全对账、迁移与回滚操作步骤。

## 1. 架构设计与存储职责

| 存储层 | 服务器模式（`server`）职责 | 本地独立模式（`local`）职责 |
| --- | --- | --- |
| **PostgreSQL** | **唯一权威数据源**：在单事务内同时保存路由文档版本（`gateway_route_config_state` / `gateway_route_config_revisions`）、稳定身份映射（`gateway_route_config_identity_links`）、迁移备份快照（`gateway_route_config_migration_backups`）以及业务路由关系表（`gateway_provider_accounts`、`gateway_provider_credentials`、`gateway_provider_capability_catalog`、`gateway_platform_access_catalog`、`gateway_model_aliases`）和访问授权目录。 | 不使用（零外部依赖）。 |
| **Redis** | 非权威运行态：路由修订缓存、Pub/Sub 失效通知、访问目录投影缓存（`gw:access:projection:*`）、运行态凭据缓存、分布式刷新锁与配额计数。Redis 重启或 `FLUSHDB` 后自动从 PostgreSQL 自愈重建。 | 不使用。 |
| **YAML (`routes.yaml`)** | 非权威导入/导出文件及空库首次引导输入；**绝不在服务器模式下绕过 PostgreSQL 授权隐式回退**。 | 权威路由与账号配置（配合本地 SQLite `runtime.sqlite3`）。 |

应用层流量计数与基础审计共用 `gateway_request_audits` 行。收尾时按审计 ID 条件写入 `route_trace.networkTraffic`，既有的结算流程保留该子树。计数不决定计费、权限或路由。管理端按保留期内的终态行汇总，不依赖 Redis，也不写 YAML。见[计量边界和异常处理](responses-transport.md)。

### 1.1 写入一致性与事务边界

1. **统一写入链路**。管理 UI（`PUT /v1/internal/gateway/console/route-config`）、ChatGPT 及其他 OAuth 回调、模型与协议发现、账号启禁用或删除、凭据池自动化刷新在服务器模式下全部通过 `PostgresRouteConfigBackend` 写入 PostgreSQL。
   - 在单个 ACID 事务内锁定 `gateway_route_config_state FOR UPDATE`，校验乐观并发版本（`expected_revision`）。
   - 若检测到 PostgreSQL 已有存量 `gateway_provider_accounts` 但尚未初始化 `gateway_route_config_state`（存量分叉未对账），**主动阻止盲目覆盖**，返回 `server_route_authority_reconciliation_required`，要求先执行显式对账迁移。
   - 同步更新 `gateway_provider_accounts`、`gateway_provider_credentials`、`gateway_provider_capability_catalog`、`gateway_platform_access_catalog` 与 `gateway_model_aliases`，并保持既有 PostgreSQL UUID 与外部引用不变。
   - 当凭据 Token 发生轮换或账号重新启用时，同事务清除 `cooldown_until`、`last_error`、`failure_count` 与 `gateway_provider_credential_model_states` 的失效模型冷却状态。
   - 同事务执行 `bump_all_access_projection_versions`，提交后主动清理 Redis `gw:access:projection:*` 与变更凭据的运行态缓存并发布 Pub/Sub 事件。
2. **后台刷新与防旧覆盖（Freshness Fencing）**：
   - `RevisionActor::CredentialPoolAutomation` 提交与 `keepalive`（`chatgpt_web` / `qwen_web`）回写均校验 `token_expires_at` 与 `FOR UPDATE` 行锁快照；若待写入 Token 的有效期早于 PostgreSQL 现有权威记录，则拒绝覆盖，防止旧刷新任务回退较新的交互式 OAuth 凭据。
   - 直接通过 `/v1/internal/gateway/provider-credentials/:id` 或 keepalive 更新 PostgreSQL 凭据时，同步反向更新 `gateway_route_config_state` 对应条目并递增版本号，保证控制台 UI 与实际路由视图一致。
3. **多实例收敛**：
   - 除 Redis Pub/Sub 通知外，每个服务器实例运行 `RouteAuthoritySync` 后台任务（约 3 秒轻量主键版本对比），并在控制台读取 `GET /v1/internal/gateway/console/route-config` 时按需执行 `reconcile_if_behind`，即使 Redis 重启或丢消息也能在秒级收敛到 PostgreSQL 最新版本。
4. **严格授权边界（Zero Implicit Permission Expansion）**：
   - 投影新增服务商与模型能力仅写入 `gateway_provider_capability_catalog` 与 `gateway_platform_access_catalog`，**绝不自动加入任何 `gateway_access_bundles`**。
   - 管理员可在控制台「高级管理 → 授权包」或调用 `POST /v1/internal/gateway/access/bundles/:id/items/replace` 将新能力显式授予指定授权包；未授权密钥始终返回 `403 access_key_not_authorized`。

## 2. 路由失败诊断与审计字段

请求审计的 `routeTrace` 新增：
- `authoritySource`（例如 `postgres_access_catalog`）
- `routeRevision`（当前内存路由配置版本 ID）
- `projectionVersion` 与 `projectionCacheHit`（PostgreSQL 访问投影版本及缓存命中标记）
- `rejectedCandidates[].stage`（过滤阶段：`access_balance`、`provider_status`、`credential_pool`、`credential_filter`、`protocol_resolution`、`account_group`、`model_health`）与 `reason`

空候选错误不再统一坍缩为模糊的 `access_candidates_exhausted`，而是按实际根因返回精确错误码：

| HTTP | 错误码 | 含义 |
| --- | --- | --- |
| `403` | `access_key_not_authorized` | 当前访问密钥未绑定包含该模型/端点的授权包 |
| `429` | `access_balance_exhausted` | 访问密钥额度/余额不足或时间通票已过期 |
| `503` | `provider_catalog_not_synced` | 存在授权绑定但服务商能力目录未启用或未同步 |
| `503` | `credential_token_expired` | 授权候选的 OAuth/会话凭据在发送前已检测到过期 |
| `503` | `authorized_candidates_disabled` | 授权服务商或凭据被禁用/已移除 |
| `503` | `authorized_candidates_cooling` | 所有授权候选正处于冷却期或熔断状态 |
| `400` | `protocol_not_supported` | 授权候选不支持所请求协议端点（如 Responses / Chat） |
| `403` | `upstream_client_restricted` | 受上游客户端接入或账号分组策略限制（不绕过供应商限制） |
| `503` | `access_candidates_exhausted` | 其他综合原因导致无可用候选（具体过滤阶段见 `routeTrace.rejectedCandidates`） |

## 3. 存量 VPS 数据对账、迁移与回滚操作指南

> 本指南适用于升级已存在 `/data/routes.yaml` 与 PostgreSQL 双存储分叉的服务器实例（例如通过 SpringBok / Docker Compose 部署的 VPS）。**请先完整备份，严禁删除原始 `routes.yaml`。**

### 3.1 升级前备份

```bash
# 1. 备份当前 PostgreSQL 数据库（自定义归档格式，支持单库恢复）
docker compose exec -T postgres pg_dump -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Fc \
  > "gateway-pg-pre-013-$(date +%Y%m%d-%H%M%S).dump"

# 2. 只读留存当前 routes.yaml（切勿删除或原地覆盖原文件）
cp -a /data/routes.yaml "/data/routes.yaml.pre-013.$(date +%Y%m%d-%H%M%S).bak"
```

### 3.2 应用加法数据库迁移（`013`）

Gateway 运行时不执行 PostgreSQL DDL。升级二进制前，由数据库管理员审阅并在单事务内应用幂等迁移脚本 `deploy/postgres/initdb/013-gateway-server-route-authority.sql`：

```bash
docker compose exec -T postgres psql -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" \
  < deploy/postgres/initdb/013-gateway-server-route-authority.sql
```

检查新增表是否存在：
```bash
docker compose exec -T postgres psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -c "\dt gateway_route_config_*"
```

### 3.3 升级二进制并检查权威存储状态

启动新版本 Gateway 后，若存在存量 `gateway_provider_accounts` 且尚未对账，系统会保持现有 PostgreSQL 路由读取不受破坏，并阻止控制台未对账前的盲目覆盖。检查当前状态：

```bash
# CLI 方式（容器内执行，环境变量复用 GATEWAY_DATABASE_URL / GATEWAY_REDIS_URL / GATEWAY_ROUTES_FILE）
gateway reconcile-storage --status

# 或管理 API 方式（需携带管理 Token）
curl -sS -H "Authorization: Bearer $GATEWAY_MANAGEMENT_TOKEN" \
  http://127.0.0.1:4200/v1/internal/gateway/server-storage/status
```

预期返回 `"state": "reconciliation_required"`，同时列出当前 PostgreSQL 账号数与内存配置服务商数。

### 3.4 预演对账（Dry-Run，零写入、零密钥输出）

```bash
gateway reconcile-storage --dry-run --routes-file /data/routes.yaml > reconcile-preview.json
```

或调用管理 API `POST /v1/internal/gateway/server-storage/reconcile/preview`。

核查 `reconcile-preview.json`（报告仅包含非敏感 SHA-256 摘要、身份标识与到期时间，**绝不输出 Token 或 API Key**）：
1. `counts.providersToCreate` / `counts.pgOnlyAccountsPreserved`：确认 YAML 缺失于 PG 的合法服务商将被合并，且 PG 独有服务商完整保留。
2. `credentials[]`：核对已有 OAuth 账号（如 `vmjcv222`）是否通过 `verified_stable_identity`（如 `Chatgpt-Account-Id`）精确关联到既有 `pgCredentialId`，且仅当 YAML Token 明确更新（`promote_yaml`）时才升级，绝不会用旧 YAML Token 覆盖较新的 PG Token（`keep_pg`）。
3. `counts.blockingConflicts`：若存在缺少有效期依据的静态 API Key 冲突或歧义匹配，`canApply` 为 `false`。按需通过以下参数显式消歧后重新预演：
   - `--conflict-policy prefer-yaml` 或 `--conflict-policy prefer-pg`
   - `--map-provider <YAML_PROVIDER_ID>=<PG_ACCOUNT_ID>`
   - `--map-credential <PROVIDER_ID>/<CRED_ID>=<PG_CREDENTIAL_ID>`
4. `bundlePermissionsExpanded`：确认必须为 `false`，且 `accessKeyVisibility` 中存量访问密钥（如 `codex-v016`）仅保持其原有授权范围。

### 3.5 执行事务对账迁移（Apply）

确认预演报告无阻塞冲突后执行：

```bash
gateway reconcile-storage --apply --routes-file /data/routes.yaml > reconcile-applied.json
```

（若通过管理 API `POST /v1/internal/gateway/server-storage/reconcile/apply` 调用，须同时携带 `Authorization` 与 `X-Secret-Grant` 鉴权头。）

记录输出中的：
- `backupId`（例如 `mig-...`，已原子写入 `gateway_route_config_migration_backups`）
- `resultingRevisionId`
- `accessKeyVisibility`

再次运行 `--apply` 应返回 `"alreadyInSync": true`，且不产生重复账号或凭据。

### 3.6 迁移后核验

1. **存储状态**：`gateway reconcile-storage --status` 应显示 `"state": "active"`。
2. **凭据与 UI 一致性**：打开控制台确认账号列表与 OAuth 有效期（如 `vmjcv222` 的新到期时间）已与 PostgreSQL 一致。
3. **真实推理链路验证**：使用受控测试密钥（或 `codex-v016`）发送一次 `POST /v1/responses` 流式请求，检查审计详情中的 `routeTrace.authoritySource = "postgres_access_catalog"` 与最新 `routeRevision`。
4. **按需增量授权**：对于本次从 YAML 新并入 PostgreSQL 的服务商（例如 `custom-api-7`），默认尚未授予任何密钥；仅在确认符合上游接入规范后，前往控制台「高级管理 → 授权包」显式勾选并保存。

### 3.7 兼容性与回滚方案

- **数据层回滚（保留历史审计与账单）**：
  仅在备份状态为 `applied` 且迁移后的路由状态、身份映射、业务投影和授权包条目未变时，才可使用迁移生成的 `backupId` 执行事务回滚：
  ```bash
  gateway reconcile-storage --rollback <backup_id>
  ```
  或调用 `POST /v1/internal/gateway/server-storage/reconcile/rollback`（需 `X-Secret-Grant`）。回滚会将 `gateway_provider_accounts`、`gateway_provider_credentials`、`gateway_provider_capability_catalog`、`gateway_platform_access_catalog`、`gateway_model_aliases` 及路由权威状态原子恢复到迁移前快照，**完整保留历史 `gateway_request_audits`、访问密钥、授权包与余额记录**，并自动清理 Redis 缓存。
  缺少 `appliedDigest` 的旧备份或迁移后发生变更时，自动回滚会返回 `migration_rollback_conflict`。请保留现场及对象存储历史版本，在隔离库恢复并核对差异，不要覆盖后续写入。已回滚的备份不能再次使用。
- **写入入口**：已关联的账号修改、删除及凭证删除通过路由编辑器完成，避免旧管理接口的修改在下一次投影时丢失。对象存储按内容分版本写入，不能在事务提交前覆盖或删除旧对象；清理时须排除现有数据和可恢复备份引用的版本。
- **二进制回退兼容性**：
  `013-gateway-server-route-authority.sql` 为纯加法表结构，未修改或删除任何既有列。如需回退到旧版本 Gateway 二进制，**保留新增的 4 张表和数据即可，不要删库或清空数据卷**；旧版只读既有业务表，完全兼容。极端情况下也可使用步骤 3.1 的 `pg_dump` 文件整库恢复。
