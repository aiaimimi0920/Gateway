# Python 逐例审阅

位置是 `tests/python/` 下的基线定义。此表截至本批，只记录已核实的子集。

## 夹具隔离

- `test_cursor_managed_egress.py:45,62`：保持离线行为断言，不直接清空真实进程环境；`main()` 的清理仍对替身环境有正向断言。首跑中，Windows Git 夹具在这个模块运行后报 `fatal: unable to parse command-line config`，与测试中的空环境值无法正确恢复有关，不是目录名长度。改后同进程复验原始环境下 `git init` 成功。
- `test_gateway_standalone_ci_plan.py:161`、`test_gateway_standalone_ci_codeql.py:73`、`test_gateway_standalone_powershell_environment.py:29`：环境只注入所属模块，不修改整个 Python 进程的 `os.environ`。四个模块合跑 28/28。

## 已落盘的优化

- `test_gateway_desktop_ui_contract.py`：退役两个锁定旧内部 Rust/TS 文件位置的扫描；产品配置合同保留，不将新组件拆分视为回归。
- `test_gateway_standalone_deploy.py:139`：退役插值写法检查；`:147` 的真实 PowerShell Parser 和 Docker verifier 行为测试承担语法与结果保护。
- 同文件 `:172` 与 `:191`：合并重复模式断言，保留 deploy 可选 `dev` 及验证器的适用范围。
- 同文件 `:202`：退役 `.env` 内容恢复的源码字符串，交由原生 Windows verifier fixture 验证。
- `test_gateway_standalone_docker_verifier.py:92` 成功 build/stderr 后步骤、两个准确回环 probe；`:100` 精确 tag、不误走 build，且新增无原 `.env` 时清理；`:106` 原退出码非零且 Compose 未调用；`:113` Compose 失败后尝试诊断和清理。已有 `.env` 的分支按原字节核对恢复。
- `test_gateway_python_fast_runner.py`：契约标题用 `124` 对齐超时回执，不把子进程超时当成功。
- `test_gateway_standalone_web_transactions.py:14`、`:88`：两个发布者最终索引必须精确属于一个生产者，不接受任意无 alpha 标记的索引；非 prune 与 prune 各保留。
- 同文件 `:164`、`:298`：同一 marker 注入点合并。保留旧索引、旧 marker、被覆盖文件、额外新增目录回滚，以及 `.next-`、`.publish-`、锁残留检查。
- 同文件 `:357`：单次 prune 成功结果并入并发 prune `:88`；提交 marker 的时序由 `:239` 独立保护。
- `test_gateway_devtest_build.py:95`：不再接受任意启动失败；必须出现 `Invalid devtest VersionId`。

回归：Web 发布事务 5/5；`test_devtest_cannot_use_a_release_name` 1/1；首批五个相关 Python 模块分两次执行通过，runner 模块重叠不重复计。

## Web 同步、Docker 与源指纹

| 基线位置 | 合同与决定 |
| --- | --- |
| `test_gateway_nested_worker_package_contract.py:16` | 保留真实 packager 递归载荷和记录、打包后的 inventory/import 接线；不是所有运行依赖联调。 |
| `test_gateway_standalone_web_readiness.py:15` | 保留正常发布 no-prune 的新旧资产结果，名称的中间时序目前未测。 |
| `:72` | 保留全部发布文件 hash、marker/schema、index 对应。 |
| `:135` | 保留 marker 写入阶段旧 marker 不存在且仍持锁；不声称首次资产修改前已经观察。 |
| `:201` | 保留未知 owner 不抢；当前仅靠短 sleep，若增强用可观测握手，不声称 PID 为活。 |
| `:270` | 保留真实死 PID 回收，区别于未知 owner。 |
| `:325` | 保留过 grace 尚未写完整 owner 时回收。 |
| `test_gateway_standalone_web_transactions.py:239` | 保留 marker 提交时 stale 资产已经清除，不是最终文件清单的重复。 |
| `:400` | 待优化：仅检查重试常量和调用文字，宜用可控失败注入验证恢复、非暂态错误与预算耗尽。 |
| `test_gateway_standalone_deploy.py:15` | 保留 Docker builder 编译阶段必须携带 schema 与目录。 |
| `:30` | 保留挂载模型、数据卷与真路由配置不进镜像；宜按 Compose service 结构验证。 |
| `:62` | 保留开发挂载、实时 watch 和 staging 的接线；不把固定锁实现当行为。 |
| `:108` | 保留开发与容器构建资源策略差异，应核显式 jobs 的覆盖次序。 |
| `:133` | 保留文档启动入口；不冒充真实部署。 |
| `:147` | 保留实际 PowerShell Parser 覆盖 deploy、verify、export。 |
| `:211` | 保留 env 空行兼容意图，宜用实参替代参数属性搜索。 |
| `:220` | 保留正则运行时语义意图，Parser 不覆盖；宜用键值写入 fixture。 |
| `:228` | 保留首次 loopback 初始化、有配置与非 loopback 对照，待增强为真实行为。 |
| `:237` | 保留两份 README 对默认本地登录的可发现性。 |
| `test_gateway_standalone_container_binding.py:9` | 保留容器监听与宿主机映射独立。 |
| `:17` | 保留隔离验证器实际发布端口在宿主回环，非容器内部逻辑。 |
| `test_gateway_standalone_source_state.py:19` | 顶层发布产物不进指纹；待迁到真实 Git 夹具。 |
| `:33` | 保留 Git 枚举失败必须关门；其余 ignore 核对与真实 fixture 重合。 |
| `:54` | 保留 release 构建按独立仓库根而非调用者 cwd 工作。 |
| `:68` | 保留 builder 根 pathspec 为 `.`。 |
| `:104` | 保留 packager 的独立根 pathspec 为 `.`。 |
| `:146` | 保留 Git 实证：ignored、未跟踪、已跟踪忽略项和两入口一致。 |
| `test_gateway_standalone_powershell_environment.py:17` | 保留原生 Windows PowerShell 重做 `PSModulePath`，不改父字典。 |
| `:24` | 保留 Windows 中大小写混用键与可执行文件路径。 |
| `:29` | 保留默认取 `os.environ` 的副本。 |
| `:36` | 保留 pwsh/POSIX 不重写模块路径。 |
| `:45` | 保留同步和 barrier publisher 的实际 env 接线。 |
| `test_gateway_standalone_aws_transport.py:12` | 保留 S3 Cargo features 的 TLS、签名和禁默认值。 |
| `:22` | 保留最新 behavior 使用，精确路径与次数有迁移误报风险。 |
| `:46` | 保留最终锁排除旧 HTTPS transport，范围不同于 manifest。 |

## CI 和开发构建

| 文件 | 已核逐项 |
| --- | --- |
| `test_gateway_standalone_ci.py` | `:20` Windows Python 先于 Rust；`:29` 前端与平台产物依赖；`:41` history fetch；`:60` Linux 动态发现；`:69` 生产 UI prebuilt；`:101` build 失败不 down 现有 Compose（与原生夹具保留跨平台差异）；`:171` validation deps 锁；`:210` README 安装入口；`:220` 两份 npm 审计策略；`:235` 安装→审计→构建；`:270` 开发审计独立；`:285` Docker 分层审计；`:323` DryRun 顺序；`:380` Node 版本文档；`:386` 广泛静态重复可并入精确门禁；`:410` 同 ref 串行；`:422` Docker 发布拒绝非法 tag。 |
| `test_gateway_standalone_ci_plan.py` | `:28` UI/docs skip；`:47` PR base 对 merge；`:53` push before 与周期全量；`:63` 无效比较全量；`:71` 非法 SHA 不启动 Git；`:78` symlink mode 回退；`:83` rename 保留旧 owner；`:107` additive targeted、删除 full；`:124` 摘要 identity 与实质字段区分；`:148` 共享 provider family；`:161` 当前仅 schedule 输出，不能声称已验 changed path 注入；`:178` 产品/前端/条件线 gate，前端存在性与 CI 重合。 |
| `test_gateway_standalone_ci_codeql.py` | `:27` 语言集合与 union；`:40` 施工配置和未知输入全覆盖；`:52` 异常比较 fail-closed；`:62` 周期或手动不裁；`:73` 语言矩阵且不进 release build。 |
| `test_gateway_standalone_repository_contract.py` | `:24` 公开入口；`:50` 仓库/工具链元数据；`:66` 默认发行根；`:74` Gateway 自有 verifier；`:82` CLI help；`:95` 仅旧根路径黑名单待换行为；`:104` 独立 clone 文档；`:116` CI 归档接线；`:140` 部署布局与实物重合，先迁负例；`:163` Docker allowlist 与实物重合；`:183` 非法版本拒绝；`:212` 重复发布不可覆盖；`:260` 无锁 Docker receipt 恢复；`:312` 无锁 Windows receipt 恢复；`:374` 迟到 SHA 碰撞且不污染原路径。 |
| `test_gateway_devtest_build.py` | `:23` 根与 Tauri profile 隔离；`:31` DryRun edition/jobs；`:66` 实物 devtest 与错误 kind；`:95` 已加强真实拒绝；`:100` 另一方向 kind 不匹配；`:113` 编译失败无凭证。 |

这五个模块 55 条静态审阅；43 条经安全定向运行通过，另外 12 条未跑，不能把静态审查算执行通过。

## 发布、Redis 与边界入口

| 基线位置 | 处置 |
| --- | --- |
| `test_gateway_release_candidate_gate.py:78` | 拆分：真实 PowerShell 夹具验证启动失败仍恢复旧环境、绑定回环、不在父脚本日志打印 Redis 密码；静态护栏保留原生 HTTP/canary 接线。模块 5/5；不算真实发布 EXE 烟测。 |
| `test_gateway_console_redis_e2e.py` 唯一用例 | 修复不存在的独立 Cargo target，精确执行聚合 suite 的 opt-in Rust 用例并验一条真实命中；固定回环、一次性 Docker 容器/随机 namespace，移除 `FLUSHDB`。本地 `redis:7-alpine` 隔离验证 1/1 并核实清理。 |
| `test_verify_gateway_line_listonly.py` 两例 | 默认列表和 skip 展开都检查唯一、完整、准确的 manifest ID 集；仅枚举，不编译或运行线路。模块 2/2。 |
| `test_verify_gateway_line_shards.py` 改动处 | 收窄名字，不把数字/枚举合同当真实 Rust 编译或命中。模块 5/5。 |
| `test_gateway_docs_consistency.py` 改动处 | 更正标题为真实文档存在性与引用合同。模块 4/4。 |
| `test_gateway_package_example_routes.py`（6） | `:80` 保留本地私有路由、不装入示例包；`:83` 无私有路由仍正常；`:86` 默认本地包保留选路；`:89` 示例缺失失败，无发布目录且源未改；`:104` Windows PowerShell 路径复用行为合同，未直接验证运行时版本；`:110` 两条上传 workflow 的具名步骤带 `-UseExampleRoutes`，不是产物溯源验收。 |
| `test_gateway_startup_window_contract.py`（5） | `:10` 配置主窗口初始不创建、不显示；`:18` 合法页面加载后显示 console 再销毁 settings；`:29` 同文档握手／跨文档隐藏及导航；`:41` 加载与连接失败进入 recovery；`:50` recovery 关闭时检查 console 可见性和退出。均非实体 WebView2。 |
| `test_gateway_ui_playwright_contract.py:8` | 保留开发 Web 端口与 Playwright 回环 `/ui/` 的一致性；不启动 Chromium。 |
| `test_gateway_windows_icon_contract.py`（5） | `:18` 资源、二进制 owner、rebuild 依赖；`:30` 实际 ICO 多尺寸帧；`:34` 拒空、截断与畸形；`:44` desktop 双 EXE 同帧且错帧失败；`:56` API 单 EXE 与 edition/capability。最后两项模拟 PE 解析，不算发行产物检查。 |

Python 审阅回执合计 447 个基线登记定义。当前文档仅落盘上面的逐例子集；不能用分批合计代替按 ID 去重，其他批次仍需回填证据并收口候选。
