# FreeBuff 协议合同：双层会话状态机与设备签名业务线

更新时间：2026-11-28

本文统一规定 `src/protocol/freebuff/` 的双层认证/排队状态机、本地密封 Ed25519 设备签名、目录绑定请求构建、单步/多步费用结算及公共入口边界。开源参考范围与 Apache-2.0 声明见 `src/protocol/freebuff/REFERENCE.md` 与 `src/protocol/freebuff/catalog/REFERENCE.md`（对照固定提交 `CodebuffAI/freebuff@6f567ec21542afc07dbe447bce0dcaf7a5a73a8d`，网关纯 Rust 独立实现）。

---

## 1. 双层身份与状态机（严禁混同刷新）

FreeBuff 包含三个独立概念，绝不合并为单一 OAuth refresh token：

1. **账号凭据（`authToken`）**：固定针对 `https://freebuff.com` 的服务端数据库会话令牌，与本地密封生成的 Ed25519 设备密钥绑定；不支持网关自刷新，遇 `401` 直接标记凭据失效，绝不调用 `/session` 尝试修复 `401`。
2. **免费席位准入声明（`SessionClaim`）**：由 `cli:<uuid>` 实例 ID 与同 UUID `attempt` 标识的时段席位（非登录刷新接口）。所有购买前必须先在本地 SQLite 密封落盘待决 claim，发送超时或未知响应保留原待决记录对账，绝不自动重新购买。
3. **单次运行上下文（`CatalogRun`）**：绑定服务端 `START` 返回的真实 `run_id`、目录快照中的精确 `handle` / `fetchId` 与原 `SessionClaim`。

### 会话协议操作表

| 操作 | 固定请求 | 语义与安全边界 |
| --- | --- | --- |
| `inspect` | `GET /api/v1/freebuff/session` | 只读快照查询；不发送心跳、不发起购买、不启动后台轮询 |
| `prepare_cli_admission` + `send` | `POST /api/v1/freebuff/session/admission` | 需请求绑定的管理端逐次价格/余额批准（60s 单调报价 TTL + `x-secret-grant` + 修订 CAS）；单次消费，禁止重定向或自动重投 |
| `heartbeat` | `GET /api/v1/freebuff/session` | 针对同一已激活 `SessionClaim` 检查续存与限流 |
| `end` | `DELETE /api/v1/freebuff/session/attempt` | 精确释放原 `instance/attempt`；仅当返回无 `pending/grace` 的最终 `freebucksRefund` 回执时才在同事务归档并移除活动行 |

---

## 2. 冻结字节签名与目录模型输入

- **同快照绑定（`CatalogSession::business_requests`）**：借用不可变的账号、设备能力与当前有效目录快照，仅允许选择开放行（拒绝 `locked`、未知稳定 key 或直接把临时 `handle` 当稳定 key），读取同行的 `compaction` / `legacyDigests` 模型策略（见 [模型输入回执](progress/2026-11-07-provider-channel-expansion-freebuff-root-model.md) 与 [业务目标回执](progress/2026-11-06-provider-channel-expansion-freebuff-business-target.md)）。
- **单遍序列化与 Ed25519 签名（`PreparedCompletion`）**：固定 `POST /api/v1/chat/completions`，校验 `model == selected handle`，在 `1..=50 MiB` 上限内一次性序列化为不可变 `Bytes`，对该精确字节计算 SHA-256 与 Ed25519 设备签名后直接发出（绝不二次 `.json(...)` 序列化；设备密钥注册与 UI 边界见 [设备运行时回执](progress/2026-11-06-provider-channel-expansion-freebuff-device-runtime.md) 与 [设备界面回执](progress/2026-11-06-provider-channel-expansion-freebuff-device-ui.md)）。
- **Root 请求构建与上下文治理**：内部默认 CLI root 构建器支持完整 system core + appendix、[原生历史工具配对清理与相邻 assistant 合并](progress/2026-11-07-provider-channel-expansion-freebuff-root-history.md)（[builder 回执](progress/2026-11-07-provider-channel-expansion-freebuff-root-builder.md)）、[原生上下文估算校准](progress/2026-11-07-provider-channel-expansion-freebuff-root-context.md) 以及达到 80% 阈值时的[同 run 前台结构化自动摘要](progress/2026-11-08-provider-channel-expansion-freebuff-summary.md)。

---

## 3. 运行步骤、费用结算与公共调用边界

- **逐步计量与显式 `FINISH`**：[报价冻结](progress/2026-11-07-provider-channel-expansion-freebuff-purchase-quote.md)与[运行上下文](progress/2026-11-07-provider-channel-expansion-freebuff-run-context.md)落入本地 SQLite 运行日志（`START` / 模型步骤 / `FINISH` 意图均先落盘并加密保存真实 `run_id`/`client_id`）。解码器取每步最后非空 `usage.cost + usage.cost_details.upstream_inference_cost`，按固定 `PROFIT_MARGIN = 0.055` 计算 reported SDK credits；缺失或溢出保持 `unknown`，**绝不伪造 `0`**。
- **协作取消与收尾**：公共请求收到客户端断开、关停或到期信号后，对已确认 `START` 的在途运行给予最多 20 秒发送一次显式 `completed / failed / cancelled` `FINISH`（`FINISH` 不自动释放时段 `SessionClaim`，原 claim 由管理界面显式确认 `end`）；直接进程强杀或未知 `START/FINISH` 结果在重启后严禁自动重放。
- **公共入口当前范围**：
  - Local 模式目录 CLI 渠道支持需管理端逐次消费批准的公共非流式 `/v1/chat/completions`（透传合法文本与 `function` 工具历史，拒绝隐藏音频与未知扩展）以及已有有效 claim 下的公共 Chat / Responses / Messages 单轮实时 SSE；
  - 根据 [场景驱动开发模式](development-mode.md)，特殊排队/领奖积分机制不属于优先扩展主线，当前保持 `已实现未实测` 状态归档，不默认开启后台购买或跨服务商回退。
