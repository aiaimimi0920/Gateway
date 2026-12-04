# CI 分层、并发编译与打包加速

## 1. 日常 PR / `main` 分层策略

产品 CI 采用参照 Otter `v0.3.2` 的不可变 Git diff 三档测试分层（`tools/plan-gateway-ci-tier.py`）与进程级隔离的 `cargo-nextest`（`.config/nextest.toml` `profile.ci`）：

1. **`skip`（仅文档变更）**：仅修改已知普通文件（`100644`）的 Markdown 文档或 `docs/assets/` 图片时，Windows 与 Linux 产品任务仅运行有效行数检查器、manifest 校验及文档/CI 契约单测，跳过 600+ Rust 依赖编译、前端打包与 Tauri 检查；符号链接、重命名移出源码目录、空 diff 均自动回退至 `full`。
2. **`slim`（有界叶子模块变更）**：日常 PR 与普通 `main` push 若仅触及受控叶子域（如 `src/protocol/*`、`src/upstream/*`、`apps/desktop/src/*`、`scripts/*`、`manifests/lines/*` 或特定 `tests/consolidated_suites/*`），Nextest 强制执行核心底座（`gateway-core`、`gateway-provider-kit`、`cpa-*`、`smoke`、`prebuilt_web_ui_build_contract`）叠加变更域对应的聚合套与库内模块命名空间（带 `--no-tests=fail` 防空跑）。
3. **`full`（核心或全量回归）**：触及 `Cargo.toml` / `Cargo.lock`、`src/pipeline/`、`src/routing/`、`src/http/`、`src/db/`、`crates/`、`build.rs`、工作流、`tools/` 或未知路径，以及每周日定时任务、`Vx.y.z` 标签和手动勾选 `full_tests=true` 时，执行 100% 全量 Nextest 套件加 Cargo doctests。

在 `main` 分支修复 push 上，`tools/ci-previous-failures.py` 会先提取上一提交失败 run 中的精确 Nextest 用例（自动剥离重定向 `Authorization` 头并限制日志体积）做秒级前置重测：前置重测失败立即快速中止，前置重测通过或日志缺失仍继续执行完整的必跑分层门禁。

产品测试和 feature 矩阵的 CI 进程与本地快速测试入口统一使用 `RUST_MIN_STACK=8388608`，避免未优化的进程内联调夹具在测试线程中栈溢出。不改变生产栈、用例范围或失败判定。
Windows 候选包与标签发布仅在 `Test Rust gateway` 步骤使用相同的测试栈设置；后续正式二进制构建和打包不继承该设置。
Linux 托管 runner 曾在全量 Nextest 编译、尚未运行用例时收到终止信号；该阶段将编译并发限制到 2，并记录可用内存和磁盘空间。普通 `cargo check` 仍使用 4 个编译任务，测试执行并发和全量覆盖不变。

## 2. Feature 线路矩阵与缓存复用

- `tools/plan-gateway-line-matrix.py` 对完整 Git diff 判定是否需要运行 59 条 feature 线路隔离矩阵；仅已知纯 UI/文档变更可跳过矩阵。
- 完整矩阵在独立 Windows job 中均分为 6 片并行（`shard: [0..5]`），显式启用 `CARGO_BUILD_JOBS=4` 与 `lld-link.exe`。
- `Swatinem/rust-cache@v2` 采用按分片稳定的 `shared-key: lines-v2-shard-<n>` 配合 `target/line-matrix`：任意 `.rs` 源码改动仍可命中并恢复全部 600+ 第三方依赖缓存，由 Cargo 自身指纹精确重编变更的 workspace crate。
- `Windows product validation` 保持既有必过检查名称，聚合 `line-plan`、`line-matrix` 与 `windows` 结果；失败、取消或非预期跳过均无法通过。

## 3. 编译、链接与发布打包优化

- **多核与快速链接器**：GitHub 托管 4 核 runner 统一显式设置 `CARGO_BUILD_JOBS=4`（覆盖仓库 `.cargo/config.toml` 面向本地保守兜底的 `jobs = 1`），Windows 统一启用 `lld-link.exe`（并在根 `build.rs` 抑制预编译 BoringSSL 缺失 PDB 的 `LNK4099` 探针告警），Linux 启用 `clang` + `lld`，`Dockerfile` 与 `build-gateway-release.ps1` 统一在保留 ThinLTO 的前提下启用 `codegen-units=16` 并行代码生成。
- **消除重复构建与串行等待**：
  - Python 契约测试在 CI 与标签发布中统一走 `tools/run-python-tests-fast.py --jobs 4`（重任务优先 LPT 并行调度）。
  - 集成测试顶层二进制收敛为 `smoke`、`prebuilt_web_ui_build_contract`、`gemini_web_disabled_execution_contract` 与 7 个 `suite_*.rs` 聚合入口，避免重复链接数百 MB 测试可执行文件。
  - 各工作流在 Cargo 步骤前单次执行 `npm run build:web` 并注入 `GATEWAY_PREBUILT_WEB_UI=1`，`build-windows.yml` 与 `release-tag.yml` 在完成独立 `npm ci` + `audit:prod` 后向 `build-gateway-release.ps1` 传入 `-UseInstalledDependencies`，并共享 `windows-candidate-v2` 全量 crate 缓存，避免在 Windows NTFS 上二次清空重装 `node_modules` 或重复编译 Release 依赖。
  - 安全门禁（`security.yml`、OSV 全锁文件扫描、Gitleaks 历史扫描、不可变 `source_sha` 交接与打包哈希回执校验）保持严格不变。
