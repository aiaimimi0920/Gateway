# Gateway CI 编译终极优化方案

状态：待实施。基线：2026 年 12 月 5 日，`main` 的 `e18f6827cf3168a064001f657ae529e835245df9`。本方案合并 Antigravity 的工作流、测试、缓存和拆包设计，以及 GitHub Actions 实测和关键路径分析。它是一个完整改造方案，不是已完成的发布回执。

## 1. 已授权的实施边界

1. **允许直推 `main`，不经过 PR；必要时允许强制推送。** 能用普通 fast-forward push 就不用强推；确需覆盖历史时，只对已核实的 `refs/heads/main` 使用带远端预期旧 SHA 的 `--force-with-lease`。推送前记录远端旧 SHA 和可恢复的备份引用；如果远端移动或 GitHub 保护拒绝更新，停止并重新核对，不退回裸 `--force`，不擅改保护规则，不移动发布标签或覆盖其他分支。
2. **允许改造当前编译结构。** 可以调整 job 拓扑、runner、Cargo 编译目标、缓存、feature、测试入口和 workspace 子库边界。保留 Gateway 的公开接口、默认能力、包类型和数据兼容契约；性能收益不能靠静默少编、少测或少交付来实现。
3. **允许停用、合并或删除冗余 GitHub Actions。** 可以直接移除不必要的触发器、job、步骤或工作流文件。删除前确认替代检查已真实运行，并核对 required checks、rulesets、可复用调用者、徽章、产物消费者与手动入口；不把唯一的安全、发布或平台覆盖误当冗余。

整项改造在同一推进周期收口，但按可独立回退的阶段落地。尤其不把第一次推送变成「一次性搬迁数千文件 + 改门禁 + 改发布」：每阶段必须有可观察结果，最终再做一套完整收口验收。写方案不等同于开始改 CI、执行推送或发布。

## 2. 已核实的基线与优化目标

| 口径 | 基线 | 结论 |
|---|---:|---|
| [`CI #206`](https://github.com/aiaimimi0920/Gateway/actions/runs/47466351590) | **83 分 56 秒** | 最慢 Windows feature 分片约 **84 分钟**；独立 Windows 产品测试约 **59 分钟**，Linux 约 **51 分钟**。上一次样本 [`CI #204`](https://github.com/aiaimimi0920/Gateway/actions/runs/47390729672) 约 **100 分钟**。 |
| [`Build Windows #155`](https://github.com/aiaimimi0920/Gateway/actions/runs/47466351614) | **73 分 25 秒** | Rust 测试 **37 分 03 秒**、Release 二进制构建 **29 分 55 秒**，串行执行；打包与完整性验证合计 **26 秒**。已上传 Windows 候选包，不能把它当正式 `Release Tag` 的计时。 |
| [`CodeQL #171`](https://github.com/aiaimimi0920/Gateway/actions/runs/47466351576) | **64 分 39 秒** | Rust job **64 分 34 秒**，独立于产品 CI；只缩短产品 CI 不保证所有工作流更早结束。 |
| [`Docker #198`](https://github.com/aiaimimi0920/Gateway/actions/runs/47466351584) | **20 分 24 秒** | 第一次 Buildx 验证构建约 **18 分钟**；第二次 Buildx 推送步约 **10 秒**。改成同一镜像验证后晋级主要是为了避免验证对象和发布对象不一致，并非本轮提速主线。 |

同一 checkout 有 **3,791 个**受 Git 跟踪的 `src/**/*.rs`、**10 个**顶层集成测试入口。现有 **59 条**线路清单包含 **131 个**过滤词，意味着现有脚本在全量时调用 `cargo test` 131 次，**不等于完整编译 131 次**。不要把它们或另案的物理行数写成门禁常量。

`4845d4fd..e18f6827` 只改了桌面 `package.json`、桌面 npm 锁和 `scripts/tests/security-ci-policy.test.mjs`；本地重放确认产品测试选择 `full`，当前线路规划器也会跑全矩阵。这能解释为什么桌面依赖修复仍要等服务商线路，但不能据此把整个 `apps/desktop/` 简单列入白名单。

**第一阶段目标**：对可证明与 Rust feature 无关的改动，移除约 84 分钟的矩阵关键路径；按 #206 同次运行回放，若其余 job 不变，产品 CI 约 **59 分钟**，只是估算。**最终目标**：分别缩短日常反馈、手动候选包、全矩阵、正式发布四条路径；一并降低总 runner 分钟。原案的「6–14 分钟」「降 85%+」「单线秒级」只作为待实验假设，不能当承诺或通过门槛。

## 3. 目标工作流

| 入口 | 默认执行 | 不再默认执行 / 保留的替代入口 |
|---|---|---|
| `main` 直推 / 可选 PR | 有界产品检查、适用的 Win/Linux 契约、按变更范围的线路验证与 CodeQL、独立 Security；Docker 暂保留既有镜像交付语义。 | **取消 `Build Windows` 的 `push: main` 自动候选构建。** 不再为每次推送生成 Windows 候选包；README 徽章、使用说明和下载方式同步调整。 |
| 手动 Windows 候选包 | 保留 `workflow_dispatch`，`scan_only=false` 才出包。候选编译与同版本测试并行；独立严格安全、测试和包校验全部通过后才上传。 | `scan_only=true` 和 PR 的重复安全扫描若已有等价入口且没有消费者，合并到独立 Security；否则保留轻量入口。只有该工作流的手动出包能力被等价迁移后，才可删除整个文件。 |
| 周期 / 手动全量 | 全量产品测试和 59 条线路基线全覆盖；CodeQL 全语言。定期保留 Windows 全线路运行，不用 Linux 结果冒充 Windows 隔离证据。 | 手动参数应让全量意图可见、可复验；`full_tests` / `full_lines` 的含义及组合写入 summary。 |
| 正式 `Vx.y.z` 发布 | 保留 `Release Tag` 严格链路、标签与 `main` 祖先校验、同 SHA 安全扫描、生产依赖审计、完整测试、正式 Windows 包与完整性/启动校验、确定性 ZIP 与 SHA-256。发布前再次解析标签。 | 不消费 `devtest` 当正式包；不凭旧工作流绿灯、旧矩阵回执或旧产物放行新提交。若有覆盖迁移，在当前 SHA 上取得所需平台证据或重跑。 |

### 可以移除什么

- **第一批**：`Build Windows` 的 `main` 自动触发；CI 中两端重复的纯前端/可移植 Node 测试（迁入独立 job 后删除）；任意临时或历史 workflow 的重复入口在依赖清点后再停用。不能用停掉 workflow 来替代停掉一个昂贵触发器。
- **证明等价后**：`Build Windows` 重复的 PR 扫描与重复 Nextest；产品 CI 确认零用例后的 doctest 调度；被同一编译图覆盖的 `cargo check` 目标；Docker 验证后的第二次 Buildx 调用；`pool-card-ui.yml` 可并入浏览器验证 job，但须保留真实 Chromium 交互、截图与失败 trace，不能用 Vitest 替换。
- **不列为冗余**：`security.yml` 的安全报告所有权、`osv-scan.yml` 的唯一可复用锁文件扫描、`Release Tag` 的独立严格门禁、Rust/JS/Actions CodeQL 的必要语言覆盖、Windows 专属契约。独立 Security 和严格发布调用目前不等价，不能只凭独立 Security workflow 成功就跳过严格扫描。

## 4. 实施顺序

### A. 先减少不需要运行的工作，并拆开串行链路

1. **记录前后对照**：按 run ID / SHA 记录队列等待、job 墙钟、runner 分钟、最慢线路、缓存 restore/save 与大小、测试清单、产物/checksum。耗时长的步骤先把编译、链接和执行分开计时，不能把 `Test Rust gateway` 整段都报成编译。
2. **线路规划 `skip / targeted / full`**：保留 `run_matrix` 或兼容迁移；先做严格白名单，再接入 `manifest → 路径 → LineId` 的映射。仅对明确的文档、纯 UI、无构建影响脚本或测试夹具跳过；桌面锁或 `package.json` 只允许经字段与构建影响验证的窄例外，并仍执行前端及安全锁扫描。经确认的私有 leaf 变更选择所有受影响线路；共享 feature、跨线注册、构建脚本/Cargo/工作流、未知路径、缺历史、异常文件类型或比较失败统一 `full`。重命名同时考虑旧路径与新路径，共享依赖无法确定时不降档。
3. **Linux 定向、Windows 保底**：对可移植线路先并行试跑 Linux `cargo check --lib --locked --no-default-features --features <exact-features>`；它只能证明编译，不能代替线路测试。选中线路仍按变更风险执行原有契约；涉及 Windows、原生工具链、浏览器/系统差异时在 Windows 上执行对应探针。核心变更、定时和手动全量保留 Windows 测试，直到平台覆盖对照证明可以等价迁移。迁移前验证 OpenSSL/BoringSSL 隔离，证明线路不消费嵌入 UI 或 Node worker 后才移除 npm 初始化。
4. **独立 `frontend-and-workers`**：把通用 Vitest、前端类型检查及可移植 worker 测试从 Windows/Linux Rust job 拆出并行，仅运行一次；保留平台专属 worker/Python/Tauri 检查，不能按扩展名直接假定可移植。Rust 编译需要相同预构建 UI 的 job 本地重建（#206 构建本身仅数秒），或使用同 SHA 且校验哈希的产物，不因共享前端测试把 Rust job 重新串行化。
5. **移除自动候选构建，手动链路并行**：先列出现有产物消费者，切换到手动入口。候选 Rust 测试只有在 SHA、runner/target、features、profile、套件清单及嵌入资源一致时才与产品 CI 去重；`slim` 绿灯不替代全量。编译与测试可在同一受控流程并行执行；最终上传同时依赖严格安全、测试和包验证。
6. **汇总门禁不假绿**：保持 `Windows product validation` 等现有必过检查名直到迁移完成；汇总 job 必须拒绝计划缺失/失败、必跑 job 失败/取消/非预期跳过，只接受计划明确允许的跳过。CodeQL 的语言覆盖也需先核对 GitHub 保护设置。

### B. 让必须跑的全量检查变快

1. **矩阵一次构建、多过滤词**：同一线路或完全相同的编译配置，只用 `cargo test --no-run --message-format=json` 构建一次；按 package/target/test/profile 解析测试二进制，逐条执行既有过滤词并保留原执行语义。缺二进制、任一 filter 零命中、失败或超时均使 job 失败。不同 feature 集合不能合并来假装通过隔离。用收集到的各线路耗时平衡六个 shard，同时保证每条线路恰好分配一次，并保留缓存稳定性对照。
2. **Rust 测试提速**：按 Nextest 耗时而非按搜索到的 `sleep` 数量取样。纯 Tokio 定时器用虚拟时钟；等待后台状态用 `Notify`、事件或 `oneshot`；保留真实 I/O、真实时钟、重启恢复边界的代表性契约。同构渠道转为表驱动测试时，公共协议仍保留真实 loopback 合同和渠道差异用例。PoW/Argon2 只缩短明确注入的测试路径，不改变生产参数、真实强度测试或超时覆盖。
3. **前端、Python、Node**：Vitest 分 `unit-node` 与 `ui-dom`，按实际 DOM 和全局状态依赖分类；初始保持隔离，证明无串扰后才试 `isolate: false`。只替换不需要逐键语义的交互；保留键盘、焦点和输入事件的真实测试。Python 静态用例合并进程、重型测试仍隔离，前后对照测试数量与失败传播；Node 并发以无全局副作用为前提。
4. **删除空跑与双重编译**：实际确认各 workspace 包的 rustdoc 测试库存后，才移除零用例目标的常规 doctest 调度；不要永久关闭未来有效用例的检测。对比 Cargo/Nextest 目标集合后，仅删除确已覆盖的 `cargo check --bins --examples` 部分；独有的 examples、Tauri、doctest 仍单独检查。
5. **扩大产品 `slim` 的有效覆盖**：以 `tools/plan-gateway-ci-tier.py` 为入口，给高频 leaf 和新子包绑定核心 smoke、实际目标与对应集成套件，验证过滤器不空跑。单纯加 Nextest 过滤词不等于少编译；必要时显式限定 `-p`、`--lib` 或 `--test` 并比对测试清单。公开入口、共享子库、构建与未知改动仍用 `full`。

### C. 缓存、CodeQL 与 Docker：按实测取舍

1. **缓存/并发 A/B**：以现有 `Swatinem/rust-cache`、`lld-link` 和 `debug = 0` 为基线；可在单一矩阵分片试 `sccache`，明确第三方依赖与 `target` 缓存职责，记录缓存命中与不可缓存原因、传输和容量，不假设大链接可被缓存。Linux 的单编译任务限制有历史资源风险，先在相同 runner 测 `1 → 2 → 3`，比较峰值内存、磁盘、OOM 和耗时；不能单凭本机核数取消限制。只在实际存在且可测获益时启用 Cargo pipelining 或追加 `/DEBUG:NONE`。保留 `RUST_MIN_STACK=8388608` 直至栈回归有等价证据；不把测试参数扩散到正式产物。正式 Release 的 ThinLTO 和当前 CGU 策略不作为首轮提速项。
2. **CodeQL 按语言判定变更**：路径映射包含 Rust/Cargo/构建输入、依赖/生成配置和分析工作流；比较失败、工作流/分析配置变更、定时和手动运行维持全语言。先保留 `security-extended`，不为了缩短耗时降低查询覆盖。若 ruleset 或 Code Scanning 要求每个 SHA 提供 Rust 分析，保留该语言运行，不把 `skipped` 当有效报告。保留按语言独立的队列和报告上传。
3. **Docker 一次构建、验证后晋级**：比较发布标签、OCI labels、平台和 manifest 后，优先把已通过 stack 验证的同一镜像晋级；必要时先保留双 Buildx 调用并用 digest/构建配置证明同源。仅严格扫描、生产依赖审计、stack 验证通过后允许写 GHCR；PR 继续只验证。文档改动是否跳过镜像构建另看 `latest` / `sha-*` 下游依赖，不能静默改变该交付契约。

### D. Workspace 与依赖结构：解决重复编译的根因

1. **先画实际依赖 DAG 与锁清单**：根包保留 gateway 二进制、运行时、路由、状态、鉴权、管理与组装。扩展已有 `gateway-core` / `gateway-provider-kit` 优先；只有多个协议族确需共享无状态契约时才新增 `gateway-types`，不得把 `AppState`、数据库池或根包反向引用塞入底层。现有 **8 份**受跟踪的 `Cargo.lock`，`gateway-sqlx` 本身没有独立锁；按 `cargo metadata --locked` 逐一确认 workspace 成员、独立包和实际扫描所有者，不能用 `crates/*` 一次吞并。
2. **按协议族垂直切分**：不把整个 `protocol` 与 `upstream` 横拆为两个互相依赖的 crate。先用 Search 族作为最小实证，成对迁移协议实现、上游适配与内联测试；再按实际依赖拓扑推进 OpenAI 兼容、Cloud、Google、Web/Media，原案的五族作为规划分组，不强行按名单或搬迁行数切分。根包用显式重导出保持公共路径，已有聚合测试入口不扩散。
3. **编译图要真的变小**：在真实消费者和 `cargo tree -e features` 证据下，把 `aws-sdk-s3`、媒体编解码、原生 WebSocket 等重依赖门控到实际能力；保留 API/Web/Desktop 默认行为与 `runtime-defaults` 的能力集合。不通过 feature 并集掩盖单线隔离；至少证明一个不相关 root 源码变更不会重编已抽离的代表性子库，并对比单线、全量及 Release 时间。
4. **逐族迁移门禁**：按族比对 API、路由/配置序列化、feature 与测试清单，验证 Win/Linux 且保持发布产物契约；依赖锁有调整就同步 OSV 扫描覆盖、Dependabot、审核规则和有效行数治理。新文件优先 100–250 有效行、原则上不超过 500；根包/子包职责单向，避免把巨石原样搬到新的 crate。完整五族不是跳过证据的理由：如有边界不成立，保留旧路径并在收口列出实测原因与未迁移项。

## 5. 验收、推送与回退

- **本地合同**：同步 `security-ci-policy.test.mjs`、`security-release-gates.test.mjs`、`development-quality.test.mjs`、`test_gateway_standalone_ci*.py`、`test_verify_gateway_line_*.py`、`test_gateway_ci_tier_and_preflight.py`、桌面和 Docker 合同测试中受影响的真实契约；将「恰好出现两次某条命令」等实现断言迁为覆盖、权限和失败传播断言。新增外部 action 锁 40 位 SHA。最终执行契约 Node/Python 测试、前端测试/typecheck/构建、子包定向及全量 Nextest、格式与有效行数检查、`git diff --check`。
- **负例必须真失败**：未知变更不能跳矩阵；漏线、重复线和零命中过滤词不能过关；缺失/过期/跨 SHA 的回执、失败/取消的必跑 job、扫描未通过、包 checksum 错误、Docker smoke 失败，均不得上传可交付候选包、发布到 GHCR 或发 GitHub Release。安全回执与产物只从同一受信链路接收，不能从不可信 PR 或用模糊工件名兜底。
- **远端覆盖证据**：至少验证纯文档、纯 UI、桌面依赖/构建钩子、单线路、共享 Rust/Cargo、Windows 专属、手动候选、全矩阵与标签发布链路。正式发布链路可在无写权限的演练中跑到 publish guard，不为压测移动标签、发生产包或切换实例；标注未执行的正式发布步骤。
- **性能收据**：同类输入、同 runner 和可比缓存条件下分别记录冷/热多轮结果。报告日常首个必过结果、产品 CI、所有工作流、手动拿包、全矩阵与发布链路的独立耗时，另列 runner 分钟、缓存代价、覆盖清单和失败率；先看中位数和最慢分片，样本足够再报告尾延迟。不要把删除一个任务后下降的总时长冒充该任务编译提速。
- **无 PR 推送顺序**：先核对 checkout、他人改动、`origin/main` 和 GitHub 保护；限定提交范围，保存可恢复旧引用。优先普通直推；只在必须重写时按第 1 节执行 lease 强推。推后核验远端 SHA、触发的检查、预期未触发的 workflow 和产物 lineage。发现错误优先用新提交回退相应阶段，恢复旧触发器/聚合关系；如需再次强推，重新核对 lease，不覆盖他人推进，不改标签。

**推荐落地路径：先做 A 让普通提交退出不必要的重型链路，B/C 解决必须跑的检查，D 逐族消除根包重复编译。** A–D 任一阶段未过门禁时保留旧路径，不以跳过、缺失报告或零测试换绿灯。全部收口后，将真实配置更新到 [CI 验证文档](ci-validation.md) 与[安全发布门禁文档](security-release-gates.md)，将本方案更新为有回执的完成状态。
