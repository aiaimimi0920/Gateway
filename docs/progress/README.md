# 里程碑验收回执归档说明

`docs/progress/` 目录已完成冗余切片清理，当前**仅保留 47 份**受源码注册表、实现线清单或路线图直接引用的里程碑回执，不再新增日常微切片进度日志：

1. **受前端模板适配表直接引用的回执（26 份）**：
   - `apps/desktop/src/features/console/providerTemplateAdaptation.ts` 引用的标准服务商模板审查与真实请求验收回执（`2026-10-25` 至 `2026-11-01`）。
2. **受实现线清单与子系统 `REFERENCE.md` 锁定的回执（20 份）**：
   - `manifests/lines/dim/user-oauth.json` 与 `docs/provider-reference-report.json` 引用的 `2026-11-08-dim-local.md`；
   - `src/protocol/freebuff/catalog/REFERENCE.md`（10 份）、`src/protocol/kiro_oauth/REFERENCE.md`（1 份）、`crates/gateway-copilot-runtime/README.md`（3 份）、`crates/http2-go-compat/README.md`（1 份）与 `tools/luma/README.md`（4 份）引用的底层边界回执。
3. **路线图保留的线级对照回执（1 份）**：
   - `2026-11-24-mistral-studio-vibe-api.md`（Mistral Studio / Vibe 双线对照回执）。

## 后续开发记录规范

按 [场景驱动开发模式与验收标准](../development-mode.md) 执行：
- 新完成的渠道真实验收结论，直接更新至该渠道的**唯一合同文档**（位于 `docs/providers/`）及 [服务商接入路线图](../providers/roadmap.md)；
- 原始测试命令日志、数据库只读对账快照与包哈希统一存放于仓库外的 `target/provider-evidence/` 或 `target/deploy-evidence/`，禁止在 `docs/progress/` 下继续堆砌逐回合过程文件。
