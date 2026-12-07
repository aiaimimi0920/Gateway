# python：用例断言索引

未标记改动的契约默认保留。这里记录静态审阅的实际断言和改进候选；最终采用的改动与运行状态见上一级台账。局部旧行号按审阅基线定位，不能据此认定候选已落盘或用例已在运行环境执行。

## 记录 5

第一批审查覆盖 7 个 Python 文件、56 个测试方法。`main` HEAD 为 `c4a385c5`，用 `python -B` 定向执行，**56 通过、0 跳过**。未改文件，未运行重型构建、原生桌面、Playwright 或 Redis。下表行号均为相应测试文件内的定义行；“补后退”表示先补可执行行为断言，再撤对应字符串断言，不是直接删测试。

### `tests/python/test_gateway_desktop_product_contract.py`

| 测试方法 | 核对结果 |
|---|---|
| `test_profile_runtime_role_and_management_token_are_editable_and_validated`（16） | 角色切换、密码输入已由 `apps/desktop/src/features/config/ConfigPanel.test.tsx:27` 交互覆盖；“validated”只查词。补真实非法输入及保留变量冲突后退。 |
| `test_path_check_surfaces_dependency_preflight_and_shutdown_state`（32） | 混查预检显示、强制退出、管理头。管理头已有 `apps/desktop/src-tauri/src/process/tests.rs:81`；独立保留预检失败消息和 forced 状态可见性，改用两项行为断言。 |
| `test_profile_transfer_does_not_export_management_token`（48） | 与 runtime 的 transfer 测试职责重复；合并到实际调用 `buildGatewayProfileExportText` 的测试，断言序列化内容不含哨兵 token。 |
| `test_desktop_shell_has_a_usable_mobile_layout_and_non_overlapping_brand`（52） | 窄屏最后一条导航 CSS 断言有明确防回归目标；品牌类名与 UI 文件重复，其他全局 `assertIn` 不能证明不重叠。补 720px 以下几何边界、导航可滚和页面无横向溢出后退。 |
| `test_desktop_process_isolation_and_tree_lifecycle_contract`（77） | 环境移除、进程树、二进制解析及日志边界，已有 `process/tests.rs:45,312`、`profile/tests.rs:55,91`、`logs.rs:243`；`state.rs:59` 验证 Drop drain。重复子断言可退；“不启动 Redis/Docker”黑名单不等于无此行为，若仍是契约，在托管子进程边界断言。 |
| `test_desktop_redaction_fails_closed_for_malformed_urls_and_runtime_logs`（100） | Rust 部分有 `logs.rs:243,261,270`；TS 只在文件任何位置找返回字面量。补诊断和 transfer 的 malformed URL、密码/token 哨兵，断言输出既无原值又确有脱敏标记。 |

### `tests/python/test_gateway_desktop_release_contract.py`

这里的拥有者主要是 `tools/build-gateway-release.ps1` 和 `tools/smoke-gateway-ui-release.ps1`；发布验证不能用下面的源码扫描充数。

| 测试方法 | 核对结果 |
|---|---|
| `test_release_plan_includes_headless_and_ui_gateway_exes`（12） | `tools/release-editions.ps1:2,36` 的布局与命令；与下一项重复检查 `cargo build`。合并到 `test_gateway_release_editions.py:51` 的真实 `-DryRun`，追加 desktop 两个产物名/路径。 |
| `test_gateway_owned_release_builder_builds_ui_and_headless`（22） | builder 的 desktop 分支 `build-gateway-release.ps1:427,443,467,505`；保留实际两构建入口的区别，去掉上一项重复字符串；dry-run 不足以证明编译。 |
| `test_gateway_owned_release_builder_installs_desktop_dependencies_before_headless_build`（39） | 文本顺序对应 builder `:427,467`，不能排除条件分支跳过；用接管 `npm`/`cargo` 的调用记录验证 desktop/web 安装在 Cargo 前，api 不安装。 |
| `test_gateway_owned_release_builder_retries_transient_npm_ci_file_locks`（54） | builder `:42,238`；改用受控退出和 stderr：暂态前两次失败第三次成功、永久错误不重试、三次耗尽报错。 |
| `test_gateway_owned_release_builder_runs_native_commands_via_process_capture`（66） | builder `:182`；双流和非零退出已有 `test_gateway_release_native_exit.py:15` 实验覆盖。是否隐藏窗口是不同的 Windows 契约，不要误称同一个测试验证过。 |
| `test_gateway_owned_release_builder_streams_long_running_child_output`（78） | builder `:132,182`；替换为子进程活着时父进程已收到 stdout/stderr、退出后尾部不丢；不要锁死 200ms。 |
| `test_gateway_owned_release_builder_prefers_application_wrappers_for_start_process`（93） | builder `:113`；替换为同名脚本与 Application 的解析优先级和缺失报错，不锁数组计数写法。 |
| `test_gateway_owned_release_builder_has_stage_logs_and_artifact_hash_summary`（101） | builder `:94,324`；实际检查阶段名与已知 fixture SHA-256 进入摘要，避免用函数名替代输出。 |
| `test_gateway_release_builder_restores_cargo_environment_after_completion_or_failure`（111） | builder `:402,544`；在同一 PowerShell 进程检查变量原本 unset/已有值两种情况及成功/失败两个出口。 |
| `test_gateway_owned_ui_release_smoke_script_validates_artifacts_and_optional_launch`（121） | smoke `:111,247,285`；用 fixture 证明正确包被接受、缺清单/不符校验和失败，默认不启动。真实 `-LaunchUi` 是独立运行验收。 |
| `test_gateway_ui_release_smoke_only_detects_and_cleans_release_owned_sidecars`（146） | smoke `:189,226,285`；完整性关键词与上一项重复；保留所有权边界，用模拟 CIM 返回验证同名外部进程或预存 PID 不清理，仅清理本次启动且归属正确者，不碰活实例。 |
| `test_gateway_owned_release_builder_lets_tauri_run_frontend_build_once`（172） | Tauri `build.beforeBuildCommand` 是配置值检查；`assertNotIn("& npm run build", …)` 漏掉通过 capture 重复调用。补调用计划精确计数后退掉字符串排除。 |
| `test_vitest_excludes_playwright_e2e_specs`（182） | `apps/desktop/vitest.config.ts` 与 `package.json` 的双 runner 边界独立保留；若替换，用 Vitest 收集结果无 `e2e/`，不是只找 `exclude`。 |

### `tests/python/test_gateway_desktop_runtime_contract.py`

| 测试方法 | 核对结果 |
|---|---|
| `test_desktop_state_auto_starts_gateway_when_backend_health_is_missing`（12） | `useGatewayDesktopState.ts:376`；`apps/desktop/src/state/useGatewayDesktopState.test.tsx:103,113` 已有不健康仅一次、健康不启动，静态重复可退；重试重置若属独立契约需另测。 |
| `test_desktop_state_supports_explicit_profile_reload_preference`（22） | `useGatewayProfileState.ts:89,159,182`；补首选项已存在与不存在的实际选择，及保存/重置后选择；当前测试没证明优先级。 |
| `test_desktop_process_waits_for_graceful_shutdown_before_kill`（30） | `process/shutdown.rs:79`；`process/tests.rs:108` 覆盖非零退出不算 graceful，`state.rs:59` 覆盖授权 drain。仍需验证超时才强杀、正常退出不强杀；不能用 sleep 方法名证明次序。 |
| `test_desktop_process_waits_for_startup_probe_and_reports_fast_exit_logs`（41） | `process.rs:50,91`、`process/startup.rs:73`；补占用端口、新子进程快速退出、日志进入快照的行为；源码中的 URL 与字段名只证明存在。 |
| `test_desktop_profile_validation_blocks_bad_config_before_runtime_actions`（71） | `profileValidation.ts:39`、`useGatewayDesktopState.ts:111,199`；`ConfigPanel.test.tsx:65` 已验 aria 关联，但输入是预置错误，不验证真实阻止启动/保存。补无效端口或 Redis URL 触发真实校验且无 sidecar/save 调用；删“测试源码包含 aria-invalid”及未用样式读取。 |
| `test_desktop_profile_validation_reports_extra_env_errors_by_row`（109） | `profileValidation.ts:25,98`；`ConfigPanel.test.tsx:18,27` 有编辑和移除，未证明错误行关联。补两个行输入，仅错误行显示并关联错误。 |
| `test_desktop_profile_import_export_uses_sanitized_json_transfer`（127） | `profileTransfer.ts:98,108`、`useGatewayProfileState.ts:191,212`；`ConfigPanel.test.tsx:44` 已验 UI 按钮委托。补 schema round-trip、非法 schema、秘密剔除、导入只改草稿；吸收 product 的 token 断言。 |
| `test_desktop_profile_path_precheck_uses_tauri_backend_resolution`（164） | `profile.rs:210` 与前后端命令接线；`src/lib/tauri.test.ts:19,55` 覆盖映射，`ConfigPanel.test.tsx:44` 覆盖按钮，`profile/tests.rs:14` 覆盖相对路径的一部分。补缺失路径的 `resolvedPath` 和预检查失败渲染，不锁 UI/CSS 私有类。 |
| `test_desktop_profile_edits_invalidate_stale_path_check`（204） | `useGatewayProfileState.ts:77,85`；可与 workbench 的来源变更测试共享 hook fixture；分别断言编辑和切换清掉真实旧结果。 |
| `test_desktop_profile_templates_update_draft_without_saving`（214） | `profileTemplates.ts:57`、`useGatewayProfileState.ts:258`；已有模板按钮委托测试，补模板字段及“调用前后均无 save”；负面源码字符串证据弱。 |
| `test_tauri_profile_validation_rejects_invalid_paths_and_env_keys`（246） | `profile/validation.rs:63,91,102`；原用例只查诊断原文。补 Rust 表驱动不存在路径、无效键、大小写归一后重复、保留键。 |

### `tests/python/test_gateway_desktop_ui_contract.py`

| 测试方法 | 核对结果 |
|---|---|
| `test_desktop_backend_runtime_modules_exist`（15） | 内部 Rust 文件名，不是发布契约；交给编译和模块行为测试，可退。 |
| `test_desktop_frontend_feature_modules_exist`（29） | 内部 TS 模块/目录名，不验证可挂载；交给 TS 构建与面板交互测试，可退。 |
| `test_desktop_project_declares_tauri_react_rsbuild_stack`（49） | `apps/desktop/package.json`：包名、入口、Node 约束为真实配置；React 精确补丁版本/Router 固定值只在有独立版本政策时保留，否则与依赖锁重复。 |
| `test_desktop_tauri_binary_is_named_gateway_ui`（70） | Tauri Cargo/config 的包身份和 dist 值是独立发布契约；保留，依赖版本子断言与命名无关。 |
| `test_tauri_bundle_declares_cross_platform_icons`（86） | 资源清单、存在性与 PNG 签名值得保留；PNG 签名不等于可解码，ICO 目前只验存在。 |
| `test_desktop_uses_neuroterminal_theme_tokens`（106） | 与 `apps/desktop/src/styles.test.ts:20,33` 的 palette alias / 禁旧紫重复，也与 product 移动测试品牌类重复；跨应用引入共享样式属于独立边界，保留该检查。 |
| `test_browser_console_uses_shared_theme_scoped_dismissible_toasts`（130） | `BrowserConsoleApp.feedback.test.tsx:13,18,39,70` 已验反馈路径和位置；补 dismiss、危险级 aria、挂到选定 theme portal；不锁 `5200` 或 `dismissItem` 实现名。 |
| `test_account_ledger_filters_orphans_and_wires_trusted_pool_automation`（153） | `BrowserConsoleApp.accounts.test.tsx:104` 已验 orphan 消失；`BrowserConsoleApp.pool.test.tsx:127,244` 有自动 prune 限制及用户 refill。可去重复；不能因扫描没出现 `api.pruneCredentialPool(` 就证明没有绕过，保留并实测 preview→确认→apply 和只读限制。 |
| `test_credential_refill_framework_wires_all_three_triggers_without_stream_secrets`（189） | `src/credential_refill/creation.rs:125,174` 的 Redis 事件/触发器、`src/http/router/credential_lifecycle.rs` 的入口与 UI 可用性是三个独立契约。Lua regex 黑名单不能证明值不泄漏；补 Redis 实读事件字段白名单及哨兵值（Rust `src/credential_refill/tests.rs:31` 测的是 view，不是流）。端点实际鉴权与三触发接线分开验证。 |

### `tests/python/test_gateway_desktop_workbench_contract.py`

| 测试方法 | 核对结果 |
|---|---|
| `test_desktop_onboarding_checklist_is_derived_from_runtime_state`（12） | `src/lib/onboarding.ts:39`；用多状态组合检查步骤 done/pending/warning，另验列表显示。当前只是符号连通。 |
| `test_desktop_profile_dirty_state_warns_about_unsaved_changes`（44） | hook `useGatewayDesktopState.test.tsx:121,143` 已验保存成功清脏、失败保留草稿；仅保留/补 launcher 和 config 脏态提示及规范化边界。 |
| `test_desktop_start_button_explains_unsaved_profile_auto_save`（77） | `App.controls.test.tsx:52` 有标题栏提示测试，`useGatewayDesktopState.ts:199–237` 为所有者；补保存成功才启动与失败不启动，不重复实体提示。 |
| `test_desktop_api_test_result_is_invalidated_when_inputs_or_profile_change`（99） | `useGatewayDesktopState.ts:72,145,264–285`。当前仅证明有清空语句；补 deferred 请求，在修改输入/切 Profile 后让旧请求完成，断言不会重新显示旧结果。未运行；源码中的无条件 `setApiTestResult(result)` 是待核的竞态线索。 |
| `test_desktop_api_test_result_records_request_context`（110） | `useGatewayDesktopState.ts:264–272` 构造元数据；`DesktopPanels.test.tsx:25` 已验展示部分。补 hook 请求快照、trim 后模型、同一请求的 URL/time，再撤 CSS/字段字符串。 |
| `test_desktop_profile_source_changes_clear_profile_bound_derived_state`（139） | `useGatewayProfileState.ts:77,114,120,212,258`；`useGatewayDesktopState.test.tsx:121` 有编辑后 probe 失效。与 runtime 的 stale path 共享夹具，参数化切换/重置/导入/模板，检查 path/API/health/ready/models。 |
| `test_desktop_can_copy_sanitized_diagnostics_bundle`（160） | `useGatewayDesktopState.ts:320–347`、`diagnostics.ts:147`；`DesktopPanels.test.tsx:38` 已验按钮。实际断言剪贴板收到无秘密的报告，可并入 fallback 用例组。 |
| `test_desktop_diagnostics_include_api_test_context_summary`（183） | `diagnostics.ts:104`；与 API 面板展示不同，保留报告输出契约，真实报告断言 endpoint/status/duration/模型等且敏感值不可见。 |
| `test_desktop_diagnostics_truncate_long_errors_and_log_tail`（207） | `diagnostics.ts:15–17,73,126`；补超过 80 行及 800/1200 字符的输出测试、尾部保留及截断标记，少查内部函数名。 |
| `test_desktop_log_panel_opens_log_directory_and_copies_log_path`（226） | `DesktopPanels.test.tsx:38` 有按钮委托，`tauri.test.ts:19,55` 有映射；`useGatewayDesktopState.ts:287–318` 的 logTail 路径优先、缺路径提示和剪贴板失败仍是独立行为；不要把 `explorer` 字样当作开目录验收。 |
| `test_desktop_diagnostics_copy_fallback_keeps_report_visible`（255） | `DesktopPanels.test.tsx:38` 已验证现有文本可见，未触发实际 clipboard 不支持/拒绝；补两种失败仍显示同一脱敏报告，与成功分支共测。 |
| `test_browser_preview_disables_local_runtime_actions`（272） | `DesktopPanels.test.tsx:47–51` 验 logs 权限并保留复制诊断，`ConfigPanel.test.tsx:59–62` 验配置部分；补普通浏览器 App/Launcher 按钮不能调用 native，保留预览提示，不锁 `!state.isTauriAvailable` 写法。 |
| `test_desktop_readiness_ui_surfaces_degraded_mode`（290） | `DesktopPanels.test.tsx:69` 已验状态面板区分健康与降级；标题栏 `App.tsx:73` 是独立位置，补 App 用例后退源码片段。 |

### Live E2E 和 Python runner

| 文件及方法 | 核对结果 |
|---|---|
| `test_gateway_console_live_e2e_contract.py:6` `test_live_console_runner_uses_real_gateway_runtime_and_playwright_env` | `tools/run-gateway-console-live-e2e.ps1:31,33,277`；隔离前置条件和 runner/spec 文件选择是有价值的守卫，但字符串不证 fixture 真隔离。保留独立守卫，改以可检查 fixture 计划/实际 smoke 验 loopback、临时目录、Redis namespace、单 worker。 |
| 同文件 `:27` `test_live_console_runner_covers_revision_restore_after_browser_mutation` | `apps/desktop/e2e/console.live.spec.ts:98–112,128–157` 有真实创建和回放验证。静态检查不等于通过；正式调用隔离 live spec 后再退相应词法检查。 |
| 同文件 `:45` `test_live_console_runner_routes_chat_completions_through_local_fixture_upstream` | 同一 live spec `:72–83,114–124` 已写出不同 loopback origin 和真实 API 响应验证，属于上一测试中的独立分步；合并调度守卫但不删除 Playwright 步骤。该 spec 自身 `:71` 在未设置 disposable fixture 时跳过，本轮未运行。 |
| `test_gateway_python_fast_runner.py:13` `test_module_timeout_reports_partial_output_without_aborting_the_runner` | 保留实际 `_run_module` 超时测试，`tools/run-python-tests-fast.py:54–85` 与 bytes/str 两类证据吻合；名称后半超出测试，因为没调用 `main` 的调度循环。可改名为 `_run_module` 返回码 124，或另测同时一个模块成功、一个超时仍汇总两结果（runner `:111–134`）。 |

以上替换建议是静态核对，不代表替代测试已运行。未覆盖这 7 个文件以外的测试台账，也未实证 Redis 流、浏览器移动布局、真实 HWND 或构建子进程行为。

## 记录 7

第二批核对了 **9 个文件、48 个测试方法**，无第一批重复，HEAD 为 `c4a385c5`。只读执行 deploy、container binding、PowerShell environment、AWS transport，**24/24 通过、0 跳过**。其余 24 项涉及生成临时发布包、写 Web 发布夹具、模拟 Docker 或建 Git fixture，本轮只读源码，未执行。没有观察到已运行用例失效；下面将冗余、覆盖缺口与未实测分开。

### 嵌套发布包（1）

`test_gateway_nested_worker_package_contract.py:16` **`test_extracted_worker_and_inventory_modules_ship_with_verified_support_records`**：保留。真实 fixture 调 packager，逐文件核对 bytes、`supportFiles`、SHA-256、`checksums.sha256`（`:190–220`），另从产物执行 inventory `--help` 和选定 Node 导入（`:222–283`）。拥有者是 `tools/package-gateway-release.ps1:380–392,412–420` 的递归复制及记录。不是第一批 Live E2E 源码扫描的重复；不过手写路径不是完整依赖闭包，Node 导入也没覆盖所有入口。可将测试拆成“发布树和记录”及“选定可加载入口”，复用一次打包；Windows 的 PowerShell helper 检查是条件分支（`:285–294`），不代表 Redis 或浏览器实测。

### Web 发布（13）

所有者路径：`apps/desktop/tools/publish-web-dist.mjs:248–308`（加锁、失效旧 marker、替换资产/索引、prune、提交 marker）、`:321–378`（回滚/清理）；`web-publish-lock.mjs:105–199`；`web-publish-cleanup.mjs:18–31`。

| 文件及方法 | 证据及处理建议 |
|---|---|
| `test_gateway_standalone_web_readiness.py:15` `test_web_dist_publisher_keeps_previous_assets_until_new_index_is_published` | CLI 真实发布后验新索引、新旧资产、marker。保留 no-prune 独立边界；名称中的 “until” 没有在替换索引之前采样，宜改成“发布后仍保留旧资产”或补中途观察。 |
| 同文件 `:72` `test_web_dist_ready_marker_hashes_every_published_file` | 真实输出和 staging 的全部 hash 逐项相等，另验 index/hash 与 schema 1。保留。 |
| `:135` `test_web_dist_publisher_invalidates_old_marker_while_lock_is_held` | marker 写入钩子观察旧 marker 不在且 owner 文件在。保留；未证明失效早于第一次资产修改，若要求该时序应在首次资产修改处观察。 |
| `:201` `test_web_dist_publisher_does_not_steal_an_old_lock_without_owner_release` | 使用老 mtime 及有效 JSON、**没有 PID**，覆盖 owner 生死未知不抢；不等于已证明活跃 PID。`time.sleep(0.3)` 不证明子进程已到锁，应用有界握手替代，并区分未知 PID、活 PID。 |
| `:270` `test_web_dist_publisher_recovers_a_lock_owned_by_a_dead_process` | 已退出的实际 Node PID 检验死主回收，与未知 PID 独立。保留；极端 PID 重用是潜在夹具波动。 |
| `:325` `test_web_dist_publisher_recovers_an_incomplete_owner_after_grace` | 空 owner JSON、过 grace 的 mtime，实现分支不同于死 PID。保留；可补 grace 内不抢。 |
| `test_gateway_standalone_web_transactions.py:14` `test_two_concurrent_web_publishers_commit_a_consistent_live_revision` | 两进程真实发布、最终 marker/index 一致且赢家资产可读。保留并发 no-prune 边界，建议检查 winner 的全部 marker 文件和索引明确属于 alpha/beta；当前“不是 alpha 就认 beta”偏弱。 |
| 同文件 `:88` `test_two_concurrent_pruning_publishers_leave_only_the_winning_revision` | 与上例并发机制相同，但增加 loser/old 不存在；独立保留 prune 断言，可共用夹具/参数化。 |
| `:164` `test_web_dist_publisher_restores_overwritten_and_added_assets_when_marker_commit_fails` | 注入 marker 失败、检查旧索引和 marker、被覆盖资产与新路径回滚。保留，适合作为合并主体。 |
| `:239` `test_web_dist_publisher_commits_ready_marker_after_prune_completes` | 在 marker 提交钩子处验 stale 已清；是顺序契约，非最终状态重复。保留。 |
| `:298` `test_web_dist_publisher_rolls_back_index_and_marker_when_marker_commit_fails` | 与 `:164` 同一注入点、重复旧索引/marker。合并前需搬走 `:348–355` 的**无 `.next-`、`.publish-`、publish lock 残留**断言。 |
| `:357` `test_web_dist_publisher_prune_mode_removes_stale_live_assets` | 单发布成功删除旧、保留新，已被 `:88` 实际并发 prune 覆盖，可合并；保留两进程失败定位信息。 |
| `:400` `test_web_dist_publisher_retries_transient_cleanup_failures` | 只搜名字与常量，完全未触发重试。用可控 `rm`/sleep 替身验证暂态恢复、非暂态立即失败、耗尽失败；不以真实锁的时机作为单测唯一依据。 |

### Docker 部署、验证和绑定（20）

`test_gateway_standalone_deploy.py`（14）：

| 方法 | 证据及处理建议 |
|---|---|
| `test_release_builder_copies_compile_time_schema_and_model_catalog`（15） | Dockerfile builder 在 `cargo build` 前 COPY 两源目录/文件，是可解释的无 Docker 回归守卫；保留。 |
| `test_service_deploy_stack_exists_for_direct_docker_deployment`（30） | Dockerfile、`.dockerignore`、两个 Compose 和 README 混测。保留安全相关的真实路由配置不进镜像、挂载卷和两套模式；可用 Compose 解析后的具体 service 字段替代全文件搜词。 |
| `test_source_mounted_dev_docker_stack_exists_for_live_iteration`（62） | dev Dockerfile、Compose、entrypoint、`apps/desktop/rsbuild.config.ts:13,32`。保留 source mount/watch/staging 契约，清掉 UUID、PID、固定重试源码等实现细节；不把两种 Web publish 行为用例当成验证 Compose watch。 |
| `test_repository_release_build_entrypoints_enforce_cargo_resource_policy`（108） | `.cargo/config.toml`、两 Dockerfile、`tools/build-gateway-release.ps1:48,75`。容器非增量与开发不强制单任务是真实差别；PowerShell 容量评估应测不同资源/显式 jobs 与继承变量。 |
| `test_docker_readmes_document_one_click_deploy_script`（133） | 只验三份 README 出现脚本名；保留为跨文档导航检查，强化为命令或链接能指向存在入口，不作为部署证据。 |
| `test_verify_docker_stack_script_avoids_unbraced_image_tag_interpolation`（139） | `tools/verify-gateway-docker-stack.ps1:98` 的格式写法不必锁死。同文件 `:147` 实际 Parser 令非法语法失败，verifier native fixture 另走实际 `build/tag`；可退静态重复。 |
| `test_docker_helper_scripts_are_powershell_parseable`（147） | 真实 PowerShell Parser 解析 deploy/verifier/export 三入口；保留，不声称跨 PowerShell 版本均已执行。 |
| `test_docker_helper_scripts_resolve_compose_filename_before_join_path`（172） | deploy `:145–146`、verifier `:91–92`。完整一行锁实现，宜用 fake CLI 对各模式核对实际 `-f` 路径。 |
| `test_deploy_helper_supports_dev_mode_for_source_mounted_gateway_stack`（191） | `ValidateSet("named", "local", "dev")` 与上一项的同一 `$composeFileName` 行重复。并入模式测试，保留 deploy 支持 dev、verifier 不支持 dev 的区别。 |
| `test_verify_docker_stack_script_restores_compose_env_file`（202） | `verify-gateway-docker-stack.ps1:94–105,173–187`。已有下组 native fixture `:87` 逐字节验证恢复；可退字符串检查，新增原来没有 `.env` 时删除生成文件的分支。 |
| `test_docker_helper_env_writers_accept_blank_lines_from_env_templates`（211） | deploy `:37`、verifier `:33` 只验参数属性。改喂空行/空集合并比较输出；这一回归没有被 parser 覆盖。 |
| `test_deploy_helper_avoids_non_dotnet_regex_escape_sequences`（220） | deploy `:60,84`。Parser 不能验证此运行时正则语义；用含正则元字符的键与普通键验证精确更新、相邻键不动，然后退查词。 |
| `test_deploy_helper_seeds_loopback_console_defaults_for_fresh_local_users`（228） | deploy `:189–201`，新建与已有 env 的控制分支不同。应行为覆盖新建 loopback、显式值保留、非 loopback 不种默认值，不能只查函数名和两行字符串。 |
| `test_readmes_explain_the_default_loopback_console_login_for_the_root_helper`（237） | 两份 README 的默认登录契约与产品行为测试不重复；目前只验关键词，宜限制在同一快速启动段落或与模板对比。 |

`test_gateway_standalone_docker_verifier.py`（4，Windows PowerShell 限定，测试文件 `:14`，本轮未跑）：

- **`test_successful_build_and_compose_stderr_does_not_fail_verification`**（92）：保留成功 stderr、build、up/down。现在只数两个 probe，宜验两个确切 loopback URL。
- **`test_successful_tag_stderr_does_not_fail_verification`**（100）：保留 SourceImage/tag 独立分支；宜验完整目标 tag，并明确不执行 build。
- **`test_nonzero_build_exit_still_fails_before_compose`**（106）：保留退出码 23 短路、无 Compose 或探针；防止把 stdout/stderr 处理调整成吞失败。
- **`test_nonzero_compose_exit_still_fails_and_attempts_cleanup`**（113）：保留 Compose 失败仍 logs/down；fake Docker 有意令所有 Compose 都返回 23，因此证据只是**尝试**清理。四例共用的 `:87` 验 `.env` 原字节恢复。

`test_gateway_standalone_container_binding.py`（2）：

- **`test_container_listener_is_independent_from_host_port_binding`**（9）：三种 Compose 中 `gateway` 内监听与宿主映射独立（`deploy/docker-compose.yml:11`、`.local.yml:11`、`.dev.yml:38`）；保留，优先结构化解析代替按缩进切文本。
- **`test_isolated_ci_keeps_the_published_port_on_host_loopback`**（17）：`verify-gateway-docker-stack.ps1:9,128`、`.github/workflows/docker.yml:133`。与容器内部监听不同，保留；可用 fake Docker 内读 `.env` 验默认映射，而非全 workflow 禁止 `-BindHost`。

### 源指纹（6）

`test_gateway_standalone_source_state.py`：

- **`test_release_artifacts_are_excluded_from_source_fingerprints`**（19）：两项参数指同一个 `tools/package-release/source-provenance.ps1:154,191`，没有两份独立实现。`test_gateway_package_contract.py:99` 有仓库内 release 打包证据；建议给本组 Git fixture 增加顶层 release 可变但嵌套同名目录仍计入的断言，再退文本重复。
- **`test_source_fingerprints_follow_git_ignore_rules`**（33）：同一个 source 模块被查两遍；ignore 行为与 `:146` 重复。保留算法 ID 和 Git 枚举失败必须 fail-closed 的独立契约（`source-provenance.ps1:164–167`），后者当前仅文本。
- **`test_build_script_uses_gateway_repository_root`**（54）：`build-gateway-release.ps1` 的 Cargo cwd/manifest 归属有价值；与第一批 release 共享 cargo 参数检查，可把归属用外部 cwd 调用、记录假 Cargo cwd 替代，保留范围差别。
- **`test_build_source_state_uses_dot_for_the_repository_root_pathspec`**（68）：运行提取后的 builder `Get-RelativeUnixPath`（`build-gateway-release.ps1:338`）验 `.`。保留边缘行为，可并为参数组。
- **`test_package_source_state_uses_dot_for_the_repository_root_pathspec`**（104）：packager 有自己的 `Get-RelativeUnixPath`（`package-gateway-release.ps1:118`）及 Resolve，不能只删一个；与前项共享 runner。
- **`test_build_and_package_source_state_match_git_file_semantics`**（146）：真实 Git fixture，验证 ignored 不改变 hash、untracked 和 ignored-but-tracked 改变 hash、两入口结果一致（`:288–319`）；保留。提取函数不能证明真实入口的加载顺序，不宜扩大表述。

### PowerShell 环境及 AWS（8）

`test_gateway_standalone_powershell_environment.py`，所有者 `powershell_test_utils.py:14–26`、`gateway_release_publication_fixture.py:129,161`：

- **`test_windows_powershell_rebuilds_module_path_without_mutating_input`**（17）：绝对 exe 路径，清 PSModulePath，保留其他输入且不改原字典；保留。
- **`test_windows_environment_keys_are_case_insensitive`**（24）：混合大小写键和 exe，独立边界；可同上参数化。
- **`test_default_environment_is_copied_and_parent_is_not_changed`**（29）：实测省略参数走 `os.environ` 的拷贝分支，保留。
- **`test_pwsh_and_non_windows_children_keep_their_module_path`**（36）：Windows pwsh 与 POSIX 负向分支，且返回不同对象；保留。
- **`test_sync_and_barrier_publishers_use_the_isolated_environment`**（45）：实际 fixture 接线到 `run`/`Popen`，mock 验 env，区别于 helper 本身；保留。

`test_gateway_standalone_aws_transport.py`：

- **`test_s3_retains_signing_runtime_and_modern_https_features`**（12）：结构化 TOML 比对 `Cargo.toml:276`，保留显式 capability/禁默认 feature。
- **`test_each_s3_builder_selects_latest_behavior`**（22）：当前定位的五个调用点确实存在：`src/object_storage/configuration.rs:53`、`src/credential_pool_storage/s3.rs:94`、`src/console/backup/remote/s3.rs:22`、`src/object_storage/tests/s3.rs:52`、`src/object_storage/listing/tests.rs:49`。保护 latest 语义有价值；精确路径/次数表和 `split(".build()")` 会把新增或移动安全 builder 当失败，也漏别名写法。可改为统一构造路径并保留受控约束，或减少精确私有布局依赖。
- **`test_lock_excludes_obsolete_aws_https_stack`**（46）：与 Cargo manifest 断言不同，直接验最终锁文件没有特定旧版本；保留，但全锁扫描会因未来无关依赖引入同版本而失败，届时应按政策明确是全仓禁用还是 AWS 依赖树独有禁用。

## 记录 14

第三批完成 **5 个文件、55 个显式测试方法**的只读审阅；未复核前两批。HEAD `c4a385c5`。定向运行其中 **43/43 通过、0 跳过**；另外 12 项涉及临时打包、Git 或子进程夹具，本轮未运行。未运行重型构建、容器或 GitHub Actions，未修改文件。工作区已有前两批其他改动，不包含本批五个文件。

下列行号均相对于对应的 `tests/python/` 文件；“合并”指迁移独立断言后再移除重复用例。

### `test_gateway_standalone_ci.py`（17）

| 测试方法 | 合同、证据及建议 |
|---|---|
| `test_windows_python_contracts_fail_before_rust_without_serial_line_matrix`（20） | `.github/workflows/ci.yml` 的 Windows job 中 Python 先于 Rust，且主 job 不跑串行功能线。保留；当前只测名称顺序，不证明失败不可继续，宜结构化检查步骤条件及 `continue-on-error`。 |
| `test_product_artifacts_keep_platform_builds_and_wait_for_desktop_regressions`（29） | `ci.yml:165–235,421,620`；保留安装→前端测试→typecheck 与各 OS 构建顺序。frontend gate/Web/Tauri 存在性和 `ci_plan:178` 合并。 |
| `test_baseline_validating_workflows_fetch_repository_history`（41） | `ci.yml:252,446`、`build-windows.yml:67,180`、`release-tag.yml:100` 的 `fetch-depth: 0`。保留；基于 checkout action 结构而不是显示名截取更稳。 |
| `test_linux_standalone_gate_discovers_all_responsibility_suites`（60） | Linux 的 `test_gateway_standalone*.py` 动态发现；保留 glob 合同，移除专门禁止旧单模块命令的重复负断言。 |
| `test_docker_builder_uses_node22_ui_stage_and_prebuilt_web_assets`（69） | `Dockerfile:26,43`、`crates/gateway-embedded-ui/build.rs:33,146`。保留镜像确实传入 dist、marker 和 prebuilt 信号，以及生产 prune；删除重复 Node 22 前缀、旧 apt 命令和泛化 `[build-dependencies]` 检查。 |
| `test_docker_verifier_build_failure_does_not_compose_down_existing_project`（101） | 模拟 build 非零，查无 Compose、原 `.env` hash 不变。第二批 native verifier 的 `test_nonzero_build_exit_still_fails_before_compose` 已验相同行为，但此 fixture 不限定 Windows native stderr。可共用 fixture，不丢跨平台守卫。**未运行。** |
| `test_python_validation_dependencies_are_pinned_and_installed`（171） | 四个发布/产品 job require install（`ci.yml:270,455`、`build-windows.yml:84`、`release-tag.yml:117`）。保留依赖钉扎及 setup→install→使用。若“所有验证 job”才是目标，还应纳入 `ci.yml:89` line-matrix；不要把安装命令格式当唯一合法写法。 |
| `test_readmes_install_python_validation_dependencies`（210） | 两份 README 的本地运行入口，不等同 CI 接线。保留文档一致性，可与 `:171` 共用 requirements 参数证据。 |
| `test_both_node_production_dependency_trees_define_high_severity_audits`（220） | 两份 `package.json` 的 `audit:prod` 精确策略，不与 workflow 调用重复。保留。 |
| `test_release_workflows_install_then_audit_both_node_trees`（235） | `build-windows.yml:110–119`、`release-tag.yml:150–159`；保留两树 install→audit→测试/构建，nextest `--no-tests=fail` 可挪到测试 gate 用例。 |
| `test_development_audits_are_independent_of_product_validation`（270） | `ci.yml:235,425,624`，独立 quality 与产品 job；保留“不让开发审计阻断产品依赖链”的语义，改检查实际依赖关系而非禁止任意 `needs:`。 |
| `test_docker_workflow_audits_both_node_trees_outside_buildkit_cache`（285） | `docker.yml:70–86` 及 Dockerfile 内双层审计顺序；保留，策略补丁版本/注释不是该用例核心。 |
| `test_release_builder_checks_node_and_installs_then_audits_both_node_trees`（323） | 真实 `-DryRun` 已证明顺序输出；实际 `tools/build-gateway-release.ps1:295,427–467` 的同序文本可简化。保留执行计划与运行路径一致性；不能说已执行 npm audit。 |
| `test_readmes_require_the_supported_node_patch_release`（380） | 两份 README 的 Node 基线。保留或与 package engines / builder 最低版本交叉比对，避免三处重复硬编码期望。 |
| `test_workflows_cover_validation_build_container_and_release`（386） | 聚合烟测混入本文件其他测试的 Python、Node、tag 重复。保留独立的 PR 触发、发布资产上传/registry 门限，拆到具体拥有者；具体行为不由关键词证明。 |
| `test_docker_publish_is_serialized_per_ref`（410） | `docker.yml:13–14` 的 concurrency group + cancel 合同，保留；结构化读 YAML 优于锁缩进。 |
| `test_docker_rejects_tags_outside_the_release_tag_contract`（422） | `docker.yml:50` 校验在登录前，与 `release-tag.yml:26` 共同策略。保留；若要验证接受/拒绝，运行提取出的无副作用校验分支，不靠出现正则与 `exit 1`。 |

### `test_gateway_standalone_ci_plan.py`（12）

所有者：`tools/plan-gateway-line-matrix.py:134–214`，共享 diff `tools/gateway_ci_diff.py:18–43`。

| 测试方法 | 合同、证据及建议 |
|---|---|
| `test_only_known_ui_and_documentation_skip_feature_builds`（28） | 实际 `compare` 对已审 UI/docs 跳过、共享/未知路径 full。保留。 |
| `test_pr_compares_event_base_with_checked_out_merge_revision`（47） | PR base 与传入 checkout HEAD 配对，检查传参。保留；不证明 workflow checkout 本身，应与 workflow 接线区分。 |
| `test_push_uses_before_and_full_events_do_not_need_git`（53） | 普通 push 对 before，定时/未知或 force-full 不调 Git。保留；手动指定比较基准是未覆盖分支（planner `:178–182`），宜补祖先检查拒绝。 |
| `test_missing_base_git_failure_and_empty_diff_run_full_coverage`（63） | 缺基准、异常、空 diff 全覆盖。保留；与 CodeQL 类似但不同输出边界。 |
| `test_untrusted_revision_is_rejected_without_spawning_git`（71） | 非法 SHA 在 `subprocess.run` 前被拒绝；保留，可双向覆盖 base/head。 |
| `test_irregular_modes_do_not_enter_the_whitelist`（78） | 喂 Git raw symlink mode，实际走共享 parser 和 full 回退。保留，不能用只 mock `changed_files` 替代。 |
| `test_rename_out_of_rust_owner_cannot_hide_deleted_path`（83） | 真实 Git rename fixture 验旧、新 owner 均保留并 full；区别于另一产品 tier 回归，若合并应保留两个 planner 结果。**未运行。** |
| `test_selects_one_line_for_additive_manifest_filter_and_preserves_old_filters`（107） | 验 Jina additive → 精确 targeted features；删先前过滤项 → full。保留。 |
| `test_regenerated_reference_identity_does_not_hide_report_or_manifest_changes`（124） | reference 两 identity 字段变化不扩大覆盖，但有实质报告变化则 full。保留。 |
| `test_shared_family_leaf_selects_every_declared_family_member`（148） | 从真实 catalog 动态算共享 search-family 全员，保留；可补每个 matrix entry 的 feature 正确。 |
| `test_outputs_are_fixed_booleans_and_summary_not_changed_file_content`（161） | 实际仅运行空的 schedule fixture，验证 full 输出键、bool、6 shards，**没有喂任何 changed path** 验“不进入 summary”。保留已有 CLI 契约；另用普通 push、带哨兵路径的受控 diff 显式负验，再保留现名。**未运行。** |
| `test_product_gate_requires_both_product_and_conditional_feature_results`（178） | `ci.yml:165–192` 的 `full/targeted/skip` 矩阵+产品/前端结果路径是承重契约；建议抽取/运行门控步骤的真值表，合并与 CI `:29` 重复的前端命令存在性，缓存路径另作资源策略检查。 |

### `test_gateway_standalone_ci_codeql.py`（5）

所有者：`tools/plan-gateway-codeql.py:16–53`，workflow 入口 `.github/workflows/codeql.yml:16–31`。

| 测试方法 | 合同、证据及建议 |
|---|---|
| `test_selects_languages_for_reviewed_sources_and_unions_mixed_changes`（27） | docs 空、UI JS/TS、Rust 单语、混合并集。保留。 |
| `test_build_config_workflow_and_unknown_inputs_use_every_language`（40） | 构建链/未知 owner → 所有语言，空 diff 亦全量。保留；测试传入 `vite.config.ts` 是未知路径的合成例，不是实际 Rsbuild 配置验收，可加真实 `rsbuild.config.ts`。 |
| `test_missing_failed_irregular_or_empty_comparison_never_reduces_coverage`（52） | 实际 `plan` 回退，包括 raw 非法 mode，保留；与功能线同用 parser 但该例保护 CodeQL fallback。 |
| `test_checks_the_push_or_pull_request_diff_but_never_limits_periodic_or_manual_runs`（62） | schedule/manual/unknown 和 created/deleted/forced push 不做 diff；正常 PR/push 对正确基准。保留。 |
| `test_matrix_has_stable_language_ids_and_never_uses_release_build_mode`（73） | CLI 输出 `run_analysis=true`、稳定语言矩阵、`build-mode: none`。保留；补 docs-only 的 `false` 与空 matrix，对应 workflow 跳过门控。**未运行。** |

### `test_gateway_standalone_repository_contract.py`（15）

| 测试方法 | 合同、证据及建议 |
|---|---|
| `test_repository_metadata_and_workflows_exist`（24） | LICENSE、双 README 等仓库公开入口可保留；去掉 deployment/workflow 用例已经读取、仅重复存在性的路径。 |
| `test_cargo_metadata_identifies_the_independent_repository`（50） | `Cargo.toml` 与 `rust-toolchain.toml` 的仓库 URL、许可、README、工具链契约。改结构化 TOML、专门对比工具链；description 文案不是稳定协议。 |
| `test_packager_defaults_to_repository_local_release_root`（66） | `tools/package-gateway-release.ps1:85–92,185`。默认根独立于上一批“打包到指定仓库内 release 不影响 hash”；可用无副作用 dry-run/fixture 在非仓库 cwd 核默认决策。 |
| `test_evidence_runner_owns_its_line_verifier`（74） | `tools/run-gateway-line-evidence.ps1:28`，Gateway 源码拥有本地 verifier；保留，若有实际 standalone 调用验证可撤字符串。 |
| `test_cli_help_uses_repository_owned_validation_entrypoints`（82） | `src/main.rs:39–40` 的公开 CLI 帮助；与 runner 执行路径不同。保留，适合并入已有打包可执行文件 smoke，不为此单独构建。 |
| `test_browser_probe_scripts_resolve_the_gateway_root_from_scripts`（95） | 只禁止一段旧写法，脚本即使根目录错误或完全没解析也可通过。用代表性的无网络探针在外部 cwd 验实际配置定位后退。 |
| `test_readme_documents_independent_clone_and_release`（104） | README 独立 clone/build 指令，保留文档合同；验证能指向现存入口优于禁止历史句子。 |
| `test_docker_helper_scripts_and_release_bundle_are_repository_owned`（116） | `docker.yml:133`、`release-tag.yml:238–239,334–335`；保留发布 ZIP/收据接线，文件存在性和 Docker verifier 名称与其他组重复。 |
| `test_packager_includes_deploy_directory_in_release_layout`（140） | `package-gateway-release.ps1:394–403`；真打包 `test_gateway_package_layout_contract.py:12` 覆盖布局/metadata。迁移“未列出的部署文件不得混入”负例后撤词法守卫。 |
| `test_docker_deploy_bundle_uses_a_release_payload_allowlist`（163） | 独立 exporter，不与 Windows 包相同；`test_gateway_release_publication_contract.py:147` 已验 ZIP entry 精确和确定性。保留实际 allowlist 证据，若该 fixture 还未植入额外非允文件，先加再退静态守卫。 |
| `test_docker_deploy_bundle_rejects_unsafe_version_ids`（183） | 实际 exporter 拒绝带分隔符版本名且无输出，`export-gateway-docker-deploy-bundle.ps1:38`；保留。**未运行。** |
| `test_docker_deploy_bundle_refuses_to_overwrite_existing_artifacts`（212） | 真实重复调用后 ZIP+SHA 原字节不变；不是 Windows compressor 已证不可覆盖的替身。可共享跨发布器参数化，不直接退。**未运行。** |
| `test_docker_deploy_bundle_resumes_an_interrupted_checksum_publication`（260） | 无锁、已有 bytes+journal、缺 SHA 恢复；对应 exporter `:111–186`。`publication_recovery.py:17` 有真实 ZIP 但添加 dead-owner lock；两种边界可用 `no-owner`/`dead-owner` 参数，不直接删。**未运行。** |
| `test_windows_release_compressor_resumes_an_interrupted_checksum_publication`（312） | 同上，但 Windows ZIP SHA 格式/换行不同，`compress-gateway-release.ps1:110–188`。并入共享合法 ZIP fixture，保留 Windows 精确换行。**未运行。** |
| `test_docker_deploy_bundle_rejects_late_hash_path_collision_before_publication`（374） | staging barrier 后占用 SHA 路径，期望未发布 ZIP、碰撞目录/marker 不变、staging 被清（`:496–521`）。区别于普通不可覆盖及互斥竞争；保留，考虑复用已有 publication barrier fixture，少依赖生产文本锚点。**未运行。** |

### `test_gateway_devtest_build.py`（6）

| 测试方法 | 合同、证据及建议 |
|---|---|
| `test_profiles_are_independent_and_incremental`（23） | 结构化检查根/Tauri Cargo `[profile.devtest]`（`Cargo.toml:376`、`apps/desktop/src-tauri/Cargo.toml:44`）的优化、LTO、增量和 assertions。保留。 |
| `test_dry_run_respects_jobs_and_edition`（31） | 实际 devtest `-DryRun` 验 api/web/desktop 选择、传入 jobs、profile 隔离、登录策略和无 `--release`（`build-gateway-devtest.ps1:62–67`）。保留；不是编译验收。 |
| `test_real_packager_enforces_kind_and_integrity`（66） | 真 packager 用 fixture 验 devtest 接受及 release receipt 拒绝，包 migration 和 integrity smoke；`source-provenance.ps1:235,258`。与普通 migration 布局有重叠，但 devtest 分支和 kind 不可撤；若标题要涵盖拒绝损坏包，还需负向内容篡改。**未运行。** |
| `test_devtest_cannot_use_a_release_name`（95） | 执行 dry-run 只验非零，任意启动错误也可满足。补 `Invalid devtest VersionId`（`package-gateway-devtest.ps1:20`），可再查未触发编译。 |
| `test_release_packager_rejects_devtest_receipt`（100） | release←devtest 的拒绝是 `:66` 反向组合，不重复；保持两向参数化。**未运行。** |
| `test_builder_writes_receipt_and_fails_closed_on_compiler_error`（113） | 只替换编译进程，实际 builder 验成功 receipt 字段及失败无 receipt（`build-gateway-devtest.ps1:75,137–141`）。保留；可补已有旧 receipt 与当前失败，不允许旧凭证伪装此次成功。**未运行。** |

## 记录 20

第四批审阅 **11 个文件、52 个显式测试方法**，HEAD `c4a385c5`。其中 **23/23 通过、0 跳过**；其余 29 项只读核对，未执行真实发布、打包/并发夹具、运行时 smoke 或构建。未修改文件。前三批的 `test_gateway_standalone*.py` 已覆盖，本批不重复。

### 优先发现

- **两套运行时 smoke 未强制 Gateway 监听回环地址。** `tools/smoke-gateway-packaged-runtime.ps1:59,71–82,109–128` 和 `tools/verify-gateway-release-candidate.runtime.ps1:202–224` 设置的是探测客户端的回环 URL，不是服务端绑定。`src/runtime.rs:306–311` 在未设置 `GATEWAY_BIND_HOST` 时监听 `0.0.0.0`。这是源码证据，未启动服务复验。建议两入口明确覆盖并恢复 `GATEWAY_BIND_HOST`，用隔离子进程夹具验证实际环境，而不是继续查回环 URL 字样。
- **候选 smoke 的秘密脱敏测试没有拦住完整 Redis URL 入日志。** `tools/verify-gateway-release-candidate.runtime.ps1:203,211` 将继承的完整 `$redisUrl` 加入日志；如配置含凭据，可能写入日志。建议只记录模式或脱敏地址，添加秘密哨兵测试。`test_packaged_runtime_smoke_does_not_print_secret_values` 检查的是另一入口，本身也只排除两种精确打印写法。

### Release candidate、edition 与 native exit（9）

| 文件内方法及行 | 合同及处理 |
|---|---|
| `test_gateway_release_candidate_gate.py:21` `test_release_candidate_script_reports_skipped_heavy_steps_as_json` | 真 CLI 执行 manifest validator 和安全 canary preflight，再报告五项 heavy step `skipped`；保留，勿称正式候选验收。实现 `tools/verify-gateway-release-candidate.ps1:59–87,133–182`。未运行。 |
| 同文件 `:65` `test_gateway_package_workflow_contains_line_matrix_release_gate` | 实际读的是 `.github/workflows/ci.yml`，名称所称“package/release gate”过宽。与第三批 CI plan 的 line-matrix 接线合并；若要验正式发布，另定位 `release-tag.yml` 实际依赖。 |
| `:78` `test_release_candidate_runtime_smoke_forces_standalone_role` | `verify-gateway-release-candidate.runtime.ps1:216` 确有设置。保留 standalone、探测/认证契约，但 canary 关键词与另外两例重复；改实测子进程 env、回环绑定和敏感值不进入日志。 |
| `:99` `test_release_candidate_live_canary_preflight_cannot_enable_live_calls` | `verify-gateway-release-candidate.ps1:138–148,172–179` 同时有参数边界与结果拒绝分支。保留；用 stub canary 捕获 argv，参数化安全跳过、返回非跳过或声明允许 live 时 fail-closed，弥补字符串黑名单。 |
| `test_gateway_release_editions.py:51` `test_build_plans_separate_frontend_and_desktop_capabilities` | 实际 `-DryRun` 验 api/web/desktop/all；应吸收第一批重复的正式产物类型/路径守卫，不用重新编译。实现 `tools/release-editions.ps1:2–51`。 |
| 同文件 `:68` `test_release_excludes_tests_and_generated_screenshots_everywhere` | 真 fixture 同时查包文件、manifest 和 checksum，覆盖跨目录排除；`tools/package-release/artifact-copy.ps1:130`。保留；与大包 layout 共用夹具不等于删除独有路径。未运行。 |
| `:94` `test_api_and_web_packages_ignore_stale_desktop_artifacts` | 确认陈旧 UI EXE 不进入 api/web 包，edition/capability 正确，integrity 通过、LaunchUi 被拒。保留负向 stale-input，不与 dry-run 合并成仅计划检查。未运行。 |
| `:117` `test_packager_rejects_edition_capability_mismatch` | 错配 receipt 拒绝且无最终包，与 devtest `buildKind` 冲突不同；保留，可共用 provenance 夹具。未运行。 |
| `test_gateway_release_native_exit.py:15` `test_native_exit_codes_and_streams_are_preserved` | 用生产 runner 的 AST 函数、真实 Windows 子进程，验证 0/7/19 与双流（`:34–55`）。保留；只验退出后的完整输出，未验流式及时可见，不能代替第一批 streaming 建议。Windows PowerShell 限定，未运行。 |

### Publication contract、并发和恢复（12）

所有者为 `tools/release-publication/lock.ps1:49–159`、`tools/compress-gateway-release.ps1:110–188`、`tools/export-gateway-docker-deploy-bundle.ps1:111–186`。

| 文件内方法及行 | 合同及处理 |
|---|---|
| `test_gateway_release_publication_contract.py:17` `test_publication_contract_runs_on_windows_powershell_51_when_available` | 只验 fixture 选中的 executable 实际是 Desktop 5.1，方法本身没有跑发布；非 Windows 空返回而非显式 skip。改名并明确平台行，其他测试才是兼容运行证据。未运行。 |
| 同文件 `:43` `test_publishers_use_owner_state_locks_and_never_roll_back_final_paths` | 保护 owner-state/发布顺序；两 publisher 使用同一个锁脚本，相关字面量不要重复查。不可删除/回滚最终件已由行为夹具部分覆盖，保留尚未覆盖的跨进程 mutex、原子写阶段语义，不锁内部函数/字符串。 |
| `:112` `test_windows_release_artifacts_are_immutable_with_or_without_force` | 真 Windows 包发布同名不可覆盖、`-Force` 不绕过且 ZIP/SHA 原字节和无 journal；与第三批 Docker 不覆盖用例参数化共用，但保留平台与 Force 差异。未运行。 |
| `:147` `test_docker_bundle_entries_are_portable_exact_and_deterministic` | 真 ZIP 精确 entry、正斜杠、无目录 entry、epoch 时间、校验格式；可接收第三批 allowlist 的负向 fixture。名称的确定性目前是元数据/顺序，不是独立二次构建字节相同。未运行。 |
| `test_gateway_release_publication_concurrency.py:17` `test_ready_barrier_serializes_three_concurrent_publishers` | 三进程同名，恰一成功二不可覆盖，最终 ZIP/收据有效、无 journal。保持同步 barrier 和 publisher 参数化。未运行。 |
| 同文件 `:83` `test_same_version_different_output_directories_keep_docker_staging_isolated` | 同版本不同输出根互不抢占/清理，并验两套产物和 staging 隔离；不同于同根互斥，保留。未运行。 |
| `:202` `test_active_owner_times_out_without_touching_journal_then_crash_recovers` | 活 owner 时 timeout 且未动原 journal/产物，随后 crash 与恢复。这是端到端所有权状态变迁，不等同人工 dead owner fixture；保留。未运行。 |
| `:280` `test_real_publisher_crash_staging_is_cleaned_by_same_version_successor` | 实际发布进程在 staging 停止，无 final/journal，后继清理 stale staging 并成功。与上一例的 journal recovery 分支不同；保留。未运行。 |
| `test_gateway_release_publication_recovery.py:17` `test_dead_owner_lock_recovers_missing_checksum` | 双 publisher 实际 ZIP、配套 journal、死 owner、私有 residue，恢复 exact checksum、保留原 ZIP。和第三批 no-owner 用例共用真实 ZIP 夹具，同时保留两种 owner 条件。未运行。 |
| 同文件 `:81` `test_mismatched_interrupted_states_fail_closed_without_deleting_artifacts` | 参数化异常恢复状态，保留存在性和原字节不变的关键断言。不能用笼统“返回非零”替代。未运行。 |
| `:158` `test_completed_interrupted_publication_removes_only_validated_journal` | ZIP+checksum 完整、journal 迟清理；与缺 checksum 恢复不同，保留。未运行。 |
| `:203` `test_cleanup_failure_keeps_journal_for_same_version_recovery` | 已更新：两个临时 publisher 副本在实际清理前握手，先确认持有独占文件句柄，再放行清理；要求报错点名锁文件，最终 ZIP/校验、journal 和 staging 仍完整。放锁后由原脚本恢复并证明最终字节不变。Windows 定向通过。 |

### Package provenance、layout 和 junction（14）

| 文件内方法及行 | 合同及处理 |
|---|---|
| `test_gateway_package_contract.py:20` `test_packager_source_fingerprint_ignores_git_ignored_local_files` | 真 Git + 真 packager 验 ignored 变化不改 fingerprint。第三批 source-state 部分重叠，但后者提取函数、不走包；保留至少一个包端验证。未运行。 |
| 同文件 `:99` `test_repository_local_release_root_does_not_change_source_fingerprint` | 仓库内生成 release 仍通过第二次源 tree 检查，manifest 与 provenance fingerprint 一致；是 `package-gateway-release.ps1:489` 的真集成证据。保留。未运行。 |
| `:132` `test_gateway_source_owns_packaged_canary_and_runner_resolves_it_locally` | 保留源脚本、`.env.example` 与 repo-owned 接线；nested package/layout 已验打包存在，可撤重复存在性，不把入口会找文件表述成真实上下游调用。 |
| `:143` `test_portable_docs_mark_the_full_evidence_runner_as_source_only` | 文档注明 source-only 和 portable 可用替代路径；`package_layout_contract.py:142–143` 反向验证发行包确实不带完整 runner。两层可保留。 |
| `:160` `test_skip_build_rejects_missing_or_stale_provenance_without_partial_output` | 缺 receipt/改过源文件拒绝且无包，`source-provenance.ps1:235–280`。建议分别验明确错误和两支均无 evidence/staging，保留不伪造 receipt 断言。未运行。 |
| `:184` `test_skip_build_rejects_inconsistent_nested_source_provenance` | nested source 状态不一致，区别于缺 receipt/新提交；保留。若泛化用例报错可能来自其他字段，改验对应 mismatch 原文。未运行。 |
| `:215` `test_existing_evidence_provenance_blocks_release_without_overwrite` | `artifact-copy.ps1:78` 的已有 evidence 不可覆写，既存哨兵保全且不发布，独立于 final ZIP 不可覆盖。保留。未运行。 |
| `:250` `test_packager_rolls_back_a_new_release_when_evidence_publish_fails` | 新发布目录建立后 evidence 失败，只回滚**本次新目录**，保留碰撞哨兵并可重试；`package-gateway-release.ps1:101`。与 archive 永不回滚最终件边界不同。保留。未运行。 |
| `:295` `test_packager_rejects_source_changes_during_staging` | staging 中修改源，复算检测并清 staging、不产 evidence。保留；现 `:342` 观察 staging 有时序依赖，宜复用受控 barrier。未运行。 |
| `:363` `test_missing_environment_template_creates_no_release_or_evidence` | `package-gateway-release.ps1:240` 环境模板必需，缺失不副作用；保留。未运行。 |
| `:389` `test_custom_release_root_requires_explicit_test_opt_in` | `package-gateway-release.ps1:85–96,190` 拒绝未明确许可的输出根且不创建；与默认根选择不同。保留。未运行。 |
| `:408` `test_runtime_and_ui_integrity_smokes_reject_checksum_path_aliases` | 两个真实检查入口先过合法包，后拒绝非精确 checksum 路径；运行时仅 `-IntegrityOnly`，从未启动服务。可吸收下一组的完整性静态断言；补 bytes/SHA 不符以及兼顾 manifest/清单语法。未运行。 |
| `test_gateway_package_layout_contract.py:12` `test_staged_package_has_deterministic_gateway_layout_and_metadata` | 真 packager 验包含/排除、路径规范、bytes+SHA、来源记录、重跑不覆写；保留。名称的“deterministic”不是两次独立构建同字节；可按合同分段共用 fixture，承接部署 payload 禁入其他文件的负例。未运行。 |
| `test_gateway_package_link_contract.py:13` `test_evidence_junctions_cannot_publish_into_an_outside_directory` | Windows junction 真实边界检查：外部目录仅留原 sentinel、无发布；`artifact-copy.ps1:1–18` linked descendants 是关键。保留；区别于非法版本名、显式启用自定义根。Windows 条件 `:11`，未运行。 |

### Packaged runtime smoke（9；本轮通过的是源码检查）

所有者：`tools/smoke-gateway-packaged-runtime.ps1`、`.integrity.ps1`、`.runtime.ps1` 同前缀模块。

| `test_gateway_packaged_runtime_contract.py` 方法及行 | 合同及处理 |
|---|---|
| `test_packaged_runtime_smoke_has_isolated_process_and_endpoint_contract`（19） | 保留健康/模型/协议/metrics/授权 drain 和退出契约，改 fixture 记录请求与子进程 env；源码里的 loopback probe 不是隔离证明，绑定缺口见开头。 |
| `test_packaged_runtime_smoke_does_not_print_secret_values`（46） | 两个 `Write-Output` 黑名单不足。不碰真实凭证，用临时哨兵检查 stdout/stderr、日志和证据，覆盖错误路径。 |
| `test_packaged_runtime_verifies_manifest_and_exact_checksum_entries_before_start`（52） | `:41–47`确实先 integrity；已有同批 `package_contract.py:408` 实测 alias 拒绝。迁入“无启动”哨兵及字节/SHA mismatch 后退字符串检查。 |
| `test_packaged_runtime_retries_refused_connections_without_strict_mode_property_errors`（69） | `.runtime.ps1:227–296` 的 transport-only retry；改启动受控本地响应/短路夹具，拒绝连接后成功与已收到 HTTP 错误不盲目重试。 |
| `test_default_packaged_runtime_smoke_owns_disposable_redis_instead_of_reusing_host_default`（75） | 主脚本 `:93–106,204–213,252–259` 区分 explicit/default；用 fake Docker 核容器生命周期、动态端口、继承 Redis env 被忽略；静态检查没动现网，也没验证清理。 |
| `test_packaged_runtime_smoke_captures_docker_output_via_process_wrapper`（97） | `.runtime.ps1:50–113` 是另一个 wrapper，不是 release/native fixture 的同一函数。保留独立 exit/双流契约，可复用 test runner，不保留只是参数名称的检查。 |
| `test_packaged_runtime_evidence_uses_paths_relative_to_evidence_file`（110） | 主脚本 `:219–231`，验生成 JSON 中 paths 基于 evidence 父目录、可移拷重定位；源码负断言无法覆盖跨卷或绝对回退。 |
| `test_packaged_runtime_smoke_redirects_gateway_state_outside_release_dir`（126） | 主脚本 `:64–69,117`，默认将 state 放到 evidence 附近；如果用户提供证据路径在 release 内，仅文本测试不能证明“outside release”。明确是默认行为还是强约束，再加 fixture 验 release 树不改。 |
| `test_packaged_runtime_evidence_records_the_observed_process_exit_code`（137） | 主脚本 `:193–201,215–241`：真实读子进程退出码，只有 0 才写 pass evidence。用 fake 子进程验证 0 和非零两支；不要宣称非零也进入证据 JSON。 |

### CI tier 与前置复验（8）

| `test_gateway_ci_tier_and_preflight.py` 方法及行 | 合同及处理 |
|---|---|
| `test_docs_only_selects_skip_while_irregular_or_empty_diffs_fail_closed`（29） | `tools/plan-gateway-ci-tier.py:217–232` 的产品 tier docs-only skip、空/异常/force full。与前批功能线不同，保留。 |
| `test_bounded_leaf_domains_select_slim_with_base_and_domain_clauses`（40） | 产品 slim 过滤包含基本 smoke + domain，UI-only 标记和混合条件；保留，可直接检查生成过滤表达式能被 nextest 解析，避免纯 substring。 |
| `test_shared_core_locks_and_unknown_owners_select_full`（62） | 高影响路径和未知 owner fail-closed；保留。 |
| `test_git_rename_and_force_push_do_not_reduce_product_coverage`（83） | 真 Git fixture 证明 rename 不藏旧 owner，再验证 push 事件旗标；与功能线 rename 共享场景但不是同一个 planner，合并时保留双入口结果。未运行。 |
| `test_previous_failure_parser_extracts_ansi_and_plain_nextest_failures_only`（123） | 真实解析器保留 FAIL/TIMEOUT，不把 PASS/任意日志变成表达式；保留。 |
| `test_previous_failure_redirect_handler_strips_authorization_and_blocks_http`（137） | 无网络调用，直接核重定向对象无 Authorization 且拒绝 HTTP；保留实际信任边界用例。 |
| `test_previous_failure_lookup_handles_success_and_failed_main_runs`（151） | fake reader 只构造失败 run/job，另传全零 SHA，并没有成功 run；补成功 run 返回空、且不读日志，或收窄测试名称。 |
| `test_top_level_integration_test_binaries_remain_consolidated`（179） | 精确允许名单实现仓库测试二进制治理，保留；若允许合法 suite 重组，名单应作为显式治理项更新，而非放宽为任意数量。 |

## 记录 25

第五批只读审阅覆盖 `tests/python/` 下 16 个模块、**81 例**（含 9 个 `async def`）。其中 **61 例进入本地运行：60 通过、1 跳过；另 20 例未运行**。跳过的是 Linux/OpenSSL 原生工具夹具；未运行的是 ChatGPT 打包、CPA BSSL 准备、Cursor ACP、Redis E2E、全入口性能五个模块。未修改文件、未编译、未启动 Docker 或请求上游。另用 `cargo metadata --no-deps --offline --locked --format-version 1` 核对实际 Cargo target。

## 两处验收缺口

1. **Redis E2E 的 opt-in 路径指向不存在的 Cargo target。** `tests/python/test_gateway_console_redis_e2e.py:109–120` 调用 `cargo test --test console_redis_live_contract`；当前 metadata 只列 `suite_console_probes_and_catalogs`、`suite_routing_and_console` 两个相关 target，`tests/suite_routing_and_console.rs:50–51` 则将 `console_redis_live_contract` 挂为后者的子模块。默认关闭及 Docker 不可用都会跳过（`:29–48`），因此不能用默认 Python 绿灯证明它可运行。建议对准 suite 和具体模块/方法，先核 `--list` 命中非零，再用受控 Redis 验提交及副本协调。Docker 子命令没有单次超时，清理结果也未断言。
2. **文档“一致性”测试没有比较内容。** `tests/python/test_gateway_docs_consistency.py:153` 的 `test_gateway_doc_copies_are_identical_for_release_status_designs` 只对三份根目录文档调用 `.is_file()`。它只证明存在，不能证明副本一致。宜改成存在性命名；只有确有受治理副本时才补比较，不为测试另造权威文档。

## 逐例记录

以下文件均相对于 `tests/python/`；每个行号指向一例定义。

**`test_aistudio_probe_script_contract.py`（1）**
- `:7` 禁止 probe 入口直接调用 `process.exit(`。保留为窄守卫；`scripts/probe-aistudio-live-request.mjs:382` 才是 `finally`，退出码由 `scripts/aistudio-live-probe/cli-io.mjs:66–68` 设置，当前测试未证明失败时实际清理。

**`test_chatgpt_browser_runtime_package.py`（2）**
- `:27` 验必需文件字节、依赖白名单、排除未锁定文件，以及 manifest 和 `checksums.sha256` 的摘要；保留真实临时布局验证。
- `:53` 验不匹配、缺件、新增依赖 runtime 会拒绝打包且不留下 release 目录；保留负例，不等同于浏览器能启动。

**`test_cpa_bssl_preparation.py`（2）**
- `:18` 验归档拒绝路径穿越和不支持的链接；保留归档边界。
- `:34` 验已准备源码可复用、驱动文件改动后复验失败（`prepared source modified`）；保留，未证明原生构建。

**`test_cursor_acp_egress_proxy.py`（13，其中 async 9）**
- `:58` 官方主机精确允许；`:62` 其他目标拒绝。保留正负成对检查。
- `:71` 拒绝歧义请求 framing；`:82` 拒绝本地、fake-IP 和非单播范围。保留两个独立边界。
- `:92` 混合 DNS 回答须在拨号前失败；`:103` 拨已核验 IP，不做第二次主机解析；`:113` 代理拒绝时不拨号。保留各自调用次数约束。
- `:127` 用 fake upstream 验双向 relay；`:158` CONNECT 目标允许但 TLS 名错误时仍不得连上游。保留，均不是外部连通性证据。
- `:178` 父代理模式要求 SNI 匹配且不用直连 DNS；`:200` 父代理拒绝不算隧道建立。保留父代理专属合同。
- `:222` 分片 ClientHello 保留原始字节并不吞后续字节；`:232` 歧义或加密 hello 失败关闭。保留 parser 的正负边界。实现所有者为 `tools/cursor_acp_egress_proxy.py` 与 `tools/cursor_acp_tls_hello.py`。

**`test_cursor_managed_egress.py`（6）**
- `:18` 非允许 HEAD 目标不会建立连接；`:24` 隧道内 HEAD 固定 authority、不带凭据、不跟重定向。保留两个边界。
- `:37` 公共信任验证失败后不得转 appliance CA 重试；`:45` CONNECT 200 加明文 HTTP 403 不构成 HTTPS 拒绝证据。保留，属于判据测试。
- `:53` 命令回显不算 helper 成功；`:62` 选择性出站必须在同一策略阶段得到直连拒绝。保留，不能据此宣布设备策略已验。所有者见 `tools/probe-cursor-managed-egress.py:84–145`。

**`test_cursor_protocol_reconciliation.py`（2）**
- `:13` 缺少 usage 不得跳过必查对账；`:20` 计数必须为精确正整数，排除 `bool`。保留独立负例；实际规则还要求恰好一笔 completed 账单（`tools/cursor_remote/reconcile_protocols.py:14,30`），这些不是实账验证。

**`test_gateway_aws_dependency_contract.py`（4）**
- `:22` Rust pin 满足评审过的 AWS SDK；`:28` 构建入口共用同一 Rust pin。可共享 `gateway_ci_toolchain.assert_ci_toolchain`，保留 AWS 版本下限。
- `:35` S3 显式能力/default 与升级下限；和第二批 standalone AWS transport 可只合并重叠 feature 断言，保留版本下限。
- `:41` 锁文件不得恢复两条受影响的 LRU 版本链；保留解析锁文件的断言，不当成构建验证。

**`test_gateway_console_e2e_contract.py`（1）**
- `:6` 查 runner 存在、使用仓库内 `.runtime\console-e2e`、桌面 spec、`--output` 和 npm，且不用 bash。保留为静态入口守卫，不代表 Playwright 已启动或 spec 有命中。

**`test_gateway_console_redis_e2e.py`（1）**
- `:34` 设计验命名空间内 Redis 提交和副本协调；实际入口失效，见上。该例未启用，不能记通过。

**`test_gateway_docker_dependency_contract.py`（24）**
- `:58` Compose 用命名卷隔离 worker 依赖；`:70` 开发入口用锁匹配安装 worker 依赖；`:93` watcher 前审计两棵 Node 依赖树。保留隔离、锁和先后顺序；双审计可与 standalone 源码断言去重。
- `:125` worker package 声明 Node 下限；`:138` 正式镜像 Node stages 执行下限检查；`:153` 开发镜像执行同一下限检查。可共享下限判据，保留三个入口。
- `:160` apt layer 缓存索引并重试；`:181` Node 安装用缓存、`prefer-offline` 和重试；`:197` dev 镜像为 pinned toolchain 预装 rustfmt；`:204` dev entrypoint 先查 Node 再安装。保留各层约束，不从静态断言推断构建提速。
- `:220` dev Cargo 默认区别于 release；`:248` dev Compose 将 Gemini 手工添加路由到宿主浏览器 executor；`:261` 部署 helper 启动该 executor。`:248` 和 `:261` 分属路由和启动，不互相替代；均未启动浏览器。
- `:284` 正式 Docker 审计消费 cache-bust nonce；`:305` nonce 的失效范围在依赖安装之后才开始；`:330` builder 复用缓存 target；`:338` release link 用 lld。保留消费点、失效范围和构建脚手架边界。
- `:351` Linux 原生链接选择 OpenSSL、不误取同名 BoringSSL archive；**本轮跳过**（夹具前置 `:347–351`），不能记作通过。
- `:389` Rust 重编不击穿 runtime 脚本依赖层；`:414` builder 不复制非运行/编译必需输入。保留缓存边界与输入裁剪，未量化 layer 命中。
- `:427` workflow 给两个镜像构建各自传入唯一 nonce；`:443` verifier 不依赖宿主 Node，仍传唯一 nonce。保留不同生产入口，可共享 nonce 判据。
- `:451` README 区别 fresh audit build 和 raw cached build；`:478` README 说明串行 Rust 测试及便携 worker 审计。保留文档承诺；可合并与前批重叠的关键词断言，不替代命令合同。

**`test_gateway_docs_consistency.py`（4）**
- `:13` request body limit 设计与 Rust 合同；`:49` prompt cache 监控设计与 Rust 合同；`:112` 错误处理设计与结构化错误合同。这三例确有源码和文档的正负字符串检查；保留独立 owning contract，不等同运行行为。
- `:153` 只查文件存在，名称夸大，见上。

**`test_gateway_embedded_settings_contract.py`（6）**
- `:11` capability 使用精确 webview、不授远程访问；`:17` server 仍拒绝、child 仅窄命令列表。保留结构化 scope；原生拒绝需由实际 IPC 或 Rust 权限测试独立证明。
- `:27` 只有 backend 和 desktop 使用原生设置；`:35` 本地 child 不是新窗口或远程 frame。保留预期角色和打开路径；避免把构造器字符串当实际窗口行为。
- `:50` 嵌入连接失败停留原地；与 `EmbeddedDesktopSettings.test.tsx` 的 UI 行为有重叠，别把任一当原生权限证据。
- `:56` 名称声称覆盖 chrome/tray/OAuth，实际只是排除一个 `get_webview_window` 字样。宜收窄命名，或按真实 owner 分别补证。

**`test_gateway_full_ingress_perf.py`（2）**
- `:14` 端口预留及本地产物 manifest 拒绝；`:29` 回环 synthetic peer 验 SSE 首文本计时、closed/open-loop 实际计数。保留测量器正确性，不当作产品性能结果。所有者见 `tools/perf/ingress_http.py:21,109,129,154`、`tools/perf/ingress_instance.py:16`。

**`test_gateway_http_client_cutover_contract.py`（6）**
- `:17` HTTP aliases 的显式 features/评审版本；`:37` 根 lock 不得恢复旧客户端或受影响父链。保留 manifest 与解析结果两层。
- `:51` Rust toolchain、CI、Docker、README 与客户端 MSRV 对齐。可共用 CI pin helper，保留该客户端的门槛。
- `:66` detached lock owners 不带入 Gateway/wreq；`:73` wreq 默认 builder 经 Gateway 代理策略；`:101` FreeBuff login 经代理工厂且显式不重试。保留隔离、默认接线和特例，不表示真实上游传输已验。

**`test_gateway_http_client_profiles.py`（2）**
- `:42` 查生产所有者接线（`src/upstream/client_initialization.rs`、`src/splitter/service.rs`）；`:45` 用七种源码突变确认守卫会拒绝 profile/流超时回归。保留 owner wiring，可降低对变量名和确切链式调用文本的依赖；后者验证的是检查器，不是 TLS/wire。

**`test_gateway_indirect_cargo_throttle_contract.py`（5）**
- `:61` line verifier 每次 Cargo test 用 `--locked` 并复用目标目录；`:84` feature/filter 在 harness 分隔符之前，串行线程参数在后；`:110` release candidate 按 all-targets 串行运行 harness。保留真实 argv 边界（`tools/verify-gateway-line.ps1:141–190`、`tools/verify-gateway-release-candidate.ps1:235`）。
- `:138` 候选 Docker build 传唯一审计 nonce；`:171` 声称保证 release profile，实际只查两个 env 字面量不出现。可用同一 argv 捕获夹具验 nonce 和实际 profile 参数（`tools/verify-gateway-release-candidate.ps1:257–262`）。

本批没有覆盖 `test_verify_gateway_line_*`、`test_validate_gateway_line_manifests_unit.py` 或 `test_gateway_provider_*`，不应计入上述 81 例。

## 记录 30

第六批只读审阅 **13 个 Python 模块、66 个测试方法**：指定的 provider、line verifier、manifest validator 共 55 例，另补相邻的 Nous、provider ID 迁移、Qwen 退役共 11 例。**本批没有执行测试**，未编译、未启动服务、未请求上游。以下是源码审阅，不是运行验收。

### 可复核的假绿

- **`-All` 报表“覆盖每份清单”实际只验数量。** `tests/python/test_verify_gateway_line_listonly.py:87–95` 从磁盘建立 `manifest_ids`，但只检查源集合包含 Nous、`payload["lineCount"] == len(manifest_ids)` 和 `cargoSkipped`。返回结果漏 A、重复 B 而计数不变仍可绿。相邻 shard 测试已经展示了逐条比较方法（`test_verify_gateway_line_shards.py:53–62`）。普通 `-ListOnly` 也仅对子串做抽样（`test_verify_gateway_line_listonly.py:36–42`）。
- **“其他缓存留在原地”并未观测缓存。** `tests/python/test_verify_gateway_line_shards.py:41–51` 只执行 `-ListOnly`，验证 override 所属 shard、完整覆盖和未 override 行的原索引归属；不读写缓存，也不测实际编译时间平衡。宜把命名收窄为“未 override 行保持 shard 归属”；若要证明缓存复用，另验真实缓存键或实际命中。
- **“live 显式委派”该例没有到达委派。** `tests/python/test_gateway_provider_evidence_runner.py:127–138` 只检查源码 token；`:155–173` 实际运行故意不传 `GatewayBaseUrl`，在前置参数门禁失败。把该例理解为 opt-in 前置条件和入口接线守卫；真正的 fixture 委派合同在 `test_gateway_provider_evidence_runner_delegation.py:292–390`，包含 invocation marker。两者都不证明真实上游。

### 逐例账

以下路径相对 `tests/python/`，每个行号对应一个方法定义。

| 模块 | 逐例合同及处置建议 |
|---|---|
| `test_gateway_provider_evidence_runner.py` | `:11` 默认离线产出代表性记录、gateway-relative artifact、无凭据，保持 `metadata_only`，不能宣传成实测；保留。`:118` 显式 live 开关与无 URL 必须失败；收窄标题，真实委派留专用模块。 |
| `test_gateway_provider_evidence_runner_delegation.py` | `:10` canary 工具故障不能归为缺凭据，并且敏感正文不写入证据；保留错误分类与脱敏。`:103` 整体 canary 失败不抹掉具完整证明的单目标成功；保留部分结果语义。`:200` Gateway key 以环境变量委派；保留信任边界。`:292` GET 目标不被重写，可经 stub 证明真正委派；保留。 |
| `test_gateway_provider_evidence_runner_route_proof.py` | `:10` `live_passed` 必须具版本化、与请求绑定且匹配的 proof；`:110` 拒绝不可信 proof 形状及状态；`:202` proof 不匹配归 `external_gate` / `route_proof`。三项分别保护正例、非法输入和持久化分类；不能把 fixture 交易写成外部 route 已验。 |
| `test_gateway_provider_inventory_contract.py` | `:122` 离线生成可重复、每份 manifest 恰覆盖一次；`:168` OpenRouter 等记录的 Cargo、实现、路由、验证元数据正确联接；`:207` 同时间显式证据替换合成默认值。保留三种独立语义。`:253` 非 compiled 状态要求时间和分类失败；`:299` schema 引用相对输出，且 validator 实际走 JSON Schema；`:324` 不能通过缩小 manifest 集合缩小 canonical 合同。保留这些反退化检查。`:356` `live_passed` 要求 live 模式和观测到的 route proof；与 runner 合同分属消费者和生成者，不宜互删。`:403` artifact 须 gateway-relative；`:427` scrubber 覆盖 Basic、AWS、Google、cookie 材料；`:441` 显式证据在进入产物时清洗 label/message 和规范路径。保留单元与集成两层。`:495` schema 声明 inventory/evidence 字段；若减少结构静态断言，仍应保留 `:299` 的真实负例。 |
| `test_gateway_provider_reference_contract.py` | `:96` 每个 manifest 引用只分类一次；`:143` source revision 按内容寻址，不随 Git revision 变化；`:159` 指纹规范化换行；`:178` legacy path 明确分类并指向本地 guide；`:195` guide 仅含明显占位符。保留分类与输入稳定性。`:211` 拒绝重复分类；`:231` 拒绝过期 source metadata、允许合法时间戳变化；`:262` 拒绝篡改唯一引用的明细；`:293` 非 Gateway 路径必须给明确问题；`:326` 缺引用声明失败；`:346` 生成器也拒绝缺失或非规范声明。`:326`/`:346` 分别保护验证和生成，合并夹具可以，不能丢任一路径。`:398` 通用 provider key 形状被 secret detector 拒绝，不证明任意秘密都能检出；`:424` 生成字节级确定性；`:435` 入库 report/guide 与当前源一致且可验证。保留生成器确定性与仓库 freshness 两层。 |
| `test_validate_gateway_line_manifests_unit.py` | `:27` 移除历史 `gateway/` 前缀；`:37` 已相对路径不变；两例可参数化。`:47` 检测声明的 Cargo line feature 与不存在的 feature；`:57` 历史文档引用不视作缺失 Gateway 文件；`:69` 真正缺失文件要报告。保留后两例的接受/拒绝配对。 |
| `test_verify_gateway_line_compile_once.py` | `:41` artifact 解析只接受一次真实成功的库测试可执行文件；保留解析边界。`:65` 实际用临时 crate 构建，验证一次 `[line-compile]`、两个过滤回放通过以及零命中、仅 ignored、失败例保留失败；是本批唯一明确需要编译的测试，未执行。它验证样本 libtest 语义，不证明完整 Gateway feature 线等价。 |
| `test_verify_gateway_line_execution.py` | `:68` Cargo exit 0 但零命中须失败；`:72` 缺 libtest summary 须失败；`:75` 仅 ignored 须失败；`:79` 前一过滤成功不掩盖后一过滤零命中；`:85` 允许无命中辅助 harness，但总体必须执行测试；`:99` 成功 summary 不覆盖 Cargo 非零退出；`:104` `-SkipCargo` 保留 manifest-only 成功。保留七条判定；可共用 fake Cargo，不与真实编译样本混账。 |
| `test_verify_gateway_line_listonly.py` | `:11` 文本列表抽样含七条 ID；增强为结构化全集合比较。`:44` `-All -SkipCargo` 返回 manifest-only `pass` 和数量；增强结果 ID、唯一性，若合同还要求绝不调用 Cargo，另用调用哨兵。 |
| `test_verify_gateway_line_shards.py` | `:28` 六个默认 shard 全覆盖、不重叠、数量差≤1，且按步长切片；`:38` 默认与显式 0/1 shard 一致；`:41` override 完整覆盖、未 override 行保持原归属，未验缓存；`:53` `-All -SkipCargo` 仅返回所选 shard，报告 index/count；`:64` 拒绝无效数量、越界、空 shard、单 line 与多 shard 歧义。保留 selector 真实执行及负例，数量平衡不等于耗时平衡。 |
| `test_nous_line_manifest.py` | `:15` 固定身份、协议、adapter、feature/filter、能力族、owner 路径及 validator；`:33` 固定两 endpoint pool、必须显式凭据、凭据和模型路由为空；`:49` verifier 精确解析 Nous，明确 `cargoSkipped`。保留产品元数据和示例安全；第三条只是 manifest-only。 |
| `test_provider_id_migration.py` | `:38` 文档迁移保凭据、分组、匹配 pattern，重跑幂等；`:49` ID 碰撞和隐式凭据失败关闭；`:57` 运行时只迁精确字段，保 prompt/protocol，支持重跑和反迁；`:69` 模型身份碰撞回滚 audit；`:83` 遇未评审的队列状态拒绝迁移。保留这组状态保护；未验证生产库或运行中实例。 |
| `test_qwen_dashscope_retirement.py` | `:11` 默认路由不恢复退役 provider；`:19` 生产源码不带退役产品接线；`:39` 共享 manifest 指向仍保留的 coding plan 和 `line-qwen-official-api`。保留负向退役与正向保留两侧；源码扫词不等于实际请求分流。 |

`test_gateway_live_provider_canary*.py` 不计入本批 66 例；本轮只核了 canary 夹具的 loopback 接线，没有把它记作新一批逐例覆盖。

## 记录 35

第七批只读登记 **16 个模块、72 个测试方法**：canary 及超时 12 例，运维、状态、依赖、worker 与 PowerShell 可移植性 60 例。没有运行测试、编译、启动服务或请求上游。以下行号均相对 `tests/python/`。

## 优先修正的验收口径

- **Canary 超时和挑战分类只有静态守卫。** `test_gateway_live_provider_canary_timeout_contract.py:10–15` 只比较两个 `return` 字符串在文件中的先后，不能证明同一个挑战响应实际被分类为 `browser_challenge_required`；`:17–25` 只查默认 `60`、`wait_timeout_secs + 30` 和参数赋值文本，不能证明请求收到了该超时值。适合分别用受控响应和请求参数捕获夹具补证，无需访问上游。真实 canary 的回环测试 runner 也未对 PowerShell 子进程设 `timeout`（`test_gateway_live_provider_canary.py:63–86`）；服务器线程的 `join(timeout=5)` 不是子进程时限。
- **运维手册测试没有比对运行时实现。** `test_gateway_operations_contract.py:222–259` 读手册和告警配置、断言路径与指标字符串、扫描明显的凭据赋值；没有加载路由表或指标注册表。`test_gateway_operator_summary_contract.py:261–305` 有更有用的 SLO 时间窗口、告警表达式和 runbook 约束，但也不是 Prometheus 执行验收。两例共享文档守卫即可，不宜包装成运行时校验。相邻 `:307` 只查验证入口文本包含 `promtool`，未运行它。
- **失败 worker 清理不要重复算实证。** `test_gateway_phase3_access_reliability_contract.py:122–128` 只找 `terminate_unready_worker` 和 `replacement_readiness_failed`；真正观测旧 worker 保持、新 worker 退出、后续崩溃恢复的是 opt-in `test_gateway_splitter_worker_e2e.py:71`，由 `:31–39` 的开关和 Docker 前置条件保护，未执行。类似地，`test_gateway_operations_contract.py:265,290` 受 `GATEWAY_RUN_RECOVERY_DOCKER_TESTS=1` 控制，不应把静态备份合同当成 Redis/PostgreSQL 实还原。

## 逐例账

| 模块 | 每例实际保护的边界 |
|---|---|
| `test_gateway_live_provider_canary.py`（10） | `:88` 单目标文档被接受且输出恰一项；`:126` 回环请求携带 request ID，证据绑定返回的 `v1` proof，并不凭空产生 `adapter`/`protocol_profile`；`:193` 线路不符拒绝通过；`:236` 缺 proof 拒绝通过；`:275` 未显式指定 expected line 也仍须 proof。保留真实 HTTP 夹具，可参数化缺失与错配。`:313` 429 token quota、`:353` 402 credits 均分类为 `quota_or_rate_limit`；同类可参数化但保留不同状态/响应。`:393` 缺 `provider_line` 不得从文档默认值晋级；`:424` 缺 `expected_provider_line` 时用声明行，仍拒绝错路由；`:460` 实际发 GET 且空 body。与第六批证据 runner 有概念重合，但这里验证 PowerShell canary 和 HTTP 输入输出，前批验证委派后的晋级和持久化，两层不互删。 |
| `test_gateway_live_provider_canary_timeout_contract.py`（2） | `:10` 挑战分支先于 quota 的文本代理；`:17` 媒体等待加 30 秒余量的文本代理。保留窄守卫或升级行为测试，不能算分支/时间行为已验。 |
| `test_gateway_operations_contract.py`（7） | `:52` 本地对象存储备份/还原及 checksum；`:127` checksum 被篡改，写入前拒绝；`:159` dry-run 无副作用且隐藏连接秘密。保留三种文件副作用边界。`:190` 脚本具 namespace 参数、`SCAN`/`DUMP`/`PTTL`/`RESTORE`，并禁止数据库级 flush；合并字符串不能证明每条命令受 namespace 限制。`:222` 手册/告警内容静态检查。`:265` 隔离 Redis recovery 的证据要求 `network=none`、零发布端口、恢复 3 key 和 2 object；`:290` 隔离 PostgreSQL 容器备份还原。后两例是单独的 opt-in 运行门禁，与第五批 Redis console 提交及副本协调不是同一条链。 |
| `test_gateway_operator_summary_contract.py`（7） | `:158` management-header 请求、JSON 输出及 token 不泄漏；`:174` Bearer 与非成功 HTTP 503 的稳定失败；`:193` 传输超时诊断稳定且不泄漏 token；`:213` 两种输出模式拒绝缺必要 schema，不冒出 `PropertyNotFound`。保留可观察客户端边界。`:235` PowerShell 解析器验语法，endpoint/auth/date 仅查源码文本；可与前四例共享线路断言，保留语法检查。`:261` SLO、告警的 30d/短窗口、指标、runbook 引用；`:307` promtool 校验入口静态接线。 |
| `test_gateway_phase3_access_reliability_contract.py`（5） | `:9` 保存事务与 projection cache 版本相关接线；`:26` 依赖写入的版本推进接线；`:87` project/tenant/bundle 校验接线；`:103` 自动路由 membership 的 aggregate/project/tenant 约束接线；`:122` readiness 失败 worker 清理接线。都是源码守卫；尤其事务原子性、跨 scope 拒绝、真实进程退出不能由 token 存在推导。 |
| `test_gateway_splitter_worker_harness.py`（4） | `:45` mock HTTP helper 保持请求、202/502 响应与头；`:79` readiness 夹具的无关 worker ID 同时在头和 body 可见；`:97` polling 重试瞬态异常并返回成功值，核对三次调用；`:112` socket/port 与 HTTP 响应读取 helper。保留夹具自身的行为证据，不算生产 splitter 已运行。 |
| `test_gateway_splitter_worker_e2e.py`（1） | `:71` 真实 worker 替换、旧连接 drain、失败替换不影响当前 worker，及 crash 后 503 和恢复；对 status、转发、退出和容器清理有观察。保留完整的隔离生命周期门禁，本批未运行。 |
| `test_gateway_sqlx_dependency_contract.py`（4） | `:21` 根项目使用内部 SQLx 依赖边界；`:29` 官方版本和 runtime 能力显式保留；`:46` 根 lock 不回引 umbrella/MySQL/RSA；`:59` 本地存储及交付入口保持 owner。保留 workspace/lock/入口三层；与第五批 AWS/HTTP 只共享“依赖断言”形态，不重复保护同一依赖。 |
| `test_gateway_state_process.py`（4） | `:42` 二进制 stdin 不加编码前导；`:53` native argv 保留空格、引号及尾反斜杠；`:63` native 失败不暴露 stderr；`:73` 成功和子进程启动失败都恢复 Console 输入编码。保留实际状态及过程边界；不是 release 脚本传播退出码的同一合同。 |
| `test_gemini_worker_payload_layout.py`（1） | `:7` 镜像 `/app` payload、`/usr/local/bin/gateway` 和 `/data` 状态/路由布局分离。静态守卫，不声称容器内文件已验。 |
| `test_gemini_worker_runtime_package.py`（2） | `:34` 正式 packager 导入已锁 Gemini closure（抑制 `main`）、记录摘要、排除未锁文件；`:50` 缺依赖时阻止发布目录出现。可与第五批 ChatGPT packager 共用 fixture 工具，但保留各自依赖闭包及失败路径；不证明浏览器已启动。 |
| `test_local_browser_executor_lifecycle_contract.py`（3） | `:11` 同 provider 串行，断连取消，按执行 token 清理；`:21` 等子进程终止、Windows 进程树清理 fallback、产物回收；`:30` worker 有 deadline，返回超时码并清理 timer。保留窄守卫，实际进程消失和计时需独立 fixture。 |
| `test_luma_model_capture.py`（3） | `:21` 固定过期标识可诊断；`:26` 未知标识及供应商任意正文不输出；`:31` 畸形及错误类型静默。保留明确允许输出与默认拒绝两类边界。 |
| `test_media_login_browser_launcher_contract.py`（2） | `:10` 每 provider 稳定 profile，端口已使用识别为 `already-running`，不引入后台 helper、计划任务或强停；`:22` launcher 保留 Udio 手动验证等待与诊断路径设置。保留各自启动合同，不当作真实窗口/环境恢复已验。 |
| `test_suno_browser_worker_contract.py`（5） | `:12` 入口实际引用抽离的 browser/clip/model 模块；`:21` 借用 CDP 上下文不改写、不夺焦点，和 owned 生命周期有区分；`:41` 只认可见挑战而不把隐藏 input 当活动挑战；`:49` 创建走原生页面验证及 Simple Mode 控件；`:73` 返回每段 clip 都有资产才视为完成。均为静态合同，不把页面选择器命中或平台行为记成实测。 |
| `test_udio_browser_worker_contract.py`（7） | `:18` 调试路径可注入、检查已知日志位置仅记录长度而非 token；`:25` 借用 CDP 不抢焦点、不主动导航；`:36` 不用静态 cookie 覆盖运行态；`:43` 优先选匹配 provider 的已登录上下文，不默认首个；`:52` 授权资料处理顺序及提交不重放；`:79` 手动验证只有一个受限等待窗口；`:94` CDP 走原生创建、限定响应匹配并清理监听，且等待全部返回目标。保留各守卫，不能由文本检查推出全面脱敏、授权正确或真实浏览器可用。 |
| `test_gateway_powershell_portability.py`（5） | `:20` helper 首选 `pwsh`；`:29` 不可用才回退 `powershell`，并检查探测顺序；`:36` Python Gateway 测试不硬编码 Windows PowerShell；`:50` release candidate 将解析后的 shell 传给嵌套 gate；`:66` Windows workflow 设 runner-local `TEMP`/`TMP`。前两项是 mock 行为，后三项是接线；与前批 standalone 环境检查可共享 shell/TEMP 静态判据，别删真实的 fallback 顺序测试。 |

## 记录 38

固定基线 `c4a385c569afc0b2c71af29a4cea0fa97e02c51d`：`tests/python/test*.py` 共 **82 个文件、447 个显式 `test_` 定义**。七批回执合计 **430**，本轮补审的差集为下列 **4 文件、17 例**。按定义去重，不展开 `subTest`，不把 mock、静态合同或 opt-in 测试算作运行通过。本轮未修改、未运行。

当前工作树同为 82 个文件，但只有 **441** 个显式定义：桌面 UI 删除 2 个、standalone deploy 删除 3 个、web transactions 删除 2 个，release candidate 原 1 个改为 2 个；另有等量更名。以上差异没有用于重写基线分母，也没有把工作树新名称当成额外基线实例。前三四批在我可见摘要中没有展开逐文件清单；本轮差集与其范围、分批计数及基线总量相符，但总数吻合本身不代替主代理原批名单交叉核验。

| 基线文件 | 逐例审阅 |
|---|---|
| `tests/python/test_gateway_package_example_routes.py`（6） | `:80` 示例模式保留源端本地路由，但不把它载入发行包；`:83` 不存在本地路由仍可用示例出包；`:86` 默认本地打包保留原选路；`:89` 示例缺失即失败，不回退私有路由，不留下发布目录且不动源文件；`:104` 同一示例合同在 Windows PowerShell 路径执行，Windows-only；`:110` 两个上传 workflow 的具名打包步骤含 `-UseExampleRoutes`。保留前三类隐私/兼容边界；最后一例只查 workflow 文本，不能证明上传的就是该步骤产物。`:104–108` 只定位 `powershell` 可执行文件，没有读取运行时版本，严格说不能仅据此声称已验证 **5.1**。 |
| `tests/python/test_gateway_startup_window_contract.py`（5） | `:10` 主 settings 窗口不预创建、不预显示，配置为 `#06080d`；`:18` console 初始隐藏，合法 origin 的 `PageLoadEvent::Finished` 后才显示，并在显示后销毁 settings；`:29` 同文档复用先等 `console_ready`，跨文档先隐藏再导航，不能提前显示；`:41` load/connect 失败接到 recovery，connect 限 settings 调用；`:50` 关闭 recovery 时，console 尚不可见就退出。保留启动与重连的不同状态转换。除配置 JSON 外主要是源码片段和顺序守卫，尤其 `:50–54` 只确认可见性判断和退出调用都在事件处理函数中，未证明二者准确分支归属，也未验真实 WebView 白闪、恢复窗口或进程退出。 |
| `tests/python/test_gateway_ui_playwright_contract.py`（1） | `:8` 从 `dev:web` 取 `--port`，与 Playwright 默认的 loopback `/ui/` URL 比较；保留端口一致性。它**不同于**第五批 console E2E runner 的输出目录合同；两例都未启动 Chromium。 |
| `tests/python/test_gateway_windows_icon_contract.py`（5） | `:18` `windows.rc` 链接共享 ICO，只对 `gateway` 目标且注册 Cargo rebuild 依赖；`:30` 实读 ICO，精确验 `[256, 128, 96, 64, 48, 40, 32, 24, 20, 16]`；`:34` 空、截断、畸形帧拒绝；`:44` 两个 EXE 都须匹配帧，UI 缺帧/错帧须失败；`:56` API 只读 `gateway.exe`，拒绝 edition/capability 不符及残留 `gateway-ui.exe`。保留真实 ICO 解析与发布策略两层；`:44–76` mock 了 `read_exe_frames`，不证明实际 PE 资源读取或产物图标一致。 |
