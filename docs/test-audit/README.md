# Gateway 测试逐例审阅

审阅起点：`c4a385c569afc0b2c71af29a4cea0fa97e02c51d`。起点的本地 `main` 与远端 `main` 一致。此前的覆盖收敛提交 `b6ebf267` 是参考，不计作本轮逐例审阅。

## 范围与完成条件

- 以 Git 跟踪源码和实际 runner 注册结果交叉盘点。Rust 包含根 Workspace 库、二进制、聚合集成、doctest，以及 Tauri、独立 Cargo 包和按线路/平台条件注册的用例；不能仅以默认 Nextest 清单为分母。
- 前端包含 Vitest 的 `unit-node`/`ui-dom`，以及 Playwright 模拟 API 和独立真实 Gateway 两类。每个源码用例审一次，参数化分支均需看；不同项目运行实例分别记验证结果。
- Node 和 Python 包含每条注册用例；同一用例的 subtest、负路径、超时、平台分支一并核对。独立 PowerShell、发布烟测及仓库内独立 runner 另记。历史运行产物、第三方原样资产、测试辅助实现不计为测试用例。
- 逐例记录保留、更新、合并或退役和理由。合并或退役必须能指出替代测试或说明被测契约已废止；隔离外部依赖、ignored、条件分支不能因默认不跑而忽略。未修改的结果不伪装成已验证的改动。
- 交付前用实际 runner 与台账对账，复核未落单用例、替代覆盖、可运行分支和未执行项目；检查作用域后提交推送。以推送后的精确 SHA 运行 GitHub `Release Tag` 的 `rehearsal=true`，同时验编译和最终演练结果。失败需定位、修复并以新 SHA 重跑；不创建发布标签，不把演练发布为正式 Release。

## 逐例记录与优化

| 入口 | 已核实的盘点证据 | 逐例记录 |
| --- | --- | --- |
| Python `unittest` | 起点 82 个模块、447 个用例，loader 无错误、无重复 ID | [Python](python.md) |
| Playwright | 起点 6 个 spec、8 个源码用例；桌面和移动各注册 8，默认模式分别跳过 2 个 live | [浏览器端到端](playwright.md) |
| Vitest | 基线清单输出 3196 个实例（`unit-node` 81、`ui-dom` 3115），来自 480 个列出用例的文件；Perplexity 显式导出和 Web Session 私样本按独立条件登记 | [桌面前端](vitest.md) |
| Node `node:test` | CI 的 `scripts/tests/*.test.mjs` 有 296 个跟踪文件；其中存在循环注册，不按文件数计用例 | [Node](node.md) |
| Rust | 审阅清单登记 8466 项：根库 6899（其中 120 ignored），其余 1567（集成 1407、bin 7、`gateway-core` 143、`gateway-provider-kit` 10）。清单反映了已开始的合并，不是纯起点快照；根库用例编号逐项与断言对账。互斥 feature 的登记见 Rust 分表；静态找到一个 `rust,ignore` 围栏，未运行 rustdoc 枚举 | [Rust](rust.md) |
| Tauri Cargo | 主 Workspace 显式排除 `apps/desktop/src-tauri`；独立登记 59 个用例，含 7 个仅在 Windows 注册的用例。CI 的 `cargo check` 不算通过 | [独立入口与浏览器](case-notes/browser-and-standalone.md) |
| 其他独立 Cargo 包 | 六个包登记 83 个自有显式用例，包含 9 个 Copilot `test-fixture` 用例；排除固定 vendor 资产 | [独立入口与浏览器](case-notes/browser-and-standalone.md) |
| PowerShell / 发布 smoke | `tests/powershell/test-console-live-functions.ps1` 和 `test-release-candidate-runtime.ps1` 从 Python 调用，不重复计；integrity-only、dry-run、ListOnly 与运行烟测拆分 | [独立入口与浏览器](case-notes/browser-and-standalone.md) |
| glob 外单测 | 图标 Node、Cursor SDK Node、Luma 显式本机 Chromium、8 个 packaged Python fixture 模块分别计，不能并入默认运行通过数 | [独立入口与浏览器](case-notes/browser-and-standalone.md) |

**详细断言索引**：[Node](case-notes/node.md) · [Python](case-notes/python.md) · [Vitest](case-notes/vitest.md) · [Rust 集成与子库](case-notes/rust-integration-and-crates.md) · Rust 根库 [1](case-notes/rust-root-1.md) / [2](case-notes/rust-root-2.md) / [3](case-notes/rust-root-3.md) / [4](case-notes/rust-root-4.md)。根库编号可在 [Nextest 用例名索引](case-notes/rust-root-index.tsv) 消歧。

子表用测试基线文件名和定义行定位，同名或参数化实例另加参数。详细索引记录静态断言和候选，不是测试执行日志；以子表中「已更新」「已合并」「已退役」和 Git diff 为准。未跑真实外部依赖的分支单独列出，不折算通过。

## 本地运行结果

| 检查 | 实际结果与边界 |
| --- | --- |
| Node 主 glob | 2763 项，2752 通过、11 跳过、0 失败；之后加强的 Gemini 浏览器池主文件另定向 5/5。 |
| Vitest 默认项目 | 477 文件通过、1 跳过；3176 项通过、2 跳过。之后修正会话轮换与设置页 HTTP 夹具，两文件 8/8，`tsc --noEmit` 通过。 |
| Playwright Chromium | Desktop 和 mobile 的 mock 12/12，真实浏览器但 mock API；四个 live 项未绕过祖先 `.env` guard。 |
| Python | `unittest discover` 442 项：437 通过、5 跳过、0 失败；Release 同入口 `run-python-tests-fast.py --jobs 4` 为 82/82 模块通过。使用锁定的 `jsonschema`；原 Git 失败由同进程环境夹具污染触发，改用模块局部夹具后，28 条定向和随后执行的 `git init` 通过。 |
| Rust Workspace（`runtime-defaults`，不含 `management-ui`） | 首轮 Nextest 8230 项：8228 通过、2 失败，另有 226 跳过。SenseNova 夹具在绑定回环端口时报 `WSAENOBUFS`（Windows 10055），原二进制单例连续 3 次通过；备份往返同二进制短临时路径通过，97 字符临时路径复现 HTTP 400，已缩短测试自建目录并保留真实 SQLite/WAL 往返。 |
| Rust 收口定向 | 新构建的备份往返在原 97 字符路径下通过，`gateway-core` 阻断短路和 `gateway-provider-kit` SSE 帧测试也各 1/1。根库重链接遇到本机旧 `.exe` 的 `permission denied`，这次未把未运行的根库新用例计作通过；由 GitHub Release 的默认 feature 回归再验证。 |
| Luma Redis | 隔离容器，精确 ignored 目标 1/1，容器已停止；没有使用现有服务数据库。Luma PostgreSQL 镜像未具备，不计通过。 |
| 独立入口 | 图标 3/3，另在无浏览器路径时以精确过滤验证纯 ICO 用例 1/1；Cursor metadata 9/9、Luma Chromium loopback 4/4、packaged-provider Python 夹具 32/32、桌面更新包合成输入 5/5。未运行原生桌面点按或真实服务商请求。 |
