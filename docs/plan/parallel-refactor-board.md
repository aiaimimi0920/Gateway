# 并行重构协作与所有权边界（2026-11-28 归档收口版）

2026-09-08 启动的有效代码行数拆分重构已完成历史超限源码清零（当前全仓受管源码均已控制在 `≤500` 有效行以内，门禁由 [effective-code-lines.md](../effective-code-lines.md) 与 `npm run check:effective-lines --prefix scripts` 持续守护）。原 3,600 余行逐日分片检查点已清理，仅保留后续多代理协作仍须遵守的所有权边界：

## 现行写权限与串行构建纪律

1. **S06 历史保留边界**：`S06`（Rust `gemini_canvas` / `gemini_web` 直连与媒体子系统）保持独立模块所有权；未经明确任务指派，其他代理不在无关任务中顺手大改该区域。
2. **独占写范围（Exclusive Write Scope）**：协调者派发可写子代理时，每个子代理必须绑定互不重叠的目录或模块范围；禁止两个代理同时编辑同一入口文件（如 `src/protocol/mod.rs`、`Cargo.toml`、`providerCatalog.ts`）。
3. **单写者构建与发布串行化**：
   - 共享 `target/` 的 Cargo 编译、打包（`tools/package-gateway-devtest.ps1` / `package-gateway-release.ps1`）与实例切换必须由协调者串行执行；
   - 多文件编码阶段的静态快检优先使用隔离缓存的 `npm run check:rust:fast --prefix scripts` 与 `npm run check:effective-lines:fast --prefix scripts`。
4. **后续需求统一入口**：日常功能与服务商接入遵循 [场景驱动开发模式](../development-mode.md) 与 [服务商接入路线图](../providers/roadmap.md)。
