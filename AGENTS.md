# Gateway Repository Instructions

适用于本独立仓库及子目录。开发前读 `README.md`、`ARCHITECTURE.md`、下列相关权威文档及所属协议/安全/测试/发布合同。挂载于 Neuro 时，公共扩展规范见 `../docs/DEVELOPMENT_STANDARD.md`；独立检出仍遵守本文件。

## 范围与证据
- Gateway 负责服务商路由、协议、凭证、管理 API、运行 worker、桌面控制台及打包；不搬入 Platform、Loom、Otter、Talk、Tea 实现来规避跨项目合同。
- 服务商开发遵循 [`docs/development-mode.md`](docs/development-mode.md) 和 [`docs/providers/roadmap.md`](docs/providers/roadmap.md)，区分「服务商 → 产品 → 接入渠道 → 能力」，按聊天/编码/专项场景验收。
- 证据只用 `仅登记 / 已实现未实测 / 真实请求通过 / 已部署并复验 / 资格受阻`，不伪造能力或用量。每个复杂服务商最多一份现行合同，不向 `docs/progress/`、`docs/status/`、`docs/plan/` 追加日常微切片日志。

## VPS 部署
- 部署或升级公网 VPS 前读 [VPS 与 Nginx 部署手册](deploy/vps-nginx.md)。只开放确认支持的 API 路径，保留会话、缓存和续接信息，验收鉴权、流式与回滚；不要公开管理入口或提交真实环境与凭据。

## 手测与正式发布
- 普通“编译、EXE、出包、release 包”默认 devtest；仅明确要求正式发布/最终交付/正式 Release 流程时走正式脚本。本节优先于旧技能中每次变更跑完整发布的要求。
- 手测用 `tools/package-gateway-devtest.ps1`，仅构建用 `tools/build-gateway-devtest.ps1`；默认 desktop，支持 `-Edition api|web|desktop`。`devtest` profile 为 opt-level 1、无 LTO、增量，默认最多 6 jobs，可用 `-Jobs` 调整，不无故单任务或未经资源评估占满核心。
- 依赖锁定，不自动升级/重装；复用由 Cargo 指纹判断，不凭时间戳复制旧 EXE。不修改运行实例、凭证或数据库，不自动创建便携 `.ng`；保留旧包、不覆盖同版本目录。
- 手测目录以 `gateway-devtest-` 开头，manifest/构建凭据标 `buildKind=devtest`；与正式产物分开，禁止改名或伪造凭据充当正式包。
- 日常只做相关定向检查及包完整性检查，不重复全量回归、付费上游调用或正式安全审计。首次/启动流程改动补隔离启动验证。仅 devtest 允许构建及打包阶段源码指纹变化，告警并记录差异后继续；编译失败、凭据损坏、包类型不符或产物哈希错误仍阻止交付。
- 正式流程保留 `tools/build-gateway-release.ps1`、`tools/package-gateway-release.ps1` 的严格门禁。交付报告包类型、路径、已过/未做检查；冷热构建分别计时，不无实测承诺提速。细节见 [`docs/devtest-build.md`](docs/devtest-build.md)。

## 实现与构建纪律
- 复用 `crates/gateway-core`（错误/限流/重试/凭据）、`gateway-embedded-ui`（前端嵌入）、`gateway-provider-kit`（声明式服务商/有界 SSE）与 `apps/desktop/src/features/console/declarativeProviderSpec.ts`，不散落重复样板。契约测试归 `tests/suite_*.rs`，不新增零散顶层测试二进制。
- 样板/调用点批读、独立检索同轮并发。复杂服务商涉及 4+ 模块/协议目录/外部 SDK，或跨服务商盘点时，同轮派 3–4 个只读 `default` 子代理，`fork_turns="none"` 分片预研。
- 先按 150–500 有效行规划职责，再用原生 `apply_patch` 整批实现获准整卡的后端、数据库、前端与测试；不对普通局部编辑使用 FastCtx `replace` 或 PowerShell 切片脚本。
- 复用全局 `CARGO_INCREMENTAL=1`、`CARGO_BUILD_JOBS=6`、`lld-link`、`debug=0`、build-override opt-level 3。主 `target/` 单写者；另一仓库重编或内存紧张时降至 3 jobs，不在 `linshi` 新建空 `CARGO_TARGET_DIR`。
- `exec_command` 显式 `yield_time_ms=30000, login=false`；后台期间预审下一批，`write_stdin` 等待 60000–120000ms，不短轮询空等。
- 不在主缓存来回切换 `line-<provider>` / `runtime-defaults` 或临时 debug 配置；单线隔离编译只在里程碑做一次探针，不先 `cargo check --tests` 后零改动测试重编。

### 验证入口（按改动选取，不全跑）
| 阶段 | 命令 / 约束 |
| --- | --- |
| 子库快检 | `cargo check -p gateway-core` / `cargo check -p gateway-provider-kit` |
| Rust 中间类型检查 | `npm run check:rust:fast --prefix scripts`，独立 `target/nightly-check`、6 线程，不污染 stable |
| 行数内循环 | `npm run check:effective-lines:fast --prefix scripts` |
| 定向测试 | `npm run test:rust:fast --prefix scripts -- "<expr>"`，或 `cargo nextest run --locked --offline --lib --no-default-features --features runtime-defaults -E "test(<filter>)"` |
| 无源码变化复验 | `npm run test:rust:retest --prefix scripts -- "<substring>"` |
| Rust 格式化 | 迭代 `rustfmt --edition 2021 --config skip_children=true <文件>`；里程碑 `cargo fmt --all --check` |
| 收口 | 相关测试/直接依赖类型检查、`git diff --check` 与 scoped diff；权威行数门禁见下节 |

普通对话及 `/goal` 都按整张获准服务商卡收口：认证、协议、媒体/推理、持久化生命周期、计费归属及单测等非账号代码切片完成并过源码级 nextest 后，才执行一次 devtest 打包、一次权威行数检查、一次汇总回执。纯后端用 `-Edition api`，涉及前端用 desktop；不每改 100–200 行就提前结束回合、重写台账、反复跑门禁/打包或点击 WebView2。运行时/发布工作执行相关文档的包/运行时门禁；纯文档治理不构建假发布包。

## 有效代码行与历史债务
- 目标约 150 行，优选 100–250；251–500 仅限单一职责。新增/修改的 501–700 行文件须有 `scripts/effective-code-lines-exceptions.json` 精确、未过期、独立批准且有保护测试的例外；新增/拆出文件 >700 必拆，>1500 无豁免。
- 有效行不计空行、纯注释及纯注释多行区域；代码夹行内注释仍计入。手写生产代码、测试、脚本、样式均受控；生成/不可变第三方仅按显式政策排除。禁止靠压行、扩展名、字符串、注释、生成标记或 `common/utils/helpers` 堆放规避。
- 机器权威为 `scripts/effective-code-lines{,-lexer,-runtime-artifacts}.mjs` 与 `scripts/effective-code-lines-policy.json`、`scripts/effective-code-lines-baseline.json`、`scripts/effective-code-lines-exceptions.json`；更严本地/CI 门禁优先。细节见 [`docs/effective-code-lines.md`](docs/effective-code-lines.md)。
- 正常门禁是 adoption-baseline `ratchet`；拒绝新增超标文件及基线 >700 文件增长。`strict` 是迁移收口审计，债务存在时仍失败；精确哈希绑定的不可变运行资源单列。不得重生成 baseline 让普通任务变绿。
- 历史债务仅保护原内容，不保护新增职责/类型/函数。无关任务无需重构全部旧债；新增职责落合规模块、旧大文件仅接线。>700 文件可原位做窄 correctness/security/compatibility/wiring 修复但不得增长，须报前后有效行及理由；原先 ≤700 不得越界，明确重构的新/迁移结果全部 ≤700。
- 设计前量测并核更严政策；按职责、依赖方向、状态及资源生命周期拆分。用定向测试护行为，注释说明非显然的不变量、信任边界、并发、取消、清理及性能权衡。
- 新增/实质改动审查输入/认证/秘密、注入/路径穿越、内存/队列边界、任务/句柄/进程清理、阻塞、分配/复制、并发及复杂度。
- 整卡/里程碑仅一次 `npm run check:effective-lines --prefix scripts`；只有 checker/lexer/runtime matcher/policy/baseline/exceptions 改动时才跑 `npm run test:effective-lines --prefix scripts`。

## 本地数据与凭证兼容
- 两个 EXE 共用 gateway-local-data：已有 EXE 邻接 `.ng` 优先于用户 home/.ng，不按 cwd 推导、不隐式创建便携目录。凭证、状态、运行对象和桌面设置在版本化交付包外，保留显式 server/Docker 存储配置。
- 加性修改采用兼容 reader、可选字段及默认值，不升存储版本或重写已有库。不可避免的破坏变更须同包迁移、注册 startup owner，在读写者启动前执行，留恢复副本、可崩溃重试，拒绝不兼容并发实例/更新存储格式。
- 验证旧格式、secret/ID 保全、重复启动及中断恢复；正常升级不让用户改库或跑 SQL，服务器迁移另审设计。遵循 [`docs/local-data-storage.md`](docs/local-data-storage.md)，禁止发布真实 `.ng` 或凭证。
