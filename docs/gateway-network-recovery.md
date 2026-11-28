# 出口网络波动保护、手动健康重置与探测定向恢复

本文统一规定网关出口网络波动检测与回滚、服务商调度开关触发的手动健康重置，以及管理端生成探测的 expected-state CAS 定向健康恢复。

---

## 1. 出口网络波动保护与自动回退

任一模型/凭据熔断（circuit）因传输失败升级至时间禁用级别时，当前 Gateway 进程自动发起一次无凭据出口连通性检查：

- **固定探针**：并发请求 `https://www.gstatic.com/generate_204` 与 `https://cp.cloudflare.com/generate_204`（沿用网关环境/系统代理策略，每目标上限 4 秒，禁重定向、不带任何认证头）。任一返回 `2xx` 视为出口可达；两者均失败则进入 `temporary_network_fluctuation`（「临时网络波动」，暴露于站点健康 `gateway_network` 字段）。
- **波动期拦截**：每 15 秒复查一次；期间暂停新业务调用及手动/自动模型测试并返回 `gateway_network_unstable`，避免断网期间遍历全池把所有健康账号误打进熔断。
- **恢复回退**：出口恢复可达后，使用内存 circuit generation 与 SQLite 原始 JSON / PostgreSQL `xmin:ctid` CAS，精确回退**本次波动窗口内因网络传输故障新增**的熔断升级与持久化健康处罚；波动前既有的冷却、认证失败、余额不足与限流原样保留，不全局清零。

---

## 2. 服务商调度开关与手动健康重置

服务商卡片开关汇总池内 `credential.enabled` 并经管理端配置保存接口提交。当整个服务商发生「可调度 → 全池暂停」「全池暂停 → 恢复启用」或「部分暂停 → 全池启用」转换时，显式清除该服务商的运行期健康处罚：

- 清除该服务商的 circuit 等级、连续失败计数、时间禁用与试探租约；
- 清除各 `credential / profile / model` 的失败计数、冷却与 `blocked` 健康行（含 Server 模式的账号/凭据 breaker）；
- 清除该服务商的 SmartRouting 可用性扣分、会话黏性缓存及网络波动窗口内的旧检查点。

仅修改名称等普通元数据或仅暂停池内单个账号不触发全池重置。若路由配置已提交而健康存储清理失败，接口明确返回 `provider_health_reset_failed`，提示刷新后重试。

---

## 3. 生成探测的定向健康恢复（Expected-State CAS）

管理控制台对 OpenAI 兼容 Chat / 官方 Codex 执行手动或自动生成式测试计划时，在发起请求前锁定精确健康身份（`provider ID + 真实 credential ref + 有效 protocol profile + 映射后 upstream model`）及预期前态：

- **CAS 并发保护**：Local SQLite 在 `BEGIN IMMEDIATE` 事务内校验原始 JSON payload 且保证 `updated_at` 严格单调递增；Server PostgreSQL 在事务内锁定精确行并核对 `xmin:ctid`。探测期间若配置修订、OAuth 运行时覆盖或健康行已被其他请求改写，则跳过覆盖。
- **硬限制保护**：已处于永久 `blocked` 或已禁用的凭据不因探测自动解封；仅完整非空生成回复才尝试写入 `active`。
- **独立回执字段（`healthRecovery`）**：单次探测结果与测试计划用例返回 `applied`、`failure_recorded`、`failure_not_penalized`、`stale_health`、`stale_configuration`、`configuration_changed_after_write`、`protected`、`storage_failed` 或 `unavailable`，前端独立展示恢复结果，不用绿色联通状态掩盖存储或并发不确定性。
