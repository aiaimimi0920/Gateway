# rust-integration-and-crates：用例断言索引

未标记改动的契约默认保留。这里记录静态审阅的实际断言和改进候选；最终采用的改动与运行状态见上一级台账。局部旧行号按审阅基线定位，不能据此认定候选已落盘或用例已在运行环境执行。

## 记录 3

只读核对了 `c4a385c5`：两个测试入口、直接挂载的 `tests/support/mod.rs` 和 Web 构建实现，以及相关覆盖。范围内工作树无改动；未编译、未执行测试。共 **32 个用例：Smoke 16 个，Web 构建合同 16 个**。两入口不是无主遗留：`docs/ci-validation.md:8、33、48–49` 明确保留，Windows/Linux UI slim CI 显式选择它们（`.github/workflows/ci.yml:399、591`）。

### `tests/smoke.rs`

| 用例 | 现有回归及审查意见 |
|---|---|
| `healthz_returns_json_and_request_id_without_auth`（142） | 保留。实际路由上同时验证匿名 `200`、自动生成请求 ID 和 `status=ok`。`src/http/routes/health.rs:222` 有处理器测试；`router_layer_contract.rs:165–170` 有 drain 时的匿名健康/请求 ID 测试，但二者各缺这一组合的一部分。 |
| `binary_help_does_not_require_runtime_config`（158） | 保留真实 `gateway --help` 子进程验证。`src/main.rs:14–54、158–170` 在本地目录、dotenv 和 Tokio 初始化前分流。当前仅移除四个变量，仍可继承其他配置及当前目录，且成功/`Usage` 不证明没有状态副作用；若要严格证明去配置启动，需用明确的隔离环境和目录。不是服务启动烟测。 |
| `models_returns_list`（182） | 保留。`GET /v1/models` 加 Bearer 后，兼容响应必须为 `object=list`、`data` 数组；当前不保证目录内容，对空路由夹具合理。Owner：`src/http/router/inference.rs:301`、`src/http/routes/models.rs:23–85`。 |
| `head_models_preserves_request_id`（200） | 保留。验证真实 GET 路由的 HEAD 行为、客户端请求 ID 回传、无正文；`src/http/middleware.rs:48–55、102` 的辅助层测试不替代 HEAD 装配。 |
| `chat_completions_rejects_get`（225） | 保留。有效凭据下 GET 仍为 `405`，保护 `src/http/router/inference.rs:30–37` 的 POST-only 挂载。 |
| `models_accepts_api_key_header`（239） | 保留。内建 `api-key` 进入 models 直接认证并取得 `200`，不是仅验证提取。`src/http/request_headers/tests.rs:120` 是较低层重叠。 |
| `models_accepts_configured_alias_header`（254） | 保留。`x-auth-token` 别名配置实际接至 models 认证；`src/http/request_headers.rs:119–146`、同目录 `tests.rs:146` 覆盖组装/提取层。 |
| `missing_auth_returns_401`（269） | 保留。合法 JSON 缺凭据，验证 `401` 与 JSON 错误对象。 |
| `legacy_completions_route_exists_and_accepts_alias_auth`（295） | 保留意图、加强断言。验证 `/v1/completions` 上的自定义别名进入推理 pipeline，不同于 models 直接认证；但只排除 `401/404`，`405/500` 或认证前的任意 `400` 仍会通过。挂载 `src/http/router/inference.rs:39–44`，handler `src/http/routes/completions.rs:75–98`。 |
| `embeddings_route_exists_and_accepts_api_key_auth`（318） | 同样保留并加强。验证 `/v1/embeddings` 的有效 `api-key`；只排除 `401/404`。挂载 `inference.rs:102–104`，handler `src/http/routes/embeddings.rs:23–46`。 |
| `audio_speech_route_exists_and_accepts_api_key_auth`（341） | 同样保留并加强。验证 `/v1/audio/speech` 的 `api-key`；只排除 `401/404`。当前数据含归一化所需 `input`，不缺 `voice` 校验（`src/protocol/openai/normalize.rs:216–244`）；handler `src/http/routes/audio.rs:164–188`。不测合成或二进制输出。 |
| `wrong_auth_returns_401`（364） | 保留。与缺凭据独立，防止任意非空 Bearer 被视为有效；同 chat handler。 |
| `valid_auth_but_no_routes_returns_error`（386） | 保留并加强。当前接受任意 `400/503` 和任意 `error` 对象；夹具无账户组约束、无路由，空候选 owner 的明确结果是 `GatewayError::bad_request` 和 `No providers configured for model 'nonexistent'. …`（`src/pipeline/stage_route.rs:439–456`）。宜断言 `400` 与该稳定诊断前缀。 |
| `x_api_key_auth_works`（419） | 保留并加强。`/v1/messages` 是与 OpenAI 路径不同的认证接线；仅排除 `401`，甚至 `404` 也会通过。`src/http/router/inference.rs:46–48`、`src/http/routes/messages.rs:32–107`。 |
| `error_response_is_json_not_html`（448） | 保留并加强。独立意图是非法 JSON 的 extractor 错误，而非缺凭据；只看 `content-type` 含 `json`，无凭据产生的 `401` 同样通过。`src/http/extractors.rs:97–125` 当前给 `Invalid JSON body: …` 的 `400`；可带有效凭据、断言 `400`、解析并检查错误消息。 |
| `oversized_request_returns_413_with_request_too_large_code`（472） | 保留。无显式 `Content-Length` 的真实 chat 装配验证 `413`、JSON `request_too_large`；`ingress_extractor_limits.rs:55–74` 验证独立 extractor，`router_layer_contract.rs:106–120` 验证已知长度的全局 `413`，均非同一合同。 |
| `search_uses_smaller_body_limit_than_chat`（489） | 可在聚合覆盖确定进入同一门禁时合并，否则加强 chat 对照。当前 search 严格 `413`，chat 仅 `!=413`，连 `404/500` 也通过。`router_layer_contract.rs:31–53、56–102` 已用不同独立阈值对 search/chat 及别名做 `limit/limit+1`；此例残余差异是同一请求正文及未显式写入 `Content-Length`。 |

四个“带正确凭据的 POST”用例可用同一路径和合法请求比较无效凭据 `401` 与有效凭据之后的精确路由错误，而不是仅排除几个状态；无需真实 provider。`tests/support/mod.rs:16–47` 创建 lazy Redis pool、空 PG/local runtime、调用方传入路由表；Smoke 自己传空路由（`smoke.rs:111`）且不绑定端口。`GATEWAY_SMOKE_TEST_REDIS_URL` 可改变配置（`:57–58`），但仍需是可初始化的 URL。

### `tests/prebuilt_web_ui_build_contract.rs`

该文件实际 `include!` `crates/gateway-embedded-ui/build.rs`（`:1–9`）；后者挂载 `build_support/{embed_source,manifest,publish_lock,snapshot}.rs`（`:2–9`）。未找到这些 owner 中另行注册的 Rust 单测。

| 用例 | 现有回归及审查意见 |
|---|---|
| `rejects_a_ready_marker_while_the_publisher_lock_is_active`（134） | 保留验证锁优先于旧 marker；fixture 的 owner 无 `pid`，实际证明的是**不可回收**锁阻挡读取，不是操作系统已确认运行的 publisher。宜断言 `web publish lock is active:`，当前只查 `"publish lock"`。`publish_lock.rs:11–28、134–141`。 |
| `rejects_a_marker_that_omits_an_index_referenced_asset`（148） | 保留，宜让资产实际存在但仅 marker 漏列，并检查 `has no digest for published file`；现夹具物理文件也不存在、断言只查路径，无法隔离遗漏与缺文件。`manifest.rs:33–48、142–146`。 |
| `rejects_a_published_asset_whose_digest_does_not_match_the_marker`（161） | 保留，实际文件存在、账面和实物不同；宜检查 digest 诊断而不只查路径。`manifest.rs:119–133`。 |
| `accepts_a_stable_complete_published_manifest`（176） | 保留，完整 CSS/JS/index 正例验证可以成功读取。`manifest.rs:72–152`。 |
| `stale_lock_recovery_requires_a_parseable_owner_pid`（195） | 保留，实际只覆盖 `pid` 缺失、probe 未调用、锁保留；非零约束、错误类型和溢出没有覆盖。`publish_lock.rs:134–142`。 |
| `stale_lock_recovery_preserves_a_lock_while_its_owner_is_alive`（213） | 保留，注入 `Ok(true)`，检查准确 PID 和保留锁。`publish_lock.rs:144–150`。 |
| `platform_process_probe_recognizes_the_current_process`（232） | 保留唯一真实 OS probe 正例。Windows `OpenProcess` / `GetExitCodeProcess`，Unix `kill(pid, 0)`；测试本身未 cfg，非 Windows/Unix 的显式 `Err` 分支必失败。若纳入其他平台，按 `publish_lock.rs:249–324` 的平台合同加同条件或单独断言不支持。 |
| `stale_lock_recovery_preserves_a_lock_when_liveness_cannot_be_proven`（240） | 保留，注入 `Err`，与确认活着不同。`publish_lock.rs:144–147`。 |
| `stale_lock_recovery_reclaims_only_a_lock_whose_owner_has_exited`（259） | 保留，注入 `Ok(false)` 后 canonical 锁消失；不能证明实际死进程判定、无 quarantine 残留、或换 owner 竞态。`publish_lock.rs:152–194`。 |
| `active_lock_waiting_has_a_bounded_retry_budget`（278） | 保留意图；当前只测常量乘积 ≤5 秒，不能证明实际循环停止或不无限等待。真实循环为 `build.rs:68–79`，还包含文件 I/O；若要验证执行，注入计时/休眠或计数，避免真等 5 秒。 |
| `snapshot_excludes_live_files_missing_from_the_ready_marker`（288） | 保留。快照文件集必须精确匹配 manifest，且清掉旧快照残余，两种负样本均有。`snapshot.rs:190–215`。 |
| `snapshot_is_detached_from_later_live_publish_mutation`（315） | 保留。修改 live index/JS 后快照字节不变，防止误用硬链接或 live 路径。`snapshot.rs:190–197`。 |
| `snapshot_copy_rechecks_the_destination_digest`（336） | 保留。copy 成功返回但目标字节被破坏，验证目标重读验哈希（`snapshot.rs:123–146`）；不验证上层失败清 staging。 |
| `prebuilt_mode_snapshots_without_invoking_the_source_builder`（366） | 保留。闭包调用会 panic，正例证明预制分支只快照现有发布。`build.rs:82–90`。 |
| `source_build_mode_snapshots_the_publish_created_by_the_builder`（381） | 保留。真实 prepare 先调夹具 builder，再读取其新 marker/index；不证明真 `npm` 成功（真实启动见 `build.rs:141–154`）。 |
| `generated_rust_embed_source_targets_only_the_out_dir_snapshot`（400） | 保留但主要是文本接线断言；传入的 `snapshot` 实际是 `out_dir` 的兄弟目录，不证明主入口的 `OUT_DIR.join(...)`，也未加载生成资源。真实接线 `build.rs:139–163`、`embed_source.rs:5–31`。 |
| `snapshot_path_is_exported_to_rustc_for_build_diagnostics`（425） | 保留。精确核对 Cargo directive 字符串，不证明 rustc 环境实际注入；`embed_source.rs:34–46`、`build.rs:189–193`。 |

额外边界：

- `tests/python/test_gateway_standalone_web_readiness.py:72、135、201、270` 测 JS 发布者/marker，与 Rust 消费者功能相邻，不是重复证据。当前 Rust 测试未覆盖 `publish_lock.rs:203–245` 的无 `owner.json` 回收例外（不同于 malformed owner）；也未覆盖 `build.rs:169–188` 后加的 Brotli 产物。后者在默认 `management-ui` Cargo 编译中实际执行，即使 `GATEWAY_PREBUILT_WEB_UI=1` 也需要 `node`；单测 closure 不执行这些工具。
- Web 夹具借 `CURRENT_DIR_LOCK` 管理进程级 CWD，使用 `env::temp_dir()`（`tests/prebuilt_web_ui_build_contract.rs:16、25–44、85–89`）。保留独立入口下，测试内所有 CWD 改动都走同一个锁；若迁进其他集成入口，不能假设该锁会隔离别的模块。也未证当前环境的 temp 绝对路径符合 `C:` 热存储边界，执行前应核实。

## 记录 6

**更正上一批计数：`smoke` 17 个，`prebuilt_web_ui_build_contract` 17 个，共 34 个。** 按测试属性重新计数，上一批逐例列表未漏，错误仅在汇总数字。

本批只读核对了 Gemini 独立入口和 auth/billing 聚合入口的前五个完整模块（含其二级挂载），共 **40 个登记用例：Gemini 1，auth/billing 39**。未修改、编译或运行。auth/billing 全入口共 **86 个登记用例**：直接模块 45，账户组选路子树 13，现金计费子树 15，刷新凭据子树 13；此数包含 `#[ignore]` 和互斥 feature 分支，不是单次运行数。

## Gemini 编译裁剪合同

- `disabled_gemini_execution_entrypoints_refuse_without_network`（`tests/gemini_web_disabled_execution_contract.rs:2–81`）：保留。用真实编译出的入口验证普通、流式、语音、转写全部返回 `gateway_provider_line_compiled_out`，配置的 loopback 代理未收到连接。Owner：`src/upstream/gemini/web_reverse/disabled.rs:12–60`。仅当 `line-gemini-web-reverse` 和 `line-gemini-canvas-program` 都关闭才注册；需要本地 TCP，不需要外网或凭据。它证明四个 **Web 入口** 在该组合下拒绝，不直接调用 Canvas API；语音/转写复用 chat 请求夹具，证明的是拒绝先于业务处理，不是有效媒体载荷合同。

## 余额、访问密钥编辑、管理密钥槽位

以下文件位于 `tests/consolidated_suites/auth_and_billing/`。

| 用例 | 回归合同和审查意见 |
|---|---|
| `access_balance_contract.rs:189` `sqlite_spending_contract` | 保留。真实 SQLite 保存密钥后跑共享 spending 序列，覆盖余额调整、预留、结算、退款及额度边界；`src/access_balance.rs:36–110` 是运算入口。 |
| `access_balance_contract.rs:199` `sqlite_rotation_restart_and_inflight_deletion_share_one_account` | 保留。轮换、删除旧密钥后，旧预留仍可结算到新凭据共享账户，禁止用旧 ID 再预留，重开数据库后余额仍为 `(100,93)` 且新 token 可认证。 |
| `access_balance_contract.rs:259` `postgres_spending_contract` | 保留为外部数据库合同。与 SQLite 共享逻辑不是重复：真实 PostgreSQL 路径及禁用 Redis 后读取余额。`#[ignore]`，要求 `GATEWAY_TEST_BALANCE_POSTGRES_URL` 指向可丢弃且允许自建 schema 的库；`DROP SCHEMA … CASCADE` 只在用例走到末尾执行，断言失败可能留隔离 schema。 |
| `access_key_editor_contract.rs:19` `sparse_patch_preserves_dormant_groups_and_enforces_merged_limit` | 保留。编辑保留休眠组、针对合并后的数量上限拒绝追加且不改原值；与组 ID 解析、线上路由授权不同。 |
| `access_key_editor_contract.rs:79` `managed_copy_and_quota_wire_contract` | 保留。真实 Router+SQLite 串起密钥创建、仅管理者可复制、`no-store`、不出现在 catalog、非 loopback/错误方法阻止、非法配额/到期时间/未知组不写入、有效 PATCH 和撤销后不可读。宜把 `:113、223–227` 的 `!is_success()` 收紧为合同指定拒绝状态，且检查 `:215–222` 撤销操作响应；否则通用服务故障也可通过部分负例。 |
| `console_key_slots_contract.rs:29` `disabled_keys_persist_and_passwordless_sessions_stop_when_a_key_is_enabled` | 保留。禁用 key 持久化且不得认证，恢复启用后已签发的本地免密 marker 失效。`src/console/auth/key_slots.rs:6–20`、`src/console/auth.rs:146、275–329`。 |
| `console_key_slots_contract.rs:89` `marker_keeps_remote_policy_and_cannot_forge_transport_context` | 保留。显式 peer 模拟 loopback、远端和无 peer；并发打不带显式 peer extractor 的 `/costs`，验证 task-local 认证上下文不串。loopback `503` 是通过认证后无 PostgreSQL，不是业务成功。 |
| `console_key_slots_contract.rs:154` `set_slot_http_contract_and_old_ring_defaults_preserve_credentials` | 保留。实际 `setSlot` 路由检查 `401/400/200`，再删旧 key-ring 记录的 `enabled` 字段，验证 legacy 记录仍启用、凭据不丢。 |

## 账户组合同（16 个）

生产 owner：组 ID `src/access_key_groups.rs:12`，约束及无候选分类 `src/pipeline/stage_route/account_group.rs:73`，等待/容量策略 `src/pipeline/request_budget_wait.rs`、`src/pipeline/request_budget_capacity.rs`。`access_key_groups_contract.rs:1–13` 挂载下列五个子模块及共享夹具。

| 用例 | 回归合同和审查意见 |
|---|---|
| `access_key_groups_contract.rs:117` `group_metadata_is_bounded_and_distinguishes_legacy_from_deny_all` | 保留。缺字段是 legacy；显式空 `[]` 是 deny-all；非法值和边界拒绝。 |
| `access_key_groups_contract.rs:142` `multi_group_keys_filter_models_accounts_edits_rotation_and_live_membership` | 保留。管理 API、模型列表、推理、改组、轮换、动态成员、重启闭环；确保禁组请求未转发。 |
| `access_key_groups_contract.rs:376` `default_accounts_restrict_declared_models_without_breaking_aliases_or_mappings` | 保留。解默认组账户时保留显式 alias/mapping，同时不能放开未声明模型。 |
| `tests/access_key_groups_contract/attribution.rs:5` `unavailable_accounts_are_attributed_and_concrete_account_model_enables_backup` | 保留。明确验证未发起上游尝试、`account_disabled` 及凭据引用的审计归因、备选只有具备具体账户模型后才发送，且审计不泄漏秘密。 |
| `dispatch.rs:5` `disabled_preferred_provider_uses_authorized_backup_and_unavailable_is_not_forbidden` | 保留。与 attribution 有备用账户重叠，但另保护仅获首选授权的密钥得到 `503` 而非权限错误，且不会越组调用备用。 |
| `capacity.rs:164` `capacity_responses_json_recovers_without_restart` | 保留。缓冲 Responses 一次容量拒绝后原进程恢复，成功且恰好两次发送。 |
| `capacity.rs:168` `capacity_first_nonsticky_responses_stream_recovers_without_restart` | 保留。与上一条共享夹具，但保护非 sticky 流在首事件前的真实输出路径，不等同 JSON。 |
| `capacity.rs:173` `capacity_twice_returns_original_error_then_recovers_in_same_state` | 保留。连续拒绝时对外保持原 `429`、错误码、消息和 `retry-after: 4`，后续请求使用同一状态恢复。 |
| `ip_block.rs:138` `ip_block_http_switches_authorized_provider_without_poisoning_credentials` | 保留。HTTP IP block 切换到已授权备用；其他模型仍可用，同凭据没有被误伤，单组密钥不越界。 |
| `ip_block.rs:143` `ip_block_stream_start_switches_authorized_provider_without_replaying_tools` | 保留独立流式分支；夹具模拟的是流启动、授权切换的安全边界，不能推广为已开始交付工具调用后的恢复保证。 |
| `recovery_wait.rs:60` `recovery_json_survives_more_than_six_explicit_capacity_refusals` | **明确重复候选**。调用 `recovers(7,false,false)`，同文件 `:69–70` 唯一差别是次数为 17；两者同一 helper、协议、断言，未看到针对第 7 轮的独立分支。保留更强门槛或合并为一表。 |
| `recovery_wait.rs:64` `recovery_sse_before_first_event_and_tool_declarations_are_safe` | 保留。`recovers(7,true,true)` 是流式、有工具声明且还未发首事件的独立条件。 |
| `recovery_wait.rs:69` `one_request_survives_more_recovery_rounds_than_the_per_key_slot_limit` | 保留。`recovers(17,false,false)` 检验同一请求的内部轮次不被误记为每 key 并行请求槽位。 |
| `recovery_wait.rs:74` `bounded_wait_stops_at_original_deadline_without_an_extra_send` | 保留。原始总时限、归还原 `429`、事后不继续发送。`<=2` 不等同于验证第二次发送时间；`10ms` 真睡眠是调度同步的潜在脆弱点，未实证抖动。 |
| `recovery_wait.rs:108` `real_http_disconnect_cancels_long_wait_without_background_replay` | 保留真实 TCP 回归。第一发后关闭客户端，等 5 秒，无第二发送；与 `oneshot` 请求取消不同。它证明的是 5 秒观察窗口，不是无限期证明。 |
| `recovery_wait.rs:138` `waiting_request_rechecks_manual_disable_and_entitlement_group_membership` | 保留。等待中更新手动禁用或移出授权组，两种情况都 `403` 且只有首次上游调用；使用真实 loopback 首次拒绝、之后推进虚拟时钟。 |

## 现金计费合同（15 个）

用例位于 `tests/cash_billing_contract/`。共享 `fixture.rs:38–80` 为 SQLite 本地模式加 loopback 模拟上游，不对真实服务商计费。Owner：`src/cash_billing/admission.rs:32`、`pricing.rs:13`、`finalization.rs:14`。

| 用例 | 回归合同和审查意见 |
|---|---|
| `default_group.rs:6` `implicit_default_group_authorizes_and_bills_without_a_document_migration` | 保留。无迁移时隐式默认组仍授权并入账，结算组 `default`、金额 160。 |
| `key_status.rs:15` `management_toggle_and_delete_preserve_cash_history` | 保留。管理禁用/重新启用/删除的准入变化不能改变历史余额、账本，也不允许删除后继续发送。 |
| `pricing_read.rs:7` `pricing_read_is_authorized_redacted_and_preserves_partial_updates` | 保留。读接口权限、`no-store`、不泄漏秘密，部分更新保留旧值并进入后续结算；拒绝分支 `:12` 只断言非成功，可收紧到对应身份错误。 |
| `safety.rs:10` `fixture_setup_future_is_boxed_on_default_windows_test_stacks` | 保留为**夹具防回退**，不是产品合同。只验证 `size_of_val(&Fixture::new()) <= 32`，不执行 future、不验证 Windows 默认栈实际承载；`Fixture::new` 当前显式返回 boxed future（`fixture.rs:38–40`）。 |
| `safety.rs:15` `changing_quota_units_between_checks_cannot_bypass_cash_admission` | 保留。早期检查和实际准入间切换额度单位，须 `key_quota_changed` 且零上游调用。 |
| `safety.rs:44` `missing_tariffs_unknown_bounds_and_exhaustion_are_rejected_before_upstream` | 保留。缺费率、未知上界、耗尽等不同拒绝在发送及建账前完成；明确断言零上游、空账本。 |
| `safety.rs:93` `concurrent_http_admissions_do_not_spend_reserved_cash_again` | 保留。第一请求持有预留，第二不得双花；恰好一次上游发送，最终结算 240、预留归零。 |
| `safety.rs:127` `malformed_or_missing_upstream_usage_is_pending_not_a_free_invoice` | 保留。未证用量不结算免费，保留四条 pending 及正预留，已花费仍为零。 |
| `safety.rs:155` `ledger_is_management_only_and_bad_prices_do_not_mutate_the_previous_tariff` | 保留。账本权限与非法费率变更原子性；后续账单仍沿用旧费率，且现金余额不混入 token/message 字段。与 pricing_read 的读接口/部分更新不同。 |
| `settlement.rs:7` `buffered_and_sse_use_actual_usage_lowest_authorized_or_explicit_group` | 保留。JSON 默认选最低授权组、SSE 显式选组且有 `[DONE]`；真实用量入账与目录金额相符，总额 560。 |
| `settlement.rs:44` `changing_all_three_tariff_layers_cannot_reprice_a_reserved_request` | 保留。执行中更改三层价格不重算已预留请求，旧单 240、新单 2700。 |
| `settlement.rs:79` `anthropic_cache_and_cross_protocol_stream_bill_input_once` | 保留。Anthropic cache 与跨协议适配流，缓存输入分列而不重复计费。 |
| `settlement.rs:98` `selected_account_not_card_summary_determines_the_account_multiplier` | 保留。以选中的 `account-b` 而非卡片总览计费，结果 120；与组倍率选择不同。 |
| `lifecycle.rs:8` `rotation_limit_edits_and_restart_preserve_one_cash_account_and_old_inflight_bill` | 保留。现金账户在额度编辑、轮换、重启后延续，旧在途请求仍入同一账；SQLite token 余额用例不是现金账本替代。 |
| `lifecycle.rs:54` `cancellation_before_response_and_mid_stream_retains_reservations` | 保留。响应前取消与 SSE 中断均保持 pending 和预留，不记已花费；与缺 usage 的正常完成路径不同。 |

**剩余未逐例核对：47 项。** 精确余项为 `console_refresh_grant_contract.rs` 及其 Redis、receipt 子模块（20，Redis 6 个 `#[ignore]`）；`credential_key_reveal_contract.rs`（1）；`internal_management_access_contract.rs`（4）；`internal_management_routes_contract.rs`（4）；`kiro_oauth_runtime_contract.rs`（6，存在互斥 feature）；`phase3_access_reliability_contract.rs`（8）；`request_fallback_authorization_contract.rs`（4）。范围对应 `tests/suite_auth_and_billing.rs:13–26`。

## 记录 15

在 `c4a385c5` 完成 auth/billing 剩余 **47 个登记用例**的只读审阅；加上前批 39 个，该入口 86 个已逐例核对。另审了实际挂载的协议目标矩阵 2 个用例。未修改文件、未编译、未执行用例或访问外部服务。

## 刷新凭据持久化：20 个

本地 owner：`src/console/persistence/refresh_grants.rs:97–162`；Redis owner：`src/console/redis_store/refresh_grants.rs:113–215`。下述本地用例使用合成 token 和实际文件持久化，不访问 issuer。夹具在 `tests/consolidated_suites/auth_and_billing/console_refresh_grant_contract.rs:16–41` 用 `env::temp_dir()` 创建根目录；该 fixture 没有清理实现，三组用例重复跑会留下测试文件。以下文件简称均对应仓库中的实际路径。

### 本地 grant

文件：`tests/consolidated_suites/auth_and_billing/console_refresh_grant_contract.rs`。

| 行 / 用例 | 合同与处理 |
|---|---|
| 80 `local_bootstrap_metadata_difference_does_not_change_the_authorized_document` | 保留。同文档而 bootstrap metadata 不同仍可 reserve；保护本地授权等价性，不等于 Redis 原始 revision CAS。 |
| 95 `same_tokens_with_extended_expiry_have_a_safe_published_successor_and_permanent_history` | 保留。同 token 家族、不同 material；发布确认前阻止再 reserve，确认后允许，旧 material 文件保留 `Published`。 |
| 155 `editing_expiry_or_access_cannot_escape_an_unknown_refresh_token_family` | 保留。未知发送结果的 family 不会因改 access 和到期时间变成可重发；旧 revision 同时返回 `Stale`。 |
| 187 `dangling_or_corrupt_head_never_becomes_an_absent_intent` | 保留。悬空或非法 head 必须报错，不能按首次发送处理。 |
| 214 `abandoned_send_intent_survives_new_persistence_and_never_becomes_a_lease` | 保留并准确表述边界。重开本地持久化仍返回同一 `Sending`，Debug 不泄漏 token；未跨计时边界，因此本用例只证重开不重新授予，不单独证明任意时间后仍如此。 |
| 244 `result_is_immutable_replayable_and_cannot_claim_publication_before_authority` | 保留。同一 result 幂等，冲突拒绝，错误 authority 不得标记发布，再 reserve 回放原记录。 |
| 307 `malformed_unknown_and_oversized_records_fail_closed_without_secret_errors` | 保留并加强。非法记录、未知版本、过大记录及无效 result 拒绝；`:314` 仅检查错误不包含**整串**输入，现有输入也没有独立秘密哨兵，不能阻止局部泄漏。可像 Redis/receipt 用例一样检查独立标记。 |

### Nous receipt

文件：`tests/console_refresh_grant_contract/receipt.rs`。这些是 receipt/发布状态合同，不是 Nous 实网换 token；`:233` 的 JWT 签名也是合成字节。

| 行 / 用例 | 合同与处理 |
|---|---|
| 35 `nous_receipt_is_recoverable_without_becoming_a_publishable_result` | 保留。直接读带不可用 access/到期字段的 receipt 记录，仍 `Sending`、无 result、Debug 隐去 successor；独立保护记录读取格式。 |
| 58 `nous_receipt_is_immutable_durable_and_never_releases_the_consumed_old_grant` | 保留。相同 receipt 写入幂等，竞争 successor 拒绝，重开后旧 grant 不可再发，捏造 result 或提前发布失败。 |
| 121 `nous_received_result_requires_its_exact_admissible_successor` | 与 `:58` 末段有明显重叠；独有条件是 receipt refresh 等于已消费旧 token，而伪造 result 的两种 token 都不同。保留该边界，或并入 `:58` 的负例表；不宜当作已验证每种差异独立拒绝。 |
| 148 `nous_legacy_generic_result_without_receipt_remains_readable_and_unchanged` | 保留意图。保护无 receipt 时保存及回读旧式 result 的形状；当前由当代 writer 生成再读回。若要证明真实旧版本兼容，另需固定旧 wire 样本。 |
| 176 `nous_receipt_storage_obligation_survives_revoked_authority_without_publishing_secrets` | 保留。发布权已转移仍必须持久化迟到 receipt，但不改 routes YAML/当前 revision，不能标记发布；旧 revision reserve 为 `Stale`。 |
| 215 `nous_receipts_cannot_be_attached_to_another_issuer_or_malformed_record` | 保留。错误 issuer 拒绝；畸形持久化记录拒绝，错误中不带独立 successor 哨兵。 |
| 233 `nous_exact_validated_receipt_can_advance_without_downgrading_on_late_acknowledgement` | 保留。错误到期时间不能升级，确切合法 result 能升级到 `Result`、再到 `Published`；迟到 receipt ACK 在两阶段均不回退。 |

### Redis（6 个全为 `#[ignore]`）

文件：`tests/console_refresh_grant_contract/redis.rs`。必须显式设置 `GATEWAY_REFRESH_GRANT_REDIS_TEST_URL`，host 强制为 `127.0.0.1`（`:11–25`），使用随机 namespace 和真实 Lua；不会 `FLUSH`，也未见用例结束清理 namespace。应继续只用一次性 Redis，即使是 loopback。与文件持久化的同类合同不互相替代。

| 行 / 用例 | 合同与处理 |
|---|---|
| 83 `pooled_backend_accepts_bootstrap_metadata_but_preserves_the_real_immutable_revision_raw` | 保留。真实原始 revision JSON 与调用者 metadata 不同，仍可 reserve；Redis 内原始值不被重写。 |
| 111 `concurrent_instances_have_one_confirmed_sender_and_no_lease_expiry` | 保留。两个 store 共享 namespace 并争用，准确一个 `Reserved`，后续 `Existing`，head/material TTL 都是 `-1`。 |
| 146 `durable_result_replays_and_same_tokens_can_renew_only_after_proven_publication` | 保留。Redis 上幂等写、发布前阻止、确证后续任、旧结果仍可获得。 |
| 217 `authority_cas_rejects_stale_snapshot_without_creating_a_send_intent` | 保留。先更新 authority，旧 snapshot 返回 `Stale` 且未创建 family head。 |
| 243 `unknown_family_blocks_edited_access_and_expiry_but_not_another_namespace` | 保留。同 namespace 编辑材料不能绕过，另一 namespace 仍可独立 reserve。 |
| 283 `malformed_or_oversized_head_and_unknown_record_do_not_reset_consumption` | 保留。真实 Redis 中非法/超长/悬空 head 及未知/超大 material 不会误开放，且不泄漏哨兵。 |

## 凭据查看和管理鉴权：9 个

以下文件位于 `tests/consolidated_suites/auth_and_billing/`。Router 夹具无 PostgreSQL；可以证明真实路由响应及准入与依赖故障的相对顺序，不能把用例名的 `before_io` / `before_side_effects` 当作已有零副作用探针。

| 文件:行 / 用例 | 合同与处理 |
|---|---|
| `credential_key_reveal_contract.rs:10` `reveal_requires_grant_and_exact_account_revision` | 保留。无 grant `403`、有 grant 精确凭据及 `no-store`、未知 provider/account `404`、旧 revision `409`，错误无密钥，支持明确继承。Owner `src/http/routes/internal_console/credential_secret.rs:21`；继承分支 `:82–85` 宜也检查 `200` 和 `no-store`。 |
| `internal_management_access_contract.rs:172` `control_reads_reject_missing_and_public_credentials_before_io` | 保留。凭据、访问密钥、项目及用量读域的路由矩阵，缺 token 或把公共 key 放在管理头都必须 `401` 且消息严格一致。 |
| `internal_management_access_contract.rs:197` `control_mutations_reject_forged_actors_before_writes` | 保留。凭据及访问控制写域不能凭 `x-user-id` / `x-operator-user-id` 获权；覆盖 `:33–164` 列举的操作。现断言只有 `401`。 |
| `internal_management_access_contract.rs:220` `legacy_user_credential_aliases_keep_the_management_gate` | 保留。旧 `/v1/internal/user-credentials/{issue,verify,revoke}` 别名各须 `401`，不被上一个 canonical 路由矩阵替代。 |
| `internal_management_access_contract.rs:243` `admitted_control_reads_preserve_the_missing_database_response` | 保留。八条凭据/项目/访问读路由经管理凭据后走到无库 `503`，不是业务成功；当前不检查响应原因。 |
| `internal_management_routes_contract.rs:76` `all_management_reads_reject_missing_or_public_credentials_before_io` | 保留。与 `access:172` 同类型但不同路由集合：诊断、审计、分析、provider；`all` 不表示全仓所有新增路由（集合见 `:13–73`）。 |
| `internal_management_routes_contract.rs:103` `management_mutations_reject_forged_actors_before_side_effects` | 保留。分析导出/运维与 provider 操作授权，不同于凭据写矩阵；只断言 `401`，未捕获真实副作用。 |
| `internal_management_routes_contract.rs:206` `supported_management_tokens_preserve_unconfigured_database_response` | 保留。对四条诊断/provider 路由、三种支持的 header 检查准入后 `503` 和 JSON 错误消息；不是 `access:243` 的重复。 |
| `internal_management_routes_contract.rs:242` `invalid_explicit_management_token_cannot_fall_back_to_valid_bearer` | 保留。显式错误管理头不得因同时存在有效 Bearer 而获权。 |

两个管理矩阵可复用断言辅助函数，但路径集合和 token 场景不同，不宜只保留一组。

## Kiro OAuth 编译与凭据绑定：6 个登记用例

文件：`tests/consolidated_suites/auth_and_billing/kiro_oauth_runtime_contract.rs`。`compile`（`:19–20`）实际只运行 `RouteConfigStore::from_document`，这些都不是运行期发送验收。较低层真实 sender 另见 `src/upstream/client/tests/kiro_oauth_runtime.rs:10、90、124`。

| 行 / 用例 | 合同与处理 |
|---|---|
| 25 `kiro_oauth_runtime_compiles_with_separate_directory_and_profile_regions` | 保留；仅 `line-kiro-official-vendor-api` 启用注册。独立 directory/runtime 区域的有效配置必须登记一个 provider。 |
| 32 `kiro_oauth_runtime_empty_template_pool_compiles_without_inventing_registration` | 保留；同上 cfg。空池可编译但没有候选，不隐式造账户。 |
| 43 `kiro_oauth_runtime_rejects_missing_registration_and_cross_product_overrides` | 保留意图并加强。分别删 registration 或跨认证模式/目标；当前无 cfg、仅 `is_err()`，在裁剪构建里整份基线本来就不能编译，三个负例可全假绿。宜和正例同 cfg，并先确认未改基线可编译，再匹配错误类别。 |
| 56 `kiro_oauth_runtime_requires_explicit_matching_profile_and_fixed_audience` | 同样需要修正假绿条件。负例覆盖 profile 缺失/类型/不匹配、非固定 host 或 path、认证头覆盖；禁用 feature 时只能证明编译失败，不能证明这些校验在工作。 |
| 80 `kiro_oauth_runtime_profile_keep_is_bound_even_with_the_same_region` | 保留；仅启用 feature 注册。`keep` patch 不能把现有秘密转移到同 region 但不同 profile（`src/console/secrets.rs:316`）。 |
| 101 `kiro_oauth_runtime_compiled_out_cannot_create_a_sender` | 保留为**裁剪配置拒绝**，仅禁用 feature 注册；`compile().is_err()` 未创建或探测 sender，宜核对裁剪专属错误或缩窄测试名称。 |

## 内部边界、限流与 Splitter：8 个

文件：`tests/consolidated_suites/auth_and_billing/phase3_access_reliability_contract.rs`。全部是直接调用辅助层的测试，不是 HTTP、Redis 或进程级集成。

| 行 / 用例 | 合同与处理 |
|---|---|
| 17 `internal_surfaces_fail_closed_without_configured_tokens` | 保留并加强。两个 surface 都应 `503`；`:26–30` 对每个 surface 均接受任一个错误码，交换码也能通过，宜逐面绑定期望码。 |
| 35 `internal_surfaces_require_the_exact_configured_token` | 保留。管理错误 token 被拒，正确 Bearer 准入，BrowserExecutor 接正确 `x-internal-api-key`。未双向覆盖两种 surface 之间 token 混用。 |
| 66 `access_boundaries_reject_cross_tenant_and_cross_project_bindings` | 保留。相同边界正例、跨租户/项目各独立拒绝且精确 `access_boundary_mismatch`。 |
| 94 `scoped_resource_ids_reject_ids_outside_the_resolved_boundary` | 保留。边界确定后，资源列表仍须逐项受允许集合约束，错误指向 `bundle-b`。 |
| 106 `rate_limit_scope_keys_cover_project_key_model_endpoint_and_provider` | 保留。五作用域齐全、五 key 不重；不证明 model/endpoint 规范化结果或实际执行限流（owner `src/rate_limit/rules.rs:60`）。 |
| 139 `rate_limit_scope_keys_are_tenant_project_and_component_collision_safe` | 保留。两个可能发生分隔符歧义的 tenant/project tuple 在各作用域都不碰撞；未穷举组件。 |
| 173 `splitter_routes_only_workers_in_the_active_state` | 保留为 `can_receive_traffic` 枚举合同（`src/splitter.rs:142`），不证明运行时选择器确实调用了它。 |
| 182 `splitter_replacement_requires_ready_cutover_before_old_worker_drain` | 保留枚举状态机证据，测试名偏强。分别构造新/旧状态过渡并拒绝 `Starting→Active`（`src/splitter.rs:146`），但两个实例没有共同控制器，不能证明运行中先 cutover 再 drain。 |

## fallback 授权来源：4 个

文件：`tests/consolidated_suites/auth_and_billing/request_fallback_authorization_contract.rs`；owner `src/routing/config/snapshot.rs:152–177`。均只解析候选，不发请求。

| 行 / 用例 | 合同与处理 |
|---|---|
| 16 `automatic_support_or_all_provider_fallback_never_authorizes_replay` | 保留。无模型、alias、未知模型仍可有自动候选，但没有显式 provider provenance；不证明 pipeline 重放本身被拦。 |
| 29 `enabled_matching_rules_preserve_alias_priority_dedup_and_exact_ids` | 保留。alias、优先级、去重、无关规则排除；替换当前文档不追改旧快照。旧快照目前只断言 2 个 ID，可加强为精确原序列。 |
| 72 `disabled_matches_do_not_fall_back_to_automatic_authority` | 保留。禁用的显式匹配必须是空候选和 `Some([])`，不可偷换成“没有显式规则”的 `None`。 |
| 86 `explicit_rules_cannot_bypass_an_account_group_filter` | 保留。显式规则列出两个 provider，但授权账户组只留下一个实际候选。`src/routing/config/candidates/fallback_tests.rs:61–79` 保护的是账户组能否**扩张**候选的另一方向。 |

## 附：实际协议目标矩阵

未找到 `tests/suite_protocol_matrix.rs` 或同名跟踪文件。最接近且明确挂载的是 `tests/suite_web_and_media_contracts.rs:53–54` → `tests/consolidated_suites/web_and_media_contracts/protocol_target_matrix_contract.rs`，只读审了该模块：

- `:64` `override_is_closed_without_development_build_gate`：保留关门合同，非开发构建收到调试头返回 `400/debug_protocol_override_disabled`。`:65–67` 在 `dev-protocol-override && debug_assertions` 时提前返回，导致“绿但未测”；可改成互补的 `#[cfg(not(all(...)))]`，并让门禁明确在两种构建跑不同测试。
- `:89` `seven_ingress_formats_reach_both_targets_with_output_limits`：保留。仅上述开发构建注册，真实 loopback MockPeer 检查七种入站协议 × Chat/Messages 两种发现目标共 14 次；校验目标路由、调试头不外送、`max_tokens=32`、输入映射、不泄漏来源配置，以及未发现的 Bedrock 不回落、不额外发送。不是实网联调，也不等同于逐事件消费客户端流。

## 记录 19

基线 `c4a385c5`。按 `tests/suite_runtime_and_storage.rs:4–15` 的实际挂载顺序，审完前五个模块，以及第六个 `pipeline_send_runtime_contract` 中 `:1–29` 挂载的 11 个用例模块，共 **65 个登记用例（29 + 36）**。`config`、`fixture`、`support` 是辅助模块，无登记用例。未修改、编译或运行。

## Browser executor、HTTP、SQLite、Nous（29 个）

以下五个文件都位于 `tests/consolidated_suites/runtime_and_storage/`。行号指测试函数。

### `browser_executor_runtime_contract.rs`（10 个）

全部 `#[ignore]`。`tests/browser_executor_runtime_contract/fixture.rs:32–64` 要求 `GATEWAY_BROWSER_EXECUTOR_TEST_REDIS_URL`、`GATEWAY_BROWSER_EXECUTOR_TEST_RUN_ID`，且 Redis 的 `gw:browser_executor:contract_run` 必须匹配。实际验证 Redis 租约状态，不启动浏览器。Owner：`src/browser_executor_runtime/leases.rs:18、129`。

| 行 / 用例 | 独有合同与处理 |
|---|---|
| 50 `current_owner_clean_release_preserves_metadata` | 保留。当前 owner 正常释放解锁，slot 回 `Warm`，保留原元数据。 |
| 56 `current_owner_failed_release_records_cooling` | 保留。相同 release 路径，但失败原因必须让 slot 进入 `Cooling`，不可当作正常释放。 |
| 62 `superseded_release_preserves_the_replacement_owner` | 保留。旧 owner 的迟到释放不能清除新 owner 或覆盖当前 slot。 |
| 80 `expired_release_does_not_change_slot_availability` | 保留。锁已过期且无替代 owner 时，释放只更新旧租约，不改 slot。与上一条的“已有新 owner”不同。 |
| 93 `malformed_slot_release_retains_the_owned_lock` | 保留。存在但无法解析的 slot 必须报 `ServerError` 且保留锁，不做部分释放。 |
| 115 `missing_slot_does_not_prevent_owned_lease_cleanup` | 保留。slot 完全不存在可以清掉本 owner 的租约/锁，但不凭空重建 slot；与畸形数据故障不同。 |
| 137 `representable_ttls_keep_defaults_minimum_and_retention` | 保留。检查实际 Redis TTL、默认值、最小值和历史保留期，不只是测试参数解析。 |
| 188 `overflowing_retention_ttl_is_rejected_before_locking` | 保留该边界，适合与后两条参数化。`u64::MAX` 拒绝且不写锁、slot 或租约；未检查具体拒绝分支。 |
| 194 `signed_timestamp_overflow_is_rejected_before_locking` | 同上，边界 `i64::MAX as u64`，不应删除输入覆盖。 |
| 200 `unsigned_timestamp_overflow_is_rejected_before_locking` | 同上，边界 `i64::MAX as u64 + 1`。三条共用 `assert_invalid_ttl`，都只要求 `400` 及未写入；不能仅凭名称声称已分别命中三种错误分支。 |

### `http_client_connection_contract.rs`（4 个）

都用真实 `127.0.0.1` TCP、HTTP/1 和 `src/http_client.rs:23` 的 Gateway builder；无外部服务、无 ignore/cfg。

| 行 / 用例 | 独有合同与处理 |
|---|---|
| 21 `cloned_client_reuses_a_connection_after_a_completed_body` | 保留。读完响应体后通过 clone 发第二次请求，必须复用同一连接；不扩大为跨协议或未读完正文也复用。 |
| 50 `temporary_redirect_preserves_post_body_and_content_type` | 保留。307/308 后继续发 POST，正文和 `Content-Type` 保持。 |
| 93 `cross_origin_redirect_strips_authorization_and_cookie_headers` | 保留。不同 loopback origin 上捕获真实第二跳，`Authorization` 和 Cookie 不外送。 |
| 141 `default_and_request_redirect_none_do_not_follow` | 保留。默认/请求级禁跟随均返回原 `302`、`Location` 和正文，不发第二跳。 |

### `http_client_proxy_contract.rs`（9 个）

两个 loopback listener 分辨真实去向，请求到代理时断言 absolute-form、到 origin 时断言 origin-form。父测试用隔离子进程设置环境，Windows `cfg` 仅控制 `CREATE_NO_WINDOW`（`:24–115`），不限制注册平台。

| 行 / 用例 | 独有合同与处理 |
|---|---|
| 121 `default_client_discovers_environment_proxy` | 保留。默认 client 实际走环境 `HTTP_PROXY`。 |
| 126 `no_proxy_environment_bypasses_default_proxy` | 保留。匹配 loopback 的 `NO_PROXY` 应直连。 |
| 131 `explicit_no_proxy_disables_environment_proxy` | 保留。builder `.no_proxy()` 明确禁用环境代理，与匹配 bypass 不同。 |
| 136 `nonmatching_bypass_does_not_load_windows_bypass` | 保留。非匹配环境 bypass 时仍走环境代理；**未固定 Windows 系统 bypass 配置**，不应视为所有系统设置组合都已验证。 |
| 141 `all_proxy_is_used_without_http_proxy` | 保留。缺 HTTP 专用代理时使用 `ALL_PROXY`。 |
| 146 `cgi_ignores_http_but_retains_all_proxy` | 保留。有 `REQUEST_METHOD` 时忽略指向失败端口的 `HTTP_PROXY`，仍使用 `ALL_PROXY`。 |
| 151 `http_proxy_overrides_all_proxy` | 保留。两者都设置时 HTTP 专用代理优先；与 CGI 条件独立。 |
| 156 `environment_proxy_preserves_synthetic_basic_auth` | 保留。带合成用户名密码的 URL 发出精确的代理 Basic 认证，普通场景没有该 header。 |
| 162 `proxy_child` | 保留为辅助入口。虽 `#[ignore]`，八个父测试各用 `--exact … --ignored` 启动，并验 `HTTP_PROXY_CHILD_OK`；因此不是一项未运行的业务合同。直接广跑 `--include-ignored` 必须避免将它当无环境的独立用例执行。 |

### `local_storage_pipeline_contract.rs`（3 个）

Owner：`src/runtime.rs:56`、`src/http/routes/health.rs:37`。无 ignore/cfg。

| 行 / 用例 | 独有合同与处理 |
|---|---|
| 100 `local_mode_ignores_external_databases_and_enforces_http_balances` | 保留。实际 SQLite + Router + loopback 上游；local 忽略外部 DB 配置，覆盖密钥、catalog、有效/无效请求、JSON/SSE 消耗、额度耗尽、恢复/退款和撤销；另有调用方 future ≤32 字节的夹具护栏。部分负例只断言非成功，但上下游计数与余额检查提供额外因果证据。 |
| 292 `config_local_mode_needs_no_redis_and_server_mode_still_requires_it` | 保留合同，**建议隔离执行**。用例在聚合测试进程内修改五个环境变量，只在 Drop 时恢复（`:293–327`），无跨模块进程级隔离；并行路径若读取同名变量可能受影响。未观察到实际失败，子进程模式可复用相邻 proxy 用例做法。 |
| 334 `local_readiness_checks_sqlite_before_any_provider_is_configured` | 保留。空路由时可用 SQLite 的 `/readyz` 返回 `200` 和明确 local 状态；关闭 SQLite 后 `503`。不同于普通 `/healthz`。 |

### `nous_portal_runtime_contract.rs`（3 个）

只执行准备/计划，不向 Nous 发请求。Owner：`src/protocol/call_flow/preparation.rs:32`、`src/upstream/client/request_plan_part_1.rs:27`。

| 行 / 用例 | 独有合同与处理 |
|---|---|
| 19 `nous_responses_uses_chat_messages_and_preserves_function_history` | 保留；`line-nous-portal-oauth`。Responses 输入变成 Chat 请求，并保留工具调用 ID、工具结果关联和声明，目标 path 及 response kind 明确。 |
| 43 `nous_chat_bridge_rejects_remote_responses_state_and_hosted_tools` | 保留；同一 feature。拒绝前序/会话、`store`、`background`、hosted search，不把这些状态假装译成 Chat。 |
| 65 `nous_rejects_foreign_transport_and_identity_before_shortcuts` | 保留意图、加强归因。拒绝外部 base、adapter、CLI profile、cookie、其他 path 和 body 路由覆盖。无 cfg、仅 `prepare(...).is_err()`，无法区分“目标校验命中”与“feature 已裁掉”或其他早期失败；宜在启用构建先验证未改基线，再断言各拒绝归因，单独验裁剪原因。 |

## Pipeline send 前缀（36 个）

以下文件均位于 `tests/pipeline_send_runtime/`，由 `tests/consolidated_suites/runtime_and_storage/pipeline_send_runtime_contract.rs:1–29` 挂载。该前缀没有 ignore 或 feature cfg；`deadline.rs:113` 显式暂停虚拟时钟。主要走 `src/pipeline/stage_send.rs:132`、`src/pipeline/stage_send/admission.rs:111` 和 loopback mock；测试直调 send stage，不应当作完整公网 HTTP、鉴权或计费链路。

| 文件:行 / 用例 | 独有合同与处理 |
|---|---|
| `balance_dispatch.rs:29` `balance_rejection_switches_sibling_in_same_request_and_excludes_it_across_models` | 保留。同请求换同池 sibling；失败账号被跨模型排除，后续缓存路径不重打失败账号。 |
| `balance_dispatch.rs:92` `balance_rejection_falls_back_to_authorized_provider_without_repeated_send` | 保留。已授权**跨 provider** 备用，不反复发给余额失败账号；与同池 sibling 不同。 |
| `balance_dispatch.rs:112` `preoutput_stream_balance_refusal_allows_tool_fallback_but_output_never_replays` | 保留。已提前拒绝的有工具流可以 fallback，已开始输出则候选零发送。 |
| `credential_eligibility.rs:9` `disabled_credential_in_old_queue_is_never_sent` | 保留。候选队列过时也必须在真实发送前再次核实凭据状态，禁用账号零发送。 |
| `credential_eligibility.rs:45` `upstream_disabled_key_is_persisted_before_fallback` | 保留。首次上游表明凭据禁用后，同状态的第二请求不再发送旧凭据。断言表现为 `(1,2)` 网络计数，未跨进程/重开存储验证持久性。 |
| `affinity.rs:65` `mapped_upstream_reads_reliability_under_the_callers_model` | 保留。模型改写后，后续排序仍能按调用方模型读取失败历史；另一个 session 的测试避免只见到 sticky 效果。 |
| `affinity.rs:88` `terminal_upstream_error_releases_session_sticky` | 保留。终止性缓冲错误单次发送，随后请求不再黏住坏 provider。 |
| `affinity.rs:111` `failed_handed_off_stream_releases_session_sticky_without_replay` | 保留。已移交流后来失败，当前请求不重发，下次请求去 preferred；与缓冲错误阶段不同。 |
| `affinity.rs:137` `actual_send_pins_same_session_over_healthy_preferred_provider` | 保留。真实发送固定会话到已选 provider；包含一次取消和两次完成，preferred 始终零发送。 |
| `budget.rs:11` `http_callers_hold_only_a_boxed_pipeline_future` | 保留为栈/结构护栏，不是 runtime 验证；检查调用方持有的 pipeline future 足够小，owner `src/pipeline/mod.rs:402`。 |
| `budget.rs:25` `logical_request_default_budget_prevents_candidate_multiplication` | 保留。默认每个逻辑请求总计六次 `(3,3,0)`，不能按候选放大，预算终止后保留真实错误且不可重试。 |
| `buffered.rs:13` `buffered_success_preserves_wire_model_usage_and_releases_permit` | 保留。上游保持改写模型和授权、对外恢复 caller alias、保留 usage、一次发送并释放 permit/记录成功。 |
| `buffered.rs:53` `transient_failure_retries_then_falls_back_to_next_provider` | 保留。瞬态错误在首 provider 三次再切第二、共四次，核实两者的 AIMD/permit 结果。 |
| `buffered.rs:106` `permanent_client_error_does_not_retry_or_contact_next_candidate` | 保留。永久 `400` 不用瞬态策略，只首次发送、下一候选零发送并归还 permit。 |
| `buffered.rs:139` `cancelling_while_queued_consumes_no_admission_or_outbound_attempt` | 保留。排队中**调用方取消**，零发送/零尝试且不释放他人 permit；与请求 deadline 自行到期不同。 |
| `deadline.rs:16` `deadline_while_queued_has_zero_sends_and_preserves_other_permits` | 保留。超时而非调用方取消；同请求重入仍不可发送，其他十个 permit 保持。 |
| `deadline.rs:48` `deadline_in_flight_releases_permit_and_never_sends_again` | 保留。在途已产生恰好一次尝试，超时后归还 permit、不误惩罚 provider、重入不发送。 |
| `deadline.rs:78` `deadline_during_s1_sleep_preserves_the_last_real_failure` | 保留。重试休眠期间到期，停止原因是 deadline，但公开错误码和消息仍来自最后真实失败。 |
| `deadline.rs:114` `policy_tightens_from_original_start_and_never_resets_or_accepts_corruption` | 保留。虚拟时钟下策略只可从原始请求起点收紧，无效策略明确报错，不重置预算。 |
| `deadline.rs:145` `fresh_recovery_invocations_share_slots_and_admission_is_not_a_send` | 保留。新的 recovery 调用共享同一逻辑预算，admit 不计发送；真实执行/观察恰好两次。 |
| `deadline.rs:213` `actual_rate_limit_rejection_never_counts_a_send_or_overwrites_real_failure` | 保留。实际 limiter 的 `429` 在准入前零发送，并保留已经发生的真实失败，不增加 attempts/observations。 |
| `html_diagnostic.rs:26` `html_403_tool_conversation_falls_back_in_both_protocols_and_modes` | 保留。HTML 403 分类在有工具上下文、两协议及缓冲/流式矩阵均允许已授权 fallback，不把 HTML 正文当成功。 |
| `html_diagnostic.rs:81` `html_403_does_not_bypass_cross_provider_authorization` | 保留。可 fallback 的故障类别不能自行授予跨 provider 权限。 |
| `html_diagnostic.rs:107` `consecutive_html_403_refusals_share_six_attempt_limit` | 保留六次上限、精确 `upstream_html_diagnostic` 和未触及预算外候选；可与 `model_pricing.rs:109` 共享表驱动装配，但保留故障分类。 |
| `html_diagnostic.rs:134` `html_403_uses_smart_sorted_authorized_fallback_queue` | 保留。真实健康历史改变队列，fallback 应选排序后的健康候选，而非任意授权项。 |
| `model_circuit.rs:36` `third_html_failure_hard_blocks_the_fourth_send_and_keeps_fallback` | 保留。第三次同类失败开路，第四个请求不继续打原账号但仍可走备用；与单请求六次预算不同。 |
| `model_circuit.rs:87` `pool_filters_failed_plus_before_round_robin_without_disabling_pro` | 保留。失败模型先于轮转被过滤，不污染同池另一模型 Pro。 |
| `model_circuit.rs:143` `stream_transport_failures_after_handoff_are_not_header_successes` | 保留。已拿到响应头且开始流出仍可能是 transport 失败，不能被计为成功并阻止熔断。 |
| `model_circuit.rs:180` `upstream_queue_full_recovers_after_short_wait_without_account_toggle` | 保留。短冷却期间零尝试，到期后同状态恢复完整流，不必切账号开关；跨请求模型熔断语义不同于上一批的单请求 recovery 轮次。 |
| `model_pricing.rs:25` `model_pricing_400_falls_back_with_tools_in_both_protocols_and_modes` | 保留。与 HTML 矩阵外观相似，但保护精确价格拒绝 `400`，不是普通 `400`；两协议/两模式都测试。 |
| `model_pricing.rs:80` `model_pricing_400_does_not_bypass_fallback_authorization` | 保留价格分类不能越权；可与 HTML 否定用例共享装配，不能省掉该错误种类。 |
| `model_pricing.rs:109` `model_pricing_refusals_share_six_attempt_limit` | 保留原 `400/model_price_error`、诊断与六次停止。共享预算与 HTML 路径相同，错误分类和外部合同不同。 |
| `model_pricing.rs:138` `exhausted_model_pricing_candidates_preserve_original_error_without_retry` | 保留。不是六次用尽，而是候选集合已耗尽；单次后归还真实价格错误，不再试同一候选。 |
| `model_pricing_smart.rs:9` `model_pricing_fallback_uses_smart_sorted_authorized_candidates` | 保留。实际注入历史并验证故障后命中排序后的健康、已授权候选；可复用 HTML smart 夹具而不丢价格分支。 |
| `model_pricing_stream.rs:16` `model_pricing_early_sse_errors_fall_back_before_tools_or_output` | 保留。不同于响应头阶段的 `400`，是在真正 SSE 内解析早期价格错误，旧错误不透出，准确两次尝试。 |
| `model_pricing_stream.rs:83` `model_pricing_error_after_output_does_not_replay` | 保留。SSE 已有输出后才报价格错误，流表现为错误，第二候选零调用。 |

**续审位置：** 从 `pipeline_send_runtime_contract.rs:30–43` 的 `recovery_admission` 开始，后续 `rejected_channel`、`responses_completeness`、`safety`、`session_accounts`、`stream_budget`、`streaming` 尚未逐例审；之后接 `tests/suite_runtime_and_storage.rs:16` 的 `provider_credential_folder_sync_database`。

## 记录 23

基线 `c4a385c5`，本批只读审完 **55 个登记用例**：`pipeline_send_runtime_contract.rs:30–43` 剩余 31 个，以及 `tests/suite_runtime_and_storage.rs:16–19` 的文件夹同步数据库 14 个、文件删除 10 个。范围内工作树无改动，未编译、未执行用例、未访问外部服务。下一整个模块有 23 个登记用例，未拆开塞进本批。

## Pipeline send 剩余 31 个

路径前缀 `tests/pipeline_send_runtime/`，无 ignore 或 feature cfg。使用本地模拟上游；大部分直调 `src/pipeline/stage_send.rs:132`，不是公网完整业务验收。

| 文件:行 / 函数 | 独有合同与处理 |
|---|---|
| `recovery_admission.rs:8` `recovery_keeps_an_authorized_open_circuit_without_sending_before_recovery` | 保留。开路候选仍进入可等待队列，不误报零候选；本请求先到 deadline，旧上游总数保持三次、此请求零发送。未验证到恢复时点后成功。 |
| `recovery_admission.rs:60` `recovery_mode_never_replays_after_partial_stream_handoff` | 保留意图，建议收紧。现仅一个候选、未显式配置开启的 `request_wait`、也丢弃 `:79` 的后段结果；证明此场景不重发同一上游，不能证明明确开启 recovery 时不向已授权备用重放。 |
| `rejected_channel.rs:13` `diagnostic_html_403_advances_to_next_provider` | 可合并但保留**无工具声明的流式**参数。与前批 `html_diagnostic.rs:26–72` 的两协议/两模式工具场景共用 HTML 403 分类，却未覆盖完全相同的输入。 |
| `rejected_channel.rs:42` `output_then_error_in_same_chunk_is_forwarded_without_replay` | 保留。同一上游 chunk 内先有输出再拒绝；外部仍能看到部分输出及错误，备用零请求。不同于跨 chunk 的失败。 |
| `rejected_channel.rs:74` `created_response_id_then_model_error_never_replays_the_tool_request` | 保留。远端已创建 response ID，即使尚非普通文本，也不能因后来的模型拒绝重放工具请求。 |
| `rejected_channel.rs:117` `mentioning_model_not_found_does_not_authorize_tool_replay` | 保留。消息提及错误关键词但未构成明确拒绝，不能凭自由文本取得重放权限。 |
| `rejected_channel.rs:145` `stream_model_refusal_before_output_uses_next_provider` | 保留。响应头已成功但 SSE 首输出前明确模型拒绝，才允许切备用；准确两次网络调用。 |
| `rejected_channel.rs:179` `rejected_tool_request_advances_once_in_streaming_and_buffered_modes` | 保留。明确拒绝后，有工具的缓冲/流式请求都只各发送首选、备用一次。与 SSE 内的早期错误位置不同。 |
| `rejected_channel.rs:222` `upstream_authentication_rejection_switches_without_retrying_bad_token` | 保留。上游真实 `401` 跨已授权凭据切换，不重试坏 token；带分类断言和两次发送计数。 |
| `rejected_channel.rs:277` `responses_cli_tools_rejection_reaches_completed_stream` | 保留。Responses CLI 工具场景走多种拒绝/退避分支，最终真实 `/v1/responses` 发出完成流；总尝试六次，各模拟上游调用数明确。 |
| `responses_completeness.rs:18` `truncated_responses_never_reports_success_or_retries_after_handoff` | 保留。截断 native SSE 只出现一个协议错误，无成功、无重试、释放 permit；校验确实走 `/v1/responses`。 |
| `responses_completeness.rs:87` `native_responses_preserves_wire_and_records_one_success` | 保留。完整 native SSE 字节精确不变，且记录一次成功；抗“只验终态、不验透传”回退。 |
| `responses_completeness.rs:118` `responses_request_bridged_to_chat_does_not_require_responses_terminal` | 保留。上游使用 Chat framing，不应被错误要求发 Responses 结束事件；桥接后下游仍有 `response.completed`。 |
| `responses_completeness.rs:146` `buffered_responses_requires_completion_on_real_forced_streaming_wire` | 保留。缓冲调用者的真实上游仍为 SSE；只有完成才产出 JSON 和用量，截断返回 `responses_stream_incomplete`。 |
| `safety.rs:13` `no_explicit_allowlist_never_promotes_a_failed_proxy_to_another_account` | 保留。无显式 authority 时实际失败请求不能用自动候选升格跨账号重放；备用零发送，不同于此前仅解析 provenance 的单测。 |
| `safety.rs:58` `policy_denied_candidate_has_zero_requests_even_when_first_in_queue` | 保留。排序首位不构成授权，拒绝项零发送、允许项单次发送。 |
| `safety.rs:86` `account_ids_are_case_sensitive_and_all_denied_returns_explicit_error` | 保留。账号 ID 不做大小写折叠；全拒明确 `403/provider_not_authorized`，零网络尝试。 |
| `safety.rs:110` `tool_or_media_request_never_retries_or_creates_on_a_second_account` | 保留。工具声明、choice、history、媒体及未分类 `404` 的不安全重试边界；核实仅第一次发送。名称中的「创建」是通过无第二次发送证明，不直接读取外部创建状态。 |
| `safety.rs:193` `buffered_success_handoff_prevents_a_second_network_call` | 保留。缓冲成功移交后再用同一个上下文调用 send，不能再发包；独立于流式移交。 |
| `safety.rs:212` `standalone_explicit_route_authority_preserves_cross_proxy_fallback` | 保留。真实配置显式授权的正例，不因防重放而过度阻断；主备各一次。 |
| `safety.rs:260` `custom_fallback_model_advances_after_primary_exhaustion_and_returns_requested_model` | 保留。主模型用尽后跳往显式备用模型；上游得到备用 ID，下游仍得到请求 ID。 |
| `session_accounts.rs:114` `buffered_session_retains_account_and_rebinds_after_manual_disable` | 保留。缓冲模式固定池内账号，另一个会话可分流，手动禁用后同会话迁移并继续复用新账号。 |
| `session_accounts.rs:119` `streamed_session_retains_account_and_rebinds_after_manual_disable` | 保留流式参数；与上一条可并表，不能省略实际消费流。 |
| `session_accounts.rs:124` `remembered_account_cannot_escape_the_requested_account_group` | 保留。已有粘性不能越过本请求账户组；精确核对每个账号收到的请求数。 |
| `stream_budget.rs:16` `post_handoff_deadline_has_no_duplicate_text_tools_or_provider_penalty` | 保留。流输出一次文本/工具后 deadline；结束理由正确，备用零发送、permit 释放，且不惩罚上游。 |
| `stream_budget.rs:75` `post_handoff_drop_does_not_replay_on_an_authorized_second_account` | 保留。调用方 drop 按 `cancelled` 终止，同上下文重入也不向已授权第二账号发送。 |
| `stream_budget.rs:107` `post_handoff_transport_failure_never_replays_text_or_tools` | 保留。与 deadline 不同，真实 transport 故障应惩罚 provider，同时不重复文本、工具或发送。 |
| `streaming.rs:13` `clean_stream_defers_success_until_eof_and_reports_once` | 保留。开始传送仍占 permit 且未记成功，干净 EOF 后带终止标记/用量，成功只计一次。 |
| `streaming.rs:60` `dropping_stream_finalizes_without_provider_penalty_or_held_permit` | 保留。针对 AIMD 和 permit 的取消结果；`stream_budget.rs:75` 则保护已授权备用和同上下文重入，两者可共享夹具但不能互相替代。 |
| `streaming.rs:97` `stream_start_failure_falls_back_before_returning_any_sse` | 保留。真正移交 SSE 前发生容量/传输侧失败可切备用，并核实失败方 AIMD/permit。 |
| `streaming.rs:148` `cancelling_a_real_in_flight_send_records_one_attempt_and_no_ttft` | 保留。已实际发送、但尚未得到首 token 时取消：恰好一次尝试、无 TTFT、归还 permit；与队列中零发送或移交后取消不同。 |

## 文件夹同步数据库：14 个

文件 `tests/consolidated_suites/runtime_and_storage/provider_credential_folder_sync_database.rs`。**全部 `#[ignore]`，要求串行和专用受保护 PostgreSQL/Redis**。共享夹具 `tests/provider_management_deletion/fixture.rs:32–53、90` 要求 `GATEWAY_DELETE_TEST_RUN_ID`、`GATEWAY_DELETE_TEST_DATABASE_URL`、`GATEWAY_DELETE_TEST_REDIS_URL`；两端 loopback、PG 数据库名 `/gateway_delete_fixture`，并核对双方 guard。不能用日常实例补跑。对象存储用例没有真实 R2 服务证据。

| 行 / 函数 | 独有合同与处理 |
|---|---|
| 40 `import_create_update_skip_and_export_persist_exact_state` | 保留。真实 PG/文件导入、更新、同哈希跳过、导出全链；验证保留标签/禁用状态、源 hash、存储身份、导出字节和状态/计数。 |
| 105 `unrelated_missing_payload_does_not_block_import` | 保留。无关坏凭据不能阻断当前导入，旧行不改、应新增另一条。 |
| 123 `same_hash_skips_without_hydrating_or_repairing_payload` | 保留。选中凭据同哈希而旧 payload 缺失，仍只跳过，不读取修复。 |
| 136 `same_hash_skips_without_hydrating_selected_account_payload` | 保留。缺的是**选中 provider account** payload，而不是凭据 payload；同哈希路径仍只跳过并保留原行。 |
| 161 `unselected_object_storage_account_is_not_hydrated` | 保留。未选中 R2 account 包含不存在的对象引用，不阻止正常导入；证明未选中对象不构成读取前提，不证明真实 R2 I/O 计数为零。 |
| 181 `selected_account_uses_scalar_classification_then_requires_full_payload` | 保留。需真正创建的选中 account 缺完整 payload，明确 `409/conflict`、`Provider account payload 缺失`，未创建凭据；不是同哈希短路。 |
| 205 `oversized_inline_account_fails_before_credential_mutation_or_deletion` | 保留。超出 `33554432` 字节的内联 account 报专属错误，并保留旧凭据和四个 Redis key。 |
| 253 `provider_account_limit_accepts_exact_boundary_and_stops_before_deletion` | 保留。4096 行可扫描，越界报对应诊断，旧 PG 行/Redis key 不被 delete-missing 清理。 |
| 301 `credential_metadata_limit_accepts_exact_boundary_and_stops_before_deletion` | 保留。100000 metadata 行边界和超限时不删除，是与 account 数不同的预算。 |
| 358 `source_path_byte_limit_stops_before_deletion` | 保留。总源路径字节上界 `33554432` 与两种行数限制分别保护；本用例证超限拒绝和保留旧状态，未验恰满成功。 |
| 406 `changed_file_repairs_missing_old_payload_with_existing_identity` | 保留。变化的文件应修复缺失 payload，不新造 ID、不清掉旧标签；与同哈希不修复配对。 |
| 424 `duplicate_source_path_updates_last_created_row_only` | 保留。同源路径重复记录只更新最新创建行，较老整行原样。 |
| 442 `missing_file_deletion_uses_metadata_and_preserves_ineligible_rows` | 保留。仅 metadata 符合条件且文件缺失的记录被删除并清理对应 Redis；不符合条件的仍保留。 |
| 493 `public_full_lookup_and_export_still_require_real_payload` | 保留。import 快路径不 hydrate 不能扩大到公开完整读取/列表/导出；缺 payload 仍拒绝且不将坏记录伪装成导出成功。 |

## 文件夹同步本地删除：10 个

文件 `tests/consolidated_suites/runtime_and_storage/provider_credential_folder_sync_deletion.rs`。真实临时文件系统，无 ignore、无数据库服务；owner `src/provider_credential_folder_sync/deletion.rs:31`。夹具 `tests/provider_credential_folder_sync_deletion/fixture.rs:17–28、46–89` 使用独占临时根，Unix 创建 symlink，Windows 创建 Junction；退出先摘链接再清根。

| 行 / 函数 | 独有合同与处理 |
|---|---|
| 14 `parent_traversal_cannot_delete_outside_file` | 保留。普通 parent 路径拒绝，根外文件仍存在；可与下两条参数化。 |
| 25 `backslash_traversal_cannot_delete_outside_file` | 保留反斜杠输入覆盖，不能假设 Unix 上不解释反斜杠就等于跨平台安全。 |
| 39 `nested_traversal_cannot_delete_outside_file` | 保留嵌套目录边界，确保不是仅检查首组件。 |
| 52 `directory_link_cannot_delete_outside_file` | 保留，`cfg(any(unix, windows))`。真实目录 symlink/Junction 不得穿越到根外。 |
| 65 `in_root_directory_link_is_rejected_too` | 保留，同一 cfg。目标在根内也拒绝经链接别名删除；不同于只检查 canonical 目标是否越界。 |
| 79 `rooted_paths_are_rejected_before_normalization` | 保留。拒绝各类带根形式，同时保留同名合法相对文件；验证不先做会丢根的归一化。 |
| 100 `ambiguous_names_are_rejected_without_alias_deletion` | 保留。歧义组件、设备名、别名及不可解析形式必须报错，实际同名文件保留；底层 `src/provider_credential_folder_sync/tests/filesystem.rs:107` 的纯解析覆盖不替代文件幸存断言。 |
| 129 `normal_relative_deletion_preserves_separator_compatibility` | 保留正面合同。合法相对路径多种分隔符均能删除；二次删除为 no-op，避免实现一律拒绝。 |
| 148 `empty_missing_and_disabled_deletions_are_noops` | 保留。空白、缺文件/父目录/根、功能禁用均是成功 no-op；禁用时不触摸实际文件。 |
| 167 `leaf_symlinks_including_dangling_links_are_rejected` | 保留，`cfg(unix)`。有效及 dangling 的 leaf symlink 均拒绝，链接和目标保留；不能据此声称已验证 Windows leaf reparse point。 |

**续审边界：** `tests/suite_runtime_and_storage.rs:20` 的 `provider_credential_folder_sync_runtime` 尚未逐例审阅（入口 6 + `enable` 8 + `run` 5 + `shutdown` 4，共 23 个）。其后从 `:22` `provider_credential_snapshot_contract` 继续。

## 记录 29

已核对 `HEAD=c4a385c5`。从 `tests/suite_runtime_and_storage.rs:20` 开始至该入口结束，共 **70 个登记实例**：36 个 `#[ignore]`（23 个 Redis、13 个 PG/Redis），其余 34 个中有 5 个按 Qwen feature 互斥登记。未改文件、未构建、未执行测试。下面的“保留／加强／合并”均为审阅建议，不代表实际测试结果。为避免重复长路径，各节先声明文件或目录，节内行号均指函数定义。

### Folder sync runtime：23 个

全部显式 `#[ignore = "requires a dedicated guarded Redis instance; run with --test-threads=1"]`。`tests/provider_credential_folder_sync_runtime/fixture.rs:26–71` 要求 `GATEWAY_FOLDER_STARTUP_TEST_RUN_ID`（32 位十六进制）、`GATEWAY_FOLDER_STARTUP_TEST_REDIS_URL`，校验 `gw:folder-startup:contract_run` 后才删四个当前／旧版测试键。该段未见 URL 的 loopback 限定，不能与下一节 PG/Redis 夹具的防护混为一谈。固定轮询间隔 3600 秒，旨在排除周期轮询冒充即时启用。

`tests/consolidated_suites/runtime_and_storage/provider_credential_folder_sync_runtime.rs`：

| 行 | 函数 | 独有保障与建议 |
|---|---|---|
| 22 | `folder_sync_disabled_start_enables_filesystem_watch_without_restart` | 禁用启动后原任务可启用文件监听；保留，不能由状态读回替代。 |
| 50 | `folder_sync_disabled_start_enables_runtime_without_watchers` | 禁用启动后也可走不带 watcher 的启用路径；可与上一例共用参数化辅助，保留分支。 |
| 62 | `folder_sync_enable_during_disabled_status_write_is_retained` | 禁用状态写入未完成时并发启用，更新不丢；保留竞态屏障。 |
| 82 | `folder_sync_disabled_wait_cancellation_releases_task_state` | 禁用等待期间取消会释放任务状态；保留，与完整 shutdown 入口不同。 |
| 91 | `folder_sync_enabled_start_keeps_immediate_initialization` | 已启用启动立即初始化，不等周期回退；保留。 |
| 101 | `folder_sync_unconfigured_root_still_exits_without_initialization` | 未配置根目录直接退出、不做初始化；保留负例。 |

`tests/provider_credential_folder_sync_runtime/enable.rs`：

| 行 | 函数 | 独有保障与建议 |
|---|---|---|
| 96 | `folder_sync_admitted_enable_survives_caller_cancellation` | 准入后调用方取消不撤销启用；保留。 |
| 123 | `folder_sync_cancelled_enable_waiter_does_not_mutate_state` | 尚在等准入的启用请求被取消不得改状态；与上一例成对保留。 |
| 151 | `folder_sync_enable_requests_commit_in_admission_order` | 对向启停请求按准入次序提交；保留。 |
| 173 | `folder_sync_status_error_releases_enable_admission_without_partial_write` | 状态读取报错后释放准入且无部分写入；保留。 |
| 211 | `folder_sync_status_reads_shared_enabled_override_without_mutating_local_runtime` | 状态读走共享 override，但查询不会改变本地运行态；保留。 |
| 228 | `folder_sync_startup_enabled_override_ignores_malformed_status` | 启动读 enabled override 不因无关畸形状态而失败；保留。 |
| 253 | `folder_sync_enabled_control_converges_across_runtime_tasks` | 多运行任务的启停最终收敛；保留，不能表述成跨机验收。 |
| 293 | `folder_sync_enabled_control_reconciles_after_pubsub_disconnect` | Redis Pub/Sub 断连后重新对齐共享状态；保留，区别于连通时传播。 |

`tests/provider_credential_folder_sync_runtime/run.rs`：

| 行 | 函数 | 独有保障与建议 |
|---|---|---|
| 37 | `folder_sync_overlapping_run_fails_before_waiting_for_redis` | 重叠运行在进入 Redis 等待前报 busy；保留。 |
| 59 | `folder_sync_cancelled_run_keeps_admission_until_its_work_finishes` | 调用取消后执行中的工作仍占准入，直至结束；保留。 |
| 90 | `folder_sync_cancelled_caller_does_not_cancel_admitted_filesystem_effect` | 准入后的实际文件副作用不被调用方取消；保留，上一例只围绕准入生命周期。 |
| 109 | `folder_sync_status_error_releases_run_and_preserves_error_order` | 状态错误后释放 run 准入，并约束错误优先级；保留。 |
| 138 | `folder_sync_manual_run_remains_available_while_auto_mode_disabled` | 自动任务禁用不连带禁用手工运行；保留。 |

`tests/provider_credential_folder_sync_runtime/shutdown.rs`：

| 行 | 函数 | 独有保障与建议 |
|---|---|---|
| 8 | `shutdown_stops_disabled_folder_task` | 停止禁用等待态任务；保留。 |
| 17 | `shutdown_stops_initialized_folder_watchers` | 停止已初始化 watcher；保留。 |
| 37 | `shutdown_does_not_wait_for_disabled_status_redis_io` | 禁用状态 Redis I/O 不得拖住停机；保留。 |
| 51 | `shutdown_drains_in_flight_status_write_before_stopping_task` | 停机等待特定已在途状态写入完成；与上一例分别锁定不同 I/O 阶段，不能合并为统一“不等 Redis”。 |

### 凭据快照与管理删除：13 个

全部显式 `#[ignore = "requires dedicated guarded PostgreSQL and Redis; serialize tests"]`。共享 `tests/provider_management_deletion/fixture.rs:32–53,90` 要求 `GATEWAY_DELETE_TEST_RUN_ID`、`GATEWAY_DELETE_TEST_DATABASE_URL`、`GATEWAY_DELETE_TEST_REDIS_URL`，限制 loopback 和 PG 库名 `/gateway_delete_fixture`，校验两端 guard。快照对象案例另要求 `AI_GATEWAY_OBJECT_STORAGE_DRIVER=local`、`AI_GATEWAY_OBJECT_STORAGE_LOCAL_DIR` 在系统临时目录下；DB 的 `storage_mode='r2'` 不代表连接了真实 R2。

`tests/consolidated_suites/runtime_and_storage/provider_credential_snapshot_contract.rs`：

| 行 | 函数 | 独有保障与建议 |
|---|---|---|
| 40 | `current_snapshot_updates_without_changing_identity` | 当代版本更新成功且沿用凭据身份；保留正控。 |
| 60 | `delayed_snapshot_cannot_overwrite_a_later_refresh` | 延迟提交不得覆盖后来的刷新；保留。 |
| 93 | `unchanged_timestamp_does_not_hide_a_new_row_version` | 同一时间戳也能辨别行版本变化；保留，阻止退回仅比较时间戳。 |
| 125 | `stale_snapshot_is_rejected_before_object_storage_side_effects` | `object_conflict(false)`：普通体积陈旧写返回 `provider_credential_snapshot_conflict`，先存对象内容仍在；建议加强，以调用观测证明“无副作用”，而不只比较终态。 |
| 131 | `stale_snapshot_cannot_put_over_a_newer_object` | `object_conflict(true)`：同一夹具另加 5000 字符，仍拒绝且保留当前对象；可保留共用助手、分别登记两个输入，不能据此声称观察了每次 `put`。 |
| 171 | `waiting_snapshot_rechecks_after_concurrent_commit` | 真实事务等待并发提交后复核版本；保留，普通先后两次写无法替代。 |
| 236 | `ordinary_update_retains_not_found_semantics` | 普通更新仍维持“不存在”的错误语义，不被快照冲突混淆；保留。 |

`tests/consolidated_suites/runtime_and_storage/provider_management_deletion.rs`：

| 行 | 函数 | 独有保障与建议 |
|---|---|---|
| 16 | `credential_success_preserves_response_and_cleans_all_keys` | 单凭据删除保持响应契约并清理相关键；保留。 |
| 35 | `account_success_cleans_each_credential_before_account` | 账户级删除覆盖多个凭据及账户的清理终态；加强顺序观测或收窄名称，终态本身不证明 `before_account`。 |
| 58 | `invalid_source_stops_before_database_and_redis_deletion` | 非法来源被拒绝，PG/Redis 数据保持；保留独立负例。 |
| 80 | `disabled_and_manual_credentials_keep_files` | 禁用同步和手工来源两个分支都保留文件；保留两组断言。 |
| 157 | `cancelled_credential_request_completes_admitted_cleanup` | 单凭据请求取消后，已准入清理仍完成；保留。 |
| 163 | `cancelled_account_request_completes_admitted_cleanup` | 账户请求取消后，已准入的账户级清理仍完成；保留与上一例共用 `cancelled_delete`，不丢分支。 |

### Qwen workspace：8 个

`tests/consolidated_suites/runtime_and_storage/qwen_workspace_runtime_contract.rs`。无 ignored；`:30,108,140` 仅 `line-qwen-official-api`，`:168,183` 仅 `not(feature = "line-qwen-official-api")`，其余三例始终登记。均为本地 planner／配置合同，不证明实网可用。

| 行 | 函数 | 独有保障与建议 |
|---|---|---|
| 30 | `qwen_workspace_text_endpoints_always_pack_chat_not_responses` | 文本入口均生成 Chat 而非原生 Responses 的上游请求；保留。 |
| 54 | `qwen_workspace_payload_has_its_own_compile_gate` | workspace 分类为 `qwen_official_api`，可用性与对应 feature 一致；保留双态合同。 |
| 65 | `qwen_workspace_marker_does_not_lose_product_identity_when_destination_changes` | 更换目的地的矩阵都被拒绝；加强：当前只断言 `is_err()`，关闭 feature 时不能认定命中目的地校验。 |
| 82 | `qwen_workspace_paths_adapters_and_flow_cannot_restore_native_wire` | 路径、adapter、执行模式等覆盖项都被拒绝；加强：同样只断言 `is_err()`，应区分 feature 关闭和参数拒绝。未独立核定生产错误路径先后。 |
| 108 | `qwen_workspace_rejects_wrong_auth_key_and_non_text_surfaces` | 启用时明确拒绝不合法鉴权值和非文本入口；保留。 |
| 140 | `qwen_workspace_all_regions_and_unmarked_raw_payloads_keep_chat_semantics` | 各地区及无显式标记的原始 payload 都保留 Chat 语义；保留，不被单一区域正例覆盖。 |
| 168 | `qwen_workspace_disabled_never_falls_back_to_generic_openai` | feature 关闭后不能落入通用 OpenAI 路径；保留裁剪负例。 |
| 183 | `qwen_workspace_api_off_also_keeps_coding_plan_planners_compiled_out` | 同一 feature 关闭时 Coding Plan planners 也不可用；保留，和 workspace 拒绝不是同一入口。 |

### WebSocket、请求链路与 Router：8 个

文件均在 `tests/consolidated_suites/runtime_and_storage/`。无 ignored 或登记 feature 条件。WebSocket 和请求画像用 loopback；不能视为实际模型或服务商联调。

| 文件和行 | 函数 | 独有保障与建议 |
|---|---|---|
| `realtime_websocket_contract.rs:102` | `session_and_conversation_control_frames_preserve_identity_and_order` | 实际 WS 会话与 conversation 控制帧的身份和顺序；保留。 |
| `realtime_websocket_contract.rs:144` | `invalid_and_unsupported_frames_return_errors_without_closing_session` | 错误帧触发错误事件但会话仍可 ping；保留负例，不表述为推理流。 |
| `request_body_limits_contract.rs:18` | `configured_body_limits_replace_axum_default_without_removing_bounds` | 已知／未知请求长度、全局／端点交叉阈值及 prune 本地 cap；保留，与路由挂载矩阵不同。 |
| `request_body_metrics_contract.rs:54` | `middleware_follows_body_eof_error_drop_and_handler_cancellation_once` | EOF、body 错误、drop、handler 取消的计数、时长和 active/drain 生命周期；保留，尤其不能只测正常返回。 |
| `request_client_profiles_runtime_contract.rs:60` | `request_client_profiles_reach_buffered_and_sse_transports` | 5 画像×3 模型类×3 入口×2 模式，捕获真实 loopback 请求；加强：`:61` 的 “This executable has one test” 与聚合入口不符；`:63–73` 是进程级环境写入，Drop 恢复不隔离同进程并发，也不回滚静态初始化。 |
| `router_layer_contract.rs:56` | `family_limits_cover_public_routes_and_new_api_aliases` | production Router 的 public 家族与别名挂载端点阈值；保留。 |
| `router_layer_contract.rs:106` | `global_limit_wraps_public_and_management_route_groups` | 全局阈值覆盖 public 和 management 路由组；保留，与单家族边界不同。 |
| `router_layer_contract.rs:125` | `cors_preflight_precedes_drain_and_drain_precedes_body_limits` | CORS preflight → drain → body 限额的顺序和健康例外；保留。 |

### Site health：6 个

文件均在 `tests/consolidated_suites/runtime_and_storage/`。无 ignored 或登记 feature 条件；是受控夹具中的探测、发布和路由行为。

| 文件和行 | 函数 | 独有保障与建议 |
|---|---|---|
| `site_health_group_runtime_contract.rs:32` | `pausing_a_plan_cancels_inflight_detection_and_discards_late_results` | 暂停取消在途检测，同时不接纳迟到结果；保留，取消信号和发布约束都不能删。 |
| `site_health_group_runtime_contract.rs:110` | `shared_plan_runs_once_but_independent_plan_does_not_inherit_its_result` | shared plan 只跑一次，independent plan 不继承结果；保留分组隔离与撤启／脱敏／配额断言。 |
| `site_health_runtime_contract.rs:44` | `restriction_skips_before_attempt_for_both_send_modes_but_advisory_does_not` | 两种发送模式下 restrict 在 attempt 前阻断，advisory 不阻断；保留对照。 |
| `site_health_runtime_contract.rs:80` | `denied_primary_keeps_fallback_candidate_indices_and_does_not_charge_an_attempt` | primary 被滤后 fallback 索引保持，被拒 primary 不消耗 attempt；保留。 |
| `site_health_runtime_contract.rs:96` | `management_auth_and_config_change_fence_site_observations` | 管理权限制与配置 revision 边界保护观测发布；保留两约束。 |
| `site_health_runtime_contract.rs:150` | `published_health_restricts_the_actual_model_without_account_or_probe_attempts` | 发布探测结果后按实际 model 而非整账户限制，并约束 probe/attempt；保留完整联动链。 |

### SQLx：5 个

`tests/consolidated_suites/runtime_and_storage/sqlx_runtime_contract.rs`。无 ignored 或登记 feature 条件；实际行解码走 SQLite，Pg 只检查 `FromRow` trait 约束。`:144` 是 `#[allow(dead_code)]`，不是 `#[should_panic]`。

| 行 | 函数 | 独有保障与建议 |
|---|---|---|
| 37 | `official_derive_supports_both_database_types` | SQLite、Pg 官方 derive 的类型可用性；保留，不能记为 Pg 实跑。 |
| 47 | `named_mapping_preserves_all_current_field_types_and_extra_columns` | 按名映射当前字段类型、容忍多余列；保留。 |
| 89 | `null_option_fields_remain_none` | SQL NULL 对可选字段仍为 `None`；保留，与非可选 String 行为不同。 |
| 113 | `official_attribute_and_raw_identifier_mapping_remain_available` | 官方属性与 raw identifier 映射仍可用；保留。 |
| 145 | `official_error_behavior_snapshot` | 缺列、类型／JSON／时间解码错误和失败顺序；另锁定 SQLite 非可选 String 的 NULL → `""`。保留行为断言；精确错误快照应随锁定 SQLx 版本审阅。 |

### 流观察器：7 个

`tests/consolidated_suites/runtime_and_storage/stream_observation_limits.rs`。无 ignored 或登记 feature 条件；`tests/stream_observation_limits/allocation.rs` 是计量助手，不计用例。

| 行 | 函数 | 独有保障与建议 |
|---|---|---|
| 74 | `oversized_chunk_does_not_allocate_an_observer_copy` | 超大单块不触发观察端同体量复制；保留分配探针，不外推为整个传输无分配。 |
| 88 | `cumulative_frame_limit_retains_previous_snapshots_and_recovers` | 跨 chunk 累计过限仍保留前一快照，之后合法帧恢复；保留。 |
| 114 | `empty_data_line_pressure_is_bounded_and_later_frames_recover` | 空 data 行压力受数量界限约束，之后恢复；与字节累计限额分开保留。 |
| 136 | `fragmented_utf8_crlf_and_invalid_lines_preserve_observation` | UTF-8/CRLF 分片和非法行不破坏后续观测；保留。 |
| 158 | `observer_specific_whitespace_and_carriage_return_rules_are_preserved` | 不同观察器各自的空白及 CR 处理语义；保留，防止统一 trim 改兼容行为。 |
| 187 | `eof_does_not_flush_unterminated_lines_or_events` | EOF 不补行或补事件边界；保留。 |
| 200 | `many_events_in_one_chunk_preserve_latest_metadata_and_byte_identity` | 同一 chunk 数个事件选择最后一份元数据，转发字节保持指针身份；保留两类断言。 |

本入口止于 `tests/suite_runtime_and_storage.rs:44–45` 的 `stream_observation_limits`，未为凑满 75 个另计其他入口，也未复计前批。此次按测试侧证据核对，未逐一追溯全部生产 owner；特别是 Qwen 两个 `is_err()` 的具体落点、删除先后与对象存储调用次数，不应记录为已证。

## 记录 34

已按 `HEAD=c4a385c5` 只读登记 **89 个实例**：`tests/suite_routing_and_console.rs` 前 11 个模块共 58 个，另加 `console_document_contract` 的前 4 个子文件共 31 个。未改文件、编译或执行测试；未覆盖主代理正在审的 `console_redis_live_contract`。下列行号均为函数定义；未单独标记的处置建议均为**保留**。

**需要单独记录的两点：**

- `console_backup_contract.rs:17,54–55` 直接修改对象存储的进程环境；`new_current_thread()` 只隔离 Tokio runtime，不隔离聚合测试的测试进程。建议将环境依赖隔离，不能因该测试原先单独链接而假定现在也独占进程。未验证实际串扰。
- `console_config_contract.rs:122,146,199,309,362` 存在提前返回，不是 `#[ignore]`。尤其是链接夹具创建失败时，该次不执行目标断言；不能把绿灯记为路径边界已受验证。建议让专用平台门禁能辨别“已检查”和“夹具不可用”。

### 账户发现、路由与后台发现（19 个）

以下文件在 `tests/consolidated_suites/routing_and_console/`。未见 `#[ignore]` 或测试级 feature 条件。涉及网络的验证为本地可控夹具，不是服务商实测。

| 文件 | 行 | 函数 | 独有合同／处置 |
|---|---:|---|---|
| `account_discovery_authorization_contract.rs` | 109 | `discovery_accepts_same_owner_renewal_after_the_original_grant_expires` | 原 grant 确已过期，同一主体续期后在途结果可返回；另断言 no-store、无 key、revision 不变。当前用 1100 ms 实时等待；可加强以减少时间依赖。 |
| 同上 | 150 | `discovery_still_rejects_expired_authority_without_renewal` | 无续期则不交付过期操作的结果。 |
| 同上 | 163 | `discovery_rejects_logout_even_while_the_original_grant_would_be_valid` | 登出撤销优先于 grant 尚未到期。 |
| 同上 | 181 | `discovery_does_not_accept_another_origin_or_client_ip_as_renewal` | 续期必须延续原 origin 和客户端 IP。 |
| 同上 | 206 | `discovery_reauthenticates_the_original_management_token_after_rotation` | 管理 token 轮转后重新认证原 token，拒绝旧授权；与 grant 到期不同。 |
| `account_discovery_contract.rs` | 24 | `persisted_protocol_selects_the_same_upstream_for_every_text_ingress` | 持久化协议驱动不同文本入口选择一致的上游线路。 |
| 同上 | 73 | `account_discovery_commit_reload_bridge_and_refresh_failure` | 发现 → 提交 → 重载 → 适配的完整链路，并验证刷新失败分支。 |
| `account_discovery_known_models_contract.rs` | 14 | `known_models_work_through_management_without_catalogue_or_key_disclosure` | 无目录服务时验证账户已知模型和显式草稿模型；缺 grant 拒绝、返回无 key，revision 不变。 |
| `account_model_directory_contract.rs` | 15 | `directory_only_fetch_uses_saved_key_without_generation_or_configuration_writes` | 仅取模型目录，使用已保存 key，不发生成、不写配置；不要与生成探针合并。 |
| 同上 | 116 | `client_restriction_is_explicit_without_echoing_private_upstream_body` | 客户端受限有明确反馈，但不回显上游私有响应体。 |
| `account_protocol_routing_contract.rs` | 96 | `discovers_all_wires_and_preserves_native_json_and_sse_after_reload` | 协议发现后重载，保留各原生 JSON、SSE 的线上语义。 |
| 同上 | 202 | `selection_prefers_native_respects_negative_evidence_and_rejects_lossy_fallback` | 选线偏好原生、尊重负证据、拒绝有损降级；不要由成功矩阵替代。 |
| `background_discovery_contract.rs` | 126 | `create_returns_first_then_merges_into_latest_revision_and_reloads` | 创建先返回，后台把结果并入最新 revision，重载可路由。 |
| 同上 | 173 | `late_result_does_not_apply_to_a_replaced_key` | key 已替换的账户不接收旧发现结果。 |
| 同上 | 201 | `failure_keeps_the_saved_account_and_requires_grant_for_new_intent` | 探测失败保留已存账户；新意图仍要 grant。 |
| 同上 | 228 | `generation_can_outlive_the_old_hundred_second_timeout` | Tokio 虚拟时间推进 101 秒，旧 100 秒阈值不误杀；不是实等 101 秒。 |
| 同上 | 266 | `replacement_job_cannot_receive_the_previous_jobs_result` | 替换任务不接收上一个任务结果；与单纯替换 key 的身份条件不同。 |
| 同上 | 310 | `request_deadline_is_ten_minutes_not_an_unbounded_wait` | 虚拟时间 599 秒仍在执行，继续跨过期限后报错；与 101 秒正控配对。 |
| 同上 | 341 | `retrying_writeback_does_not_repeat_completed_generation` | 重试写回不重复已经完成的生成。 |

### Bedrock 控制台材料（13 个）

仍在 `tests/consolidated_suites/routing_and_console/`。本组验证文档/秘密编辑边界，不等于连通 AWS 或实测 IAM。

| 文件 | 行 | 函数 | 独有合同／处置 |
|---|---:|---|---|
| `bedrock_console_keepalive_contract.rs` | 49 | `bedrock_provider_keepalive_token_cannot_be_kept_at_another_service` | provider 级 keepalive token 按目标服务绑定。 |
| 同上 | 54 | `bedrock_credential_keepalive_token_cannot_be_kept_at_another_service` | credential 级相同规则；已有共用助手，保留两个登记分支。 |
| 同上 | 59 | `bedrock_shared_keepalive_uses_whole_object_inheritance` | keepalive 整对象继承，不逐字段拼成混合归属。 |
| `bedrock_console_secret_contract.rs` | 33 | `bedrock_all_runtime_iam_aliases_use_the_secret_owner` | IAM 运行时别名一并归秘密所有者处理。 |
| 同上 | 75 | `bedrock_keep_rejects_authentication_destination_changes` | 改鉴权目的地后不能沿用 `keep`。 |
| 同上 | 105 | `bedrock_keep_binds_effective_region_and_credential_endpoint` | 守的是生效 region 和凭据 endpoint，不只原始 provider 字段。 |
| 同上 | 124 | `bedrock_provider_secret_cannot_gain_a_new_destination_through_a_new_account` | 新账户不能让共享 provider 材料增加绑定目的地。 |
| 同上 | 144 | `bedrock_keep_allows_metadata_and_stable_id_reordering_and_yaml_reload` | 正控：元数据编辑、稳定 ID 重排及 YAML 重读都可保留材料。 |
| 同上 | 173 | `bedrock_legacy_keep_is_unchanged_but_entering_explicit_mode_requires_replacement` | 旧模式继续可读可保留；进入显式模式需替换，而不是隐式搬用。 |
| 同上 | 190 | `bedrock_explicit_replace_or_clear_can_change_the_material_binding` | 显式替换或清空可合法改绑定；不把安全约束变成不可编辑。 |
| 同上 | 219 | `bedrock_shared_material_keep_excludes_credentials_with_complete_exact_overrides` | 完整精确 override 从共享材料绑定集合排除。 |
| 同上 | 240 | `bedrock_existing_credential_cannot_drop_its_override_and_borrow_a_kept_provider_key` | 既有凭据删除其 override 后不能隐式继承被 `keep` 的共享 key。 |
| 同上 | 267 | `bedrock_bearer_keep_binds_mode_destination_and_refresh_or_keepalive_target` | bearer 材料额外绑定模式、目的地及刷新/keepalive 目标。 |

### 控制台备份、配置与诊断（26 个）

仍在 `tests/consolidated_suites/routing_and_console/`。无显式 ignored。配置文件中 Windows-only 4 个、Unix-only 2 个，分别标出。

| 文件 | 行 | 函数 | 独有合同／处置 |
|---|---:|---|---|
| `console_backup_contract.rs` | 48 | `complete_backup_preserves_key_seal_balance_material_and_requires_restart` | 保留权限、加密、pending/重启接续、密封和余额材料及 SQLite WAL 往返；缩短测试自建目录，补导出响应的 no-store 和文件名断言。 |
| `console_config_contract.rs` | 14 | `console_defaults_are_loopback_first_and_namespaced` | 默认关闭远程访问、namespace=`default`、grant TTL=300、记录数=2,000。 |
| 同上 | 24 | `invalid_console_redis_namespace_is_rejected` | 错误码锁定 `console_invalid_redis_namespace`。 |
| 同上 | 35 | `release_state_directory_must_not_be_inside_release_payload` | state 与 release 重合的边界；可与后面的祖先/子孙/同级场景参数化，四个场景都要保留。 |
| 同上 | 46 | `shared_state_builder_is_used_by_existing_integration_contracts` | smoke 和 operator summary 使用共享 builder；只是源码文本扫描，建议归为结构规范，不记运行合同。 |
| 同上 | 57 | `runtime_uses_the_resolved_console_routes_path_as_its_only_yaml_source` | 扫描源码确保 runtime 使用已解析路径而非再次读环境；建议以实际竞争配置源测试补强。 |
| 同上 | 66 | `release_state_directory_descendant_is_rejected` | state 位于 release 子目录时拒绝。 |
| 同上 | 76 | `release_state_directory_sibling_is_allowed` | 同级目录正控。 |
| 同上 | 84 | `state_directory_cannot_contain_the_release_payload` | 反方向禁止 state 包含 release。 |
| 同上 | 95 | `routes_file_inside_release_payload_is_rejected` | 路由文件另有 release 边界，不由 state 目录约束替代。 |
| 同上 | 111 | `state_link_located_inside_release_is_rejected_even_when_target_is_outside` | 检查链接名所在位置，即使链接目标在外部；链接夹具失败会跳过断言。 |
| 同上 | 134 | `routes_link_located_inside_release_is_rejected_even_when_target_is_outside` | 对 routes 路径验证同方向边界；链接夹具失败会跳过断言。 |
| 同上 | 164 | `console_config_stores_resolved_absolute_mutable_paths` | 两个可写路径落为已解析绝对路径。 |
| 同上 | 188 | `windows_drive_relative_mutable_paths_are_stored_as_absolute` | Windows-only；盘符相对路径也绝对化，夹具前提不满足时提前返回。 |
| 同上 | 222 | `release_state_directory_dot_dot_components_are_resolved` | 判定 release 包含关系前规范化 `..`。 |
| 同上 | 233 | `windows_verbatim_and_regular_paths_compare_as_the_same_location` | Windows-only；verbatim 和普通形式同位置比较。 |
| 同上 | 245 | `windows_path_components_compare_case_insensitively` | Windows-only；大小写变体不破坏位置边界。 |
| 同上 | 256 | `windows_distinct_non_unicode_components_do_not_compare_equal` | Windows-only；不同非 Unicode 分量不能因有损转换而相等。 |
| 同上 | 290 | `unix_path_components_remain_case_sensitive` | Unix-only；Unix 保持大小写区分。 |
| 同上 | 298 | `existing_link_into_release_payload_is_rejected_when_links_are_available` | 词法位置在外部但链接目标在 release 则拒绝；链接不可用会跳过断言。 |
| 同上 | 321 | `environment_path_values_preserve_non_unicode_data` | 环境值以非 Unicode `OsString` 往返；建议以隔离进程或可靠恢复保护环境。 |
| 同上 | 338 | `route_config_loader_accepts_path_values_without_string_conversion` | 路由加载接收路径类型，不要求字符串化；与单纯解析配置不同。 |
| 同上 | 350 | `link_parent_traversal_is_resolved_before_dot_dot_components` | Unix-only；链接解析次序与 `..` 合成的文件系统语义；链接不可用会跳过断言。 |
| `console_diagnostics_contract.rs` | 73 | `diagnostics_require_management_auth_and_keep_remote_access_boundary` | 管理认证和远程访问约束同时生效。 |
| 同上 | 111 | `settings_persist_on_backend_and_exports_are_sanitized_no_store` | 后端持久化诊断设置，导出脱敏并 no-store。 |
| 同上 | 187 | `rejects_arbitrary_paths_unknown_fields_and_unsupported_retention` | 拒绝任意路径、未知字段及不支持的 retention；保留三类输入各自的断言。 |

### Console document 前四个子文件（31 个）

文件根为 `tests/console_document_contract/`，由 `tests/consolidated_suites/routing_and_console/console_document_contract.rs:3–13` 挂载。下表实例均无 ignored 或测试级 cfg。

| 文件 | 行 | 函数 | 独有合同／处置 |
|---|---:|---|---|
| `validation.rs` | 10 | `legacy_load_remains_tolerant_while_strict_validation_requires_repair` | 旧文档可启动，严格保存要求修复。 |
| 同上 | 49 | `strict_validation_rejects_duplicate_provider_and_effective_credential_ids` | provider 及凭据生效 ID 不允许重复。 |
| 同上 | 83 | `strict_validation_rejects_credential_ids_colliding_with_provider_default_accounts` | 显式凭据 ID 也不能撞默认账户。 |
| 同上 | 114 | `strict_validation_rejects_credential_ids_with_leading_or_trailing_whitespace` | 凭据 ID 首尾空白明确拒绝，不静默修正。 |
| 同上 | 141 | `strict_validation_rejects_provider_ids_with_leading_or_trailing_whitespace` | provider ID 同一规范；可和上一例共用矩阵，不丢层级。 |
| 同上 | 162 | `bundled_route_documents_have_no_dangling_provider_references` | 仓内随附路由文档不含悬空 provider 引用；保留真实样例检查。 |
| 同上 | 188 | `strict_validation_rejects_empty_ids_invalid_urls_routes_and_alias_cycles` | 严格验证汇报多类配置缺陷。 |
| 同上 | 221 | `validated_document_materializes_historical_anonymous_credential_ids` | 历史匿名凭据在验证后具备实体 ID。 |
| 同上 | 251 | `normalized_alias_collisions_with_different_targets_are_rejected` | 严格模式拒绝归一后指向不同目标的别名冲突。 |
| 同上 | 281 | `legacy_compiler_rejects_normalized_alias_collisions_deterministically` | 旧编译入口也确定性拒绝归一冲突，不由新入口替代。 |
| `canonical_revision.rs` | 13 | `canonical_serialization_recursively_sorts_maps_without_sorting_arrays` | map 递归排序保证摘要稳定，数组保持顺序。 |
| 同上 | 67 | `canonical_yaml_is_lf_only_utf8_without_bom_and_round_trips` | LF、UTF-8 无 BOM、末尾换行与可回读。 |
| 同上 | 82 | `yaml_emitter_preserves_legacy_bytes_used_by_revision_digests` | 旧 YAML 字节和 revision digest 兼容，语义等价不能代替。 |
| 同上 | 108 | `revision_uses_server_side_secret_digest_and_twelve_hex_prefix` | 服务器原材料参与摘要，revision ID 的 12 位十六进制前缀及元数据被锁定。 |
| 同上 | 136 | `revision_metadata_wire_deserialization_validates_identity_and_digest_invariants` | wire 回读校验 identity/digest 不变量，而非信任输入元数据。 |
| 同上 | 180 | `tolerant_startup_can_build_revision_metadata_from_canonical_document` | 需修复的旧文档仍能构建 canonical revision 元数据。 |
| `redaction.rs` | 12 | `bundled_routes_example_is_readable_by_console_redaction_pipeline` | 真正随附的 YAML 样例可以走脱敏链。 |
| 同上 | 23 | `validated_document_debug_output_never_contains_secret_material` | 已验证文档 `Debug` 不输出秘密；不同于 HTTP 脱敏。 |
| 同上 | 35 | `redaction_covers_typed_nested_and_keepalive_secrets_without_false_positives` | 类型化字段、嵌套字段和 keepalive 皆覆盖，并检查非秘密不会被误删。 |
| 同上 | 163 | `secret_descriptor_preview_is_unicode_safe_and_never_enters_the_document` | 描述符预览不破 Unicode，且不写入文档。 |
| 同上 | 181 | `configured_state_distinguishes_provider_empty_string_from_credential_some_empty` | provider 空串与 credential `Some("")` 的 configured 状态语义不同。 |
| 同上 | 205 | `secret_patch_debug_output_redacts_replace_values` | patch 的调试输出同样隐藏替换值。 |
| 同上 | 216 | `composite_cookie_value_keys_are_secret_but_cookie_name_metadata_is_not` | 复合 cookie 值是秘密，名称元数据不是。 |
| `secret_operations.rs` | 8 | `provider_storage_password_uses_the_protected_secret_patch_contract` | 存储密码走通用受保护 patch；描述符、保留和清空均在合同内。 |
| 同上 | 49 | `provider_and_credential_clear_follow_the_real_schema` | 清除按真实 schema 表示，不把 provider 必填空串和 credential 可选字段混为一谈。 |
| 同上 | 86 | `missing_duplicate_and_malformed_patches_are_rejected` | 三类错误分别落到 `secret_patch_missing`、`secret_patch_duplicate`、`secret_pointer_invalid`。 |
| 同上 | 114 | `mask_sentinel_and_generated_preview_are_never_replacement_values` | 掩码/预览不能作为替换值（`secret_mask_sentinel_rejected`），真实替换值仍可用。 |
| 同上 | 152 | `header_and_nested_extra_body_replace_and_clear_are_schema_checked` | header 和嵌套 body 的替换、清空受 schema 约束；表外路径返回 `secret_path_outside_schema`。 |
| 同上 | 202 | `top_level_extra_body_secrets_round_trip_for_providers_and_credentials` | 两层级顶层 extra_body 秘密脱敏后能按约定还原。 |
| 同上 | 251 | `replace_supports_new_entities_without_an_active_identity` | 新实体没有现行 identity 也可显式 replace，与既有实体 keep 独立。 |
| 同上 | 313 | `deserialized_operation_value_shape_is_rejected_by_the_resolver` | resolver 再约束操作与 value 的搭配，区分 `secret_patch_value_missing`/`secret_patch_value_unexpected`。 |

**接续位置**：`tests/consolidated_suites/routing_and_console/console_document_contract.rs:15–16` → `tests/console_document_contract/session_material.rs`。本轮没有审后续 8 个 document 子文件或 `console_google_web_json_contract` 之后的顶层模块，也未把测试侧合同表述为已验证所有生产调用点。

## 记录 42

基于 `HEAD=c4a385c5` 逐例登记 **99 个**：console document 后 8 个文件 41 个，Google Web JSON 至 named test plan 48 个，持久化 YAML snapshots 10 个。以下行号均指函数定义；未标“加强”的均建议**保留**。未执行测试、构建或修改文件。

**优先关注**：`console_google_web_json_contract.rs:17–25` 的 `OnceLock` 只控制本夹具初始化次数，仍直接写入 `AI_GATEWAY_OBJECT_STORAGE_DRIVER`、`AI_GATEWAY_OBJECT_STORAGE_LOCAL_DIR`；与同一聚合二进制内 `console_backup_contract.rs:17,54–55` 触及相同进程环境。建议统一隔离；未运行，不判定已发生串扰。

### Console document（41 个）

路径前缀 `tests/console_document_contract/`。仅 `session_material.rs:99` 显式 ignored，其他未见用例级 `cfg` 或 ignored。

**`session_material.rs`**
- `:9 session_header_case_changes_clear_each_old_identity`：会话头换大小写时，显式清理每个旧身份。
- `:51 session_header_new_casing_does_not_implicitly_delete_old_identity`：新大小写不自动删除旧身份；与上一例成对保留。
- `:67 session_runtime_ids_are_metadata_not_secret_patch_targets`：会话运行 ID 是元数据，不接受秘密 patch。
- `:99 session_material_frontend_to_secret_resolver_roundtrip`：8 组前端导出的合成数据经 resolver、YAML 重载、脱敏及再次 `keep` 往返。`#[ignore = "requires explicitly exported synthetic frontend fixtures"]`，用 `GATEWAY_SESSION_MATERIAL_FIXTURE_PATH`；保留跨语言合同，不计默认执行或真实会话。

**`perplexity_material.rs`**
- `:27 perplexity_material_keep_cannot_retarget_or_erase_original_product`：`keep` 绑定原产品与目的地。
- `:71 perplexity_material_keep_cannot_remove_all_product_markers_together`：同时移除所有产品标记也不能沿用材料。
- `:84 perplexity_material_keep_preserves_ids_secrets_and_non_auth_edits`：非鉴权编辑可保留 ID 和材料。
- `:105 perplexity_material_explicit_replace_and_clear_can_change_destination`：显式替换、清除仍可改目的地，避免约束变为不可编辑。

**`secret_identity.rs`**
- `:8 keep_matches_provider_and_credential_ids_across_reorder`：重排后按 provider/credential ID 匹配，不按位置继承。
- `:61 generated_active_ids_allow_existing_anonymous_credentials_to_be_kept`：历史匿名凭据已补生效 ID 后可保留。
- `:101 raw_anonymous_keep_and_identity_changes_are_rejected`：未补身份的匿名或变更后身份不得直接 `keep`。
- `:136 identity_change_is_allowed_when_every_secret_is_explicitly_replaced`：每份秘密均显式替换时允许换身份。
- `:154 provider_identity_replacement_requires_actions_for_every_configured_secret`：换 provider 身份须处理每个已配置秘密。
- `:229 credential_identity_replacement_requires_actions_for_every_configured_secret`：换 credential 身份同样覆盖每项，不能被 provider 层测试替代。

**`secret_arrays.rs`**
- `:8 extra_body_array_secret_paths_use_rfc6901_indexes`：`extra_body` 数组秘密使用 RFC 6901 索引路径。
- `:41 provider_extra_body_array_reorder_keeps_secrets_by_unique_structural_identity`：provider 数组重排依据唯一结构身份。
- `:123 credential_extra_body_array_reorder_uses_the_same_keep_guard`：凭据数组走同一绑定约束；可复用助手，保留不同层级登记。
- `:169 duplicate_redacted_array_elements_reject_keep_as_ambiguous`：脱敏后不可区分的元素拒绝 `keep`，不猜配。

**`secret_pointers.rs`**
- `:8 rfc6901_paths_round_trip_tilde_slash_and_unicode_map_keys`：转义及 Unicode map key 可往返。
- `:49 nested_array_indexes_follow_rfc6901_array_rules`：嵌套索引按 RFC 6901 数组规则处理。
- `:74 empty_rfc6901_reference_tokens_are_valid_before_schema_validation`：空 token 的指针语法有效，保留与 schema 校验的区别。

**`resource_limits.rs`**
- `:14 alias_cycle_inspection_handles_large_chains_without_rewalking_each_suffix`：长链无环及引入环后诊断正确；**加强**：现有成功/诊断断言不量化遍历次数，不据此宣称复杂度已证。
- `:38 extreme_token_expiry_is_diagnostic_and_never_panics`：严格侧极端过期值产生 `credential_token_expiry_invalid`。
- `:71 legacy_compiler_rejects_extreme_token_expiry_without_panicking`：旧编译入口也拒绝且不 panic。
- `:105 legacy_and_strict_expiry_admission_agree_without_requiring_refresh_material`：两入口的过期值准入一致，不额外强制 refresh 材料。
- `:137 very_large_secret_preview_is_bounded_and_does_not_echo_the_value`：预览不超过 9 字符且不回显全值。
- `:152 secret_patch_count_has_a_stable_upper_bound`：数量越限返回 `secret_patch_count_exceeded`。
- `:164 single_secret_replacement_value_has_a_stable_size_bound`：单个替换值越限返回 `secret_patch_value_too_large`。
- `:181 canonical_document_serialization_has_a_stable_size_bound`：canonical 序列化受文档上限约束，诊断含 `route_config_document_too_large`。
- `:198 resolver_rejects_oversized_active_and_draft_documents_before_redaction`：active 和 draft 均被 `secret_document_too_large` 拒绝，不只检查新输入。
- `:215 resolver_rejects_a_single_oversized_patch_path`：单路径上限及 `secret_patch_path_too_large`。
- `:225 resolver_rejects_excessive_total_patch_path_bytes`：累计路径字节及 `secret_patch_paths_too_large`。
- `:238 resolver_rejects_excessive_total_replacement_bytes`：累计替换值及 `secret_patch_value_total_too_large`，不被单值上限覆盖。

**`urls.rs`**
- `:43 websocket_provider_urls_follow_the_real_compiler_transport_rules`：WebSocket URL 与实际编译器传输规则一致。
- `:60 strict_url_validation_uses_environment_substitution_but_canonical_stays_raw`：严格校验用替换后的 URL，canonical 保留原表达式；本文件的互斥和 Drop 恢复不等于全进程环境隔离。
- `:120 url_userinfo_is_rejected_and_never_returned_by_redaction`：入口拒绝 userinfo，管理脱敏也不返回它。
- `:188 url_fragments_are_rejected_and_removed_from_the_management_document`：片段既不获准进入，也不会残留在管理文档。

**`storage_connections.rs`**
- `:15 secrets_are_redacted_and_keep_is_bound_to_destination`：连接秘密脱敏，`keep` 受目的地绑定。
- `:48 create_connection_then_patch_and_protocol_switch_are_supported`：新建、随后 patch、协议切换均有正控。
- `:78 embedded_auth_requires_secret_patch_and_new_archive_works`：嵌入鉴权须经秘密 patch，同时可创建新归档。
- `:103 s3_keep_rejects_region_bucket_and_endpoint_changes`：S3 生效绑定包含 region、bucket 和 endpoint；不证明真实 S3 联通。

### 路由与控制台（48 个）

路径前缀 `tests/consolidated_suites/routing_and_console/`。未见这些用例显式 ignored 或测试级 `cfg`。

**`console_google_web_json_contract.rs`**
- `:67 requires_management_and_secret_access_without_creating_a_browser_session`：真实管理 Router 要求管理和秘密权限，离线导入不创建浏览器会话。
- `:92 rejects_revision_target_format_and_size_without_mutating_active_config`：revision、目标、格式、大小拒绝时 active 不变。
- `:128 imports_all_five_families_offline_through_no_store_target_bound_drafts`：五类合成材料走对应目标绑定草稿并 no-store；不是外部会话验收。
- `:205 rejects_non_official_base_and_oversized_envelopes`：拒绝非官方 base 和超大封装；也不是上游连通检查。

**`console_hot_reload_contract.rs`**
- `:40 concurrent_readers_only_observe_complete_revisions`：四线程读者只看到完整快照。
- `:127 concurrent_writers_with_the_same_lineage_allow_exactly_one_replacement`：两线程同 lineage 作者只一个替换成功。
- `:195 replacement_rejects_revision_digest_mismatch_without_swapping`：digest 不匹配不换 active。
- `:226 unchanged_revision_is_rejected_as_a_noop`：正常 lineage 的相同 revision 被认定 no-op。
- `:247 same_document_with_stale_revision_is_a_lineage_conflict`：相同文档不能掩盖过时 revision。
- `:260 same_document_with_wrong_parent_is_a_lineage_conflict`：相同文档不能掩盖错误 parent；三个场景可共享矩阵但不可压成同一个错误预期。
- `:280 replacement_revision_must_descend_from_the_active_revision`：正常替换须传承自 active。
- `:305 recovered_install_accepts_a_monotonic_revision_gap`：恢复入口可接受单调的版本间隔，区别于直接替换。
- `:332 recovered_install_allows_a_newer_revision_with_identical_document`：恢复允许内容相同但版本更新。
- `:354 legacy_yaml_startup_keeps_dangling_routes_with_repair_diagnostics`：旧 YAML 启动保留悬挂路由及修复诊断。
- `:385 identical_provider_reuses_round_robin_runtime_state`：provider 无变化则复用轮询状态。
- `:417 changed_provider_does_not_reuse_round_robin_runtime_state`：provider 改变后不串用旧轮询状态。
- `:449 legacy_anonymous_credentials_reuse_state_after_route_only_replacement`：历史匿名凭据在仅路由变更时仍保续轮询状态。

**`console_lan_sharing_contract.rs`**
- `:85 defaults_on_without_weakening_authentication_or_creating_a_policy_file`：共享默认开不削弱鉴权，也不为默认值落策略文件。
- `:131 disables_other_devices_immediately_and_retains_local_access_across_restart`：禁用后其他设备立即受限，重启后本地仍可访问。
- `:218 a_local_adapter_address_is_not_mistaken_for_another_device`：本机网卡地址与其他设备区分；不记为实体双机实测。
- `:240 unsuccessful_writes_do_not_change_active_policy_and_corruption_is_not_default_on`：写失败不改 active，损坏时不退回默认开。

**`console_local_runtime_contract.rs`**
- `:28 local_oauth_credential_commit_preserves_nested_headers_after_restart`：OAuth 凭据提交后重启保留嵌套 header。
- `:83 local_commit_restart_and_conflict_without_redis`：本地无 Redis 提交、重开和冲突合同。
- `:127 local_bootstrap_materializes_credential_ids_before_archiving`：首启归档前实体化凭据 ID。
- `:170 local_recovers_yaml_replacement_before_authority_publication`：替换 YAML 后、发布 authority 前的中断恢复。
- `:207 local_recovers_authority_publication_before_journal_completion`：发布 authority 后、journal 结束前的中断恢复；与上一例保留两个切点。
- `:242 local_rejects_corrupt_authority_instead_of_resetting_state`：authority 损坏拒绝启动，不重置数据。
- `:259 local_missing_authority_cannot_silently_bootstrap_a_running_store`：在运行的 store 缺 authority 不得静默走首启。

**`console_management_contract.rs`**
- `:15 route_config_management_route_requires_management_authentication`：管理入口必须鉴权。
- `:30 route_config_management_route_returns_redacted_active_document`：active 只按脱敏合同返回。
- `:62 route_config_console_alias_returns_no_store_and_etag`：别名维持 no-store 与 ETag。
- `:100 route_config_management_commit_applies_secret_patches_and_updates_runtime`：提交解析秘密 patch 并更新实际 runtime。
- `:159 route_config_console_validate_returns_redacted_candidate_document`：验证返回脱敏 candidate，不将其当 active。
- `:202 route_config_management_commit_rejects_stale_revision_with_conflict`：提交旧 revision 返回冲突。
- `:239 route_config_management_commit_reports_runtime_unavailable_when_not_configured`：未配置 runtime 报不可用，不伪造提交。
- `:274 route_config_console_put_rejects_if_match_mismatch`：`If-Match` 不匹配被拒绝；是 HTTP 条件头边界，不被 payload revision 测试替代。
- `:319 route_config_management_revisions_list_returns_archived_history`：列表返回已归档历史。
- `:355 route_config_management_revision_detail_returns_redacted_current_snapshot`：revision 详情返回脱敏快照。
- `:397 route_config_management_revision_detail_returns_not_found_for_unknown_revision`：未知 revision 明确 not found。
- `:420 gemini_auth_manual_completion_route_is_registered_on_complete_suffix`：命中 `/complete` handler 后返回 `console_gemini_auth_session_not_found`，区分通用 404；只证明路由已挂载，不证明手动授权完成。

**`console_management_sensitive_contract.rs`**
- `:11 route_config_console_validate_requires_exact_secret_grant_for_sensitive_inputs`：验证入口针对敏感输入校验准确的秘密授权。
- `:111 route_config_console_commit_requires_exact_secret_grant_for_sensitive_inputs`：持久化提交独立执行授权约束，不能只信验证入口。

**`console_model_recovery_contract.rs`**
- `:10 generated_reply_recovers_exact_pooled_and_default_route_identity`：生成成功恢复精确的池化与默认路由身份。
- `:47 late_success_preserves_failure_written_during_generation`：迟到成功不抹除生成期间登记的新失败。
- `:76 configuration_change_during_probe_does_not_recover_old_binding`：探测期间配置漂移不恢复旧绑定。

**`console_named_test_plan_contract.rs`**
- `:66 two_plans_in_one_scope_keep_separate_results_and_slots_across_restart_and_deletion`：同作用域各计划的结果与 slot 跨重启和删除仍隔离。
- `:221 named_plan_validation_rejects_bad_collections_and_old_documents_remain_additive`：新集合严格验证、旧文档仍可兼容加载。
- `:251 exhausted_short_interval_plan_cannot_starve_the_next_plan`：频繁计划耗尽后不能饿死下一个计划。

### 持久化首个子文件（10 个）

`tests/console_persistence_contract/yaml_snapshots.rs`，由 `tests/consolidated_suites/routing_and_console/console_persistence_contract.rs:3–4` 挂载。无显式 ignored 或用例级 `cfg`。

- `:14 state_layout_is_namespaced_and_does_not_bootstrap_task_six_files`：状态路径命名隔离，不提前创建另一阶段文件。
- `:31 first_console_save_preserves_original_bytes_exactly_and_is_idempotent`：首存保留逐字节原始内容，重复调用不改备份。
- `:50 absent_first_save_state_survives_the_first_managed_yaml_write`：首次没有原 YAML 的状态留下可恢复证据。
- `:71 corrupt_first_save_backup_is_never_overwritten`：损坏的首存备份不被自动改写。
- `:89 canonical_yaml_rejects_bom_and_crlf_before_touching_the_target`：格式拒绝发生在目标文件改变前。
- `:107 replacing_and_restoring_existing_yaml_uses_verified_same_directory_backup`：现有 YAML 替换与回滚使用经校验的同目录备份。
- `:130 restoring_an_absent_yaml_requires_the_new_digest_to_match`：恢复原先无文件时，必须先核对新摘要。
- `:145 immutable_revision_archive_is_idempotent_and_detects_tampering`：不可变归档复写幂等，可辨内容不一致。
- `:181 immutable_revision_replay_rejects_unexpected_archive_entries`：归档多余条目也阻止重放，不只核已知条目的内容。
- `:207 transaction_replace_rejects_changed_created_or_deleted_previous_yaml`：旧文件被改、被新建、被删三类并发变化都阻止替换。

**续点**：`tests/consolidated_suites/routing_and_console/console_persistence_contract.rs:6–7` → `tests/console_persistence_contract/journal.rs`；本轮未覆盖其后持久化、provider toggle、proxy 或 Redis live。

## 记录 47

基于 `HEAD=c4a385c5` 只读登记 **147 个实例**：持久化剩余 33 个、`suite_routing_and_console` 后段 94 个、`suite_console_probes_and_catalogs` 前 20 个。未重复登记前批 99 个，也未纳入主代理单独处理的 `console_redis_live_contract`。未修改、构建或运行。下列行号为函数定义；未标“加强”的均建议**保留**，分支相近的可共享夹具，但不应丢掉独立条件或预期。

## 持久化（33 个）

路径前缀 `tests/console_persistence_contract/`。

**`journal.rs`**
- `:13 transaction_phase_machine_is_forward_only_and_aborts_before_redis_only`：phase 单向，只有 Redis 生效前允许 abort。
- `:45 durable_journal_accepts_the_complete_normal_phase_chain`：完整正常阶段链可逐步落盘。
- `:90 generic_journal_transition_cannot_claim_yaml_replacement_without_a_receipt`：通用阶段推进不能代替 YAML 替换回执。
- `:111 journal_rejects_revision_paths_outside_state_root`：归档路径不能越出状态根。
- `:118 journal_repairs_only_an_incomplete_final_line_before_append`：仅修复最后一条不完整记录，再追加。
- `:146 journal_accepts_a_complete_final_record_without_lf_and_repairs_it_before_append`：末尾完整但无 LF 可以补齐。
- `:169 journal_rejects_a_cr_terminated_final_record_without_lf`：CR 结尾不是上一例的可修复输入。
- `:193 transaction_error_codes_are_bounded_metadata_not_free_text`：事务错误只收有界元数据，不收任意文本。
- `:221 journal_rejects_malformed_newline_terminated_records`：有换行但格式坏的完整记录拒绝，不作为尾部截断吞掉。
- `:235 journal_line_limit_is_enforced_before_unbounded_or_transaction_growth`：行尺寸限额在无界增长或事务增长之前执行。
- `:257 journal_record_limit_is_checked_before_writing_the_next_transaction_json`：记录数量超限不生成下一份事务 JSON。
- `:278 oversized_existing_journal_line_is_rejected_at_the_configured_bound`：读取已有 journal 也执行行限额，而非只在写入时防护。

**`checkpoint.rs`**
- `:122 sequential_route_saves_keep_complete_window_and_pending_backup`：连续保存后保留完整窗口和 pending 备份。
- `:138 local_coordinator_120_saves_reopen_with_exact_active_and_first_save`：本地协调器实际保存 120 次，重开恢复精确 active 与首存内容。
- `:177 legacy_hundreds_self_compact_and_resume_partial_checkpoint`：旧日志自压缩，可接续未完成 checkpoint。

**`recovery.rs`**
- `:61 prepared_transaction_with_new_yaml_digest_recovers_using_preallocated_backup`：prepared 已出现新 YAML 摘要，从预分配备份恢复。
- `:96 orphan_scratch_file_forces_explicit_read_only_recovery`：孤立暂存文件进入显式只读恢复。
- `:111 recovery_rejects_tampered_revision_archive`：引用归档内容失配拒绝。
- `:150 recovery_rejects_a_missing_referenced_revision_archive`：引用归档缺失也拒绝。
- `:170 recovery_rejects_a_journal_entry_without_its_transaction_json`：只有 journal 而无事务 JSON 不接受。
- `:190 recovery_rejects_a_transaction_json_without_its_journal_entry`：反方向缺 journal 也不接受。
- `:210 recovery_rejects_a_transaction_record_that_jumps_ahead_of_its_latest_journal_phase`：事务 JSON phase 不得比最近 journal 提前。
- `:237 recovery_rejects_a_transaction_record_filename_mismatch`：事务文件名和内部身份必须相符。
- `:261 yaml_replaced_transaction_recovers_the_old_yaml_and_aborts`：只到 YAML 替换阶段恢复旧文件并 abort。
- `:284 redis_activated_transaction_is_left_for_task_five`：本地恢复不擅自撤销 Redis 已激活的事务，移交协调层。

**`atomic_backend.rs`**
- `:97 backend_spy_receives_only_safe_existing_and_absent_replace_flags`：spy 校验目标已存在／缺失时的安全原子替换参数；不代替原生文件系统测试。
- `:165 transaction_json_creation_uses_same_directory_atomic_move`：事务 JSON 采用同目录原子移动。
- `:189 failed_existing_transaction_json_replace_enters_recovery_read_only`：事务 JSON 替换失败切换为恢复只读。

**`platform_paths.rs`**
- `:21 journal_link_is_rejected_without_following_it`：journal 链接不被跟随。**加强**：`:29` 链接创建失败会提前退出，门禁需区分断言已执行与夹具不可用。
- `:42 windows_rejects_device_globalroot_and_ads_paths`：拒绝含 Windows 设备空间等非普通文件路径，Windows-only。
- `:75 windows_writer_lock_cannot_be_deleted_while_held`：锁持有期间不能删除锁文件，Windows-only。
- `:92 windows_atomic_replace_supports_paths_longer_than_max_path`：原生原子替换支持超 `MAX_PATH`，Windows-only。
- `:111 writer_lock_is_an_os_lock_and_reports_a_stable_locked_error`：真实 OS 排他锁与稳定 locked 错误，不是内存互斥。

## 路由与控制台后段（94 个）

除单独注明，路径前缀为 `tests/consolidated_suites/routing_and_console/`。

**`console_provider_toggle_health_contract.rs`**
- `:33 disabling_then_enabling_resets_every_model_but_preserves_other_provider_and_secrets`：重启用重置该 provider 的全部模型健康态，不波及其他 provider 或秘密。

**`console_proxy_contract.rs`**
- `:34 proxy_settings_require_management_auth_and_remote_access_permission`：代理设置同时受管理认证和远程权限控制。
- `:68 saves_pending_settings_and_rejects_invalid_drafts_without_network_requests`：保存 pending，拒绝无效草稿且不发网络请求；不是代理连通实测。

**`console_session_contract.rs`**
- `:105 bootstrap_status_requires_no_auth_and_reports_when_setup_is_needed`：未授权也可查询是否需要初始化。
- `:125 bootstrap_persists_argon_hash_and_session_verify_accepts_the_new_token`：初始化存 Argon 哈希，验会话接受新 token。
- `:166 bootstrap_is_loopback_only_and_rejects_remote_clients`：初始化只允许 loopback。
- `:191 rotate_invalidates_the_old_token_and_accepts_the_new_token`：轮转后旧 token 失效、新 token 生效。
- `:234 secret_access_confirmation_and_logout_use_the_console_session_routes`：秘密访问确认和 logout 的实际管理路由合同。

**`console_test_plan_multi_account_contract.rs`**
- `:15 accepts_multiple_accounts_and_keeps_membership_guards`：计划接受多账户，但不放松成员范围。

**`console_test_policy_bounds_contract.rs`**
- `:44 exhausted_sweep_does_not_claim_or_overwrite_the_next_account`：扫测额度用尽不占下一个账户、不覆写其结果。
- `:84 account_scope_is_filtered_before_the_large_pool_limit_and_empty_body_uses_saved_policy`：先过滤账户范围再应用池限，空请求走保存策略。
- `:160 changing_revision_during_a_call_stops_later_accounts_without_sending`：在途调用时 revision 改变，后续账户不发请求。

**`console_test_policy_contract.rs`**
- `:70 manual_and_automatic_share_overrides_quality_and_sqlite_results_without_redis`：手动和自动共用覆盖项、质量语义和 SQLite 结果，无需 Redis。

**`console_transaction_contract.rs`**
- `:10 default_namespace_uses_the_console_route_config_key_family`：默认 namespace 沿用约定键族。
- `:38 non_default_namespace_does_not_update_the_global_legacy_mirror`：非默认 namespace 不写全局 legacy 镜像。
- `:50 redis_route_config_namespace_rejects_colons_and_other_invalid_characters`：namespace 拒绝非法字符。
- `:57 low_level_console_route_key_builders_follow_the_specified_layout`：底层键构造器遵守布局，锁定持久化兼容。

**`console_transaction_fence_redis_contract.rs`**

9 个均 `#[ignore = "requires explicit disposable Redis URL"]`。实际 Redis 夹具 `tests/console_transaction_fence_redis_contract/support.rs:20–28` 要求 `GATEWAY_CONSOLE_FENCE_REDIS_TEST_URL` 的主机为 `127.0.0.1`，使用随机 namespace。不是默认测试，也不能与下面的 fake Redis 混算。

- `:13 missing_gate_is_fenced_before_late_prepared_and_has_no_expiry`：缺 gate 时先立持久 fence，迟到 prepared 不得取代。
- `:59 revocation_rejects_late_new_and_legacy_activation_without_writes`：撤销后新旧两种激活都拒绝且无写入。
- `:84 normal_old_active_cas_is_fenced_for_both_new_and_legacy_scripts`：正常旧 active CAS 也服从新旧脚本 fence。
- `:135 activation_first_settles_only_its_own_exact_transaction`：激活先完成时只结算精确匹配的自身事务。
- `:170 successor_with_same_revision_never_overrides_old_tombstone_or_gets_rolled_back`：相同 revision 的后继不能抹掉旧墓碑，也不能被错回滚。
- `:218 reordered_legacy_json_is_validated_before_exact_wire_cas`：重排的 legacy JSON 可先按语义验证，但 CAS 仍使用精确 wire。
- `:239 already_active_requires_the_exact_immutable_revision_payload`：already-active 判定要求精确的不可变 revision 内容。
- `:265 invalid_remote_identity_phase_and_json_are_never_overwritten`：非法远程 identity、phase 或 JSON 均不能被不知情写入覆盖。
- `:299 fence_namespace_does_not_create_or_mutate_another_namespace`：fence 不创写其他 namespace。

**`console_transaction_runtime_contract.rs`**

真实 YAML／journal 与 `FakeRedisBackend`；定义和注入见 `tests/console_transaction_support/mod.rs:28,37–48,124`。这 12 个不是 Redis 脚本实跑。

- `:13 coordinator_commit_persists_yaml_installs_redis_snapshot_and_commits_transaction`：正常协调提交联动 YAML、快照、事务。
- `:59 coordinator_bootstraps_redis_when_yaml_revision_has_no_active_key`：已有 YAML、无 active 键时可 bootstrap。
- `:88 coordinator_retry_reuses_aborted_revision_archive_after_bootstrap_conflict`：冲突 abort 后相同重试可以复用归档。
- `:134 coordinator_retry_rejects_changed_message_for_aborted_revision_archive`：同归档重试若 message 变更则拒绝。
- `:178 replica_runtime_rejects_mutations`：replica 不接收写入。
- `:197 coordinator_commit_rolls_back_yaml_when_redis_reports_revision_conflict`：明确上游 revision 冲突回滚 YAML。
- `:236 indeterminate_activation_finishes_when_new_revision_is_already_authoritative`：激活结果不确定时，若实际权威已是新版本则完成。
- `:263 replica_reconcile_installs_newer_redis_revision`：replica 同步较新权威版本。
- `:286 indeterminate_activation_rolls_back_when_old_revision_remains_active`：同一不确定分支中，旧版本仍 active 则回滚。
- `:324 startup_recovery_commits_prepared_transaction_when_redis_already_points_to_new_revision`：重启见 prepared 与新远端 active，补完成。
- `:362 startup_recovery_finishes_redis_activated_transaction_and_repairs_yaml`：重启见已激活事务，补结束并修 YAML。
- `:396 startup_recovery_uses_latest_local_committed_revision_when_redis_is_empty`：远端为空时以最新本地已提交版本接续。

**`console_ui_assets_contract.rs`** — 模块只在 `management-ui` 注册。
- `:86 ui_root_redirects_to_trailing_slash`：UI 根路径跳转到尾斜线。
- `:97 ui_index_returns_embedded_html_shell`：入口返回嵌入 HTML。
- `:126 ui_known_hashed_asset_is_served_with_immutable_caching`：带 hash 静态资源采用 immutable 缓存。
- `:157 ui_client_route_falls_back_to_index_html`：SPA 客户端路由回退到 HTML。
- `:173 brotli_negotiates_immutable_bytes_but_never_the_html_shell`：静态资源协商 Brotli，HTML shell 排除在外。
- `:217 ui_missing_static_asset_returns_not_found`：缺失静态资源应 404，而非 SPA fallback。
- `:231 ui_does_not_expose_workspace_or_state_files`：静态入口不向外暴露工作区/状态文件。

**`console_web_session_restart_contract.rs` 与子文件**
- `:127 web_session_old_read_rotation_and_clear_survive_repeated_local_restart`：旧材料可读，轮转清除可经多次本地重启续存。
- `:251 web_session_interrupted_before_publication_restores_old_material`：发布前中断恢复旧材料。
- `:256 web_session_interrupted_after_publication_keeps_new_material`：发布后中断保住新材料。
- `tests/console_web_session_restart_contract/management.rs:149 web_session_management_tcp_save_reopen_and_grant_cas_boundaries`：实际管理 TCP 提交和重开同时验证 grant/CAS；该例使用 `FakeRedisMode::Activated`，不是 Redis 实跑。

**`cursor_local_auto/`**
- `mod.rs:93 reserve_namespace_before_discovery_aliases_and_wildcard`：发现、别名及通配匹配之前先保留专用命名空间。
- `mod.rs:412 public_tcp_gateway_denies_real_lane_and_exercises_offline_control`：真实 loopback Gateway 拒绝真实 lane，离线流量走 mock 对照。`:178–180` 的 `cfg` 仅切临时路径，不裁掉此用例。
- `mod.rs:418 actual_codex_client_denied_without_dispatch_and_receives_offline_control`：用显式固定 Codex 客户端验证拒绝且无 dispatch，对照请求走 mock。`#[ignore = "explicit pinned Codex client; isolated local denial and separate mock control"]`。
- `receipt.rs:110 receipt_rejects_errors_tools_cross_session_and_truncation`：拒绝错误、工具、跨会话或截断的回执。
- `receipt.rs:141 timeout_and_caller_drop_close_the_unfinished_receipt`：超时与调用方 drop 均关闭未完成回执。

**`cursor_official_fixed/`** — 全模块 Windows-only。保留下面 5 个操作型 ignored 的授权边界，不建议并入默认执行。
- `cli/command.rs:89 diagnostics_only_expose_fixed_markers`：原始诊断映射成固定 marker，不外送任意原始文本。
- `cli/workspace.rs:167 confirmed_workspace_rejects_unbound_paths_and_permission_drift`：确认工作区拒绝未绑定路径及权限漂移。
- `cli/workspace.rs:186 confirmed_workspace_requires_empty_candidate_and_claims_once`：候选目录必须为空，且只认领一次。
- `mod.rs:267 operator_preflight_without_inference`：忽略；官方账户元数据预检，不推理。
- `mod.rs:272 failed_official_dependency_is_terminal_without_local_replay`：官方依赖失败即终止，不做本地重放。
- `mod.rs:278 operator_sdk_local_check_without_account`：忽略；固定公开 SDK 的本地检查，不登录、不推理。
- `mod.rs:284 operator_sdk_account_metadata_without_inference`：忽略；浏览器批准的短期 SDK 凭据，仅账户元数据，不推理。
- `mod.rs:290 offline_pinned_windows_helper_reports_no_filesystem_isolation`：忽略；真实固定 Windows helper 离线报告无文件系统隔离，不持账户凭据、不推理。
- `mod.rs:310 operator_one_live_fixed_question`：忽略；唯一一次真实问答，要求本次明确确认个人计费，不与上述预检混算。
- `mod.rs:322 receipt_rejects_unknown_model_tool_cross_session_and_truncation`：官方 lane 回执拒绝未知模型、工具、跨会话或截断。

**`model_catalog_reasoning_contract.rs`**
- `:46 catalog_advertises_model_specific_openai_reasoning_levels`：目录按模型暴露 OpenAI reasoning 级别。
- `:92 native_controls_are_not_advertised_as_openai_effort`：原生控制不被误宣传为 OpenAI effort。
- `:139 catalog_metadata_does_not_bypass_auth_or_route_admission`：目录能力元数据不能替代认证和路由准入。

**`model_evidence_contract.rs`**
- `:14 parsers_keep_raw_declaration_separate_from_missing_model_fallback`：原始模型声明与缺失时的 fallback 分开。
- `:39 old_canonical_json_and_synthetic_dashscope_model_stay_unknown`：历史 canonical JSON 和合成 DashScope 模型不被推断为已知证据。
- `:53 raw_buffered_and_sse_declarations_reach_management_without_body_or_secret`：buffered／SSE 模型声明可达管理端，但正文和秘密不随之公开。

**`operator_summary_contract.rs`**
- `:108 unconfigured_postgresql_is_optional_and_ready`：未配置 Pg 的就绪状态是 optional，而且不掉就绪。
- `:117 configured_unavailable_postgresql_is_required_and_not_ready`：配置后不可用属于必需依赖故障。
- `:126 bounded_dependency_probe_returns_stable_timeout_state`：依赖探测有界且超时状态稳定。
- `:139 operator_summary_route_requires_management_authentication`：summary 只向管理认证开放。
- `:153 draining_runtime_keeps_authenticated_operator_summary_available`：drain 不阻断已认证运维观察。
- `:176 draining_runtime_still_rejects_unauthenticated_operator_summary`：drain 例外不放松认证。
- `:192 internal_readiness_reports_unconfigured_postgresql_as_optional`：实际内部 HTTP readiness 同样标 Pg optional，不只验证判定助手。
- `:214 operator_summary_reports_runtime_state_without_secrets`：summary 保留运行状态而不返回秘密。
- `:267 operator_summary_degrades_when_redis_probe_times_out`：Redis 探测超时会降级 summary。
- `:301 operations_alerts_are_parseable_and_probe_the_summary_endpoint`：随附告警配置可解析并指向 summary；不记为告警系统部署验收。

**`provider_discovery_alias_contract.rs`**
- `:13 root_catalogue_does_not_suppress_alias_catalogues_or_generation`：根目录响应不抑制别名目录或生成探针。
- `:72 explicit_alias_and_version_do_not_get_appended_twice`：显式别名与版本不重复拼接。

**`qwen_catalog_binding_contract.rs`**
- `:11 all_six_workspace_regions_have_exact_catalog_bindings`：六个 workspace region 对应精确目录绑定。
- `:37 shared_directory_does_not_prove_a_different_workspace_binding`：共享目录不能证明另一个 workspace 已绑定。
- `:63 fixed_catalogs_do_not_accept_the_qwen_binding_field`：固定目录拒收 Qwen 专用绑定字段。
- `:72 qwen_requires_binding_but_legacy_fixed_catalogs_remain_byte_compatible`：Qwen 强制绑定，历史固定目录仍保持字节兼容。

**`retired_provider_preset_contract.rs`**
- `:22 retired_muyuan_preset_is_not_registered_or_loadable`：退役 preset 不可发现或加载。
- `:32 muyuan_custom_provider_remains_loadable`：独立自定义配置仍可加载，证明不是按名称广泛封停。

**`route_credential_enabled_contract.rs`**
- `:22 disabled_credentials_never_route_and_all_disabled_provider_is_skipped`：禁用凭据不入路由，全禁 provider 跳过。
- `:63 account_group_constraints_apply_before_credential_round_robin`：先做账户组范围筛选，再轮询凭据。
- `:92 disabled_credentials_remain_visible_in_account_inventory`：禁用不等于从账户管理视图删除。
- `:134 account_group_constraint_filters_concrete_candidates_from_every_runtime_source`：各运行来源的实际候选都走组约束。
- `:193 all_disabled_credentials_remove_provider_models_routes_and_aliases_from_discovery`：全禁时发现面同步移除模型、路由和别名。
- `:225 provider_without_credentials_keeps_its_default_account_models_discoverable`：没有显式凭据不等于全禁，默认账户模型仍可发现。

## 控制台探针与目录入口前段（20 个）

除单独注明，路径前缀为 `tests/consolidated_suites/console_probes_and_catalogs/`。覆盖生产管理入口或协议处理的受控夹具，不据此认定真实服务商可用。

**`console_accio_model_probe_contract.rs`** — 模块需 `line-accio-web-reverse-api`。
- `:22 accio_probe_calls_only_the_selected_account_on_native_wire`：只调用选中账户，走原生 wire。
- `:43 accio_probe_rejects_incomplete_empty_tool_and_error_answers_without_account_fallback`：非有效完成的四类响应失败，且不换账户补跑。
- `:82 accio_probe_never_generates_without_options_grant_enabled_and_model_admission`：options、grant、启用状态、模型准入不满足则不生成。
- `:117 accio_probe_redacts_all_selected_material_from_a_valid_reply`：有效回复也不返回选中账户秘密。
- `:132 accio_matrix_persists_exact_account_and_validated_usage`：矩阵落确切账户与已验证 usage。

**`console_anthropic_catalog_contract.rs`**
- `:10 anthropic_catalog_rejects_missing_grant_and_invalid_targets_before_network`：目录授权／目标验证拒绝发生在网络前。

**`console_anthropic_probe_contract.rs`**
- `:55 anthropic_prompt_probe_uses_exact_account_and_requires_completed_text`：prompt 探针用精确账户且要求完成的文本。

**`console_antigravity_oauth_contract.rs`**
- `:53 antigravity_oauth_requires_secret_access_binds_owner_and_cancels_cleanly`：管理会话需秘密访问授权，绑定 owner 且可干净取消；文件头明确不启动浏览器、不发 token 请求。**加强**：`:13–39,132` 修改进程环境，虽然有 Drop 恢复，但“binary has one test”的注释不适用于聚合入口；建议隔离或改用可注入配置。

**`console_bedrock_model_probe_contract.rs` 与子文件**
- `:28 bedrock_native_probe_uses_exact_account_and_persists_validated_usage`：原生探针用所选账户且保存有效 usage。
- `:99 bedrock_probe_rejects_incomplete_or_foreign_wire_without_fallback`：不完整或非本协议响应失败，不降级。
- `:142 bedrock_probe_admission_keeps_grant_disabled_model_and_no_options_boundaries`：grant、禁用、模型和无 options 均有准入约束。
- `:180 bedrock_probe_matrix_runs_configured_model_on_only_selected_credential`：测试矩阵仅在选中凭据执行配置模型。
- `:212 bedrock_probe_redacts_overlapping_iam_alias_values`：重叠 IAM 别名材料也不会泄漏。
- `tests/console_bedrock_model_probe_contract/lifetime.rs:65 bedrock_probe_rejects_transport_error_after_complete_metadata`：收到完成元数据后若传输错误仍不认成功。
- `tests/console_bedrock_model_probe_contract/lifetime.rs:83 dropping_bedrock_probe_closes_held_native_response`：丢弃探针时关闭仍挂起的原生响应。

**其余五个单例文件**
- `console_chatgpt_web_catalog_contract.rs:10 web_catalog_requires_grant_and_rejects_non_web_origins_and_secret_overrides`：目录要求 grant，并拒绝非 Web origin 或秘密覆盖。
- `console_chatgpt_web_probe_contract.rs:91 chatgpt_web_prompt_probe_uses_production_http_without_account_fallback`：走生产 HTTP 路径，不换账户重试；不记真实 ChatGPT 请求。
- `console_codex_model_probe_contract.rs:54 codex_probe_requires_completed_reply_and_preserves_account_identity`：要求完成回复并保持账户身份。
- `console_cohere_catalog_contract.rs:10 cohere_catalog_rejects_missing_grant_and_invalid_targets_before_network`：Cohere 独立目录入口在网络前拒绝无 grant 或非法目标。
- `console_cohere_probe_contract.rs:70 cohere_prompt_probe_requires_completed_native_output_and_exact_account`：Cohere 精确账户及原生完成结果的合同。

**续点**：`tests/suite_console_probes_and_catalogs.rs` 的 `console_credential_probe_contract`，即 `tests/consolidated_suites/console_probes_and_catalogs/console_credential_probe_contract.rs`。`routing_and_console` 已到末尾，唯一排除项是主代理已认领的 `console_redis_live_contract`。

## 记录 53

基于 `HEAD=c4a385c5` 静态登记 **170 个**：控制台探针和目录剩余 51 个，Bedrock／Cloud 至 `bedrock_public_history_contract` 共 119 个。未运行、构建或修改。下列路径以前缀加标题还原，行号指测试函数，默认建议**保留**。协议数据均为测试侧夹具，不记为真实上游验证。

**需要加强的共同点**：`console_flowmusic_import_contract.rs:23–24` 设置进程级对象存储环境；`antigravity_fingerprint_contract.rs:92–93` 设置进程级 `HTTPS_PROXY`、`NO_PROXY`。聚合后并非独占进程，建议隔离或注入测试配置，不凭静态审阅判定已发生串扰。TLS ignored 测试也修改环境，其 opt-in 不等于进程隔离。

## 控制台探针和目录（51）

路径前缀 `tests/consolidated_suites/console_probes_and_catalogs/`，另标出 NVIDIA 辅助文件。未见本段显式 ignored。DIM 目录需 `line-dim-user-oauth`；Magpie 需同时打开 `line-river-official-api`、`line-cloudflare-workers-ai`；Perplexity 搜索、Together 目录分别需 `line-perplexity-search-official-vendor-api`、`line-together-openai-aggregator-api`。

**`console_credential_probe_contract.rs`**
- `:15 credential_probe_requires_management_authentication_and_secret_access`：管理认证与 secret grant 两层。
- `:87 credential_probe_selects_explicit_and_provider_default_targets`：显式凭据及 provider 默认目标均能选中。
- `:157 provider_probe_authorizes_before_reading_and_rejects_oversized_input`：先授权再读输入，并拒绝超限。
- `:201 provider_probe_tests_all_accounts_and_aggregates_real_results`：provider 探针逐账户运行并汇总实际夹具结果。
- `:268 credential_probe_reports_disabled_unknown_and_fixed_targets_as_unsupported`：禁用、未知、固定目标不被误作可探测账户。
- `:323 credential_probe_sanitizes_failed_probe_response`：失败响应也脱敏。
- `:369 credential_probe_returns_not_found_for_unknown_global_id`：全局 ID 未知明确 not found。

**`console_dim_catalog_contract.rs`**
- `:17 dim_catalog_requires_secret_grant_without_starting_discovery`：缺 grant 不启动发现。
- `:25 dim_catalog_rejects_unknown_token_and_destination_fields`：不接受客户端自带 token 或自定义目的地字段。
- `:42 dim_catalog_rejects_stale_revision_and_nonexistent_explicit_account`：拒绝过期 revision 和不存在的显式账户。

**`console_dim_oauth_management_contract.rs`**
- `:17 dim_oauth_management_requires_secret_grant_and_never_caches_rejection`：OAuth 管理需 grant，拒绝不缓存。
- `:27 dim_oauth_management_rejects_unregistered_redirect_before_discovery`：发现前检查已登记 redirect。
- `:39 dim_oauth_management_cannot_hide_a_global_account_in_a_china_product_pool`：全球账户不能跨产品绑定到中国池。

**`console_flowmusic_import_contract.rs`**
- `:40 flowmusic_compiled_template_cannot_inherit_image_or_browser_video_capability`：编译模板不继承不属本产品的图片、浏览器视频能力。
- `:64 flowmusic_import_requires_auth_grant_revision_and_matching_provider`：认证、grant、版本及 provider 相符后才准入。
- `:103 flowmusic_import_returns_private_object_reference_and_no_token_or_browser_state`：产出私有对象引用，不返回 token 或浏览器状态；保留并隔离文件头附近的进程环境写入。

**`console_grok_oauth_contract.rs`**
- `:31 grok_login_uses_management_grant_saved_target_revision_and_no_store`：已存目标、revision、grant 与 no-store 共同约束登录管理。
- `:145 grok_start_rejects_other_products_readonly_runtime_and_untrusted_client_inputs`：其他产品、只读运行态及不可信客户端输入不能开启会话。

**`console_luma_mcp_catalog_contract.rs`**
- `:15 luma_mcp_catalog_requires_secret_consent_and_forbids_request_overrides`：目录需 secret consent，不得请求级覆盖。
- `:39 luma_mcp_catalog_rejects_stale_revision_wrong_account_and_expired_material`：拒绝旧版本、错误账户或过期材料。
- `:85 luma_mcp_normal_secret_commit_retains_context_and_uses_revision_cas`：常规秘密提交保留上下文并走 revision CAS。

**`console_luma_models_contract.rs`**
- `:11 luma_models_require_consent_and_disallow_generic_tools`：模型枚举有 consent，且不开放通用工具。
- `:41 luma_models_reject_revision_and_expired_account_before_network`：网络前检查版本和账户时效。

**`console_luma_oauth_management_contract.rs`**
- `:11 luma_login_requires_secret_consent_and_no_store`：登录请求有 consent 和 no-store。
- `:21 luma_login_rejects_stale_revision_before_listener_creation`：过期版本在创建 listener 前失败。

**`console_magpie_api_catalog_contract.rs`**
- `:16 river_and_cloudflare_catalogs_require_grants_and_reject_mixed_or_foreign_targets_before_network`：River 和 Cloudflare 各自目录在网络前验证授权及归属。
- `:90 river_explicit_model_probe_uses_exact_saved_key_and_persists_attributed_results`：River 模型探针使用准确的已存 key 并持久化归因。

**`console_qwen_catalog_contract.rs`**
- `:90 qwen_catalog_enforces_management_grant_product_and_nonarbitrary_target`：启用 `line-qwen-official-api` 时检查授权、产品与受限目标。
- `:108 qwen_catalog_compiled_out_never_becomes_a_generic_directory`：反向 cfg；裁剪掉产品后不降级成通用目录。

**其余单例文件**
- `console_exa_search_probe_contract.rs:73 exa_search_probes_use_search_wire_format_bounds_and_accurate_ungraded_audits`：Exa 搜索 wire、边界和未评分 audit。
- `console_gemini_catalog_contract.rs:10 gemini_catalog_rejects_missing_grant_and_invalid_targets_before_network`：Gemini 目录在网络前拒绝缺 grant、非法目标。
- `console_gemini_probe_contract.rs:45 gemini_prompt_probe_uses_exact_account_and_requires_completed_text`：Gemini prompt 选确切账户，必须得到完成文本。
- `console_gemini_web_probe_contract.rs:62 gemini_web_probe_keeps_session_identity_and_rejects_non_answers`：Web 会话身份保留，非回答不算成功。
- `console_groq_catalog_contract.rs:10 groq_catalog_rejects_missing_grant_and_invalid_targets_before_network`：Groq 目录独立管住授权与目标。
- `console_jina_probe_contract.rs:120 unified_jina_probes_share_one_credential_but_separate_operations_and_audits`：共用一个 Jina 凭据，但操作与审计分开归因。
- `console_linkup_search_probe_contract.rs:84 linkup_search_probes_use_search_wire_format_bounds_and_accurate_ungraded_audits`：Linkup 搜索原生格式及未评分审计边界。
- `console_manual_pool_probe_contract.rs:32 manual_pool_probe_forwards_custom_prompt_and_enforces_scope_and_grant`：手动池探针转发自定义 prompt，保留 scope 与授权。
- `console_nvidia_catalog_contract.rs:10 nvidia_catalog_rejects_missing_grant_and_invalid_targets_before_network`：NVIDIA 目录在网络前拒绝授权或目标问题。
- `console_nvidia_model_probe_contract.rs:40 nvidia_tests_generate_with_exact_credential_and_persist_model_attribution`：生成选确切凭据并持久化模型归因。
- `console_openai_catalog_contract.rs:10 openai_catalog_rejects_missing_grant_and_invalid_targets_before_network`：OpenAI 目录的网络前拒绝合同。
- `console_openrouter_catalog_contract.rs:10 openrouter_catalog_requires_grant_and_rejects_mismatched_targets`：OpenRouter 授权及目标匹配。
- `console_perplexity_search_probe_contract.rs:95 perplexity_search_probes_use_official_search_wire_and_reject_fetch_models`：官方 Search wire，不把 fetch 模型混进搜索。
- `console_poe_catalog_contract.rs:10 poe_catalog_rejects_missing_grant_and_invalid_targets_before_network`：Poe 目录的网络前拒绝合同。
- `console_tavily_search_probe_contract.rs:86 tavily_search_probes_use_search_wire_format_bounds_and_accurate_ungraded_audits`：Tavily wire、边界、未评分审计。
- `console_together_catalog_contract.rs:10 together_catalog_rejects_missing_grant_and_invalid_targets_before_network`：Together 目录的网络前拒绝合同。
- `console_websearchapi_search_probe_contract.rs:84 websearchapi_search_probes_use_search_wire_format_bounds_and_accurate_ungraded_audits`：WebSearchAPI 自身 wire、边界、未评分审计。
- `console_you_search_probe_contract.rs:56 you_search_probes_use_search_wire_format_bounds_and_accurate_ungraded_audits`：You 自身 wire、边界、未评分审计。

**`tests/console_nvidia_model_probe_contract/cleanup.rs`**
- `:30 sharing_and_lock_violations_retry_until_removed`：共享与锁冲突可重试至成功。
- `:49 persistent_lock_error_is_returned_after_bounded_attempts`：持续锁冲突有界退出并报错。
- `:65 unrelated_errors_and_non_windows_errors_are_not_retried`：非指定错误不重试。
- `:84 real_windows_open_handle_prevents_cleanup_until_released`：真实 Windows 文件句柄的释放条件，Windows-only。

## Bedrock／Cloud（119）

除显式给出 `tests/...`，路径前缀 `tests/consolidated_suites/bedrock_and_cloud_contracts/`。`accio_legacy_db_reader_contract`、`accio_relay_wire_contract`、`accio_stream_admission_contract` 需 `line-accio-web-reverse-api`。两个 Antigravity fingerprint 模块需 `cpa-rust-transport`。本段 `bedrock_exception_contract`、`bedrock_pipeline_eventstream_contract`、`bedrock_public_history_contract` 及其子文件均由 `family-bedrock-converse-official-api` 控制。

**`accio_console_management_contract.rs`**
- `:213 accio_rotation_secret_uses_grant_origin_revision_cas_and_clear`：轮转按 grant、origin、版本 CAS 提交并可清除。
- `:217 accio_secret_keep_cannot_change_audience_and_draft_cannot_embed_secret`：保留材料不许换 audience，draft 不得夹带秘密。
- `:281 accio_legacy_without_sg_and_product_transitions_keep_secret_bindings`：旧无 SG 数据及产品转换仍守秘密绑定。

**`accio_legacy_db_reader_contract.rs`** — 三例均 `#[ignore = "requires dedicated guarded PostgreSQL and Redis; serialize tests"]`，复用 `tests/provider_management_deletion/fixture.rs`；对象分支使用 local driver，不等于 R2。
- `:23 accio_same_hash_normal_readers_project_without_reimport_or_any_storage_write`：同 hash 时普通读者只投影，不重导或写存储。
- `:107 accio_old_read_projection_cannot_overwrite_a_later_rotation_via_snapshot_cas`：陈旧投影经 snapshot CAS 不能覆盖后续轮转。
- `:146 accio_object_payload_is_projected_without_put_delete_or_storage_mode_changes`：对象路径的投影保持对象及存储模式；调用级“完全没 put/delete”不应只靠终态推断。

**`accio_oauth_management_contract.rs`**
- `:11 saved_accio_target_requires_secret_consent_and_returns_only_a_bound_manual_attempt`：已存目标需 consent，只返回绑定的手动 attempt。
- `:76 provider_level_account_material_cannot_be_inherited_by_a_new_authorization`：新授权不继承 provider 账户材料。
- `:139 missing_writable_runtime_and_draining_runtime_reject_new_attempts`：缺可写 runtime 与 drain 均拒绝新 attempt。

**`accio_relay_wire_contract.rs`**
- `:112 accio_chat_buffered_has_native_wire_and_usage`：Chat buffered 的原生 wire 和 usage。
- `:116 accio_chat_stream_has_native_wire_and_usage`：Chat SSE 的原生 wire 和 usage。
- `:120 accio_responses_buffered_has_native_wire_and_usage`：Responses buffered 的相同合同，保留独立入口。
- `:124 accio_responses_stream_has_native_wire_and_usage`：Responses SSE 的相同合同，保留第四个矩阵角。
- `:129 accio_buffered_rejects_empty_unknown_truncated_and_business_errors`：四类 buffered 失败不能成为成功。
- `:154 accio_stream_does_not_hide_midstream_or_split_business_errors`：中途／分片业务失败不隐去。
- `:185 accio_stream_tool_arguments_are_not_replayed_at_finish`：结束时不重放工具实参。
- `:210 accio_consumer_drop_releases_the_inflight_native_body`：消费者 drop 释放在途原生响应。
- `:238 accio_multiple_complete_tool_calls_keep_distinct_stream_indexes`：多完整工具调用保持不同流索引。

**`accio_stream_admission_contract.rs`**
- `:26 accio_stream_handles_every_byte_boundary_and_crlf_multiline_sse`：任意字节边界、CRLF、多行 SSE。
- `:47 accio_stream_rejects_malformed_oversized_or_orphan_frames_without_success`：畸形、超限、孤立帧不变成成功。
- `:82 accio_native_accumulator_preserves_total_only_and_cache_usage_without_overflow`：只有 total 及缓存 usage 不丢、不溢出。
- `:106 accio_transport_errors_are_not_converted_to_success_or_swallowed`：传输错误可见，不伪装成功。
- `:128 accio_legacy_binary_envelope_compatibility_survives_arbitrary_chunking`：旧二进制封装在任意切块下兼容。
- `:153 accio_mixed_and_reused_source_tool_indexes_are_distinct_downstream`：混用或重用的源工具索引映射下游仍不混淆。
- `:205 accio_supported_gemini_stop_reason_is_canonical_for_model_probes`：支持的 Gemini stop reason 对探针归一。

**`antigravity_contract.rs`**
- `:13 antigravity_has_its_own_http_executor_and_fingerprint`：独立 HTTP 执行器与指纹。
- `:32 antigravity_fingerprint_cannot_leak_to_other_executors`：不把专属指纹用到其他 executor。
- `:41 antigravity_public_chat_reaches_its_owner_without_browser_or_network`：公开 Chat 调度到正确 owner；没有实网/浏览器。

**两个 fingerprint 文件**
- `antigravity_fingerprint_contract.rs:88 antigravity_first_flight_matches_installed_native_client`：首个 TLS flight 与本机原生客户端比较；**加强**进程代理环境隔离，不把它当纯生成协议样本。
- `antigravity_http_fingerprint_contract.rs:184 antigravity_https_wire_and_certificate_verification`：离线 HTTPS wire 和证书验证。`#[ignore = "requires explicit isolated DER/PEM fixtures; no Google network traffic"]`；`:205–235` 另设置临时路径、代理和 CA 环境。

**`bedrock_console_management_contract.rs`**
- `:178 bedrock_console_rejects_retargeted_keep_even_with_a_secret_grant`：有 grant 也不可把 `keep` 绑定转移到别处。
- `:183 bedrock_console_replacement_requires_exact_grant_and_current_revision`：显式替换须精确 grant 及当前 revision。

**`bedrock_eventstream_contract.rs`**
- `:66 text_usage_and_crc_frames_are_independent_of_utf8_chunk_boundaries`：UTF-8 切块不改变文本、usage 或 CRC framing。
- `:88 tool_block_starts_once_and_argument_deltas_keep_their_order`：工具块只开始一次，实参增量有序。
- `:114 upstream_errors_follow_already_queued_output_without_network_io`：已排队输出先于错误，不引入网络调用。
- `:148 downstream_drop_releases_upstream_without_eager_polling`：下游 drop 释放源且不预拉数据。
- `:174 streamed_tool_arguments_preserve_whitespace_and_empty_fragments`：工具增量保留字面空白和空片段。
- `:215 unterminated_sse_frame_cannot_exceed_the_64_mib_decoder_budget`：未结束 SSE 帧受 64 MiB 解码预算。
- `:220 distinct_tool_calls_cannot_exceed_the_4096_entry_budget`：调用身份表上限 4096。
- `:233 retained_tool_identity_and_argument_bytes_are_bounded_across_calls`：跨调用累计身份和实参字节受限。
- `:243 declared_tool_identity_changes_are_terminal_not_silent_replacements`：工具身份漂移导致终止，不静默替换。
- `:261 a_single_frame_cannot_queue_an_unbounded_delta_burst`：单帧不能造成无界增量入队。
- `:269 output_envelopes_cannot_exceed_the_64_mib_queue_budget`：输出封装独立受 64 MiB 队列预算。
- `:278 tool_indices_must_fit_the_signed_wire_field`：工具索引必须符合 wire 有符号字段表示域。
- `:286 transport_error_drops_upstream_without_polling_later_chunks`：传输错误关闭上游、不继续 poll 尾部。

**`bedrock_exception_contract.rs` 与子文件**
- `:63 modeled_failures_have_safe_semantic_classification_without_replay_permission`：已知异常有语义分类，不产生重放权限。
- `:83 unknown_failures_are_sanitized_and_never_grant_replay`：未知异常脱敏且不授权重放。
- `:106 exception_payload_and_discriminator_conflicts_are_protocol_errors_not_modeled_evidence`：载荷与判别字段冲突是协议错，不升级为可信异常证据。
- `:156 optional_exception_fields_remain_optional_and_unknown_members_do_not_leak`：可选字段可缺，未知字段不外漏。
- `:181 only_the_selected_modeled_shape_validates_its_own_optional_members`：只校验选中异常形态的可选成员。
- `tests/bedrock_exception_contract/routes.rs:78 native_tcp_modeled_exceptions_are_valid_terminal_frames_but_settle_failed_once`：原生 TCP 终止帧语法有效，仍只结算一次失败。
- `tests/bedrock_exception_contract/routes.rs:123 public_tcp_buffered_exception_keeps_semantic_status_and_never_replays_or_charges`：公开 buffered 保留异常状态，不重放、不计费。
- `tests/bedrock_exception_contract/routes.rs:145 three_public_tcp_sse_errors_preserve_failure_without_success_terminal_or_replay`：三公开 SSE 通道保留失败，不补成功终止或重放。

**`bedrock_generation_wire_contract.rs`**
- `:93 three_source_protocols_send_nested_limits_on_buffered_and_stream_wire`：三种 ingress 在 buffered、stream 原生请求均保留嵌套限制。
- `:183 invalid_generation_and_provider_defaults_are_rejected_before_http_send`：非法生成参数及 provider 默认值在发送前拒绝。

**`bedrock_long_model_contract.rs` 与子文件**
- `:42 long_models_reach_exact_wire_via_prompt_saved_temporary_named_and_automatic_tests`：多种探针入口保持长模型 ID 的准确 wire。
- `:154 long_mapped_arn_passes_real_routing_circuit_and_capacity_admission`：映射长 ARN 通过实际路由、熔断、容量准入。
- `tests/bedrock_long_model_contract/configuration.rs:29 long_bedrock_selection_survives_compilation_without_normalizing_identity`：编译不规范化掉长模型身份。
- `tests/bedrock_long_model_contract/configuration.rs:44 long_mapping_targets_have_a_structure_gate_then_a_product_gate`：长映射值先查结构，再查产品。
- `tests/bedrock_long_model_contract/configuration.rs:56 all_policy_owners_accept_long_models_only_for_bedrock`：各策略 owner 只向 Bedrock 放宽长度。
- `tests/bedrock_long_model_contract/configuration.rs:84 extended_identity_never_relaxes_other_ids_or_bedrock_grammar`：扩长不放宽其他 ID 或 Bedrock 语法。
- `tests/bedrock_long_model_contract/configuration.rs:106 named_and_subpool_policies_use_each_final_payload_not_the_provider_preset`：named/subpool 按最终 payload 而不是 provider preset 判定。
- `tests/bedrock_long_model_contract/negative.rs:9 ordinary_product_rejects_long_prompt_and_matrix_models_before_network`：普通产品的 prompt／matrix 长模型在网络前拒绝。

**`bedrock_native_outbound_contract.rs` 与子文件**
- `:16 native_outbound_headers_payload_blocks_and_trailing_usage_are_real_aws_wire`：头部、块、尾部 usage 按 AWS wire 编码，不代表实际请求 AWS。
- `:57 native_outbound_text_and_first_tool_never_share_a_content_block`：文本和首个工具不共块。
- `:84 native_outbound_eof_without_finish_is_a_terminal_failure`：缺 finish 的 EOF 是终止失败。
- `:97 native_outbound_eof_after_partial_sse_frame_is_not_silently_ignored`：半帧 EOF 不被忽略。
- `tests/bedrock_native_outbound_contract/errors.rs:31 native_rejects_missing_or_unrepresentable_usage_instead_of_inventing_zero`：usage 缺失或超表示域不伪造零。
- `tests/bedrock_native_outbound_contract/errors.rs:48 native_rejects_duplicate_or_out_of_order_terminal_events`：终止事件不得重复乱序。
- `tests/bedrock_native_outbound_contract/errors.rs:65 native_rejects_multiple_choices_and_unknown_nonnull_content_without_silent_loss`：多 choices 与未知非空内容显式失败，不暗丢数据。
- `tests/bedrock_native_outbound_contract/errors.rs:87 native_rejects_incomplete_or_invalid_tool_payloads_and_wrong_types`：工具载荷完整且类型正确。
- `tests/bedrock_native_outbound_contract/errors.rs:107 native_rejects_error_events_bad_json_utf8_and_truncated_frames_without_echoing_input`：错误事件、坏 JSON/UTF-8、截断帧均拒绝且不回显输入。
- `tests/bedrock_native_outbound_contract/errors.rs:120 native_null_optional_error_and_content_fields_are_not_failures`：可选 null `error`／content 的兼容正控。
- `tests/bedrock_native_outbound_contract/lifetime.rs:34 native_waiting_for_eof_never_emits_terminal_events_and_drop_releases_source`：等待 EOF 不先发终止；drop 释放源。
- `tests/bedrock_native_outbound_contract/lifetime.rs:62 native_tail_transport_failure_is_typed_terminal_and_does_not_poll_later_input`：尾端传输错误带类型且终止后续 poll。
- `tests/bedrock_native_outbound_contract/lifetime.rs:101 native_complete_eof_without_done_is_valid_and_sparse_usage_is_not_zeroed`：已完整的 EOF 可无 `[DONE]`；稀疏 usage 不归零。
- `tests/bedrock_native_outbound_contract/lifetime.rs:124 native_normalized_sse_accepts_lf_crlf_and_complete_heartbeat_control_lines`：LF、CRLF、完整 heartbeat 控制行均兼容。
- `tests/bedrock_native_outbound_contract/tools.rs:5 native_tools_wait_for_late_identity_and_replay_early_input_exactly_once`：延迟出现身份时缓冲早期输入，确定后恰重放一次。
- `tests/bedrock_native_outbound_contract/tools.rs:36 native_tools_keep_interleaved_identity_and_wire_indices_separate`：并行交错调用的身份和索引不串。
- `tests/bedrock_native_outbound_contract/tools.rs:70 native_tools_without_arguments_normalize_to_an_empty_json_object`：无实参正规化为空 JSON 对象。
- `tests/bedrock_native_outbound_contract/tools.rs:95 native_blank_optional_identity_is_absence_until_the_real_identity_arrives`：可选空白身份视为缺失，直到真身份到达。

**`bedrock_native_outbound_limits_contract.rs`**
- `:8 service_output_splits_large_utf8_and_json_escaped_text_without_losing_content`：大 UTF-8／JSON 转义文本按服务限制拆分、不丢内容。
- `:33 nullable_optional_tool_delta_fields_do_not_replace_a_declared_identity`：可空可选字段不能覆盖已知工具身份。
- `:55 native_tool_identities_obey_bedrock_patterns_and_length_without_silent_renaming`：ID 规则与长度严格执行，不静默改名。

**`bedrock_native_pipeline_contract.rs` 与子文件**
- `:22 native_pipeline_emits_aws_wire_and_success_only_after_outer_eof`：实际 pipeline 产 AWS 格式，最外层 EOF 后才计成功。
- `:63 native_pipeline_missing_finish_cannot_be_counted_as_inner_success`：缺 finish 不能先记内部成功。
- `:138 native_pipeline_missing_usage_bad_tool_and_truncated_tail_are_not_success`：usage 缺失、工具非法、尾部截断均不成功。
- `:149 native_pipeline_drop_after_content_is_neutral_and_releases_the_live_source`：已收到内容再 drop 是中性结果并释放实时源。
- `tests/bedrock_native_pipeline_contract/termination.rs:12 native_deadline_and_transport_failure_never_emit_terminal_success_or_replay`：期限或传输失败不发成功终止、不重放。
- `tests/bedrock_native_pipeline_contract/termination.rs:78 native_drop_after_metadata_without_polling_outer_eof_is_neutral_not_success`：收到 metadata 仍须看到外层 EOF；此前 drop 中性。

**`bedrock_native_pipeline_usage_contract.rs`**
- `:115 native_sparse_usage_and_cache_counts_reach_the_real_finalizer_unchanged`：稀疏 usage 与缓存计数原样到真正 finalizer。
- `:125 native_explicit_total_is_not_replaced_with_a_different_locally_derived_value`：不覆写上游明确 total。
- `:133 native_explicit_zero_replaces_provisional_nonzero_in_both_output_and_settlement`：明确零替换临时非零，输出及结算一致。

**`bedrock_native_route_contract.rs`**
- `:167 native_route_encodes_once_and_consumes_the_valid_body_before_committing_success`：路由只编码一次，消费完整有效 body 后才成功。
- `:174 native_route_body_failure_after_http_200_never_commits_success`：HTTP 200 后 body 失败仍不记成功。

**`bedrock_pipeline_eventstream_contract.rs`**
- `:116 bedrock_pipeline_stream_normalizes_real_aws_frames_and_finalizes_once`：AWS 格式帧经 pipeline 归一并只 finalizer 一次。
- `:160 bedrock_pipeline_buffered_uses_the_native_decoder`：buffered 同样走原生解码。
- `:183 bedrock_pipeline_partial_failure_and_consumer_drop_do_not_count_as_success`：部分失败与消费者 drop 均不记成功。

**`bedrock_public_history_contract.rs` 与子文件**
- `:74 public_history_restores_native_order_and_literal_tool_arguments_in_three_protocols`：三公开入口继续请求保留原生顺序及字面工具实参。
- `:87 public_history_cannot_change_the_resolved_upstream_model`：历史材料不改变已选上游模型。
- `:92 public_history_cannot_restore_over_policy_changes_or_extra_overrides`：策略变更与额外覆盖生效时不恢复旧带签内容。
- `:112 old_unbound_response_turn_is_not_a_public_continuation`：旧未绑定 response turn 不视为公开续接。
- `tests/bedrock_public_history_contract/adversarial.rs:14 continuation_scope_is_closed_and_must_match_the_entire_prefix`：续接范围封闭，全前缀须一致。
- `tests/bedrock_public_history_contract/adversarial.rs:50 indexed_history_schema_rejects_duplicate_unsorted_missing_and_out_of_range_turns`：历史索引禁止重复、乱序、缺失或越界。
- `tests/bedrock_public_history_contract/adversarial.rs:76 visible_text_tool_identity_and_literal_arguments_cannot_disagree_with_the_turn`：可见文本、工具身份、实参须与 turn 对应。
- `tests/bedrock_public_history_contract/adversarial.rs:91 history_union_base64_and_turn_budget_are_validated`：历史 union、Base64、turn 预算都受验证。
- `tests/bedrock_public_history_contract/adversarial.rs:117 incomplete_duplicate_and_foreign_tool_results_are_not_silently_rewritten`：无效工具结果不被静默改写。
- `tests/bedrock_public_history_contract/adversarial.rs:144 malformed_tool_arguments_cannot_match_a_fabricated_empty_object`：畸形实参不匹配合成空对象。
- `tests/bedrock_public_history_contract/adversarial.rs:158 bedrock_and_vertex_history_cannot_be_combined`：跨供应商历史不能混合。
- `tests/bedrock_public_history_contract/adversarial.rs:164 history_and_response_carriers_cannot_escape_into_other_product_plans`：历史、响应 carrier 不进入其他产品计划。
- `tests/bedrock_public_history_contract/adversarial.rs:198 public_tool_results_and_responses_assistant_items_form_one_native_turn`：公开工具结果和 Responses assistant items 可形成一条原生 turn。
- `tests/bedrock_public_history_contract/adversarial.rs:230 resolved_model_paths_and_provider_default_carriers_cannot_override_history`：解析模型路径或 provider 默认 carrier 不盖过历史约束。
- `tests/bedrock_public_history_contract/adversarial.rs:266 direct_product_shortcuts_reject_public_history_before_any_transport`：产品快捷路径在进入传输前拒绝无关历史。
- `tests/bedrock_public_history_contract/routes.rs:272 chat_json_issued_turn_continues_for_three_rounds`：Chat JSON 签发 turn 可继续三轮。
- `tests/bedrock_public_history_contract/routes.rs:276 messages_json_issued_turn_continues_for_three_rounds`：Messages JSON 的同一跨轮合同。
- `tests/bedrock_public_history_contract/routes.rs:280 responses_json_issued_turn_continues_for_three_rounds`：Responses JSON 的同一跨轮合同。
- `tests/bedrock_public_history_contract/routes.rs:284 chat_sse_issued_turn_continues_for_three_rounds`：Chat SSE 签发 turn 能用于三轮续接。
- `tests/bedrock_public_history_contract/routes.rs:288 messages_sse_issued_turn_continues_for_three_rounds`：Messages SSE，保留独立投影端。
- `tests/bedrock_public_history_contract/routes.rs:292 responses_sse_issued_turn_continues_for_three_rounds`：Responses SSE，保留六角矩阵的最后一支。

**续点**：`tests/suite_bedrock_and_cloud_contracts.rs` 的 `bedrock_public_tcp_contract`。其模块入口 `tests/consolidated_suites/bedrock_and_cloud_contracts/bedrock_public_tcp_contract.rs` 本身没有直接登记，需顺着 `#[path]` 审 `tests/bedrock_public_tcp_contract/` 下的子文件，不能按入口文件零命中判为无测试。

## 记录 58

基于 `HEAD=c4a385c5` 只读登记 **193 个**：`suite_bedrock_and_cloud_contracts` 剩余 107 个，`suite_provider_contracts` 前 21 个文件共 86 个。未执行测试、构建或改文件。下列行号指测试函数，宏注册组指 ID 所在行。默认处置为**保留**；共用夹具不等于可删除矩阵中的协议或错误分支。

## Bedrock／Cloud 剩余（107）

### 实际 TCP 夹具：16 个宏注册

`tests/consolidated_suites/bedrock_and_cloud_contracts/bedrock_public_tcp_contract.rs` 挂载子文件；两个宏模板不是两个用例。以下 **16 个**均受入口 `family-bedrock-converse-official-api` 控制。实际 loopback TCP、合成上游与本地结算，不是 AWS 联调。

**`tests/bedrock_public_tcp_contract/success.rs`**：共用工具调用、签名历史及本地结算合同，分别锁定以下八种 wire：
- `:129 chat_json_tcp_tools_signed_history_and_local_settlement`：Chat JSON。
- `:134 chat_sse_tcp_tools_signed_history_and_local_settlement`：Chat SSE。
- `:139 messages_json_tcp_tools_signed_history_and_local_settlement`：Messages JSON。
- `:144 messages_sse_tcp_tools_signed_history_and_local_settlement`：Messages SSE。
- `:149 responses_json_tcp_tools_signed_history_and_local_settlement`：Responses JSON。
- `:154 responses_sse_tcp_tools_signed_history_and_local_settlement`：Responses SSE。
- `:159 native_json_tcp_ordered_tools_signed_history_and_local_settlement`：原生 JSON 的工具顺序。
- `:164 native_eventstream_tcp_ordered_tools_signed_history_and_local_settlement`：原生 EventStream 的工具顺序。

**`tests/bedrock_public_tcp_contract/cancellation.rs`**：共用断连屏障和本地结算观察，不把断连或仅有 HTTP 200 记成功。
- `:126 chat_buffered_tcp_disconnect_cancels_and_refunds`：Chat buffered 取消退款。
- `:128 messages_buffered_tcp_disconnect_cancels_and_refunds`：Messages buffered 取消退款。
- `:133 responses_buffered_tcp_disconnect_cancels_and_refunds`：Responses buffered 取消退款。
- `:137 native_buffered_tcp_disconnect_cancels_and_refunds`：原生 buffered 取消退款。
- `:138 chat_sse_tcp_disconnect_at_each_boundary_is_neutral`：Chat SSE 在不同生命周期边界断连保持中性。
- `:140 messages_sse_tcp_disconnect_at_each_boundary_is_neutral`：Messages SSE 的对应生命周期。
- `:145 responses_sse_tcp_disconnect_at_each_boundary_is_neutral`：Responses SSE 的对应生命周期。
- `:150 native_eventstream_tcp_disconnect_at_each_boundary_is_neutral`：原生 EventStream 的对应生命周期。

### Reasoning、签名历史与上游 EventStream

未单列 `tests/...` 时，路径前缀为 `tests/consolidated_suites/bedrock_and_cloud_contracts/`。Reasoning response／route／stream 与 upstream eventstream 受 `family-bedrock-converse-official-api` 控制；`bedrock_signed_history_contract` 不受该入口级 cfg。

**`bedrock_reasoning_response_contract.rs`**
- `:16 native_json_retains_reasoning_order_and_opaque_values_outside_visible_text`：按序保留推理及不透明值，不混入可见文本。
- `:34 native_json_accepts_optional_signature_and_empty_reasoning_values`：可缺签名，推理值可空。
- `:50 malformed_native_reasoning_is_not_accepted_as_success`：畸形原生 reasoning 不能成为成功。
- `:63 native_json_tool_stop_requires_a_real_tool_identity`：工具 stop 要有实际工具身份。
- `:70 buffered_aws_frames_decode_redacted_fragments_as_bytes_not_base64_text`：redacted 片段解码成字节，不当 Base64 文本透出。
- `:85 public_json_readers_retain_the_turn_and_reject_projection_mutation`：公有 JSON 保留 turn，拒绝与投影不一致。
- `:100 public_json_rejects_null_oversized_and_duplicate_tool_turns`：null、过大值、重复工具 turn 各自拒绝。
- `:113 old_canonical_json_has_no_new_field_when_absent`：无新字段的旧 canonical JSON 不被补写。

**`tests/bedrock_reasoning_response_contract/adversarial.rs`**
- `:29 reasoning_delta_union_type_identity_and_required_text_are_validated`：校验 union 类型、身份和必需文本。
- `:47 signature_fragments_and_empty_reasoning_match_native_json`：分片签名及空推理与 JSON 语义一致。
- `:77 reasoning_snapshot_cannot_certify_missing_metadata_truncation_or_late_deltas`：快照不能掩盖缺 metadata、截断或迟到增量。
- `:98 ordered_snapshot_retains_empty_tool_input_and_native_block_indices`：有序快照保留空实参与块索引。
- `:129 text_only_over_optional_snapshot_limit_still_works_but_late_reasoning_fails`：纯文本可超可选快照限额，但不能随后引入已无法保存的 reasoning。
- `:172 reasoning_limits_cover_accumulated_fragments_and_escaped_serialized_bytes`：限制分别覆盖累计片段与转义后字节。
- `:188 opaque_turn_does_not_enable_text_tool_injection_or_other_vendor_state`：opaque turn 不授予文本工具或其他厂商状态的能力。
- `:209 public_tool_projection_must_match_without_html_entity_repair`：工具投影必须匹配，不先做 HTML 实体修复。
- `:219 malformed_realtime_reasoning_fails_and_drops_source_before_error`：实时 reasoning 非法时先关闭源再反馈错误。

**`bedrock_reasoning_route_contract.rs`**
- `:198 public_three_protocol_json_and_native_converse_keep_order_and_finish_once`：三种公共 JSON 与原生 Converse 保序且只结束一次。

**`bedrock_reasoning_stream_contract.rs`**
- `:78 normalized_stream_retains_every_native_event_and_final_ordered_turn`：归一流保留全部原生事件及最后有序 turn。
- `:105 native_roundtrip_keeps_original_blocks_close_timing_and_reasoning_fragments`：原生往返保持块、关闭时机与 reasoning 分片。
- `:125 messages_and_responses_keep_real_time_events_and_validated_terminal_turn`：两个入口同时保留实时增量与经验证的终止 turn。
- `:153 reasoning_is_delivered_before_source_eof_not_only_as_terminal_snapshot`：reasoning 在 EOF 前送出，不只在结尾做快照。
- `:180 native_carrier_does_not_duplicate_large_visible_text_and_shrink_client_frame_budget`：carrier 不复制大可见文本挤占客户端帧预算。
- `:210 large_client_text_remains_service_compliant_without_losing_native_indices`：分割大文本满足服务限制，仍保留原生索引。

**`tests/bedrock_reasoning_stream_contract/adversarial.rs`**
- `:75 native_carrier_sequence_projection_and_terminal_mutations_are_rejected`：carrier 序列、投影或终止语义发生不一致即拒绝。
- `:115 xml_tool_detection_cannot_buffer_or_rewrite_a_native_bedrock_witness`：XML 工具启发式不缓冲或改写原生证据。
- `:139 missing_terminal_done_or_clean_complete_frame_is_not_success`：缺终止或缺干净完整帧不是成功。
- `:150 extra_protocol_content_after_witness_is_not_drained_as_success`：证据之后的额外协议内容不能以成功形式耗尽。
- `:181 public_and_native_terminal_waits_for_real_eof_and_drop_releases_source`：公有与原生出口都等真实 EOF；drop 关闭源。
- `:218 error_is_delivered_after_source_drop_without_polling_future_input`：先释放源再反馈错误，不读取后续输入。
- `:243 native_carrier_keeps_the_existing_service_integer_usage_boundary`：保留原有服务整数 usage 表示域。
- `:253 malformed_original_reasoning_never_finishes_or_exposes_payload_in_errors`：畸形 reasoning 不成功且错误不泄露载荷。

**`tests/bedrock_reasoning_stream_contract/routes.rs`**
- `:190 normal_public_sse_and_native_routes_keep_reasoning_and_report_success_once`：实际公共 SSE／原生路由保留推理信息且仅记录一次成功。

**`bedrock_signed_history_contract.rs`**
- `:31 bedrock_signed_history_preserves_order_system_and_opaque_values_in_both_packers`：两个打包器保序、system 与 opaque 值。
- `:47 bedrock_signed_history_rejects_policy_changed_messages_instead_of_replaying_raw`：策略改过消息后拒绝重放旧原文。
- `:63 bedrock_signed_history_rejects_malformed_unions_without_requiring_optional_signature`：union 严格而可选签名仍可缺。
- `:98 bedrock_signed_history_rejects_tool_role_and_prefix_edits_without_raw_policy_bypass`：角色、工具和前缀变更不能借旧原文绕开现行策略。
- `:124 bedrock_reasoning_history_with_absent_system_and_optional_signature_stays_exact`：system 缺失、签名可选的正控。
- `:134 bedrock_signed_history_cannot_be_replaced_by_extra_messages_or_system`：extra messages/system 不得替掉签名历史。
- `:149 bedrock_unsigned_history_still_honors_canonical_policy_edits`：无签历史仍接受标准策略编辑。

**`tests/bedrock_signed_history_contract/wire.rs`**
- `:98 bedrock_signed_history_reaches_json_buffered_stream_and_sse_senders_unchanged`：签名历史原样抵达各 sender。
- `:163 bedrock_signed_history_policy_conflict_never_reaches_any_http_sender`：策略冲突在所有 HTTP sender 之前失败。

**`bedrock_upstream_eventstream_contract.rs`**
- `:16 bedrock_upstream_real_headers_preserve_text_tools_and_post_stop_usage`：原生协议头下保留文本、工具及 stop 后 usage。
- `:44 bedrock_upstream_crc_corruption_is_not_an_empty_success`：CRC 错误不成为空成功。
- `:56 bedrock_upstream_eof_requires_stop_metadata_and_a_complete_frame`：EOF 成功须具备 stop、metadata 和完整帧。
- `:69 bedrock_upstream_modeled_and_unmodeled_failures_never_return_partial_success`：已知／未知异常均不交付部分成功。
- `:105 bedrock_upstream_unknown_delta_and_malformed_stop_are_not_success`：未知增量与非法 stop 不成功。

**`tests/bedrock_upstream_eventstream_contract/adversarial.rs`**
- `:19 bedrock_upstream_rejects_bad_discriminators_json_and_typed_headers`：拒绝判别值、JSON 或类型头的格式错误。
- `:54 bedrock_upstream_all_header_value_types_are_bounded_and_optional_content_type_is_valid`：各种头类型有界，`content-type` 可缺。
- `:91 bedrock_upstream_untrusted_lengths_fail_at_prelude_without_allocating_claimed_body`：前导声明长度非法时早拒，不按宣称长度分配。
- `:113 bedrock_upstream_conflicting_block_identity_or_event_order_is_rejected`：冲突块身份和事件顺序不被接纳。
- `:199 bedrock_upstream_stop_reason_mapping_does_not_hide_capacity_or_filtering`：stop 映射保留容量、过滤分类。

**`tests/bedrock_upstream_eventstream_contract/limits.rs`**
- `:10 bedrock_upstream_block_and_tool_argument_budgets_are_enforced`：限制块与工具实参预算。
- `:40 bedrock_upstream_native_json_keeps_usage_and_rejects_unsupported_content`：原生 JSON 保 usage、拒不支持内容。
- `:66 bedrock_upstream_client_does_not_enforce_service_only_header_size_restrictions`：客户端不误套服务侧 header 限制。
- `:90 bedrock_upstream_client_does_not_enforce_service_only_payload_size_restrictions`：客户端也不误套服务侧 payload 限制。
- `:107 bedrock_upstream_gateway_header_count_budget_limits_decoded_map_overhead`：网关独立限制头数量及 map 开销。

**`tests/bedrock_upstream_eventstream_contract/stream.rs`**
- `:47 bedrock_upstream_stream_handles_every_byte_boundary_and_one_final_usage`：任意字节切块及恰一次最终 usage。
- `:99 bedrock_upstream_tools_use_dense_indices_and_empty_arguments_match_buffered`：工具索引稠密，空实参与 buffered 一致。
- `:146 bedrock_upstream_missing_metadata_or_trailing_corruption_never_emits_done`：缺 metadata 或尾端破损不发 done。
- `:179 bedrock_upstream_backpressure_and_downstream_drop_do_not_drain_source`：背压与 drop 不主动耗尽源。
- `:196 bedrock_upstream_terminal_error_drops_source_before_error_delivery`：终止错误先释放上游。

### Cohere、DashScope、Kiro、Vertex

**`cohere_relay_wire_contract.rs`**
- `:122 cohere_chat_buffered_bridge_negotiates_native_sse`：Chat buffered 也协商原生 SSE。
- `:126 cohere_chat_stream_bridge_negotiates_native_sse`：Chat stream 的独立协商路径。
- `:130 cohere_responses_buffered_bridge_routes_to_native_chat`：Responses buffered 绑定原生 Chat。
- `:134 cohere_responses_stream_bridge_routes_to_native_chat`：Responses stream 绑定原生 Chat。

**`dashscope_bridge_contract.rs`**
- `:75 dashscope_bidirectional_and_native_http`：双向桥接和原生 HTTP 合同。

**`kiro_api_key_console_contract.rs`** — 入口需 `line-kiro-official-vendor-api`。
- `:20 kiro_key_normal_management_add_keep_clear_obeys_grant_origin_revision_and_exact_models`：正常管理新增、keep、clear 严守 grant/origin/revision 及模型身份。
- `:158 kiro_key_normal_management_rejects_erased_product_keep_before_compile_and_activation`：抹除产品身份后的 keep 在编译激活前拒绝。

**`kiro_console_admission_contract.rs`**
- `:25 kiro_management_routes_require_management_identity_and_secret_grant`：管理身份及 secret grant 双边界。
- `:44 kiro_create_rejects_missing_explicit_machine_or_disabled_line_without_network`：缺显式 machine 或禁用线路不联网。
- `:57 kiro_management_body_limits_apply_before_json_or_session_admission`：body 限额先于 JSON／会话准入。
- `:79 kiro_builder_directory_unknown_fields_are_rejected_before_feature_or_network_admission`：目录未知字段在 feature 或联网前拒绝。
- `:94 compiled_out_kiro_management_rejects_valid_create_without_network`：`not(feature = "line-kiro-official-vendor-api")`；有效输入也不触及网络。

**`kiro_oauth_context_contract.rs`**
- `:35 credential_roundtrip_preserves_complete_registered_client_context`：完整注册上下文序列化往返。
- `:45 console_redacts_registered_secret_but_preserves_directory_and_scope_metadata`：仅屏蔽注册秘密，保留目录、scope。
- `:61 registered_secret_changes_material_identity_without_escaping_consumable_token_family`：注册秘密改变材料身份但不脱离可消费 token 家族。

**`tests/kiro_oauth_context_contract/config.rs`**
- `:5 kiro_typed_config_rejects_nested_registration_and_archive_copies`：注册与归档材料不接受重复嵌套副本。
- `:20 kiro_typed_access_and_refresh_tokens_are_bounded_atomic_material`：access/refresh 材料分别有界，作为原子材料处理。
- `:40 kiro_context_rejects_auth_header_overrides_at_provider_and_credential_levels`：两层配置都不得覆盖鉴权头。
- `:72 kiro_context_rejects_foreign_target_generic_session_and_legacy_body_auth_copies`：拒绝异目标、通用 session 和旧 body 鉴权副本。

**`tests/kiro_oauth_context_contract/grants.rs`**
- `:6 kiro_result_roundtrip_keeps_registration_expiry_scopes_and_machine_identity`：结果往返保留注册、期限、scope、machine。
- `:47 kiro_optional_extension_does_not_change_legacy_grant_json_or_material_hash`：增加可选扩展不变更旧 grant JSON 或材料 hash。

**`tests/kiro_oauth_context_contract/secrets.rs`**
- `:15 kiro_secret_keep_roundtrip_and_stable_account_reorder_preserve_exact_material`：keep 后账户重排保持准确材料。
- `:45 kiro_keep_rejects_every_registration_destination_or_secret_change`：注册目的地或秘密变更不再适用 keep。
- `:89 kiro_explicit_replace_and_clear_work_without_inline_secret_or_generic_fallback`：显式替换/清除无需内联秘密或通用降级。
- `:122 kiro_normal_management_commit_preserves_redaction_and_revision_material`：正常提交保脱敏与 revision 材料。
- `:166 kiro_entire_context_can_be_deleted_in_one_explicit_material_clear`：一个显式 clear 可删除完整上下文。
- `:185 kiro_context_deletion_without_nested_patch_cannot_keep_old_access_or_refresh`：删上下文未明确处理嵌套材料不能沿用旧 access/refresh。

**`vertex_express_console_contract.rs`** — 入口需 `line-google-agent-platform-official`。
- `:20 vertex_express_key_normal_management_add_keep_clear_obeys_grant_origin_revision_and_exact_models`：Vertex Express 新增、keep、clear 管理边界。
- `:162 vertex_express_key_normal_management_rejects_erased_product_keep_before_compile_and_activation`：产品身份抹除后，keep 不得进入编译和激活。

## Provider 前段（86）

路径前缀 `tests/consolidated_suites/provider_contracts/`。

**`accio_revision_compatibility.rs`**
- `:51 accio_pre_sg_revision_keeps_exact_wire_and_legacy_material_id`：前 SG revision 保持原始 wire 和材料 ID。
- `:70 accio_pre_sg_local_archive_restarts_twice_without_rewriting_secrets_or_digests`：旧归档本地重启两次，不改材料或摘要。

**`attempt_cancellation_metrics_contract.rs`**
- `:18 pending_send_is_observed_once_after_transport_release_without_a_retry`：释放在途传输后仅观察一次，不重试。
- `:52 cancellation_during_readmission_or_sleep_does_not_invent_an_attempt`：重新准入或睡眠中取消不虚增 attempt。

**`basispoints_channel_contract.rs`**
- `:6 explicit_credential_switch_changes_only_the_selected_channel`：凭据显式切换只改单通道。
- `:35 explicit_native_credential_overrides_the_provider_switch_and_arbitrary_endpoints_are_rejected`：显式 native 优先，目标仍受限。
- `:49 request_plan_uses_fixed_product_origin_without_rewriting_the_credential_source`：请求使用固定 product origin，不改凭据来源。
- `:69 site_health_configuration_survives_the_existing_document_contract`：健康配置经既有文档往返保留。

**`basispoints_stream_bridge_contract.rs`**
- `:31 replayed_text_is_delivered_once_by_existing_chat_translation`：桥接重放文本仅送一次。
- `:50 replayed_function_arguments_are_delivered_once_and_custom_fields_survive_buffering`：重放参数去重，自定义字段在缓冲后保留。

**`basispoints_wire_contract.rs`**
- `:18 request_preserves_constraints_and_stable_uuid_conversation`：请求约束和稳定 conversation UUID。
- `:46 function_history_roundtrip_is_stateless_and_retains_call_identity`：函数历史无状态往返，调用身份不丢。
- `:67 custom_namespace_and_none_choice_do_not_corrupt_history`：自定义命名空间、`none` 选择不破坏历史。
- `:83 invalid_tool_arguments_native_tools_and_parallel_violations_are_rejected`：拒绝错误实参、原生工具及并发违规输入。
- `:113 only_a_completed_response_is_success_and_replay_has_standard_lifecycle`：仅完整回复算成功、重放按标准生命周期。
- `:144 unsupported_continuations_and_images_fail_explicitly`：不支持的续接/图像明确失败。

**`bedrock_converse_contract.rs`**
- `:12 path_model_system_and_unknown_fields_survive_normalization`：path 模型、system 和未知扩展均保留。
- `:51 http_labels_cannot_be_reintroduced_by_canonical_extra_fields`：canonical extra 不得回填已隔离 HTTP labels。
- `:68 tool_use_and_result_keep_identity_json_and_tool_configuration`：工具调用与结果保身份、JSON 和工具配置。
- `:124 body_model_and_raw_content_are_preserved`：body 模型、原始内容保留。
- `:147 missing_or_non_array_messages_are_rejected`：messages 缺失或类型错误拒绝。
- `:162 success_response_preserves_tool_input_usage_and_stop_reasons`：成功输出保工具实参、usage、stop reason。

**`bedrock_credential_mode_contract.rs`**
- `:31 account_modes_roundtrip_and_compile_in_one_pool_with_no_shared_material`：同池账户模式往返编译，不丢自身材料或隐用共享材料。
- `:70 absent_account_mode_inherits_without_adding_a_serialized_field`：缺省模式可继承，不注入新序列化字段。
- `:95 hosted_mode_aliases_override_between_layers_but_duplicates_stay_invalid`：不同层级可覆盖，重复别名仍非法。
- `:129 explicit_empty_pool_is_valid_but_incomplete_real_accounts_are_not`：显式空池合法，不完整账户不合法。
- `:153 final_material_validation_rejects_conflict_target_and_adapter_rebinding`：最终材料验证还检查冲突目标和 adapter 改绑。
- `:179 credential_explicit_modes_protect_kept_material_even_without_provider_mode`：凭据显式模式可独立保护 keep。

**`bedrock_generation_parameters_contract.rs`**
- `:39 chat_responses_and_messages_map_basic_fields_into_inference_config`：三入口映射基本生成参数。
- `:76 native_roundtrip_preserves_extensions_and_existing_reverse_bridge`：原生扩展和既有反向桥接兼容。
- `:94 conflicting_aliases_or_native_values_are_rejected_not_hash_order_selected`：冲突拒绝，不依赖 hash 遍历顺序。
- `:112 invalid_native_or_bridged_parameter_values_fail_without_echoing_values`：参数错误不回显其值。
- `:163 equal_aliases_and_zero_sampling_values_preserve_exact_meaning`：相同别名及采样零值不变义。
- `:187 provider_defaults_are_checked_after_merge_and_cannot_replace_caller_limit`：合并后校验默认值，不能覆盖调用限制。

**`bedrock_material_roundtrip_contract.rs`**
- `:18 frontend_bedrock_material_reaches_resolver_yaml_and_final_account_payload`：三种合成前端材料贯穿 resolver／YAML／最终账户。`#[ignore = "requires explicitly exported synthetic frontend fixtures"]`，要求 `GATEWAY_BEDROCK_MATERIAL_FIXTURE_PATH`；不是默认已验。

**`claude_wire_contract.rs`**
- `:17 claude_native_system_messages_and_unknown_blocks_survive`：原生 system、消息和未知块保留。
- `:38 claude_system_cannot_smuggle_tool_results_or_unknown_roles`：system 不容纳不属该层的工具结果或未知角色。
- `:52 claude_inline_system_is_not_duplicated_at_top_level`：内联 system 不复制到顶层。
- `:66 claude_native_identity_beta_accept_and_auth_are_preserved`：身份、beta、Accept、认证配置保留。
- `:94 claude_sdk_defaults_describe_platform_without_fake_session`：SDK 默认识别平台，不捏造会话。
- `:112 claude_query_keeps_beta_encoding_without_exporting_credentials`：query beta 编码兼容，不把凭据放进去。

**`codex_native_fidelity_contract.rs`**
- `:30 codex_native_empty_tools_preserve_every_original_json_value`：空 tools 不重写原有 JSON。
- `:38 codex_native_unknown_tools_are_not_an_injection_signal`：未知工具不被当作注入信号。
- `:47 codex_native_identity_is_retained_without_inventing_version_or_browser_headers`：保身份，不造版本或浏览器头。
- `:79 codex_native_explicit_accept_and_provider_authentication_remain_authoritative`：显式 Accept 和 provider 鉴权优先。

**`conversation_archive_contract.rs`**
- `:13 archive_user_id_prefers_explicit_neuro_user_over_session_user`：显式 Neuro 用户优先。
- `:21 archive_user_id_falls_back_to_session_user_and_rejects_blank_values`：会话用户 fallback，空白不接受。
- `:30 archive_sanitizer_redacts_nested_secret_fields_but_preserves_prompt_text`：嵌套秘密脱敏但保留 prompt。
- `:64 archive_text_truncation_is_byte_safe_and_reports_status`：截断保持字节边界并报状态。
- `:73 archive_endpoint_gate_only_accepts_conversation_like_endpoints`：只归档会话类端点。
- `:86 provider_failure_classification_keeps_credential_model_and_transient_scopes_separate`：区分凭据、模型、瞬态故障范围。

**`copilot_request_contract.rs`**
- `:14 accepts_real_normalizers_and_preserves_selected_model_and_filtered_text`：真实 normalizer 兼容，保模型和过滤后文本。
- `:54 rejects_unsupported_top_level_options_even_when_normalizer_discards_them`：原始顶层选项即使 normalize 丢掉也拒绝。
- `:84 rejects_nested_options_history_tools_and_media_without_lossy_projection`：嵌套选项、历史、工具、媒体不接受有损投影。
- `:111 bounds_are_bytes_and_errors_do_not_echo_inputs`：按字节限额、错误不回显。
- `:127 rejects_canonical_mutations_independently_of_raw_body`：原始 body 合规也不掩盖 canonical 突变。

**`cpa_profile_contract.rs`**
- `:18 cpa_codex_negotiates_without_inventing_client_version_or_session`：Codex 协商不伪造客户端版本、会话。
- `:47 cpa_keeps_real_codex_continuation_and_version`：有真实续接、版本则保留。
- `:63 cpa_claude_has_its_own_pinned_device_and_third_party_stream_negotiation`：Claude 自有固定设备信息和第三方流协商。
- `:110 cpa_operator_auth_and_business_protocol_remain_authoritative`：operator 鉴权及业务协议不被 profile 替代。
- `:131 cpa_official_host_check_is_exact_and_operator_headers_win`：官方 host 精确匹配，operator headers 优先。

**`cpa_wire_contract.rs`**
- `:19 cpa_adds_measured_beta_query_without_overriding_explicit_query`：beta query 只补缺省。
- `:35 cpa_does_not_expose_gateway_request_id_but_preserves_operator_and_auth`：内部请求 ID 不外发，保留 operator 与鉴权。
- `:53 anthropic_bearer_is_explicit_auth_configuration_not_a_style_side_effect`：Anthropic bearer 来自显式鉴权配置，不由客户端风格触发。

**`default_account_group_contract.rs`**
- `:24 default_membership_covers_unassigned_accounts_and_preserves_revision_document`：默认组涵盖未分配账户，不改 revision 文档。
- `:61 default_membership_is_derived_and_disabled_default_is_not_bypassed`：默认归属派生，禁用的默认组不能绕过。
- `:94 whitespace_default_id_uses_the_inventory_identity_for_key_authorization`：空白形态的默认 ID 在鉴权时按 inventory 身份处理。

**`grok_web_typed_contract.rs`**
- `:7 grok_web_typed_plan_cannot_fall_back_to_legacy_http`：启用 `line-grok-web-reverse-api` 时 typed 计划不降到旧 HTTP。
- `:30 grok_web_typed_disabled_line_never_falls_back_to_legacy_transport`：反向 cfg；裁剪后也不落旧 transport。

**`html_upstream_rejection.rs`**
- `:10 diagnostic_html_selects_next_candidate_without_exposing_markup`：诊断 HTML 可触发下一候选但不外显内容。
- `:33 diagnostic_refusal_grants_only_next_slot_up_to_shared_limit`：诊断拒绝只授权下一个 slot，仍受共享上限。
- `:59 diagnostic_refusal_cannot_reset_deadline_or_handoff`：不能重置期限或交接约束。
- `:95 diagnostic_refusal_does_not_authorize_media_creation_replay`：不能授权重放媒体生成。
- `:103 unknown_html_and_explicit_denials_still_abort`：未知 HTML／明确拒绝终止，不泛化 fallback。

**`http_client_body_contract.rs`**
- `:25 response_stream_io_error_retains_transport_classification_and_source`：I/O 错保留传输分类与 source。
- `:63 catalog_reader_accepts_exact_budget_across_chunk_boundaries`：跨块恰达预算仍接受。
- `:73 catalog_overflow_stops_reading_and_releases_the_upstream`：超限停止并释放上游。
- `:96 catalog_failures_preserve_fixed_secret_free_messages`：失败文案稳定且无秘密。
- `:108 catalog_cancellation_releases_a_pending_body`：取消释放等待中的 body。

**`http_client_classification_contract.rs`**
- `:58 refused_connection_preserves_network_fallback_and_query_redaction`：拒绝连接保留 network fallback 分类并遮蔽 query。
- `:73 response_header_deadline_remains_timeout_not_connect_retry`：响应头期限是 timeout，不是可重试连接失败。
- `:142 truncated_body_preserves_non_connect_classification`：截断 body 仍是非连接类错误。
- `:147 stalled_body_preserves_timeout_and_non_connect_classification`：停滞 body 仍是超时、非连接错误。

**`http_client_tls_contract.rs`**
- `:178 splitter_chrome131_preserves_reviewed_client_hello`：splitter Chrome 131 的审定 ClientHello。
- `:183 upstream_chrome136_preserves_reviewed_client_hello`：上游 Chrome 136 的独立审定画像。
- `:188 plain_client_does_not_acquire_chrome_alps_emulation`：默认客户端不意外启用 Chrome ALPS。三例通过 loopback 捕获 ClientHello；不证明实际浏览器或远端 TLS 握手成功。

**续点**：`tests/consolidated_suites/provider_contracts/ingress_extractor_limits.rs`。本批没有把 TCP 宏模板当两个测试，也没有把 ignored、互斥 cfg 或本地夹具记成已执行。

## 记录 65

本批基于 `HEAD=c4a385c5`，从 `ingress_extractor_limits.rs` 审到 `responses_terminal_error_contract.rs`，共 **39 个文件、189 个登记实例**。未修改、构建或运行；协议夹具不算真实服务商联调。下文路径前缀统一为 `tests/consolidated_suites/provider_contracts/`，行号均为函数定义。默认建议**保留**；相邻矩阵可以共享助手，不能省略分支实际断言。

### 请求边界、材料和计量

**`ingress_extractor_limits.rs`**
- `:56 json_extractor_default_overrides_a_larger_configured_limit`：较大的应用配置不自动覆盖 extractor 默认限制。
- `:80 test_only_extractor_override_isolates_the_second_limit`：使用测试限定 override 隔离第二层限制。
- `:91 configured_layer_still_rejects_larger_bodies_without_extractor_default`：去掉 extractor 默认后，应用层仍拒绝过大 body。

**`kiro_api_key_secret_contract.rs`**
- `:41 kiro_key_keep_preserves_stable_identity_and_allows_metadata_model_edits`：keep 保稳定身份，允许元数据、模型编辑。
- `:57 kiro_key_keep_cannot_erase_static_identity_into_generic_or_oauth`：静态产品身份不能借 keep 转入通用或 OAuth。
- `:71 kiro_key_keep_cannot_enter_static_product_with_a_generic_kept_key`：反向进入静态产品也不能沿用通用材料。
- `:84 kiro_key_credential_mode_or_runtime_host_owns_keep_without_parent_preset`：无父 preset 时凭据模式或运行主机仍能识别材料所有者。
- `:103 kiro_key_shared_keep_cannot_gain_new_or_override_cleared_consumers`：共享秘密不因新消费者或清除 override 扩散。
- `:124 kiro_key_shared_keep_allows_new_explicit_material_in_either_patch_order`：显式提供新材料不被 patch 顺序误拒。
- `:148 kiro_key_replace_clear_and_reordered_keep_use_existing_secret_patch_owner`：替换、清除、重排均走原秘密所有者。

**`latency_histogram_contract.rs`**
- `:28 fixed_buckets_are_inclusive_cumulative_and_preserve_sum_count`：固定桶含边界、累计、保留 sum/count。
- `:84 arbitrary_failure_reasons_cannot_expand_labels_or_export_secrets`：任意错误不扩张标签、不外送秘密。
- `:102 overflow_aggregates_histograms_without_evicting_existing_series`：超基数的 series 聚合，不淘汰已有记录。
- `:134 concurrent_scrapes_keep_each_histogram_snapshot_consistent`：并发抓取中，每份快照内部一致。
- `:185 ttft_none_is_not_a_zero_sample_and_uses_the_same_fixed_buckets`：缺 TTFT 不记成零，并复用固定桶。
- `:238 reliability_event_labels_are_a_closed_domain`：可靠性标签闭集。

**`luma_agents_config_contract.rs`**
- `:25 luma_agents_registry_and_origin_inference_are_not_the_old_web_product`：Agents 注册和 origin 推断不混入旧 Web 产品。
- `:60 luma_agents_line_and_preset_obey_their_own_compile_feature`：线路与 preset 具有独立编译门槛。
- `:82 luma_agents_normal_static_accounts_empty_template_and_cleared_key_compile`：静态账户、空模板和清空 key 可编译。
- `:117 luma_agents_raw_static_identity_cannot_acquire_refresh_material`：原始静态身份不接受 refresh 材料。
- `:129 luma_agents_original_identity_and_final_account_merge_reject_foreign_surfaces`：原始身份及最终合并都拒绝异产品表面。后三例需 `line-lumalabs-agents-official-api`。

**`luma_agents_secret_contract.rs`**
- `:23 luma_agents_keep_metadata_preserves_original_key_and_stable_account`：元数据修改不改 key 或账户身份。
- `:40 luma_agents_keep_rejects_erased_preset_target_and_generic_material_entering_product`：产品边界不能借擦除 preset、目标或外来通用材料失效。
- `:86 luma_agents_shared_key_cannot_gain_consumers_even_when_override_is_cleared`：清除 override 不能扩散共享 key。
- `:113 luma_agents_explicit_replace_clear_and_reordered_provider_use_normal_secret_owner`：显式替换/清除和 provider 重排走常规 owner。
- `:154 luma_agents_each_public_identity_or_saved_key_owns_keep_without_a_preset`：无 preset 时各公开信号或已存 key 仍受 keep 保护。
- `:183 luma_agents_shared_keep_allows_new_explicit_key_in_either_patch_order`：显式新 key 对两个 patch 顺序都合法。
- `:207 luma_agents_ownership_does_not_turn_all_generic_bearer_keys_into_agents`：普通 bearer 不被一概推断成 Agents。

**`luma_mcp_management_contract.rs`**
- `:21 luma_mcp_saved_context_survives_document_roundtrip`：已存上下文经文档往返。
- `:31 luma_mcp_saved_account_compiles_only_as_disabled_management_data`：已存账户仅编译为禁用的管理数据。
- `:49 luma_mcp_config_cannot_mix_products_enable_calls_or_inherit_authorization`：不能混产品、开放调用或继承授权。
- `:112 luma_mcp_empty_template_expired_context_and_cleared_secret_remain_readable`：空模板、已过期材料和已清除秘密仍可读。

**`model_capacity_contract.rs`**
- `:10 codex_capacity_refusal_is_not_an_ordinary_turn_rate_limit`：Codex 容量拒绝与普通回合限流分类分开。
- `:38 precise_capacity_evidence_can_retry_without_rewriting_status_or_code`：准确信号可允许重试，但保原状态和错误码。
- `:67 capacity_phrase_is_scoped_to_error_fields_and_does_not_override_auth_or_validation`：只匹配限定错误字段，不能覆盖认证或校验拒绝。
- `:115 explicit_capacity_phrase_without_a_code_is_supported`：明确容量短语不要求附 code。
- `:123 capacity_response_preserves_status_code_message_and_rounds_retry_after_up`：保留原状态、代码、消息，等待值向上取整。

**`network_timeout_contract.rs`**
- `:7 upstream_transport_timeout_returns_gateway_timeout`：上游传输超时映射到 Gateway Timeout。

**`nous_portal_material_contract.rs`**
- `:7 nous_context_survives_credential_roundtrip_without_changing_legacy_absence`：材料往返，旧文档保持原有缺省。
- `:24 nous_context_is_never_inherited_or_recursively_assembled_from_account_payload`：上下文不继承，也不从账户 payload 递归拼装。

**`nous_portal_product_contract.rs`**
- `:4 nous_portal_has_a_distinct_explicit_oauth_product`：独立显式 OAuth 产品，需 `line-nous-portal-oauth`。
- `:14 nous_product_profile_and_payload_select_the_dedicated_compilation_line`：profile 和 payload 都归到独立线路。
- `:42 nous_product_can_create_an_empty_explicit_pool_without_synthesizing_credentials`：显式空池不造凭据，需同一 feature。

**`observability_contract.rs`**
- `:4 gateway_metrics_render_stable_request_and_provider_series`：请求、provider series 输出稳定。
- `:32 gateway_metrics_bound_label_values`：限制标签取值。
- `:49 gateway_metrics_bound_provider_series_cardinality`：限制 provider series 基数，区别于标签值规范化。

### OpenAI 互转、产品隔离与发现

**`openai_custom_tool_stream_contract.rs`**
- `:35 chat_custom_input_deltas_reach_responses_without_json_or_entity_rewrites`：跨入口自定义输入不被 JSON 或实体改写。
- `:67 responses_custom_input_is_not_lost_or_duplicated_by_terminal_snapshot`：终态快照既不丢也不重复自定义输入。
- `:102 custom_input_before_name_and_interleaved_calls_keep_independent_identity`：输入先于名称、多调用交错时仍区分身份。
- `:135 conflicting_terminal_input_fails_instead_of_replaying_or_claiming_success`：终态冲突显式失败，不重放、不计成功。
- `:159 too_many_tool_calls_fail_before_an_unbounded_map_can_grow`：限制调用数量，防 map 无界增长。
- `:177 delayed_tool_names_cannot_accumulate_unbounded_delta_metadata`：单独限制延迟命名的增量元数据。

**`openai_request_fidelity_contract.rs`**
- `:13 structured_schema_round_trip_preserves_false_and_raw_schema`：结构化 schema 保留显式 false 及原 schema。
- `:31 simple_output_formats_are_translated_without_inventing_strictness`：普通输出格式不被添加 strict。
- `:45 responses_custom_tool_input_and_output_keep_their_wire_kind`：自定义工具输入/输出保 wire 类型。
- `:70 chat_custom_tool_and_function_strictness_survive_responses_round_trip`：自定义工具和函数 strict 经 Responses 往返。
- `:95 allowed_tools_is_a_subset_not_an_expansion_of_the_tool_catalog`：allowed tools 只能约束集合。
- `:115 foreign_tool_wire_fields_are_not_added_to_openai_function_definitions`：异协议字段不混入 OpenAI 函数定义。
- `:128 verbosity_uses_target_layout_without_leaking_responses_only_parameters`：verbosity 按目的协议布局，Responses 专属字段不外溢。
- `:148 actual_responses_bridge_retains_structured_output_contract`：实际 bridge 请求保留结构化输出，不仅是孤立转换器。

**`openai_tool_response_contract.rs`**
- `:8 buffered_responses_custom_call_keeps_input_identity_and_namespace`：Responses buffered 保自定义输入、身份和命名空间。
- `:40 buffered_chat_custom_call_is_not_rewritten_as_a_function`：Chat buffered 不把自定义调用重写为函数。

**`perplexity_web_dispatch_gate.rs`**
- `:11 perplexity_web_dedicated_dispatcher_cannot_use_generic_custom_http`：独立 dispatcher 不走通用 custom HTTP。

**`perplexity_web_feature_contract.rs`**
- `:11 perplexity_web_feature_maps_preset_profile_and_adapter_to_one_independent_line`：三类产品标记映射同一独立线路。
- `:30 perplexity_web_feature_disabled_dispatcher_refuses_without_contacting_a_loopback_trap`：`not(feature = "line-perplexity-web-reverse-api")` 时拒绝且不访问 loopback 探针。

**`perplexity_web_material_contract.rs`**
- `:33 perplexity_web_material_exact_shape_reaches_preparation_and_session`：精确形态进入准备与会话层。
- `:53 perplexity_web_material_wrong_products_and_late_identity_overrides_fail_closed`：异产品和晚期身份覆盖均拒绝。
- `:98 perplexity_web_material_rejects_non_normalized_or_ambiguous_cookie_headers`：拒绝非规范、歧义 Cookie 头。
- `:119 perplexity_web_material_expiry_is_not_extended_or_treated_as_refresh`：期限不延长、不解释为 refresh。
- `:146 perplexity_web_material_configuration_keeps_empty_and_explicit_accounts_separate`：保持空模板和显式账户两种形态。

**`perplexity_web_material_roundtrip.rs`**
- `:23 perplexity_web_material_frontend_secret_yaml_prepare_roundtrip`：合成前端导出经秘密解析、YAML、prepare 往返。`#[ignore = "requires explicitly exported synthetic Perplexity frontend fixtures"]`，需 `GATEWAY_PERPLEXITY_MATERIAL_FIXTURE_PATH`。

**`protocol_family_contract.rs`**
- `:19 model_rules_match_alias_or_upstream_without_substring_matches`：别名、上游模型精确匹配，不做子串命中。
- `:46 global_and_model_blocks_override_allow_rules_after_canonicalization`：归一后 block 优先于 allow。
- `:59 family_parsing_preserves_first_seen_order_across_aliases_and_fields`：跨字段/别名保首次出现顺序。
- `:79 unsupported_or_fully_blocked_explicit_rules_do_not_restore_surface_defaults`：明确不支持、全阻止，不回到默认。
- `:90 empty_or_nonfamily_model_values_keep_the_global_fallback`：空值或非 family 配置仍沿用全局回退。

**`protocol_live_bridge_contract.rs`**
- `:9 responses_output_limit_is_translated_to_chat_limit`：Responses 输出限制到 Chat 参数的映射。
- `:22 responses_named_tool_choice_uses_chat_function_shape`：命名工具选择转成 Chat 函数结构。
- `:38 responses_success_uses_response_status_not_chat_finish_reason`：Responses 成功由 response status 决定。
- `:54 truncated_responses_stream_emits_incomplete_terminal_event`：截断生成 incomplete 终止事件。文件名含 `live` 不等于真实供应商验收。

**`provider_discovery_inventory_contract.rs`**
- `:13 discovers_twelve_protocols_without_enabling_missing_runtime_bridges`：登记 12 协议但不把无桥接线路标成可调用。
- `:91 native_only_catalogues_work_and_ambiguous_success_is_not_support`：独立原生目录可发现，歧义成功不当支持证据。
- `:187 live_hy_inventory`：单一 HY 的真实授权探测，显式 ignored、可能付费，需 `GATEWAY_HY_PROBE_KEY`、`GATEWAY_HY_PROBE_OUTPUT`。

**`provider_discovery_sampling_contract.rs`**
- `:13 live_authorized_discovery`：真实授权发现，显式 ignored、可能付费，需 `GATEWAY_DISCOVERY_BASE`、`GATEWAY_DISCOVERY_KEY`、`GATEWAY_DISCOVERY_OUTPUT`。
- `:35 discovery_skips_broken_variants_and_model_scoped_auth_failures`：损坏变体及模型级鉴权失败不误判为支持。

**`provider_model_mapping_contract.rs`**
- `:31 model_mapping_targets_keep_credential_and_model_paired`：目标凭据与模型始终成对。
- `:70 model_mapping_targets_reject_invalid_and_preserve_old_documents`：拒绝无效映射，同时旧文档兼容。
- `:92 model_mapping_targets_do_not_fallback_or_advertise_unsupported_targets`：不降级，也不发布无支持的目标。

**`qwen_web_secret_contract.rs`**
- `:14 qwen_web_keep_preserves_secrets_for_metadata_and_model_edits`：元数据、模型修改允许保留秘密。
- `:36 qwen_web_keep_rejects_audience_auth_ua_and_absolute_expiry_rebinding`：受众、认证、UA、绝对期限互相绑定。

**`qwen_web_typed_contract.rs`**
- `:12 qwen_web_typed_preparation_keeps_its_executor_and_material`：typed prepare 保本线路 executor 和材料。
- `:20 qwen_web_typed_disabled_line_does_not_fall_back_to_legacy_transport`：`not(feature = "line-qwen-web-reverse")` 下拒绝，不转旧 transport。

**`qwen_workspace_config_contract.rs`**
- `:23 qwen_workspace_preset_is_gated_independently_from_retired_and_plan_names`：workspace 独立于退役名称和 Coding Plan。
- `:34 qwen_workspace_empty_pool_does_not_create_a_default_account_or_model_route`：空池不合成默认账户或模型路由。
- `:49 qwen_workspace_final_accounts_can_override_an_unbound_parent_and_roundtrip`：最终账户可覆盖未绑定父设置并往返。
- `:69 qwen_workspace_default_account_requires_a_real_target_not_a_placeholder`：默认账户必须有实际目标。
- `:84 qwen_workspace_final_identity_cannot_be_lost_by_base_auth_or_adapter_overrides`：覆盖 base/auth/adapter 不丢产品身份。
- `:128 qwen_workspace_six_regions_plain_flow_no_flow_and_key_clear_keep_runtime_policy`：六 region、普通 flow/无 flow、清 key 都保运行策略。
- `:159 qwen_workspace_unbound_template_still_rejects_forbidden_declarations`：未绑定模板也不接受禁止字段。
- `:182 qwen_workspace_validates_key_format_but_keeps_software_fingerprint_independent`：key 格式校验与软件指纹解耦。
- `:210 qwen_workspace_accepts_only_native_catalog_bound_to_the_final_account`：只接受和最终账户对应的原生目录。
- `:223 qwen_workspace_compiled_out_preset_cannot_create_a_generic_fallback`：feature 裁剪后不能造通用替代。`:34–210` 需 `line-qwen-official-api`，`:223` 为反向 cfg，`:23` 双态登记。

### 限流、流处理、请求预算

**`rate_limit_enforcement_contract.rs`**
- `:45 legacy_route_policy_defaults_do_not_enable_runtime_rate_limits`：旧配置默认不激活限流。
- `:72 route_policy_resolves_project_key_model_and_endpoint_rules`：按项目、key、模型、端点解析规则。
- `:94 provider_attempt_rule_is_scoped_per_provider`：provider attempt 限额按 provider 隔离。
- `:114 redis_scope_keys_do_not_expose_raw_identity_or_api_key_material`：Redis key 不含原身份或 API key。
- `:127 request_scope_keys_share_an_anonymous_redis_cluster_hash_tag`：同请求范围共享匿名 cluster hash tag。
- `:186 redis_failure_is_fail_open_and_recovery_reenables_enforcement`：存储故障下按合同 fail-open，恢复后重新限流。
- `:214 slow_mutating_rate_limit_store_is_indeterminate_and_fails_closed`：可能已写入但超时的不确定结果 fail-closed。
- `:238 invalid_rule_index_is_indeterminate_and_fails_closed`：非法规则索引按不确定结果拒绝。
- `:261 rejected_admission_returns_stable_429_body_and_retry_after_header`：429 body 和 `Retry-After` 稳定。
- `:289 rate_limit_metrics_distinguish_rejections_and_store_fail_open`：指标区分实际拒绝和存储 fail-open。
- `:302 provider_rejections_return_the_minimum_retry_after_and_real_errors_take_priority`：拒绝等待取最小值，但实际错误优先。
- `:330 redis_fixed_window_rejection_does_not_partially_increment_other_scopes`：固定窗拒绝无其他范围部分增计。
- `:388 redis_fixed_window_repairs_missing_ttl_before_rejecting`：缺 TTL 时拒绝前修复。`:330,388` 显式 `#[ignore = "requires GATEWAY_RATE_LIMIT_REDIS_URL Redis fixture"]`；使用真实 Redis，不与默认夹具混算。`:331–337` 读 URL、建池和生成随机作用域，不据此宣称 URL 有 loopback guard。

**`reference_stream_contract.rs`**
- `:46 clean_eof_without_finish_does_not_invent_success`：干净 EOF 缺 finish 也不成功。
- `:72 finish_without_done_is_valid_and_retains_later_usage`：已有合法 finish 时允许无 done，保后续 usage。
- `:86 native_legacy_eof_also_requires_a_terminal_signal`：旧原生路径同样需要结束信号。
- `:115 eof_error_releases_source_before_reporting_and_is_emitted_once`：EOF 错先释放源再发，且只发一次。
- `:133 transport_error_is_not_replaced_by_eof_error`：保最初传输错误。
- `:155 done_remains_terminal_without_waiting_for_a_trailer`：done 是独立终点，不等待尾部。
- `:169 initial_bom_is_accepted_by_the_shared_decoder_at_every_byte_split`：起始 BOM 可任意字节切分。
- `:188 initial_bom_does_not_hide_a_responses_terminal_or_change_native_bytes`：起始 BOM 不隐藏终止、不改原生字节。
- `:208 initial_bom_observers_preserve_bytes_and_capture_finish_and_usage`：观察器保字节、可采集 finish/usage。
- `:234 bom_after_the_first_line_is_not_treated_as_a_new_stream`：首行后的 BOM 不是新流起点。
- `:244 eof_flush_preserves_parsed_delta_before_reporting_incomplete`：EOF 报不完整前保已解析增量。
- `:259 existing_early_terminal_paths_do_not_poll_a_pending_trailer`：提前终止不 poll 等待中的 trailer。
- `:272 downstream_drop_after_a_delta_releases_the_source_without_repolling`：转发增量后下游 drop 立即释放源，不重 poll。

**`request_budget_contract.rs`**
- `:16 clones_share_slots_and_keep_the_complete_last_failure`：克隆共享 slot，保完整末次错误。
- `:41 expired_deadline_never_polls_a_new_send_or_consumes_a_slot`：过期不发、也不扣 slot。
- `:58 pending_operation_stops_at_the_original_deadline`：在途操作遵循原始期限。
- `:74 dropping_dispatch_persists_cancellation_for_recovery_clones`：drop 后恢复克隆仍看见取消。
- `:110 handed_off_stream_keeps_bytes_then_times_out_once_without_replay`：交出流保字节，仅一次超时且不重放。
- `:133 dropping_handed_off_stream_releases_transport_and_blocks_future_sends`：流 drop 释放传输并锁止后续发送。
- `:145 stream_eof_and_existing_errors_do_not_create_deadline_errors`：EOF 与既有错误不被伪造成期限错误。
- `:158 deadline_cause_is_visible_before_a_pending_future_drops_its_stream`：pending future 清理流前可见 deadline 原因。
- `:179 late_non_yielding_success_is_discarded_before_handoff`：无让步操作迟到成功不能交接。
- `:202 successful_buffered_dispatch_cannot_be_reentered`：buffered 成功后不重复进入 dispatch。
- `:217 simultaneous_send_starts_cannot_overbook_shared_slots`：同时发起不会超卖共享 slot。
- `:237 budget_http_marker_preserves_upstream_body_and_never_exposes_free_text_hint`：预算 HTTP 标记不改主体，不曝光自由文本提示。

**`request_budget_rejected_channel.rs`**
- `:8 balance_rejection_is_quota_and_allows_only_next_candidate`：余额拒绝归 quota，只能试下一候选。
- `:53 preconsume_quota_rejection_allows_next_provider_without_replaying_unknown_403`：前置配额拒绝授权下一 provider，未知 403 不授权。
- `:92 recognized_bulk_probe_ip_block_allows_only_the_next_authorized_candidate`：已识别拒绝仅试下一已授权候选。
- `:138 tool_request_can_reach_next_candidate_after_explicit_rejection`：显式拒绝可使工具请求到下一候选。
- `:162 repeated_rejections_still_obey_global_attempt_cap`：反复拒绝仍守总尝试上限。
- `:180 unknown_failure_after_rejection_does_not_grant_a_third_send`：随后未知错误不发第三次。
- `:191 uncertain_failures_and_non_conversation_creates_do_not_gain_slots`：不确定失败和非会话创建不额外获得 slot。
- `:211 rejection_does_not_extend_deadline`：拒绝不延长原期限。

**`request_budget_wait_contract.rs`**
- `:7 configured_fifteen_minutes_really_extends_the_default_five`：配置 15 分钟实际替换默认 5 分钟预算。
- `:18 route_policy_accepts_ten_and_fifteen_minutes_but_not_sixteen`：策略收 10/15 分钟，拒 16 分钟边界。

**`request_client_profiles_contract.rs`**
- `:20 request_client_profiles_codex_responses_defaults`：Codex Responses 默认配置。
- `:36 request_client_profiles_selection_and_auth_are_independent`：profile 选择不改变授权。
- `:93 request_client_profiles_preserve_explicit_body_and_protocol`：保显式 body 和业务协议。
- `:122 request_client_profiles_inherit_override_roundtrip_and_reject_invalid_values`：继承、覆盖、往返、非法值拒绝。
- `:164 request_client_profiles_skip_media_browser_and_basispoints`：媒体、浏览器和 Basispoints 不应用通用画像。
- `:189 request_client_profiles_preserve_custom_authentication_header_collisions`：冲突时保自定义鉴权头。
- `:213 request_client_profiles_cover_the_official_codex_execution_bypass`：独立覆盖官方 Codex 特殊执行路径。保留其合法分支，不把测试名称里的 bypass 当鉴权绕过。
- `:246 request_client_profiles_claude_beta_negotiation_is_conditional_and_additive`：Claude beta 条件追加，不覆盖已有设置。

### Responses 请求与终止

**`responses_input_arguments_contract.rs`**
- `:16 responses_input_arguments_at_104_are_strings_on_the_actual_request_plan`：实际 planner 的较深消息输入处，arguments 按字符串发出。
- `:51 responses_input_arguments_preserve_strings_and_unrelated_opaque_fields`：已有字符串和无关 opaque 字段不动。
- `:70 responses_input_arguments_serialize_all_existing_non_string_values_once`：其余已存在非字符串值只序列化一次。

**`responses_input_call_ids_contract.rs`**
- `:80 standalone_codex_function_call_output_at_input_10_deserializes_on_strict_responses_upstream`：单独工具输出的修复满足严格 Responses 反序列化。
- `:162 paired_calls_and_local_shell_items_missing_call_id_are_deterministically_paired`：现有配对与缺 ID 的 local-shell 项确定性配对。
- `:199 canonical_bridges_demote_orphan_outputs_and_pair_repaired_calls`：canonical bridge 降格孤立输出、正确配对修复调用。
- `:240 local_shell_wire_id_and_computer_screenshot_survive_native_replay`：保 local shell wire ID 与截图。
- `:267 explicit_and_implicit_repairs_respect_turn_order_unique_ownership_and_type`：显式／隐式修复都守回合顺序、唯一归属、类型。

**`responses_native_completion_contract.rs`**
- `:41 native_completion_preserves_every_chunk_allocation_and_byte_split`：原生完成检查保 chunk 身份与任意字节切分。
- `:66 missing_terminal_is_one_error_and_releases_source_before_callback`：缺终止只发一次错误，回调前放源。
- `:103 original_transport_error_is_not_replaced_by_incomplete`：原传输错误不替换成 incomplete。
- `:125 dropping_pending_native_stream_is_cancellation_not_truncation`：等待时 drop 归为取消，不归为截断。
- `:152 native_incomplete_is_valid_but_failure_or_invalid_json_is_not`：原生 incomplete 是合法终止，明确失败、非法 JSON 不是。

**`responses_reasoning_config_contract.rs`**
- `:6 actual_responses_bridge_keeps_reasoning_generation_configuration`：实际 bridge 保推理生成配置。
- `:19 real_chat_to_responses_request_plan_keeps_configuration_and_bridge_filtering`：Chat→Responses 请求计划保配置及跨协议字段过滤。
- `:49 absent_and_explicit_null_configuration_are_not_rewritten`：区分缺省与显式 null，不自动改写。

**`responses_search_learning.rs`**
- `:190 learns_from_indexed_http_400_and_resends_buffered_request`：已知索引的 HTTP 400 用于 buffered 修复后重发。
- `:194 learns_from_typed_http_400_and_resends_stream_before_handoff`：明确类型 HTTP 400 可在流交接前修复；不授权交接后的重发。
- `:199 redirected_400_neither_retries_nor_teaches_even_when_final_url_matches`：重定向过的 400 不学习、不重试，即便最终 URL 相同。

**`responses_stream_completeness_contract.rs`**
- `:21 translated_clean_eof_without_response_terminal_is_not_success`：归一流干净 EOF 不等于有终止。
- `:45 buffered_partial_text_without_response_terminal_is_not_success`：buffered 部分文本不成功。
- `:56 tool_item_done_is_not_a_response_terminal`：工具项目结束不代表整回复结束。
- `:70 valid_completion_survives_every_byte_split_and_preserves_usage`：完整终止容忍任意切分且保 usage。
- `:87 incomplete_is_a_valid_terminal_not_a_network_truncation`：协议 incomplete 区别于网络截断。
- `:109 malformed_or_conflicting_terminal_does_not_complete`：畸形、冲突终止不算完整。
- `:125 explicit_failure_is_typed_sanitized_and_never_reports_success`：明确失败有类型、脱敏、不计成功。
- `:152 legacy_tool_status_requires_actual_tool_output_and_preserves_finish_reason`：旧工具终态需实际工具输出，保 finish reason。

**`responses_terminal_error_contract.rs`**
- `:49 buffered_failure_never_exports_provider_prose_or_unrecognized_codes`：buffered 错误不返供应商自由文本和不识别代码。
- `:80 structured_categories_keep_existing_error_policy_without_provider_text`：结构类别保现有错误策略，不需供应商文案。
- `:116 translated_byte_fragmented_failures_interrupt_without_success_or_private_errors`：任意分片的归一失败应中断，不报成功、不泄漏私有错误。
- `:178 native_failure_retains_original_wire_but_only_a_fixed_typed_error`：保原生 wire 转发，但内部错误只使用固定类型；两条输出边界不可混记为“原生 wire 已全部脱敏”。

**续点**：`tests/consolidated_suites/provider_contracts/retry_wait_budget_contract.rs:59`，首例 `cumulative_wait_never_exceeds_limit_and_preserves_last_error`。从该文件至 `workbuddy_profile_contract.rs` 还有 **15 个文件、78 个登记实例**，不计入本批。

## 记录 67

已完成 `HEAD=c4a385c5` 上 `suite_provider_contracts` 的最后 **15 个文件、78 个登记实例**。未改文件、构建或运行。以下路径前缀均为 `tests/consolidated_suites/provider_contracts/`，行号为测试函数定义。处置均建议**保留**；语义相近的可共用夹具，但应保留不同的先决条件和断言。两个公开网络用例显式 `#[ignore]`，不计默认执行；本段未见用例级 feature cfg。

### 重试预算和日志（10 个）

**`retry_wait_budget_contract.rs`** — 七例均用 Tokio 暂停时钟，不代表实际等待：
- `:59 cumulative_wait_never_exceeds_limit_and_preserves_last_error`：累计等待受总预算约束；保最后一次真实调用的 `real-call-3`、限流分类、HTTP 429 和 provider。
- `:72 excessive_and_overflow_hints_stop_without_sleep_or_readmission`：超额或溢出提示直接结束，既不睡眠也不重新准入。
- `:84 exact_limit_and_zero_hint_do_not_create_off_by_one_retries`：整好到预算与零等待分别守住重试次数边界。
- `:95 local_backoff_also_requires_wait_admission`：无上游提示时的本地退避，同样要通过等待准入。
- `:126 permanent_statuses_override_retry_hints_for_both_apis`：永久错误的状态优先于 retry hint，覆盖两种重试 API。
- `:156 admission_rejection_is_not_an_upstream_attempt`：等待后重新准入拒绝不计为第二次上游调用，返回准入的认证错误。
- `:173 dropping_either_retry_future_during_sleep_prevents_later_sends`：睡眠时 drop 任一 API 的 future，继续推进虚拟时钟也不会再准入或发送。

**`retry_wait_contract.rs`**
- `:11 plain_retry_waits_for_upstream_hint`：普通重试不早于上游提示的时间。
- `:33 admitted_retry_waits_before_readmission_and_reports_only_real_calls`：先等再重新准入；只对真实调用做观察。

**`retry_wait_logging_contract.rs`**
- `:28 retry_and_wait_exhaustion_logs_do_not_expose_error_body_or_headers`：普通重试和等待预算耗尽时，日志均不暴露原错误 body 或 headers。

### 站点健康（34 个）

**`site_health_adapters_contract.rs`**
- `:114 bindings_are_stable_across_model_map_hash_iteration_order`：map 的迭代顺序不改变健康绑定。
- `:128 manual_new_api_queries_exact_groups_with_a_finite_budget_and_no_fallback`：手工 New API 查精确组，有界且不做未授权 fallback。
- `:153 sub2api_fractional_rates_redacted_counts_missing_groups_and_coverage_are_preserved`：保留小数速率、脱敏后的计数、组缺失和覆盖范围的区别。
- `:177 monitoring_auth_errors_remain_unknown_and_redirects_never_forward_tokens`：监控授权失败只算 unknown，重定向不转发 token。

**`site_health_contract.rs`**
- `:80 automatic_detection_tries_all_known_recipes_without_account_calls`：自动检测遍历已知探测方案，但不发模型账户调用。
- `:120 selected_models_bound_embed_evidence_and_missing_groups_are_not_guessed`：证据限于所选模型范围，缺失组不猜补。
- `:155 loopback_is_rejected_without_explicit_private_network_permission`：没有显式私网许可不得访问 loopback。
- `:164 requested_remote_groups_never_reuse_an_unscoped_summary`：有组范围的请求不复用无范围的汇总。
- `:187 advisory_restriction_unknown_ttl_binding_and_model_mapping_are_separate`：咨询、限制、不确定、TTL、绑定和模型映射各自生效，不互相代替。
- `:215 configuration_has_finite_safe_defaults_and_is_additive`：配置的默认值有限且安全，扩展字段保持增量兼容。

**`site_health_fakeip_contract.rs`**
- `:7 configured_official_transport_survives_fake_ip_dns`：通过工作站 Fake-IP/代理环境抵达真实公开 HTTP 响应；不使用账号，`#[ignore = "Explicit public status fetch using the workstation network; no account credentials"]`。源文件明确区分传输可达与实际健康：403 可以仍为 unknown，不能合成模型成功率。

**`site_health_gateway_contract.rs`**
- `:123 families_and_all_legacy_wire_values_roundtrip_without_rewriting`：family 和全部旧 wire 值可原样往返。
- `:147 multiple_deployments_reuse_family_and_select_different_internal_readers`：多个部署能共用 family，并选各自的内部 reader。
- `:176 public_discovery_never_receives_secrets_and_auth_failure_never_falls_back`：公开发现不接收秘密，鉴权失败不触发 fallback。
- `:210 unrecognized_auth_uses_only_project_owned_default_and_never_guesses_extensions`：不识别的授权只用项目拥有的默认路径，不猜外部扩展。
- `:245 one_api_requires_real_health_capability_not_a_liveness_page`：One API 存活页不能冒充具备健康证据能力。
- `:259 shallow_discovery_never_publishes_unscoped_or_missing_group_evidence`：浅层发现不发布无范围或缺失组的证据。
- `:299 legacy_explicit_reader_stays_pinned_even_when_other_extensions_are_available`：已有显式旧 reader 固定，不被新扩展替换。

**`site_health_official_contract.rs`**
- `:32 official_presets_are_public_and_origin_locked`：公开状态 preset 绑定官方 origin。
- `:57 codex_exception_is_categorical_scoped_and_fenced`：Codex 例外受类别、模型/绑定范围与有效性边界限制；不能泛化给其他 adapter。
- `:92 official_public_status_smoke`：公开状态真实网络烟测。`#[ignore = "Explicit opt-in public status fetch; no model calls or user credentials"]`，不调用模型、不使用用户凭据。
- `:120 additional_component_adapters_do_not_inherit_the_codex_exception`：新增 component adapters 不继承 Codex 特例。

**`site_health_profiles_contract.rs`**
- `:15 old_flat_policy_roundtrips_and_new_plans_preserve_local_remote_group_separation`：旧扁平策略往返，新计划的本地组与远端组保持区分。
- `:43 ambiguous_plans_auth_broadcast_and_unknown_fields_are_rejected`：拒绝歧义计划、鉴权广播及未知字段。
- `:59 actual_plan_count_not_provider_count_is_bounded`：限额以实际计划数量计，不误以 provider 数计。
- `:72 plan_activation_defaults_on_and_roundtrips_without_losing_secrets`：计划默认启用，往返不丢秘密。

**`site_health_revision_compatibility.rs`**
- `:70 historical_and_explicit_activation_revisions_keep_exact_digests`：历史缺省和显式启用 revision 都维持各自精确摘要。
- `:85 tampered_historical_plan_still_fails_digest_verification`：摘要兼容不等于放宽验证，改过的旧计划仍失败。
- `:94 local_upgrade_restarts_without_rewriting_archives_or_secrets`：本地升级重开不会重写归档与秘密。

**`site_health_secrets_contract.rs`**
- `:21 redaction_and_keep_follow_provider_and_plan_reordering_in_both_directions`：脱敏及 keep 按稳定身份匹配 provider/plan，不依赖重排方向。
- `:62 embedded_tokens_and_same_slot_identity_reuse_are_rejected`：拒绝内嵌 token 及同位置换身份后沿用。
- `:88 deleted_plans_drop_their_secret_and_missing_or_cross_namespace_sources_cannot_keep`：删除计划移除其秘密；缺失或跨 namespace 来源均不可 keep。
- `:122 keep_cannot_send_an_existing_monitor_token_to_a_changed_audience`：监控 token 保持原 audience，目标变更时不能 keep。
- `:184 family_negotiation_requires_explicit_secret_authorization_instead_of_silent_migration`：family 协商影响秘密时必须显式授权，不静默迁移。

### 流观察（13 个）

**`stream_observation_contract.rs`**
- `:43 openai_usage_counter_overflow_saturates`：OpenAI 用量计数溢出按饱和处理。
- `:48 openai_explicit_total_avoids_overflow_in_fallback_arithmetic`：OpenAI 已给 total 不走可能溢出的推算。
- `:53 anthropic_usage_counter_overflow_saturates`：Anthropic 用量的独立饱和路径。
- `:58 anthropic_explicit_total_avoids_overflow_in_fallback_arithmetic`：Anthropic 明确 total 不做 fallback 运算。
- `:63 reported_usage_total_and_cache_details_are_preserved`：显式 total 和缓存细节都保留。
- `:90 archive_empty_chunk_after_exact_capacity_keeps_complete_snapshot`：恰达归档上限后遇空 chunk，快照仍完整。
- `:97 archive_zero_capacity_and_empty_chunks_do_not_report_data_loss`：零容量、无实际字节时不误报丢失。
- `:104 archive_real_overflow_keeps_forwarding_and_retains_the_prefix`：真实溢出只停止追加归档，继续转发并留前缀。
- `:111 archive_utf8_boundary_keeps_existing_lossy_snapshot_behavior`：截断 UTF-8 边界保留既有有损快照语义，而非声称逐字节无损。
- `:178 tracked_clean_end_releases_upstream_once_and_stops_polling`：正常结束释放一次上游并停止 poll。
- `:194 tracked_error_releases_upstream_once_and_prevents_later_items`：错误同样只释放一次，不再交付后续项。
- `:212 tracked_early_drop_releases_upstream_before_failure_callback`：提前 drop 先释放上游，再调用失败回调。
- `:227 tracked_completion_retains_usage_and_archive_snapshots`：完成时 usage 与归档快照都可取。

### 上游定价证据（6 个）

**`upstream_model_pricing_contract.rs`**
- `:12 pricing_compile_error_is_provider_failure_not_bad_request`：上游定价编译错误归 provider 失败，而不是客户端 bad request。
- `:34 pricing_prefix_without_code_is_recognized_without_scanning_other_json_fields`：无 code 时识别限定字段中的明确前缀，不扫描任意 JSON 字段。
- `:56 pricing_signal_cannot_override_auth_validation_or_arbitrary_errors`：定价信号不能覆盖认证、校验或其他错误。
- `:87 pricing_error_diagnostics_are_bounded_and_sanitized`：定价诊断有界且脱敏。
- `:118 pricing_fallback_does_not_reopen_media_deadlines_or_handed_off_streams`：定价 fallback 不重新开启媒体、已过 deadline 或已交接流的发送机会。
- `:167 pricing_code_alone_cannot_grant_tool_replay`：孤立定价错误码不授予工具请求重放。

### WorkBuddy 上下文和画像（15 个）

**`workbuddy_codex_context_contract.rs`**
- `:54 maps_real_codex_session_turn_and_request_without_private_identity`：真实 session、turn、request 对应关系可映射，但不带私有身份。
- `:82 preserves_real_session_across_turns_without_collapsing_turns`：跨轮维持 session，一轮一身份。
- `:100 maps_actual_parent_and_does_not_guess_compaction_state`：只映射实际 parent，不推测压缩状态。
- `:111 conflicting_or_missing_sessions_are_not_invented`：缺失或冲突 session 不合成。
- `:129 b3_and_w3c_trace_fields_are_consistent_and_preserve_sampling`：B3/W3C trace 一致并保采样信息。
- `:150 operator_headers_win_and_non_codex_clients_are_not_fabricated`：operator 头优先，不把非 Codex 客户端伪造成 Codex。
- `:171 responses_body_keeps_business_metadata_without_codex_installation_fields`：Responses body 保业务元数据，不携带 Codex 安装字段。
- `:189 custom_auth_cannot_be_reinterpreted_as_message_or_trace_context`：自定义鉴权值不得被重新解释为消息或 Trace 上下文。

**`workbuddy_profile_contract.rs`**
- `:16 workbuddy_identity_is_independent_of_model_protocol_and_inbound_client`：WorkBuddy 画像不依赖模型、业务协议或传入客户端身份；独立断言 provider 鉴权仍正确。
- `:63 workbuddy_does_not_inject_codex_body_defaults_or_change_protocol`：不注入 Codex body 默认值，也不切业务协议。
- `:80 workbuddy_custom_authentication_wins_over_identity`：自定义鉴权优先于画像字段。
- `:89 workbuddy_provider_inheritance_and_account_override_roundtrip`：provider 继承、账户覆盖可往返。
- `:115 switching_away_clears_workbuddy_software_but_preserves_operator_policy`：切走画像移除自动软件字段，保留 operator 策略。
- `:150 workbuddy_preserves_only_unchanged_message_context`：只沿用未更改的消息上下文。
- `:170 workbuddy_context_does_not_leak_to_another_style`：WorkBuddy 上下文不外溢至另一画像。

**收口**：此批抵达 `tests/suite_provider_contracts.rs` 末尾的 `workbuddy_profile_contract`，本入口内无续点。此前 189 个与本批 78 个无重叠；本批仅登记静态合同，不主张已验证外部服务、时序或工作站网络。

## 记录 73

基于 `HEAD=c4a385c5` 完成 `suite_web_and_media_contracts` 的静态逐例审阅。入口共 **140 个登记实例**：聚合目录 115 个，挂载的子文件 25 个。本次新增 **138 个**，明确跳过已审的 `tests/consolidated_suites/web_and_media_contracts/protocol_target_matrix_contract.rs:64 override_is_closed_without_development_build_gate` 与 `:89 seven_ingress_formats_reach_both_targets_with_output_limits`。未修改、构建或运行。

除显式另写 `tests/...`，以下文件统一位于 `tests/consolidated_suites/web_and_media_contracts/`，行号均指测试函数定义。默认建议**保留**；同一矩阵可共享夹具，不合并掉各入口的独有断言。

**优先加强**：`flowmusic_managed_ingress_contract.rs:22–23` 是默认登记用例，直接修改对象存储进程级环境；同一聚合目标的 `flowmusic_live.rs:47–54`、`stitch_web_live.rs:156–157` 也修改对象存储环境（两者均 ignored）。建议隔离配置，不能凭静态证据宣称已经产生串扰。

### ChatGPT、Codex、Flow 与成熟阶段合同

**`chatgpt_catalog_key_import_contract.rs`**
- `:11 key_reuse_requires_grant_reseals_and_preserves_group_restrictions`：key 复用要求 grant、重新密封，保留账户组约束。
- `:92 catalog_requires_grant_and_rejects_overrides_wrong_accounts_and_bad_material_before_network`：目录先验证授权、覆盖字段、账户及材料，再允许网络。

**`chatgpt_web_stream_ingress_contract.rs`**
- `:206 web_stream_failures_reach_protocol_bridges_and_failure_audit`：Web 流失败经协议 bridge 传播并进入失败审计，不被成功终止掩盖。

**`codex_application_contract.rs` 与子文件**
- `:14 codex_compact_and_serial_websocket_preserve_governance`：compact 和串行 WebSocket 仍走既有治理。
- `tests/codex_application_contract/failures.rs:22 codex_ws_errors_ping_and_cancellation_refund`：错误、ping 与取消退款的会话生命周期。
- `tests/codex_application_contract/failures.rs:67 codex_ws_disconnect_during_upgrade_refunds_before_stream_handoff`：连接升级中断时在流交接前退款；保留与已建连取消的阶段区别。

**`flow_web_contract.rs`**
- `:15 flow_web_has_an_independent_http_only_preset_without_claimed_models`：独立 HTTP-only preset，不虚报模型。
- `:39 flow_web_public_media_ingress_never_submits_without_fresh_http_proof`：公开媒体请求没有新鲜 HTTP 证据就不提交生成。

**`flowmusic_live.rs`**
- `:19 flowmusic_live_music_once`：真实授权后的单次音乐生成。显式 ignored，需登录及 `GATEWAY_FLOWMUSIC_LIVE=1`、`FLOWMUSIC_LIVE_ALLOW_GENERATION` 开关；不默认运行，不记成已授权。

**`flowmusic_managed_ingress_contract.rs`**
- `:11 malformed_managed_session_fails_closed_on_normal_test_stack`：普通测试栈上的畸形托管会话 fail-closed；保合同，隔离进程环境。

**`flowmusic_music_ingress_contract.rs`**
- `:90 public_music_ingress_completes_one_http_generation`：公开入口恰完成一次 HTTP 生成，使用受控上游。
- `:95 accepted_music_stream_failure_does_not_resubmit_generation`：生成已接纳，流失败后不重提交。

**`gateway_mature_phases_contract.rs`**
- `:15 credential_model_health_blocks_permanent_credential_failures`：永久凭据错误阻断对应模型健康。
- `:32 credential_model_health_cools_rate_limits_but_does_not_permanently_block`：限流作冷却，不永久封禁。
- `:45 credential_model_health_ignores_client_request_failures`：客户端请求错误不污染凭据健康。
- `:60 credential_model_health_success_resets_to_active`：成功恢复 active。
- `:70 usage_aggregation_groups_by_user_credential_and_model`：用量按用户、凭据、模型聚合。
- `:95 dataset_cleaning_redacts_secret_like_values_recursively`：数据清洗递归屏蔽疑似秘密。
- `:116 dataset_sampling_is_stable_and_bounded`：采样既确定又有界。
- `:125 dataset_publish_requires_explicit_approval`：发布数据集要求明确批准。
- `:133 clean_dataset_row_keeps_provider_metadata_and_redacts_artifacts`：保 provider 元数据，对产物内容脱敏。

### Gemini Canvas、Web 会话与媒体

**`gemini_canvas_host_ingress_contract.rs`**
- `:53 browser_host_image_edits_survive_public_candidate_selection`：浏览器宿主的图像编辑经过公开候选选择后仍可用。
- `:72 legacy_program_edits_remain_unimplemented`：不把旧程序编辑错误提升为已实现。
- `:83 browser_host_existing_text_speech_and_image_surfaces_remain_routable`：已有文本、语音、图像入口保路由能力。
- `:102 browser_host_transcription_routes_to_generate_content_only`：该宿主的转写仅走 GenerateContent。
- `:131 ordinary_web_transcription_has_its_own_public_route`：普通 Web 转写保独立公开入口。

**`gemini_web_cookie_chain_contract.rs`**
- `:45 cookie_chain_text_uses_rotated_bootstrap_cookie`：文本请求下发轮换后的 bootstrap Cookie。
- `:64 cookie_chain_speech_keeps_seed_but_sends_rotated_cookie`：语音不破坏 seed，而本次请求用轮换值。
- `:94 cookie_chain_deleted_seed_is_not_resurrected`：删除的 seed 不会复活。
- `:105 cookie_chain_bootstrap_redirect_never_follows_or_generates`：bootstrap 重定向不跟随、不发生成请求。
- `:118 cookie_chain_bootstrap_body_limit_precedes_generation`：bootstrap 超限在生成前拒绝。
- `:132 cookie_chain_streaming_keeps_the_same_rotated_session`：流式路径继续沿用同一轮换会话。
- `:167 cookie_chain_shared_client_starts_each_invocation_from_its_own_seed`：共享 HTTP client 也按调用隔离各自 seed。

**`gemini_web_http_checkpoint_contract.rs`**
- `:20 checkpoint_child`：显式 ignored 的内部子入口，不是待授权外部测试。`tests/gemini_web_http_checkpoint_contract/child.rs:19–21` 由父进程启动当前测试二进制，传 `--exact`、`--ignored` 选中它；保留独立进程语义。
- `:25 http_checkpoint_survives_fresh_processes_for_text_stream_and_speech`：文本、流、语音的 checkpoint 能跨全新进程续接。
- `:41 http_checkpoint_auth_failure_blocks_same_seed_without_contacting_upstream`：记录过认证失败的同 seed 不再发上游。
- `:70 http_checkpoint_normal_failure_keeps_previous_committed_state`：普通失败保此前已提交状态。
- `:86 http_checkpoint_deletion_survives_restart_without_seed_resurrection`：删除跨重启不恢复旧 seed。
- `:99 http_checkpoint_save_failure_preserves_success_without_replay`：保存失败不把已完成生成重放，也不抹掉该次成功。
- `:111 http_checkpoint_invalid_configuration_stops_before_network_and_disabled_keeps_legacy`：错误配置网络前停止；禁用功能保旧行为。
- `:137 http_checkpoint_invalid_response_does_not_persist_bootstrap_or_post_cookie`：无效响应不提交 bootstrap 或后续 Cookie。

**`gemini_web_ingress_contract.rs`**
- `:126 public_web_transcription_reaches_its_owner_and_rejects_before_network`：公开转写抵达正确 owner，不合法请求在网络前拒绝。

**`gemini_web_media_ingress_contract.rs` 与子文件**
- `:69 default_web_media_selector_admits_only_implemented_operations`：默认选择器仅接纳已实现操作。
- `:114 default_web_media_bridge_is_request_local_and_preserves_identity_and_policy`：bridge 局限本次请求，保身份及运行策略。
- `:163 default_web_media_dispatch_reaches_policy_owner_before_network`：dispatch 先经过正确的策略 owner。
- `:197 default_web_media_does_not_bypass_invalid_call_flow_or_other_surfaces`：媒体分支不跳过非法 call flow，也不串产品入口。
- `tests/gemini_web_media_ingress_contract/http.rs:141 public_default_web_media_routes_keep_auth_and_execution_policy`：真实管理外的公开 Router 仍执行认证与执行策略；不把它当媒体上游实测。

**`gemini_web_speech_contract.rs` 与子文件**
- `:33 default_web_speech_exports_original_input_once_without_browser_state`：只发送一次原输入且无浏览器状态。
- `:63 default_web_speech_rejects_unsupported_options_before_bootstrap`：未支持设置在 bootstrap 前拒绝。
- `:93 default_web_speech_rejects_unbound_or_incomplete_audio_without_replay`：无绑定或不完整音频报错，不重放。
- `:118 default_web_speech_does_not_follow_redirects_or_replay_failures`：不跟随重定向，不重试失败生成。
- `:149 default_web_speech_requires_fresh_bootstrap_and_respects_explicit_disabled_http`：需要新鲜 bootstrap，显式禁 HTTP 优先。
- `:184 default_web_speech_bounds_response_and_rejects_format_relabeling`：限制响应用量，不接受重新标记格式来掩盖不一致。
- `tests/gemini_web_speech_contract/admission.rs:5 native_ogg_opus_and_default_format_roundtrip_without_transcoding`：原生 Ogg/Opus 和默认格式不需转码。
- `tests/gemini_web_speech_contract/admission.rs:30 strict_rpc_envelope_rejects_duplicates_wrong_lengths_and_asset_urls`：拒绝重复、长度不符、非预期资产 URL 的 RPC envelope。
- `tests/gemini_web_speech_contract/admission.rs:64 audio_admission_rejects_truncated_or_corrupted_containers`：拒截断或破损容器。
- `tests/gemini_web_speech_contract/admission.rs:95 unsupported_models_large_input_and_invalid_call_flow_never_bootstrap`：模型、尺寸和 call flow 的独立先验检查。
- `tests/gemini_web_speech_contract/http.rs:96 public_default_web_speech_keeps_auth_and_returns_exact_binary`：真实公开 Router 保认证并返回精确二进制。

**`image_edit_ingress_limits.rs`**
- `:135 image_edit_json_routes_use_configured_limit_instead_of_axum_default`：JSON 路由使用配置上限。
- `:159 image_edit_multipart_above_axum_default_reaches_semantic_validation`：multipart 大于 Axum 默认值仍能抵达语义校验。
- `:189 image_edit_configured_route_cap_remains_enforced_below_and_above_default`：配置上限无论低于或高于默认值仍生效。

说明：`tests/gemini_canvas_host_ingress_contract/documents.rs:14` 与 `tests/gemini_canvas_host_ingress_contract/transcription_transport.rs:13` 的真实 HTTP 用例经 `src/lib.rs:8` 挂载，不属于这个集成入口的 140 个；没有把物理路径位于 `tests/` 当成注册在集成二进制的证据。

### Luma、媒体错误与 opt-in 目标

**`luma_agents_console_contract.rs`** — 入口需 `line-lumalabs-agents-official-api`。
- `:25 luma_agents_management_add_keep_clear_obeys_grant_origin_revision_and_exact_models`：三种材料操作保 grant、origin、revision 和精确模型合同。
- `:166 luma_agents_management_rejects_erased_product_keep_before_validation_and_activation`：删产品标记的 keep 在验证及激活前拒绝。

**`luma_agents_local_contract.rs` 与子文件** — 同一 feature。
- `:56 luma_agents_local_tcp_preserves_identity_keep_clear_and_sqlite_without_generation`：本地 TCP 保身份、keep、clear 及 SQLite，且不生成。
- `tests/luma_agents_local_contract/browser_fixture.rs:8 luma_agents_local_ui_fixture`：显式 ignored，需新的专用 fixture 目录和独立浏览器会话；不计默认桌面验收。

**`luma_mcp_secret_contract.rs`**
- `:8 luma_mcp_redaction_and_keep_preserve_context_and_secret_separately`：上下文与秘密分别维护，脱敏和 keep 不丢上下文。
- `:30 luma_mcp_keep_cannot_rebind_client_redirect_expiry_or_product`：保留材料不可换 client、redirect、期限或产品。
- `:66 luma_mcp_context_is_never_inherited_from_a_database_parent`：数据库父级不传播 MCP 上下文。

**`media_worker_error_contract.rs`** — 需同时打开 `line-lumalabs-web-reverse-api`、`line-suno-web-reverse-api`、`line-udio-web-reverse-api`。
- `:125 every_dynamic_error_redacts_auth_material_and_preserves_classification`：各动态错误均脱敏且保持分类。
- `:136 controls_are_replaced_without_discarding_safe_words`：替换控制字符，不误删普通安全词语。
- `:146 unicode_details_and_composed_parse_messages_obey_the_final_character_budget`：Unicode 与组合错误也遵守最终字符预算。
- `:160 oversized_details_are_omitted_before_regex_processing`：先拒超大细节，再做正则处理。
- `:181 detail_admission_includes_exactly_sixteen_kibibytes`：准入含恰 16 KiB 的边界。
- `:199 spawn_errors_hide_local_paths_and_keep_the_safe_cause`：启动错误不暴露本地路径，保安全类别。
- `:221 http_error_publication_contains_only_sanitized_worker_details`：实际 HTTP 外送只含已脱敏 worker 细节。

**`perplexity_web_management_contract.rs`**
- `:24 perplexity_web_management_frontend_save_grant_cas_and_keep_binding`：合成前端保存贯穿 grant、CAS、keep 绑定。显式 ignored，需 `GATEWAY_SESSION_MATERIAL_FIXTURE_PATH`；不是普通管理 handler 的纯 Rust 合成请求。

**`protocol_target_live_contract.rs`**
- `:97 live_hy_seven_inputs_to_both_targets`：七种入口向两种目标的付费上游矩阵；需 `all(feature = "dev-protocol-override", debug_assertions)`、显式批准，读取 `GATEWAY_HY_PROBE_KEY`、`GATEWAY_TEST_KEY`、`GATEWAY_MATRIX_OUTPUT`，且显式 ignored。与之前已审离线矩阵分开。

### Provider 发现、Qwen 控制台及 Web 终止

**`provider_discovery_identity_contract.rs`**
- `:8 directory_and_openai_probes_use_codex_while_messages_uses_claude`：目录／OpenAI 探针与 Messages 使用各自客户端身份。

**`qwen_console_keep_consumers_contract.rs`**
- `:9 qwen_shared_key_cannot_gain_new_inherited_consumers_even_when_disabled`：禁用的新消费者也不能扩张共享 key 继承关系。
- `:24 qwen_only_credential_ownership_still_protects_a_generic_provider_key`：仅凭据上识别出产品仍保护 provider 层共享 key。
- `:42 qwen_private_key_ownership_uses_effective_credential_base_not_just_parent`：私有 key 绑定生效凭据 base，不只看父设置。
- `:54 qwen_new_account_with_explicit_key_is_not_a_shared_key_consumer_in_either_patch_order`：显式独立 key 在两种 patch 顺序下都不计共享消费者。
- `:78 qwen_dropping_override_cannot_borrow_a_kept_provider_key`：删除 override 不自动使旧共享 key 增加接受者。
- `:88 qwen_adding_override_cannot_hide_a_kept_private_keys_new_audience`：添加 override 不能隐藏已存私钥的受众变化。
- `:96 qwen_unchanged_private_override_and_new_unrelated_provider_do_not_broaden_the_key`：未变私有 override 或无关 provider 新增不误扩大既有秘密。
- `:113 qwen_non_key_secrets_cannot_be_kept_into_a_new_consumer_or_refresh_target`：非 key 秘密也绑定消费者和 refresh 目标。
- `:145 protected_new_consumer_cannot_clear_map_override_to_acquire_a_kept_generic_secret`：清字典覆盖不使新受保护消费者承接旧通用秘密。
- `:164 new_private_qwen_consumer_does_not_protect_unrelated_generic_material`：独立私有消费者不让无关材料被误认成受保护产品。
- `:188 qwen_effective_credential_departure_is_protected_without_parent_identity`：无父身份时，生效凭据脱离产品仍受保护。
- `:200 checked_owner_pair_does_not_skip_later_field_new_inheritance`：检查过身份配对也不能略掉后续字段新继承。
- `:222 private_key_replacement_does_not_authorize_inherited_provider_header_retargeting`：替换私人 key 不授权改向继承的 provider header。

**`qwen_console_management_contract.rs`**
- `:178 qwen_console_rejects_retargeted_keep_with_or_without_secret_grant`：有无 grant 均拒绝 keep 改目标。
- `:183 qwen_console_replacement_requires_exact_secret_grant_and_current_revision`：显式替换要精准授权、当前版本。

**`qwen_console_secret_contract.rs`**
- `:9 qwen_keep_rejects_provider_product_destination_and_execution_changes`：provider 产品、目标、执行模式改变时拒绝 keep。
- `:40 qwen_keep_binds_effective_credential_overrides_and_refresh_targets`：守的是实际生效 override 与刷新目标。
- `:64 qwen_identity_is_detected_by_preset_marker_or_effective_workspace_not_provider_id`：按 preset、标记或生效 workspace 识别产品，不凭普通 ID。
- `:101 qwen_keep_allows_metadata_stable_reordering_and_yaml_reload`：元数据、稳定重排、YAML 重载正控。
- `:142 qwen_explicit_replace_or_clear_can_change_audience_without_mutating_active`：显式替换或清除可生成新受众候选，不就地改 active。

**`qwen_parent_endpoint_management_contract.rs`**
- `:93 qwen_parent_default_edit_preserves_keys_catalog_overrides_and_cas_without_secret_grant`：纯父级默认端点编辑保材料、目录 override 与 CAS，且无需秘密 grant；不能与实际 secret 改向混为一类。

**`qwen_web_terminal_contract.rs`** — 需 `line-qwen-web-reverse`。
- `:34 qwen_web_partial_eof_is_not_success`：部分流 EOF 不成功。
- `:43 qwen_web_error_after_text_is_not_success`：已出文本后收到明确错误也不成功。
- `:54 qwen_web_malformed_tail_is_not_success`：尾端格式不合法不隐去失败。

### Reference routing、搜索、SSE 和 Stitch

**`tests/reference_routing/cooldown.rs`**
- `:10 upstream_explicit_retry_after_survives_send_and_durable_finalization`：显式等待提示经发送、持久结算保留。
- `:57 sticky_provider_does_not_promote_a_cooling_candidate`：sticky 不提升冷却候选。
- `:74 local_cooldown_writer_reader_and_candidate_contract`：本地冷却 writer/reader/候选联通。
- `:92 a_failed_candidate_keeps_its_hint_when_an_authorized_fallback_succeeds`：fallback 成功不抹失败候选自己的等待提示。

**`tests/reference_routing/health_policy.rs`**
- `:8 absent_hint_is_not_confused_with_the_retry_loops_default`：未给提示不被退避默认值冒充。
- `:24 zero_overflow_and_non_rate_limit_policies_are_preserved`：零、溢出和非限流状态各有独立策略。

**`tests/reference_routing/health_recovery.rs`**
- `:101 local_expected_health_cas_protects_failure_absence_aba_and_parallel_recovery`：健康 CAS 保住新失败、状态缺失、ABA 和并发恢复隔离。

**`tests/reference_routing/latency_queue.rs`**
- `:19 latency_breaks_only_equal_eligible_default_ties`：延迟仅打破具备准入资格的同级默认排序。
- `:121 latency_and_sticky_never_resurrect_breaker_or_exhausted_quota`：延迟和 sticky 均不能重新引入熔断或无额度候选。
- `:181 oversized_keys_are_rejected_and_effective_upstream_alias_is_used`：key 有界，以生效上游 alias 归因。

**`tests/reference_routing/latency_runtime.rs`**
- `:12 successful_buffered_sends_teach_the_real_route_stage`：成功 buffered 请求的样本实际进入路由阶段。

**`tests/reference_routing/latency_sampling.rs`**
- `:9 only_successfully_completed_nonempty_streams_teach_ttft`：只对完整非空成功流采 TTFT。
- `:51 interrupted_streams_do_not_teach_a_success`：中断不采成功样本。
- `:91 binary_success_uses_the_shared_dispatch_sample_exit`：成功二进制响应复用 dispatch 的样本出口。
- `:120 empty_stream_does_not_invent_a_ttft_sample`：空流不造 TTFT。

**`tests/reference_routing/pg.rs`**
- `:11 postgres_cooldown_writer_reader_and_candidate_contract`：真实 PG 的冷却写、读和候选合同，显式 ignored。`:12–25` 要求 `GATEWAY_REFERENCE_TEST_DATABASE_URL`、`GATEWAY_REFERENCE_TEST_RUN_ID`、loopback、非 5432 端口、`gateway_reference_fixture` 库及 guard；不计默认本地通过。

**`reference_stream_runtime_contract.rs`**
- `:87 clean_http_eof_is_not_a_successful_legacy_completion_or_a_replay`：无协议终态的正常 HTTP EOF 不计成功，也不重发。
- `:92 bom_prefixed_chat_stream_keeps_text_usage_and_success_tracking`：BOM 前缀不破坏文本、usage 和成功计量。

**`search_fetch_tools_contract.rs`**
- `:97 search_fetch_tools_public_api_and_exact_credential_probes`：公开搜索／抓取 API 与探针的精确凭据归属。
- `:205 search_fetch_tools_retired_public_balance_never_calls_upstream`：退役公开余额入口不调用上游。

**`search_tool_audit_attribution_contract.rs`**
- `:36 tool_alias_success_and_failure_count_concrete_operation_once`：alias 成败都只记一次真实 operation。
- `:142 tool_alias_fallback_keeps_one_winning_model_and_account_total`：fallback 只把用量归到实际获胜模型和账户。

**`smart_routing_contract.rs`**
- `:5 four_tiers_have_non_overlapping_boundaries`：四档边界不重叠。
- `:22 policy_requires_a_complete_permutation`：策略顺序是完整排列，不接受缺项、重复。
- `:34 sticky_is_last_attempt_not_last_success_and_does_not_leak_sessions`：sticky 记最后 attempt，不是最后成功，且隔离会话。
- `:50 failures_reduce_only_the_affected_provider_model_and_success_recovers_gradually`：故障只降被影响的 provider/model，成功渐进恢复。
- `:62 exhausted_request_releases_sticky_but_intermediate_failure_does_not`：请求耗尽才释放 sticky，中间失败保留。
- `:77 late_failure_does_not_clear_newer_attempt_to_same_provider`：迟到失败不清同 provider 的新 attempt。
- `:96 sticky_account_changes_only_at_send_start_and_keeps_the_request_fence`：账户 sticky 在真正开始发送时变化，保请求 fence。

**`sse_typed_pipeline_contract.rs`**
- `:119 responses_stream_is_wired_through_typed_translation_and_observation`：Responses 真实 pipeline 接上 typed 翻译和观察。
- `:131 messages_stream_is_wired_through_typed_translation_and_observation`：Messages 的独立 pipeline 接线。
- `:143 completions_stream_is_wired_through_typed_translation_and_observation`：Completions 的独立 pipeline 接线。
- `:155 gemini_stream_preserves_real_http_usage_and_exactly_once_tracking`：实际 HTTP 夹具跑 Gemini usage，观察仅一次；不是 Gemini 实网。

**`stitch_web_contract.rs`**
- `:17 stitch_web_has_an_independent_native_http_preset_not_gemini_or_flow`：Stitch 有独立原生 HTTP preset，不混 Gemini 或 Flow。
- `:34 stitch_web_public_chat_ingress_reaches_its_owner_and_never_falls_back_to_a_browser`：公开 Chat 到正确 owner，不回退浏览器。

**`stitch_web_live.rs`**
- `:125 stitch_web_live_public_chat_once`：一条真实 Stitch 生成，需要明确批准、活的内存登录 bridge；显式 ignored。`:145–157` 还依赖 `STITCH_LIVE_ALLOW_GENERATION`、`STITCH_LIVE_ROOT` 并配置本地对象存储；未执行。

### 入口收口与续点

`tests/suite_web_and_media_contracts.rs` 已到末尾。基线 `HEAD:tests` 根目录只见此前已覆盖的 10 个集成测试入口，`Test-Path tests/suite_support_contracts.rs` 为 `False`，基线整仓也无 `suite_support_contracts` 的文件或注册命中。因此**没有可接着审的同名集成入口**；`tests/support/mod.rs` 等是被具体套件挂载的夹具，不能按名字另计一个 suite。若继续盘点库级合同，可从 `src/lib.rs:8` 实际注册的两个 Canvas HTTP 合同核对是否已有人审；本批没有把库级用例混入这 138 个。

## 记录 104

根库以外的 Rust 清单共 **1,567 项**：十个集成入口 1,407 项，根 bin 7 项，`gateway-core` 143 项，`gateway-provider-kit` 10 项。既有回执具名覆盖 1,400 项；初始余集 **167 项**，本轮已静态补读。未运行测试、构建或修改文件。

### 既有回执对账

按 `target/test-audit/rust-workspace-baseline.json` 的 `rust-suites.*.testcases` 键对照 `recovered-agent-reviews.json` 数组索引 `2,5,14,18,22,28,33,41,46,52,57,64,66,72` 的逐例正文。十个集成入口的末级函数名没有重名；除 `suite_routing_and_console` 外，其余入口全部具名覆盖。`gemini_web_disabled_execution_contract` 在实际清单中为 **0 项**，不能计作已执行或通过。索引 `24` 提到 Redis Rust 目标，但审的是 Python 调用方，不抵扣 Rust 用例。

### 集成入口初始余集：7 项

`tests/console_model_recovery/outcomes.rs` 下六项均属 `console_model_recovery_contract::outcomes`：

| 入口 | 实际断言 |
|---|---|
| `:15 missing_initial_health_row_does_not_override_concurrent_failure` | 初始无健康行，探测期间产生新失败；回复仍 `passed`，标 `stale_health`，保留一条 `cooling`、失败次数 1。 |
| `:38 generated_reply_preserves_model_hard_block` | 已有 401 硬封锁时，成功回复为 `passed` / `protected`，唯一状态行仍 `blocked`。 |
| `:63 failed_generation_records_only_the_exact_routing_identity` | 429 为 `failed` / `failure_recorded`；目标候选获得冷却且失败次数 1。没有检查其他身份未受影响。 |
| `:82 late_probe_failure_cannot_downgrade_a_new_hard_block` | 探测期间新增硬封锁；晚到的 429 为 `failed` / `stale_health`，持久状态仍 `blocked`。 |
| `:112 storage_failure_does_not_turn_a_real_reply_into_confirmed_recovery` | 探测途中令模型存储不可用；回复仍 `passed`，恢复标为 `storage_failed`。 |
| `:130 test_plan_keeps_recovery_per_case_and_does_not_claim_a_plan_wide_reset` | HTTP 200，结果 `passed`；结果顶层无 `healthRecovery`，仅用例内为 `applied`。 |

第七项是 `tests/consolidated_suites/routing_and_console/console_redis_live_contract.rs:29` 的 `console_redis_live_contract::real_redis_runtime_commit_and_replica_reconcile`。它显式 `#[ignore]`，要求随机命名空间和非默认端口上的 loopback Redis；直接读回 Redis 活动版本、文档与版本元数据，验证旧配置副本协调后获得新版本、Redis 来源及 `answer → new-model`。本轮未连接 Redis。

### 根 bin / provider kit：17 项

- **根 bin 7 项**：`src/local_installation/object_defaults.rs:49` 完整显式本地对象配置时只留下三个 `GATEWAY_` 默认项；`:57` 五种不完整或不匹配的选择都保留完整隔离默认值。`src/main.rs:253` 区分服务器与桌面默认栈；`:266` 核桌面 worker 上限、服务端不强制、显式覆盖、两种阻塞池默认；`:291` 接受 8 MiB；`:299` 拒绝非数字；`:306` 拒绝低于下限。
- **`gateway-provider-kit` 10 项**：`src/search.rs:112` 显式字段优先并剥离 Gateway 控制项；`:125` 单 HTTPS 目标、拒绝歧义和不安全输入；`:142` 查询仅收标量且研究 ID 去空白。`src/tests.rs:33` 精确 HTTPS origin、模型 URL 与拒绝矩阵；`:63` preset 查找与能力声明；`:72` CRLF、注释、分块、超限和合并 80 帧；`:119` 碎片/EOF 的首部 BOM、非首部 BOM 与字节上限；`:148` 四分隔符、七种分块、精确 1,024 字节；`:168` 容量限制与完成/错误后的释放；`:203` OpenCode Console/Go 独立 origin、路径及 key 形状。

### `gateway-core`：143 项

以下路径相对于 `crates/gateway-core/src/`，行号为测试定义：

| 文件 | 项数 | 覆盖 |
|---|---:|---|
| `balance.rs:96–170` | 10 | 不可用优先归零，降权系数，低余额/健康/缺失比例与零权重，JSON 回读和 `null`。 |
| `concurrency/aimd.rs:365–490`、`aimd_race_tests.rs:28–101` | 16 | 初始快照、领还许可、两个失败系数、上下界、成功阈值及重置、收缩和释放、异步领还、guard 逆序释放；另核排队不超借、并发反馈不漂移、取消等待不泄漏容量。 |
| `concurrency/registry.rs:110–161` | 6 | 同一 provider 共用实例、不同 provider 隔离、去重计数、集合快照、控制器状态、`Send + Sync`。 |
| `credential_runtime.rs:174–211` | 4 | 默认 Cookie 契约、ensure URL/超时/窗口、缺到期时间预检、未临期跳过。 |
| `error/admission_rejection.rs:31–68` | 4 | 窄范围 IP 拒绝、仅凭 code 不重放、明文证据保留、专用余额与 Cloudflare 52x fallback。 |
| `error/capability_rejection.rs:230–271`、`error/channel_unavailable.rs:117` | 4 | JSON/SSE 图片工具拒绝、英文/中文正例及误分类负例；只有结构化分销拒绝触发对应冷却分类。 |
| `error/retry_after/tests.rs:18–185` | 9 | 秒/毫秒、头优先级、HTTP 日期形态和向上取整、缺失/畸形/重复、溢出与小数、body 字段优先、header 不改错误归属或鉴权资格。 |
| `error/tests.rs:7–418` | 32 | 配额与限流隔离、脱敏和长度、kind/status/keyword 矩阵、错误构造器、401/429/500 分类和缺省、异常认证码、builder 字段、fallback 序列化。 |
| `filter/chain.rs:183–311`、`filter/filters.rs:290–420` | 25 | 禁用、通过、警告、阻断、默认链、低级匹配；关键词大小写/多命中、PII 检测和脱敏、regex、等级顺序。两条薄断言见下。 |
| `gateway_api_key.rs:247–315` | 5 | `neuro_` 同实现回环、错项目拒绝、`new_api_` 兼容、`nl_tk_` 与旧 `nl_bundle_`。`:247` 不是独立 TypeScript 互操作实测。 |
| `provider_failure.rs:303–353` | 5 | 明确无效 key 优先于通用 404；IP 封锁与分销无渠道的作用域；过期 token 与泛化 401 不永久封禁。 |
| `provider_identity/tests.rs:15–84` | 6 | 容量回收、仅授权双向扩展、顺序/大小写、拒绝歧义和非法 ID、规模边界、只选一个已发布名字。 |
| `retry.rs:240–582` | 17 | 六种重试资格、三种退避行为、四种执行结果、重试前 admission、拒绝时失败关闭、逐次观测、默认策略。 |

**可行动候选：**

- `filter/chain.rs:254–258` 只读取 `u64`，没有断言；`:264–282` 名称宣称首个 blocker 后停扫，但仅断言 `Block`，未观察第二个 filter 是否调用。
- `gateway-provider-kit/src/tests.rs:190–196` 仅在有输出时断言 `"next"`，零输出也能过。累计输出可精确检查收到一帧。
- `tests/console_model_recovery/outcomes.rs:63–78` 可补相邻路由身份的负对照；`gateway-core/src/retry.rs:431–451` 宣称返回最后一个错误，但各次使用同样的错误，仅核 `is_err()` 和调用次数，可让每次错误带不同标识后断言最后一个。

## 记录 109

**默认 nextest 清单不能代表裁剪构建、doctest 或独立 Cargo manifest 的测试全集。** 本轮仅核源码、清单和 CI；未执行 Cargo、未改文件。

### 裁剪注册点

- `tests/gemini_web_disabled_execution_contract.rs:2–5,13–14`：只有 `line-gemini-web-reverse` **和** `line-gemini-canvas-program` 都关闭时，才注册 `disabled_gemini_execution_entrypoints_refuse_without_network`。四个执行入口分别断言 `gateway_provider_line_compiled_out`，随后断言 loopback 代理没有接受连接（`:15–81`）。两个 feature 都在 `runtime-defaults`（`Cargo.toml:45–57`），因此默认清单该目标是 **0 项**，不是跳过或通过。独立验证命令：
  ```powershell
  cargo test --locked --no-default-features --test gemini_web_disabled_execution_contract disabled_gemini_execution_entrypoints_refuse_without_network
  ```
  未在 CI 找到该目标的专门调用。Windows 线路 CI 使用 `-LibOnly -CompileOnce`（`.github/workflows/ci.yml:110–130`，`tools/run-gateway-line-libtest.py:132–135`），Linux 定向线路只 `cargo check --lib --locked --no-default-features --features "$LINE_FEATURES"`（`.github/workflows/ci.yml:151–163`），两者均不运行这个集成入口。
- `tests/consolidated_suites/web_and_media_contracts/protocol_target_matrix_contract.rs:63–87`：`override_is_closed_without_development_build_gate` 在 `not(all(feature = "dev-protocol-override", debug_assertions))` 注册；`seven_ingress_formats_reach_both_targets_with_output_limits` 只在反向条件注册。定向命令是 `cargo test --locked --test suite_web_and_media_contracts --features dev-protocol-override seven_ingress_formats_reach_both_targets_with_output_limits`，不要加 `--release`。同 profile 还注册 `protocol_target_live_contract::live_hy_seven_inputs_to_both_targets`（`tests/suite_web_and_media_contracts.rs:50–52`），但它显式 `#[ignore]`，要求用户许可和真实凭证（`protocol_target_live_contract.rs:95–101`），不能算合成矩阵的一部分。
- **其他默认未登记的 feature 反向分支，按 `--test` 目标归属：**
  - `suite_auth_and_billing`：`kiro_oauth_runtime_contract::kiro_oauth_runtime_compiled_out_rejects_a_registered_configuration`（该模块 `:107–109`）；同模块默认侧五例在 `:23–88`。
  - `suite_bedrock_and_cloud_contracts`：`kiro_console_admission_contract::compiled_out_kiro_management_rejects_valid_create_without_network`（`:92–94`）。
  - `suite_console_probes_and_catalogs`：`console_qwen_catalog_contract::qwen_catalog_compiled_out_never_becomes_a_generic_directory`（`:107–108`）。
  - `suite_provider_contracts`：`grok_web_typed_contract::grok_web_typed_disabled_line_never_falls_back_to_legacy_transport`（`:29–30`）、`perplexity_web_feature_contract::perplexity_web_feature_disabled_dispatcher_refuses_without_contacting_a_loopback_trap`（`:28–30`）、`qwen_web_typed_contract::qwen_web_typed_disabled_line_does_not_fall_back_to_legacy_transport`（`:18–20`）、`qwen_workspace_config_contract::qwen_workspace_compiled_out_preset_cannot_create_a_generic_fallback`（`:221–223`）。
  - `suite_runtime_and_storage`：`qwen_workspace_runtime_contract::{qwen_workspace_disabled_never_falls_back_to_generic_openai,qwen_workspace_api_off_also_keeps_coding_plan_planners_compiled_out}`（`:166–183`）。
  - 上述文件在 `tests/consolidated_suites/<对应 suite 去掉 suite_>/` 下。裁剪以 `cargo test --locked --no-default-features --test <suite> <完整函数过滤词>` 为命令形状；除 Gemini 独立目标外，未验证整个聚合 suite 在全关 feature 时是否能编译，不能把命令形状记作实测通过。
- **整模块和平台条件也会改变注册数**：`tests/suite_bedrock_and_cloud_contracts.rs:4–80` 对 Accio、CPA transport、Bedrock family、Kiro 和 Vertex 分模块；`tests/suite_console_probes_and_catalogs.rs:2–81` 对 Accio、DIM、Perplexity Search、Together 分模块；`tests/suite_routing_and_console.rs:66–75` 分别按 `management-ui` 和 `windows` 挂载 `console_ui_assets_contract`、`cursor_official_fixed`；`tests/suite_web_and_media_contracts.rs:33–67` 另按 Luma Agents、Qwen Web feature 挂载。平台函数例见 `tests/consolidated_suites/routing_and_console/console_config_contract.rs:186–350`、`tests/consolidated_suites/runtime_and_storage/provider_credential_folder_sync_deletion.rs:50–167`。本轮没有重新对根库数千个 `cfg` 分支逐例计数。

### Doctest

- 对跟踪的 Rust 源码检索直接文档围栏、块文档和 `#[doc = ...]`，只找到两个围栏。`crates/gateway-core/src/retry.rs:129–135` 是 **`rust,ignore`**：属于 rustdoc 的忽略示例，不是默认编译或执行通过的测试。`src/protocol/grok/line.rs:32–34` 是 **`json`**：只是文档示例，不是 Rust doctest。未找到可执行的直接 Rust 文档围栏；没有跑 rustdoc 来验证实际清单。
- Windows/Linux full CI 的确单独跑 `cargo test --doc --locked -- --test-threads=1`（`.github/workflows/ci.yml:409–411,608–610`，Linux 另设 `CARGO_BUILD_JOBS=1`）。它**没有** `--workspace`；依据 `Cargo.toml:11–14` 的 `default-members = ["."]`，此次选根 `gateway` 包的 `neuro_gateway` lib，不覆盖 `gateway-core` 的忽略示例。整个 workspace 的 doctest 清单核验入口是 `cargo test --locked --workspace --doc -- --list`，本轮未执行。

### 根 Workspace 外的 manifest

`Cargo.toml:16–28` 明确排除以下十个 manifest。表内数字只数跟踪源码中直接出现的 `#[test]` / `#[tokio::test]`，**不是 Cargo 注册数**；不把宏、条件、build 生成源或不可达测试算作已核验：

| `Cargo.toml` 所在目录 | 包 / 静态结果 |
|---|---|
| `apps/desktop/src-tauri` | `gateway-ui`，lib `neuro_gateway_ui_lib`（`:2,9–10`），自身 `[workspace]`（`:26`）；59 处直接登记，含 Windows 专属 `src/tray_popup/windows/tests.rs`。根 CI 只对该 manifest `cargo check --locked --manifest-path apps/desktop/src-tauri/Cargo.toml`（`.github/workflows/ci.yml:423,622`）。 |
| `crates/cpa-claude-profile` | `gateway-cpa-claude-profile`，21 处直接登记。 |
| `crates/cpa-http-transport` | `gateway-cpa-http-transport`，24 处；文档已有 `cargo test --manifest-path crates/cpa-http-transport/Cargo.toml --locked --offline`（`docs/antigravity-oauth.md:26`）。 |
| `crates/cpa-tls-profile` | `gateway-cpa-tls-profile`，4 处。 |
| `crates/gateway-copilot-runtime` | `gateway-copilot-runtime`，lib 2 处；`catalog` 2、`owned_runtime` 3、`text` 4 均是独立集成目标且文件首行 `#![cfg(feature = "test-fixture")]`；`synthetic-runtime` bin 同样要求该 feature（manifest `:10–11,22–25`）。入口：`cargo test --locked --manifest-path crates/gateway-copilot-runtime/Cargo.toml --features test-fixture`。 |
| `crates/gateway-local-data` | `gateway-local-data`，自身 `[workspace]`（`:8`），lib 12 处及 `paths`、`startup` 各 3 处；定向脚本确实切换 `--manifest-path crates/gateway-local-data/Cargo.toml`（`tools/gateway-fast-dev.ps1:154`）。 |
| `crates/http2-go-compat` | 包名 `http2`；自有 compat 5 处，另 `src/lib.rs:9–13` 包含从锁定上游归档展开的源（`build.rs:16–52,174`），没有把可见的 5 处当作其全集。 |
| `crates/cpa-bssl-build`、`crates/cpa-bssl-sys`、`crates/gateway-embedded-ui`、`crates/gateway-sqlx` | 包名依次为 `gateway-cpa-bssl-build`、`rama-boring-sys`、`gateway-embedded-ui`、`gateway-sqlx`；未找到直接测试属性，不等于有实测的零注册清单。 |

表最后一行包含四个目录，因此**实际排除项为 11 个**（桌面 1 个、`crates/` 下 10 个；以 `Cargo.toml:16–28` 的逐项清单为准）。
