# CI 分层、并发编译与打包加速

## 1. 日常 PR / `main` 分层策略

产品 CI 采用参照 Otter `v0.3.2` 的不可变 Git diff 三档测试分层（`tools/plan-gateway-ci-tier.py`）与进程级隔离的 `cargo-nextest`（`.config/nextest.toml` `profile.ci`）：

1. **`skip`（仅文档变更）**：仅修改已知普通文件（`100644`）的 Markdown 文档或 `docs/assets/` 图片时，Windows 与 Linux 产品任务仅运行有效行数检查器、manifest 校验及文档/CI 契约单测，跳过 600+ Rust 依赖编译、前端打包与 Tauri 检查；符号链接、重命名移出源码目录、空 diff 均自动回退至 `full`。
2. **`slim`（有界叶子模块变更）**：Nextest 保留 `smoke`、`prebuilt_web_ui_build_contract` 和变更域的聚合测试及库测试。仅经审查的 UI 文件变更显式限定根库和上述两个集成目标，并执行管理 UI 能力合同；混合变更不用这一目标裁剪。`--no-tests=fail` 拒绝空集合。
3. **`full`（核心或全量回归）**：触及 `Cargo.toml` / `Cargo.lock`、`src/pipeline/`、`src/routing/`、`src/http/`、`src/db/`、`crates/`、`build.rs`、工作流、`tools/` 或未知路径，以及强制推送、每周日定时任务、`Vx.y.z` 标签和手动勾选 `full_tests=true` 时，执行 100% 全量 Nextest 套件加 Cargo doctests。

在 `main` 分支修复 push 上，`tools/ci-previous-failures.py` 会先提取上一提交失败 run 中的精确 Nextest 用例（自动剥离重定向 `Authorization` 头并限制日志体积）做秒级前置重测：前置重测失败立即快速中止，前置重测通过或日志缺失仍继续执行完整的必跑分层门禁。

产品测试和 feature 矩阵的 CI 进程与本地快速测试入口统一使用 `RUST_MIN_STACK=8388608`，避免未优化的进程内联调夹具在测试线程中栈溢出。不改变生产栈、用例范围或失败判定。
Windows 候选包与标签发布仅在 `Test Rust gateway` 步骤使用相同的测试栈设置；后续正式二进制构建和打包不继承该设置。
Linux 托管 runner 曾在全量 Nextest 编译、尚未运行用例时收到终止信号；常规 Nextest 和 doctest 保持 `CARGO_BUILD_JOBS=1`。手动勾选 `benchmark_linux_builds=true` 才会在三个 Linux runner 上运行完整的 1/2/3 分档，记录退出状态、墙钟、可用内存和磁盘空间，不写回实验缓存。普通产品 `cargo check` 仍使用 4 个编译任务。产品测试保存不含 stdout/stderr 的 Nextest JUnit 清单和计时。

## 2. Feature 线路矩阵与缓存复用

- `tools/plan-gateway-line-matrix.py` 以两端 Git 文件模式及不可变树内容判定 `skip` / `targeted` / `full`。仅审过的文档、纯 UI、独立测试和固定 Tauri npm pin 更新能跳过矩阵；后一例外要求脚本、依赖结构、安装钩子与其他锁内容不变，产品和安全扫描仍会运行。
- 已确认的 Search 私有叶子按共同 family feature 选择所有受影响线路；已知 Search manifest 只追加过滤词时可以选择单条线路。定向线路仍运行 Windows 独立 feature 测试，Linux 另跑同 feature 的编译探针而非替代测试。共享源、Windows/Tauri 构建输入、依赖结构、未知路径、异常文件类型或比较失败继续全量。
- 周期执行全量 Windows 线路和产品套件。手动运行可设 `full_tests=true` 和 `full_lines=true` 分别强制全产品和全线路；未传 `line_comparison_base` 时，两者默认全量。`line_comparison_base` 仅用于手动重放当前 SHA 与它的确切祖先间的差异，不影响 push 的判断。
- 完整矩阵在 6 个 Windows job 中并行，使用 `CARGO_BUILD_JOBS=4` 与 `lld-link.exe`。各线路只做一次 Cargo 测试编译，再用该构建的库测试二进制逐项执行原过滤词；编译（含链接）、执行耗时和命中数分开记录。没有产出唯一库测试二进制、任一过滤词零次成功、失败或超时均失败。
- 以 CI #206 的同次 59 条线路耗时为单样本，`tools/gateway-line-shard-overrides.json` 只移动 4 条线路（其余缓存归属不变）；按原耗时重放，最慢分片的线路工作估算由 81m21s 到 73m14s。它不包含队列、缓存、前置安装，也不是新分片实测。
- `Swatinem/rust-cache@v2` 采用按分片稳定的 `shared-key: lines-v2-shard-<n>` 配合 `target/line-matrix`。是否实际命中以 restore 日志为准，Cargo 指纹仍是编译产物可复用的依据。
- `Windows product validation` 保持原检查名称，要求 Windows 产品、前端/worker、线路规划及计划指定的两端线路验证成功；失败、取消、缺失计划或非预期跳过均无法通过。
- 独立 Linux 前端/worker job 跑 Vitest、前端类型检查和 Node worker 合同。Vitest 只将已审过的纯测试放进 `unit-node`，其余留在 `ui-dom`，两者保持隔离。两端 Rust job 仍在本地构建同 SHA 的 UI 资产并检查 Tauri；Windows 暂保留完整 Node worker 合同，直到平台专属行为的覆盖单独对齐。

## 3. 编译、链接与发布打包优化

- **多核与快速链接器**：GitHub 托管 4 核 runner 统一显式设置 `CARGO_BUILD_JOBS=4`（覆盖仓库 `.cargo/config.toml` 面向本地保守兜底的 `jobs = 1`），Windows 统一启用 `lld-link.exe`（并在根 `build.rs` 抑制预编译 BoringSSL 缺失 PDB 的 `LNK4099` 探针告警），Linux 启用 `clang` + `lld`，`Dockerfile` 与 `build-gateway-release.ps1` 统一在保留 ThinLTO 的前提下启用 `codegen-units=16` 并行代码生成。
- **消除重复构建与串行等待**：
  - Python 契约测试在 CI 与标签发布中统一走 `tools/run-python-tests-fast.py --jobs 4`（重任务优先 LPT 并行调度）。
  - 集成测试顶层二进制收敛为 `smoke`、`prebuilt_web_ui_build_contract`、`gemini_web_disabled_execution_contract` 与 7 个 `suite_*.rs` 聚合入口，避免重复链接数百 MB 测试可执行文件。
  - 各工作流在 Cargo 步骤前单次执行 `npm run build:web` 并注入 `GATEWAY_PREBUILT_WEB_UI=1`，`build-windows.yml` 与 `release-tag.yml` 在完成独立 `npm ci` + `audit:prod` 后向 `build-gateway-release.ps1` 传入 `-UseInstalledDependencies`，并共享 `windows-candidate-v2` 全量 crate 缓存，避免在 Windows NTFS 上二次清空重装 `node_modules` 或重复编译 Release 依赖。
  - 安全门禁（`security.yml`、OSV 全锁文件扫描、Gitleaks 历史扫描、不可变 `source_sha` 交接与打包哈希回执校验）保持严格不变。
  - 手动 Windows 候选以同一严格扫描为入口，完整 Windows Nextest 与正式配置编译在独立 runner 并行。编译暂存的 EXE 与 provenance 不是候选包；同一 attempt 的测试与编译均成功后，打包 job 按确切 artifact ID 接收临时输入，按锁重新安装浏览器 worker 的包输入，不跨 runner 传 `node_modules`，重验源指纹和 EXE 哈希，运行包校验后才上传原名候选包。需要重试时选 **Re-run all jobs**。

## 4. Workspace 与独立锁

根 Workspace 显式包含 Gateway、`gateway-core` 和 `gateway-provider-kit`。默认 package 仍是 Gateway；全量产品、Windows 候选和正式发布将成员测试一起纳入 Nextest。Tauri、已有独立锁的构建根和 vendored patch crates 不并入根 Workspace，原锁文件和 OSV 扫描入口保留。

Search family feature 启用 `gateway-provider-kit/search`。协议公开函数、账号/线路 feature 判定及请求计划留在根包；wire payload 转换和 Jina Reader 输入合同由子包负责，不依赖根运行时或账号类型。未将 AWS S3 客户端从默认能力中移除。

Gemini Web/Canvas 的文档 envelope 准入，以及 OpenAI 兼容 JSON 对话回复的结构/usage 校验归入 `gateway-provider-kit`。根包保留 MIME/限额协调、传输、canonical 转换、错误映射和原有产品合同测试入口。迁移不改变任何线路 feature 或锁文件。

## 5. 回归入口与覆盖归属

| 需要验证的行为 | 测试入口 |
| --- | --- |
| 路由方法、状态码、响应内容与 `x-request-id` | `cargo nextest run --locked --test smoke`。需要进程启动与二进制证据时，另用 Windows 候选验证的原生 runtime smoke；两者不是替代关系。 |
| Web 资源预制及开发构建的输入合同 | `cargo nextest run --locked --test prebuilt_web_ui_build_contract`。测试调用 `gateway-embedded-ui` 的实际准备实现，不再维护根构建脚本副本。 |
| 新控制台的弹窗、焦点、窄屏交互与复制值 | `pool-card-ui.yml` 驱动 Chromium 和真实 Web 构建，管理 API 使用夹具；Vitest 补组件状态、边界输入和取消路径。 |
| 新控制台的配置保存、真实路由、修订归档与刷新 | Windows 本地 `.\tools\run-gateway-console-live-e2e.ps1 -CargoProfile devtest -Project desktop-chromium`；移动尺寸用 `-Project mobile-chromium`。使用独立 Gateway、Redis 容器和 loopback 合成上游，不依赖日用实例或付费账号。`-UseBuiltGateway` 仅在确认同一检出的二进制和 Web 快照未变时用于复测。 |
| 发布包和 Windows 原生运行 | 保留独立包完整性、桌面与 headless 运行门禁，前端 mock 或本地 live 测试不能替代。 |

裁剪用例时，先确认相同的生产入口、触发条件与可观察断言都仍有归属。不同 feature、鉴权失败、取消边界、协议形态或持久化后端，即使测试函数同形，也不按重复删除。根 Workspace 的执行回执不覆盖独立 Tauri、`gateway-local-data`、`gateway-copilot-runtime` 或独立传输 crate；要验证这些测试，须用各自的 `Cargo.toml` 入口。
