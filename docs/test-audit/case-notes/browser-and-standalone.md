# browser-and-standalone：用例断言索引

未标记改动的契约默认保留。这里记录静态审阅的实际断言和改进候选；最终采用的改动与运行状态见上一级台账。局部旧行号按审阅基线定位，不能据此认定候选已落盘或用例已在运行环境执行。

## 记录 1

完成 Playwright 分片：`git ls-files apps/desktop/e2e` 确认 6 个跟踪的 `.spec.ts`，逐条审完 **8 个独立用例，无剩余**。在 `apps/desktop` 执行 `node node_modules/@playwright/test/cli.js test --list` 成功，实际注册 16 个项目实例（`desktop-chromium`、`mobile-chromium` 各 8）。未运行浏览器或 live runner，无文件改动。

| 用例（相对 `apps/desktop/e2e/`） | 证据与建议 |
|---|---|
| `console.spec.ts:5` — `bootstraps the administrator flow in a real browser` | **保留**。`BootstrapPage.tsx:33–46` 确认两次密钥并调用会话提交，`:63` 为实际标题；用例验证 bootstrap → verify → 导航出现。`ManagementSessionProvider.test.tsx:136–150,190` 有视图状态重叠，但此处覆盖浏览器跨层接线。标题的 real browser 不代表真实后端：`:6` 安装 mocks。 |
| `console.spec.ts:22` — `opens the current settings workspace after management login` | **保留**。`BrowserConsoleApp.tsx:145–156` 接线导航与设置标题区，`SettingsNavigation.tsx:52` 注册设置标签页，`GeneralAppearanceSettings.tsx:26–30` 渲染主题。`AppShell.test.tsx:99`、`BrowserConsoleApp.shell.test.tsx:96` 覆盖组件呈现；此处仅留登录后从辅助导航进入设置的短烟测。 |
| `console.credentials.spec.ts:12` — `opens provider pool settings from the credential table and restores focus` | **更新**。`CredentialPoolParentRow.tsx:218` 是父行；`ProviderStorageConnectionDialog.tsx:45–62,89–99` 负责存储/归档协议及校验，`providerStorageConnection.ts:46` 明确拒绝未经同意的明文 HTTP。保留真实浏览器的 Enter/Space、两层取消/Escape 焦点恢复。`:74` 对初始为 `null` 的 `lastCommitRequest` 轮询可立即成功，不能排除延迟误提交；`useConsoleDraftPersistence.ts:176–190` 的实际去抖是 **1200 ms**。 |
| `console.credentials.spec.ts:80` — `bounds provider rows, preserves expansion across pages and finds providers outside the current page` | **保留**。`CredentialDirectory.tsx:31,125–159` 实现 24 行分页、先全量过滤再切页、按 provider ID 保存展开集；49 行夹具实际验证 `24/24/1`、跨页搜索和清空后展开恢复。`:141` 的即时无写入断言有与上条相同的观测窗口弱点，可顺带修，但不影响分页主断言。 |
| `console.model-pool.spec.ts:4` — `reorders model channels with the keyboard and persists the new routing order` | **保留**。`ModelPoolChildRows.tsx:136–141` 调用 `onMoveProvider`；`ModelPoolWorkspace.test.tsx:155–159` 只验证回调，浏览器用例 `:47–56` 还验证可访问顺序、焦点、以及 PUT 文档中的 `provider_ids: ["second", "first"]`。这里验证的是提交到 mock，不是真实落盘。 |
| `console.provider-settings.spec.ts:8` — `validates pool bounds, keeps secrets out of cancelled drafts and copies complete endpoints` | **更新**。`ProviderRefillCard.tsx:89,322–333` 对应边界校验和两条端点；`:53–61` 的溢出及完整复制是浏览器特有覆盖，但剪贴板按 `:32–35` 为 stub。`:104` 只检查最后一次 PUT，而 `console.e2e.mocks.ts:225–227` 覆盖同一字段；因此中途错误发送的秘密可能被后续本地路径保存掩盖。需采集完整 PUT 序列并覆盖去抖窗口。`:51` 同样不能单独证明无延迟提交。 |
| `console.live.spec.ts:68` — `persists browser provider and model changes, routes a fixture request and reapplies the archived configuration` | **保留隔离运行**。`:98–157` 将 UI 配置、真实 loopback Chat、版本归档读回/重应用和最终模型目录串起来；`src/http/router/management_config.rs:186,435–439` 为实际管理端点。Rust 合同测试覆盖部分 PUT/路由，但没有这条真实浏览器跨层链。`:71` 未设置 `GATEWAY_LIVE_DISPOSABLE_FIXTURE=1` 会跳过，`:24–30,72–83` 强制独立 loopback origin；专用 runner `tools/run-gateway-console-live-e2e.ps1:276–302` 设置开关并串行执行两个 live specs。 |
| `console.refresh.live.spec.ts:4` — `refresh discards an entitlement pool edit without committing to the live runtime` | **保留隔离运行**。`BrowserConsoleApp.tsx:167–183` 将该工作区的刷新交给 route refresh；测试 `:11–17,31–50` 观察并阻断 PUT、冻结计时发起刷新、检查实际 GET/ETag 与 UI 恢复，然后推进 1500 ms 证零 PUT，超过生产 1200 ms 去抖。`:7` 同样默认跳过；只证明该浏览器未发提交，不能当作通用代理写入审计。 |

两条 live 用例在未开启专用 runner 的双项目执行中合计会跳过 4 个实例；本轮只验证注册，未观测运行结果。确认的问题是上述**断言可漏检**，不是已复现的产品泄漏。定向验证应先运行修正后的两个 mocked specs（两个 Chromium 项目），再通过仓库隔离 runner 验两条 live specs；不针对日用实例执行。

## 记录 54

本轮逐例收口 **94 个登记实例：独立 Tauri Cargo 59 条、品牌图标 Node 3 条、8 份 Python 夹具测试 32 条**。建议 87 条保留、7 条改、无退役候选。全程只读，未运行测试、构建、浏览器或真实上游。

## 独立 Tauri Cargo：23 文件／59 条

路径相对 `apps/desktop/src-tauri/src/`，行号指测试登记或函数。除标注「改」外均建议保留。查到 **7 条仅 Windows 编译进入**：授权 launcher 三条、进程树一条、电源 worker 一条、Windows tray 两条；另有同一测试内部的跨平台分支。未见显式 `#[ignore]`。源码数不等同于任一 runner 的实际发现数或通过数。

| 文件 | 逐例合同 |
|---|---|
| `connection/authorization_browser_cursor.rs`（2） | `:61` Cursor 正例走 native 总 allowlist，完整 URL 为单个 argv，同时验证允许的 Cursor 入口；`:77` 拒绝不可信 origin/path、秘密参数与歧义参数。 |
| `connection/authorization_browser_lobster.rs`（1） | `:76` 只接受固定 hash 登录与本机回调；分别拒绝非规范回调和不合规登录地址。 |
| `connection/authorization_browser_tests.rs`（11） | `:7` Luma 仅接受 MCP 授权端点；`:26` NAccount 区分官方认证域的授权／账户／登出和账号中心首页，拒绝旧域、错误 path、伪主机及泄密 URL；`:52` Nous 固定 HTTPS device origin，保持原 URL 参数并拒绝端口、凭据、片段和超长值；`:76` OpenAI 精确 HTTPS 授权路径，接受默认 443，拒绝路径编码替代及非 HTTP 方案；`:100` 阻止重叠 launcher，停止移除 worker，退出后不接受新任务；`:117` Antigravity 只开放官方 Google 授权入口；`:134` FreeBuff 只开放审批 origin，保留原 URL 参数并拒绝非允许或超长地址；`:165` URL 作为单个 argv，Windows 额外锁定 `rundll32.exe` 和 `url.dll,FileProtocolHandler`，其他平台仅核 argv 数与末项；`:191` **Windows**，真实 PowerShell 退出 0/7 分别获成功／失败；`:207` **Windows，改**：返回 `false` 且不足 5 秒也可能是 spawn 失败，且不证明进程已回收，宜确认子进程已启动并在返回后消失；`:219` **Windows，改**：以 `sleep(200 ms)` 猜已进入 live launcher，且 worker 内断言的 panic 会被 `stop()` 的 `let _ = worker.join()` 吞掉（`authorization_browser.rs:123–129`）；宜用启动握手并在测试线程接收取消结果。 |
| `connection/chrome.rs`（1） | `:139` 固定窗口动作允许集，非预期 URL 不能映射为动作。 |
| `connection/idle_reaper.rs`（1） | `:332` arm / cancel 推进代次，旧代次永远不能回收，新代次只在未取消时有效。 |
| `connection/local.rs`（2） | `:167` 真实占用 loopback 端口时报告原地址，不静默换端口；`:180` 首次运行保留已有 routes，使用隔离 SQLite／数据路径，不在包内写 routes，也不注入外部 DB/Redis。 |
| `connection/panel.rs`（3） | `:332` 文档 close 是不可被布局突发覆盖的队列屏障；`:342` 只在仍隐藏且序号匹配时回收，较新请求使旧 reap 失效；`:361` readiness 只揭示当前可显示内容，不复活隐藏、旧代次或有待处理动作的内容。 |
| `connection/panel_request.rs`（3） | `:76` 仅已知分类和展示元数据可解析，拒绝额外字段；`:102` 几何变化保留表单内容身份，分类变化不保留；`:113` 拒绝含歧义或非本地导航，裁剪到 `790×540`，过小容器不产生 bounds。 |
| `connection/presentation.rs`（3） | `:90` 只接受当前 console label 与 origin 的 show/hide；`:111` 缺失或 `null` origin、非空正文、非 GET 均拒绝；`:133` 拒绝额外字段、错误路径与方案。 |
| `connection/settings.rs`（3） | `:104` 旧设置无端口可读并用默认端口，非法端口拒绝；`:119` 规范化服务地址和 `/ui/`，拒绝携带秘密等不允许的 URL；`:140` 保存本地时剔除未使用远程草稿，远端写规范化 origin，失败不破坏确认配置。 |
| `connection/window.rs`（2） | `:279` **改**：只测 `is_current_console`：同端口 `/ui/` 及带 query/hash 子页可复用，邻近路径和异端口不可复用；不直接证明原生窗口 `reopen` 后未重载。标题宜收窄；`:295` `backend→network`、`desktop→appearance`、`about→about`，`diagnostics` 无该映射。 |
| `desktop_settings.rs`（3） | `:142` 默认退出、关闭防休眠，日志保留天数及限额为 0；`:151` 拒绝不支持的取值和携带 token 的配置；`:166` 保存／加载 round-trip，损坏文档不改写，超大输入明确报错；不证明断电场景的原子性。 |
| `logs.rs`（3） | `:243` 限定日志尾部为三行并脱敏 runtime secrets；`:261` 畸形 URL 状日志仍清理两个秘密；`:270` **改**：已验证 header、Cookie、JSON 密文不出现，但可被「整行清空」轻易满足；宜同时保留非敏感日志上下文并断言脱敏标记。 |
| `logs/rotation.rs`（1） | `:67` 保留 active、真实锁定文件和外来文件，约束文件数量；101 MiB 锁文件释放后可被移除，单独证明超量文件最终可回收。不是所有文件系统锁语义的证据。 |
| `process/tests.rs`（8） | `:24` 子进程环境包含 role、管理 token、解析 routes；`:45` 空的可选配置明确移除继承环境，保留指定覆盖；`:81` drain 请求同时有 management 与 drain 头；`:108` 实际非零子进程退出映射为 `exited`，不是 graceful，Windows 用 `cmd`、其他平台用 `sh`；`:125` standalone 有本地 routes 时 Redis 预检失败不阻断；`:185` standalone 无本地 routes 时 Redis 不可达阻断；`:249` worker 有 routes 也不能绕过 Redis 要求；`:312` **Windows**，按真实 PID 确认 grandchild 原本存在，终止进程树后不在。 |
| `profile/tests.rs`（3） | `:14` profile 序列化 role/token，包相对 routes 按解析工作目录定位；`:55` dev 布局从主 Gateway target 定位无头程序；`:91` devtest 布局优先 devtest 无头程序而非旧 release。 |
| `sleep_prevention.rs`（2） | `:116` **Windows**，owned worker 应用 System/Display/Off，停止后 handle 清空且可再次 stop；`:126` 三种 Win32 flags 精确为 `0x80000000/01/03`，没有 away mode，非法 enum 字符串拒绝。 |
| `startup_arguments.rs`（1） | `:49` **改**：实际断言带空格数据路径的 autostart 参数、绝对路径解析及相对／缺参拒绝；没调用应用环境变量的入口（写入点 `:40`），不能宣称断言了进程环境不变。宜收窄为纯参数合同。 |
| `state.rs`（1） | `:59` 真实 loopback fixture 收到授权 drain，实际子进程写下 `graceful` marker；不是打包 Gateway 进程。 |
| `tray_popup.rs`（1） | `:179` 锚点在主屏两侧及负坐标时按工作区裁剪。 |
| `tray_popup/windows/tests.rs`（2） | `:12` **Windows**，菜单反映 locale、实际 autostart 开关及未知态禁用；`:26` **Windows**，真实 HWND、合成鼠标消息，根／子菜单均不激活、不抢 foreground，选择语言回传并销毁两个窗口。该条依赖 Windows 桌面环境，不是实体任务栏点按测试；等待窗口明确有超时，未见条件跳过。 |
| `updates/model.rs`（1） | `:144` 版本数字排序、非法版本拒绝及偏好依赖约束。 |
| `updates/releases.rs`（1） | `:128` 选择更高合法版本及配套校验资产，拒绝降级和外部资产地址；输入为合成 release JSON，不表示联网查询或安装通过。 |

## 品牌图标 Node：3 条

`apps/desktop/scripts/render-brand-icons.test.mjs`：

- `:73` **已改**：纯 ICO 用例保留帧偏移、首帧 256 和完整帧列表断言；浏览器页仅由后两个图像用例按需启动。三例通过，并在指定不存在的浏览器目录时单独通过纯 ICO 用例；不把它当成 Windows 实际图标渲染。
- `:80` **保留**：逐个 ICO DPI 帧在 Chromium 解码，验证尺寸、透明角、过半透明背景、两色标志笔画、无深色底板（`:54–70`）。
- `:84` **保留**：512px PNG 满足同一透明度合同，并与当前 SVG 按生成器同样的 DOM 截图路径比较 SHA-256（`:87–96`）。这是同渲染路径的制品一致性，不是跨渲染器视觉等价。未见显式 skip。

## Packaged-provider Python：8 文件／32 条

路径相对 `tools/packaged-provider-fixture/`。`subTest` 和内部循环不另计。全量适用 unittest discovery；仅 `test_commandcode_hosted.py:67`、`test_sap_stored_stream.py:106`、`test_sensenova.py:176` 明确有 `unittest.main()`，直接运行其余文件而以退出 0 计过属于假绿。未见 `skipTest`／`@unittest.skip`。这些测试验证夹具自身及局部 loopback 交互，不能替代另行启动真实 package 的 `run_*.py` 验收。

| 文件 | 逐例合同 |
|---|---|
| `test_commandcode_hosted.py`（2） | `:17` 固定模型目录声明的原生 endpoint 与面向 alias 的公开回执校验；`:26` 合成 peer 对三种原生路径分别走 JSON/SSE，stream 各有恰好一次 terminal，错误图片 400，不进入成功调用台账。 |
| `test_sap_catalog.py`（2） | `:10` Azure 按原始行数分页，跨页重复不提前缩短总计数或丢尾页；`:20` 仅允许已知页及 executable/status 过滤形态。 |
| `test_sap_peer.py`（7） | `:22` loopback OAuth secret 与 TLS 客户端证书两条路径分别取得 synthetic token，隔离 AWS/Azure 成功记录，同时统计被拒的 OAuth／inference 尝试；`:72` 工具轮次矩阵要求精确历史及媒体，初始工具不能混进后续请求；`:98` Responses 要求无状态 reasoning wire，保留用量，拒绝正文和 `api-version` 偏离；`:109` orchestration 核对固定模型/stream 配置、SSE 与 `[DONE]`；`:122` Bedrock 要求精确 PNG，逐帧核两类 CRC，恰有五帧；`:143` 特化 chat 要求图片 detail 和 reasoning budget；`:157` orchestration 图片及签名历史精确匹配，拒绝多余标志和改写后的历史。 |
| `test_sap_stored.py`（5） | `:7` terminal 缺 usage 时 GET 仍保持未知；`:15` terminal create 必须显式 `store`，仅一条触发 immediate completion，下一条 queued；`:26` queued predecessor 不可续接，完成后可用原 identity 续接；取消重复返回 409、删除后 404，成功与全部尝试分别记账；`:47` 错 wire/公开 ID 的五次请求均拒绝且成功台账为空；`:57` 已在 transport 层记过的尝试不双计。 |
| `test_sap_stored_stream.py`（4） | `:22` loopback TLS 在释放门闩前已经刷出 `response.created`，状态仍 queued，放行才 delta/terminal/EOF；`:53` streaming opt-in 不改变旧 JSON 合同，GET 仍用 JSON，四个坏请求无持久化；`:68` 成功和截断流 ID 不复用，截断仍 queued，随后用原 ID GET 取完成证据，超过额度 429；`:95` 客户端分别拒绝敏感 marker、超长 delta、事件名与 type 不一致、缺完整边界。 |
| `test_sensenova.py`（6） | `:18` 只提取结构化错误 code，不误读任意字符串；`:59` JSON/SSE 保留回答和 usage，两次响应 ID 不同且 stream 有终止；`:77` 目录鉴权、固定结果及调用计数，与推理分离；`:99` 原生 Messages/Responses 各自验证 JSON 用量、SSE 终止事件与响应 ID；`:116` 拒绝非允许主机、错 token 和不可信 CA，拒绝不入成功台账；`:129` 两种产品 scheduler peer 隔离 host/path/模型身份，对 stream、错 prompt 及特定产品错误 budget 不计成功，只认可预期非流式请求。 |
| `test_sensenova_media.py`（5） | `:16` 精确图片字节、detail 与顺序；`:28` 从首个实际 assistant 回执构造后续 canonical wire，篡改历史或 tool call ID 拒绝；`:45` **改**：两条变体验证 reasoning 被裁剪、usage 双计均报错，但未在同一例先接受未改 `first_reply`，宜补正例避免校验器「总是拒绝」时仍通过；`:56` SSE 先验正例，再拒绝漏／重复 usage、额外文本、非 `stop` 和错误帧；`:68` JSON 拒绝附加回答、错终止原因和错总量，且共享文本校验器仍允许 provider-specific 扩展。 |
| `test_systemone_fixture.py`（1） | `:11` 仅允许精确的非流式 decision wire，拒绝流式、额外 `stream: false` 和额外查询参数；回执模型、答案、usage 精确，公开 alias 重写仍过专用校验，畸形回执拒绝。 |

下一起点：这三组已清零；若继续同一审查分片，上一轮 **只有入口盘点、还未逐例记账** 的独立脚本是 `tools/cursor_sdk_operator/metadata.test.mjs`、`tools/luma/web-worker-check.mjs`，以及独立 PowerShell 断言脚本。

## 记录 60

本轮只读核对，未运行 runner、启动进程或改文件。以下按生产 owner 去重：**Cursor Node 9 个注册实例、Luma Node 4 个注册实例；独立 PowerShell 为 1 个静态合同、5 个更新包输入、3 个更新交接场景。** 两个由 Python 调用的 PowerShell 夹具以及各 smoke 的步骤不另凑入测试条数。

### Cursor SDK 与 Luma

- **Cursor SDK metadata，9 条。** `tools/cursor_sdk_operator/metadata.test.mjs:38–51`：①精确 `auto` 只报 `auto_listed_billing_unverified`；②`auto-smart` 即使有 `auto` alias 也报 `auto_not_listed`；③非数组报 `catalog_invalid`；④普通异常报 `catalog_failed_unknown`；⑤SDK 的 403 报 `catalog_failed_403`；⑥缺 `userId`、⑦邮箱不同、⑧key 名不同，均报 `identity_mismatch` 且不查 catalog；⑨有效期过长报 `credential_scope_unverified` 且不查身份。共用夹具禁止 `Agent.create`，核登录 `store: null`、同一 `signal`、key 名与 TTL `600000`，后续 API 只收合成 key（`:5–35`）。生产 owner 为 `tools/cursor_sdk_operator/metadata.mjs:5–30`。**局限：** 不访问 SDK 或上游；测试只扫 `events` 中的合成 key 和 `@`，不证明泛化脱敏；`raw-private` 只由精确返回值间接覆盖，未断言 stdout/stderr。
- **Luma Web worker，4 条。** `tools/luma/web-worker-check.mjs:126–160`：①只返回原任务的 completed artifact；②Chromium 收到 307 不重放 POST，结果为 `lumalabs_action_redirect` / `action` / 502，且无 `signedUrl`；③合成 402 仍保留更新后 Cookie、binding、`httpOnly`、`secure`，无需重授权；④维护仅走两个已认证 GET，Cookie 轮换，不生成 action。共享夹具核 User-Agent、请求方法和顺序、POST 正文、SSE 关闭（`:52,102–121`）。调用生产 `scripts/lumalabs-browser-worker.mjs`，子进程 20 秒，单例 25 秒（`:9,18–30,126–155`）。**局限：** 真实 Chromium + loopback 夹具，不是真实 Luma、付费行为或实体桌面。`tools/luma/run-check.py:20–46` 只是临时目录和日志/退出码回执包装，继承环境、无通用子进程超时或网络沙箱，不另计一例。

### 独立 PowerShell 合同

| 生产 owner | 逐项证据与边界 |
|---|---|
| `deploy/docker-dev-entrypoint.sh` + `deploy/docker-compose.dev.yml` | `scripts/tests/test-gateway-dev-entrypoint-contract.ps1:22–45`：两文件存在；audit 默认关、有跳过日志、显式开启门控且 Compose 传默认值；watch 默认关、显式开启才轮询、稳定路径 `exec` 二进制且 Compose 不强制两类 polling；单次 builder 存在、唯一 `build: *gateway-dev-build`、build/run 分工、启动依赖成功、直接运行默认 `all` 并识别两个分模式。是文本断言，不解析 YAML 归属或执行 shell/Compose。 |
| `apps/desktop/src-tauri/src/updates/prepare.ps1` | `tools/test-desktop-update-package.ps1:8–51`：`valid` 退出 0 且有 `prepared`；`devtest`、`traversal`、`file-hash`、`archive-hash` 均须非 0 且无 marker。源码预期拦截点分别为 manifest `buildKind`、归档不安全路径、单文件摘要、整 ZIP 摘要（`prepare.ps1:34,15,42,4`）；`traversal` 和 `file-hash` 都重新计算了正确的整 ZIP 摘要，避免被整包摘要先挡。负例未核具体错误，可能被其他错误挡；越界 footprint 只扫 `$root/escaped.txt`，而 `package/../escaped.txt` 的通常落点是该场景目录，故不能仅凭 footprint 断言未发生越界写入。合成 EXE 不是安装验证。 |
| `apps/desktop/src-tauri/src/updates/restart.ps1` | `tools/test-desktop-update-handoff.ps1:6–46`：`success` 一次启动、成功结果、存在 `active.json`；`start-failure` 首次合成抛错、第二次启动旧 EXE、不写 active；`invalid-receipt` 合成回执 PID `4321` 与模拟子进程 `1234` 不符，同样回旧版本。生产匹配 PID/ready 后才写 active（`restart.ps1:41–45`），异常路径才尝试旧版（`:47–61`）。夹具未核第一次启动路径、active 内容或具体失败原因；用 mock 代替进程，未验证真实关闭、启动或安装。 |

**不重复计数的夹具：** `tests/powershell/test-console-live-functions.ps1:15–40` 由 `tests/python/test_gateway_nested_worker_package_contract.py:288` 调用；直接打本机合成 upstream，核 200 精确 completion、错 key 401、两条请求日志及自有进程退出，不经过 Gateway 或 Playwright。`tests/powershell/test-release-candidate-runtime.ps1:19–50` 由 `tests/python/test_gateway_release_candidate_gate.py:78–94` 调用；模拟 launch 失败，Python 精确断言 loopback、`standalone`、Redis URL 传给子进程、环境还原、脱敏日志；不启动任何 Gateway 或 Redis。

### Release / runtime smoke，按制品合同与运行步骤去重

- **制品完整性。** `tools/smoke-gateway-packaged-runtime.integrity.ps1:16–151` 与 `tools/smoke-gateway-ui-release.ps1:57–183` 独立实现同一组校验：安全相对路径、checksum 格式/唯一性、实际文件与索引集合、SHA256、manifest 文件记录的长度/摘要、准确 `manifest.json` 索引。runtime helper 另要求根目录唯一 `gateway.exe` 记录；UI smoke 另核 edition/capability、非 desktop 不得有 `gateway-ui.exe`、精确 EXE 集和 EXE 记录的长度/摘要/索引（`:247–281,359–391`）。两份完整性逻辑是重叠合同，不是两个不同的运行测试；独有断言未等价。
- **包的后端运行分支。** `tools/smoke-gateway-packaged-runtime.ps1:94–132,148–214`：默认启临时 Docker Redis，也可显式传 URL；检查启动及 `GET /healthz` 200、`GET /readyz` 200、带 key 的 `GET /v1/models` 200、`HEAD /healthz` 200 且有 `x-request-id`、带 key 分别 POST `{}` 到 `/v1/chat/completions`、`/v1/messages`、`/v1/responses` 均 400、未知路由 404、`/metrics` 200 且含 `gateway_requests_total`；授权 drain 202、限时退出码 0、核临时 Redis 清除。`:249–260` 异常路径收尾。没有成功推理或三类 API 正式语义覆盖。**实配：** `.github/workflows/build-windows.yml:273–282` 与 `.github/workflows/release-tag.yml:203–211` 都只传 `-IntegrityOnly`，随后运行未带 `-LaunchUi` 的 UI smoke；`tools/package-gateway-devtest.ps1:41` 同样不传 `-LaunchUi`。
- **包的本地 SQLite。** `tools/smoke-gateway-local-storage.ps1:55–80,85–149`：隔离启动并读到未 degraded、无需 Redis 的 SQLite readiness；新 key 默认 `unlimited`；调成零额度后 chat 返回 429/`message_balance_exhausted`；授权 drain 202 后重启，旧 key 能读 models、余额仍为零；加一条额度后故意使路由失败 400，`remainingMessages` 与 `totalMessages` 均仍为 1；轮换后余额仍为 1、旧 key 返回 401；再次 drain，两个指定 Redis/PostgreSQL loopback trap 无待接连接，SQLite 文件存在，并记录 EXE/SQLite 摘要。trap 不证明未访问任意其他目的端；没有用新 token 再发请求，也没有实测成功上游计费；报告中 `modelCalls = 0` 是写死字段，不是独立计量。
- **包的桌面启动。** `tools/smoke-gateway-ui-release.ps1:285–337,395–401` 仅在 `-LaunchUi` 才短启并清理包拥有的进程；未观测到 sidecar 仍能成功（`:317–323`）。`tools/luma/check-desktop.ps1:44–78` 才是复用 UI smoke 且另外强制观测包拥有的 sidecar、健康隔离 SQLite、`/ui/` 200、SQLite 文件落盘和最终无自有进程的 wrapper；不重复计外层完整性或启动步骤，也不算 Luma 业务页面操作。
- **Release candidate 裸二进制运行。** `tools/verify-gateway-release-candidate.runtime.ps1:277–317` 与包后端 smoke 重叠 health/models/HEAD 三协议空请求及未知路由；它另外核 health/models/部分错误体的字符串和 raw-body 4xx，最后清子进程。不能把这些重叠探针当两套独立产品能力，也不能用上述模拟失败夹具代替运行分支。

**未覆盖：** `verify-gateway-{docker-stack,recovery,release-candidate,line}.ps1` 的外层步骤、`run-gateway-line-evidence.ps1`、Luma `check-{postgres,web-session-redis}.ps1` 未逐步审；未查线下或 CI 的实际历史运行回执。关于断言证据强弱的描述是静态审查结论，不代表当前工作树已通过。

## 记录 62

已只读审完 7 个脚本及直接 owner，未执行任何 runner。**这些是调度入口或烟测流程，不是 7 个独立产品用例。** Luma 两个入口实际对应 **5 个显式 `#[ignore]` Rust 父用例**；重启子入口、manifest 校验、包装器与下游 runner 不重复计数。

### Docker、恢复与 release candidate

| 入口 | 实际检查与开关 | 假绿或证据边界 |
|---|---|---|
| `tools/verify-gateway-docker-stack.ps1` | `named` 默认用 `docker-compose.yml`，`local` 用 `docker-compose.local.yml`；`-BuildImage` 才构建，否则可按 `SourceImage` 打 tag。备份并临时改写 `deploy/.env`，唯一 Compose 项目名，`up -d` / `ps`，同一截止时间轮询 `/healthz`、`/readyz`，序列化响应，最后 `down -v` 并恢复 `.env`（`:72–86,89–159,173–186`）。`.github/workflows/docker.yml:130–135` 实际只传 tag 和超时，走默认 `named`，不走自建镜像或 `local`。 | 成功 HTTP 调用即通过，不断言 readiness 字段或回应者是该 Compose 实例；`ps` 未解析，固定默认端口 4252，无专门身份探针。`down -v` 失败仅告警，绿不保证清理。`local` 使用 checkout 下固定目录，随机项目名不隔离这些目录。 |
| `tools/verify-gateway-recovery.ps1` | `-DryRun` 仅打印计划并 `return`（`:130–150`）。实跑启动临时 Redis 并等 `PONG`；写 persistent、120000 ms expiring、hash，调用实际 `backup-gateway-state.ps1`，删源 key，调用 `restore-gateway-state.ps1` 到不同 namespace/本地对象目录（`:202–277`）；核三条精确值、`PTTL > 0`、对象目录文件数及逐相对路径 SHA256；回执记录 manifest/checksum 摘要（`:279–373`）。`-KeepArtifacts` 保留工作目录（`:389–401`）。 | dry-run 的零退出不代表做过恢复。只证 expiring key 仍有 TTL，不证剩余 TTL 精度或 persistent key 无 TTL；不覆盖 PostgreSQL、远程对象后端或服务重启；Redis 清理 `-AllowFailure`，成功回执不保证容器消失。 |
| `tools/verify-gateway-release-candidate.ps1` | 强制 manifest validator、live canary **安全预检**；后者要求子结果 `status = "skipped"`、`allowLiveProviderCalls = false` 才把预检记 `pass`（`:133–182,194–200`）。默认 Python unittest discover、`verify-gateway-line -All -LibOnly`（**未传** `-CompileOnce`）、`cargo test --locked --all-targets`、`cargo build --locked --release --bin gateway`、`npm ci --prefix scripts` 和 Node 主 glob；各有 `-Skip*`。Docker build 与裸二进制 runtime smoke 分别由 `-IncludeDockerBuild`、`-IncludeRuntimeSmoke` 启用（`:202–274`）。 | 总体 `pass` 允许任意显式 skip；一般子命令只看退出码，未独立核 Python/Node/Rust 的数量（`:81–130,275–303`），line 子 runner 有自己的零命中检查。预检绿不是实调上游；release build 不是正式打包；Docker build 不是 Compose smoke。 |

### Provider line 验证与证据聚合

- **`tools/verify-gateway-line.ps1`。** 先验证所选 manifest，按配置设置 Cargo 特征和各 `focusedCargoFilters`；直接 Cargo 路径每个过滤器要求非零 `passed`，`-CompileOnce` 要求 `-LibOnly`，只构建一次后逐个过滤器执行（`:102–205`）。Python owner 从 Cargo JSON 严格挑当前 manifest 下 `neuro_gateway` 的唯一 library test artifact，必须在目标目录且存在；过滤器退出非零或零通过都报错，单过滤器 600 秒上限（`tools/run-gateway-line-libtest.py:19–47,101–150`）。平衡分片核对 plan 分片数/override，禁止空分片；`-ListOnly` 只输出并 `exit 0`，`-SkipCargo` 仍可 `status="pass"` 但标 `cargoSkipped`（`verify-gateway-line.ps1:204–242,262–279`）。Windows CI 全量用 `-All -LibOnly -CompileOnce -BalancedShards` 六片，targeted 用 `-LineId -LibOnly -CompileOnce`（`.github/workflows/ci.yml:110–130`）。**边界：** 非零只证明至少一个通过，不锁定期望测试名或固定数量；`LibOnly` 不是全 targets。
- **`tools/run-gateway-line-evidence.ps1`。** 全量 manifest 预检，再由 `tools/line-evidence/offline.ps1:14–47,64–71` 逐线委派同一 verifier；`-SkipCargo` 的绿色只记 `metadata_only`，非 skip 成功才记 `fixture_passed`。显式 `-AllowLiveProviderCalls` 要 base URL、key 与 targets，零匹配生成 skipped canary，但所选线无结果会被判失败而非 `live_passed`（`:57–68,127–142,193–255`）。live 要目标均未报 fail，且首条结果有匹配 route proof：目标线/观察线/证据线相同、`gateway_response_headers_v1`、非空且一致的 request ID、2xx（客体见 `tools/line-evidence/projection.ps1:62–110`）；无理由 fallback 阻断。之后生成并验证 inventory，对 evidence/inventory JSON 调脱敏检查，最终根据记录状态返回（`:256–330,405–461`）。
  - **静态发现的边界：** `canaryExecutionFailed` 虽检查子进程退出和总体 payload 状态，但只在 `targetResults.Count -eq 0` 的分支决定失败；有目标且目标均报 pass 时，可在子进程总体非零的异常回执下仍进入成功分支（`:225–278`）。逐线只选首条目标 proof；未逐条比对请求目标与结果的数量/身份。live 记录取代 offline 记录，其最终 `status` 来自 live 分类，offline 结果只用于附加 artifacts（`:212–214,333–335,354–381,446–461`）；因此 `status=pass` 不独立保证该次 offline fixture 也成功。以上是可达代码路径，未用合成回执实测。

### Luma 隔离存储入口

`tools/luma/check-postgres.ps1:29–75` 使用本机缓存镜像与隔离 PostgreSQL、`luma_fixture_guard` run ID；后三个互斥开关额外启动 tmpfs Redis 并验 `PONG`。每次只执行一个父用例：

| 模式 | Rust owner 与独有断言 |
|---|---|
| 默认 | `src/luma_reconciliation/postgres_tests.rs:26–99`：终态未到期不入队；并发 claim 排他；真实 PostgreSQL 恢复 pending reconciliation 后保留取消终态、原输出与 `credits_charged=12.5`，变为 `settled`；陈旧持有者更新被拒；只对本机假上游 GET。 |
| `-ServerRestart` | `src/luma_reconciliation/server_recovery_tests.rs:23–168`：实际 OS 杀掉 Server 测试子进程，断在已持久化 pending 的窗口；新 PID 对同一审计记录恢复、保留原作业身份及结算/媒体验证边界，核假上游跟进路径；不是正式发布 EXE。 |
| `-McpCreation` | `src/protocol/luma_mcp/creation_server_tests.rs:15–246`：prepare 不调上游；并发 start 只 open/generate 一次；核 run/credits 及持久状态、公开审计无新增、敏感值不写入记录；重开后中断态 `unconfirmed` 不重派；缺损依赖走 503 且不继续调用假上游。 |
| `-McpRestart` | `src/protocol/luma_mcp/creation_server_process_tests.rs:24–166`：同一个父用例内覆盖有/无 run 的杀进程场景；新 PID 重读持久 checkpoint，后续分别 `completed` 或 `unconfirmed`，校验原 session/run、结算状态、调用数、409 阻止重派、版本推进并释放活动状态。 |
| `tools/luma/check-web-session-redis.ps1` | 独立 Redis 启动后运行 `src/luma_web_session/tests.rs:156–199`：两个 SessionStore 竞争恰有一个取得 CAS；写入 successor，释放并重建 store 后读到 successor；旧 receipt 拒绝，新的合法 receipt 生效。这里的「重启」是 **store 对象重建**，不是 Redis 或 Gateway OS 进程重启。 |

**Luma 共通假绿点：** 两个 wrapper 只检查 `run-check.py` 传回的退出码，不解析 Rust libtest 的实际通过数量；其 `--ignored` 加子串过滤器若重命名后变成零匹配，Cargo 仍可零退出（`check-postgres.ps1:68–75`、`check-web-session-redis.ps1:21–24`）。清理按容器标签确认归属，但失败不阻断成功；Redis-only wrapper 未在启动时显式等待 `PONG`（`:13–33`），有启动竞态风险，不等于观察到失败。所有 Luma 分支使用隔离存储、合成上游，不是外部服务商验收。

## 记录 103

已核对根 `Cargo.toml:11–28` 的排除清单和 Git 跟踪的 manifests。除已有回执的 Tauri 59 例外，**6 个独立包有 83 个自有显式测试：74 个不受用例 feature 限制，9 个需 `test-fixture`**。未见这 83 例使用 `#[ignore]` 或用例级平台限制。全部逐例定义行和关键断言见未截断的工具回执 `21bfd0`；未运行 Cargo、未改文件。

| 独立包 | 数量 | 精确源码余集 |
|---|---:|---|
| `crates/cpa-claude-profile` | 21 | `src/cache_tests.rs` 3、`src/mode_tests.rs` 7、`src/tests.rs` 11。覆盖缓存 TTL/数量、请求模式、身份隔离、失败不改输入、固定请求样本。 |
| `crates/cpa-http-transport` | 24 | `src/antigravity_wire_tests.rs` 1、`body_limit.rs` 1、`dial.rs` 1、`initialization.rs` 2、`lifecycle_tests.rs` 4、`pool_tests.rs` 2、`proxy_tests.rs` 4、`response_tests.rs` 4、`tests.rs` 3、`wire_edge_tests.rs` 2。包括真实回环/内存传输，不是外部供应商验证。 |
| `crates/cpa-tls-profile` | 4 | `src/hybrid_tests.rs:109,122,132` 验两组本地握手、TLS 1.2 不协商、畸形输入拒绝；`src/tests.rs:40` 验 ClientHello 字节结构并保留 peer verification。 |
| `crates/gateway-copilot-runtime` | 11 | `src/config.rs:49,67` 为默认配置单测；`tests/catalog.rs:7,76`、`tests/owned_runtime.rs:7,42,54`、`tests/text.rs:22,45,80,102` 使用合成 child，覆盖显式身份、目录不缓存不重放、单会话、文本结果、取消及关闭。 |
| `crates/gateway-local-data` | 18 | `src/devtest.rs` 1、`src/restore/tests.rs` 5、`src/schema/tests.rs` 6、`tests/paths.rs` 3、`tests/startup.rs` 3。覆盖 staging/rollback/retry、迁移互斥、便携数据根和 UI 启动配置。 |
| `crates/http2-go-compat` | 5 | `compat/tests.rs:16,27,42,53` 验 HPACK 字节和 Debug 脱敏；`compat/transport_tests.rs:5` 调用 `:13–52`，通过真实内存 HTTP/2 队列检查 preface、帧长上限和标记/默认模式的 Cookie wire 差异。 |

**不计入余集：** `cpa-bssl-build`、`cpa-bssl-sys`、`gateway-embedded-ui`、`gateway-sqlx` 没找到自有显式测试注册。`http2-go-compat/upstream/http2-0.5.20.crate` 和 `upstream/hpack-fixtures.tar.gz` 是摘要锁定的不可变输入；只剔除 vendor 测试，不剔除 `compat/` 自有五例。该包 README 的历史 `436 passed` 与一个上游 ignored 不是本次结果，也不是现行自有测试数（`crates/http2-go-compat/README.md:10–22,40–49`）。

**运行门槛：**

- 根 workflow 的 `--workspace` 不应被记为这些独立包的测试覆盖（`.github/workflows/ci.yml:409,608`）。六个包均有各自跟踪的 `Cargo.lock`。
- Transport 的独立命令见 `docs/antigravity-oauth.md:26`；transport / TLS 使用本仓 `cpa-bssl-sys` 的包级 BoringSSL 构建，不是纯 Rust 零前置（各自 `Cargo.toml`、`crates/cpa-bssl-sys/build.rs:1–4`）。HTTP/2 独立命令见包 README `:43`。
- `tools/gateway-fast-dev.ps1:147–161` 只为 `gateway-local-data` 特判 `--manifest-path`；不能把其他独立包当成根 workspace 的 `-p` 成员。
- Copilot 三份集成测试文件首行均用 `#![cfg(feature = "test-fixture")]`，manifest `:22–25` 同样为 `synthetic-runtime` 设置 `required-features`。README `:42–55` 要求唯一 `GATEWAY_PROBE_ROOT`；根 `.cargo/config.toml:9` 强制 `COPILOT_SKIP_CLI_DOWNLOAD=1`。仅运行默认 crate 测试不能给九个合成进程用例记绿。

**优化候选：** 给独立包建立按 manifest 和 feature 计数的验收入口，明确区分 Copilot 的 `2 + 9` 及 HTTP/2 的自有/vendor 两种口径。Transport 的初始化与连接池用例可研究用同步信号替代固定 `sleep`（`src/initialization.rs:59–61`、`src/pool_tests.rs:46,106`）；应保留超时、合并握手和取消后的资源归还断言。

## 记录 113

## 根 workspace 之外：83 个自有显式测试

路径相对所属 `crates/<包>/`，`@` 为定义行。无用例级 ignored；Copilot 下述九个集成测试需 `test-fixture` 与独立 `GATEWAY_PROBE_ROOT`。排除已有的 Tauri 59 和 HTTP/2 的固定上游归档；未运行测试。

### `cpa-claude-profile`（21）

- `src/cache_tests.rs` @5 explicit 不增 cache marker、移除选项；@14 cache limit 保最后工具、system 与近期消息的 marker；@31 前项 `5m` 后的长 TTL 被去掉。
- `src/mode_tests.rs` @5 首轮两条自定义 system 在顶层、后续搬为独立缓存块；@21 explicit/native 常规请求都带 extended cache beta；@30 native 保留 system/messages/cache 位置，重绑凭据身份、核 session header；@52 保基础和自定义 beta，去 helper effort；@65 helper 无 hour TTL、effort、extended cache；@75 Responses root 稳定且区分 caller/协议；@89 加前缀的 256 字符 session label 不被丢弃。
- `src/tests.rs` @5 billing header 等于固定 capture；@13 ID 稳定、按 secret 分域且不露 seed，核设备 ID/UUID；@29 对话增长 root 稳定而不同 caller 不同；@47 保生成参数、显式 `5m` TTL 与 session；@75 空 seed/OAuth authority 拒绝；@82 控制字符不可被 trim 隐藏，普通空格可 trim；@88 legacy 精确匹配且忽略供应商前缀；@94 拒绝无效 body，原输入不被部分改写；@103 纯图片对话稳定且不同图片根不同；@119 未知块 map 顺序及 cache controls 不改根；@129 普通 Messages 的身份与 payload 匹配固定合成 CPA 样本。

### `cpa-http-transport`（24）

- `src/antigravity_wire_tests.rs` @6 真实回环 H1 头顺序，生成请求 chunked、非生成固定长度。
- `src/body_limit.rs` @40 body 适配后仍识别 limit 错，普通 I/O 错不误识别。
- `src/dial.rs` @246 DNS 缓存跳过 localhost 系列，并验证 TTL、容量。
- `src/initialization.rs` @54 waiter 超时不取消或重复初始化，后取值 42 且只初始化一次；@77 初始化 `Error::Trust` 会缓存，后续不重跑闭包。
- `src/lifecycle_tests.rs` @14 header 超时释放 origin，明确下一次请求得到 `ok`；@49 放弃部分 body 不污染下一请求；@88 慢 H1 body 不串行阻塞独立请求；@125 外部拥有 deadline 时内部不添加隐藏 header/body 超时。
- `src/pool_tests.rs` @22 并发冷 H2 请求均 200，共享一轮 dial，清空 `connecting`；@75 失败/取消后重试可得 200、总共两次 dial、inflight 清空。
- `src/proxy_tests.rs` @6 CONNECT 请求行、响应状态与头长界限；@36 SOCKS greeting 正确，坏方法/认证/截断拒绝；@68 超长凭证返回 `Error::UnsupportedProxy`；@90 stall 取消后任务 cancelled、对端 `UnexpectedEof`。
- `src/response_tests.rs` @43 HEAD/304/204 无正文仍保表述编码头；@55 重复编码字段逆序解码得 `layered`；@68 gzip 多成员输出 `firstsecond`；@76 含不明编码时双编码头及原始字节保持不透明。
- `src/tests.rs` @4 固定 Go 1.26 H2 windows/frame/header 参数；@15 H1/H2 删除所有 `Connection` 指名头；@32 H2 序列化保 authorization/cookie sensitive 且 Debug 无夹具秘密。
- `src/wire_edge_tests.rs` @6 H2 Cookie 拆分保空白、空段和 sensitive；@27 UA 只用首值且显式空首值时省略。

### `cpa-tls-profile`（4）

- `src/hybrid_tests.rs` @109 两个混合组在 TLS 1.3 的 HRR 与直发均成功；@122 仅混合组的服务端不能协商 TLS 1.2；@132 两组均拒绝错误长度/点。
- `src/tests.rs` @40 重复取本地 ClientHello 验固定 record/握手结构；客户端仍有 `SslVerifyMode::PEER`，无可信对端时失败。

### `gateway-copilot-runtime`（11）

- `src/config.rs` @49 显式 Empty/stdio/程序路径且不用登录用户；@67 相对路径在开进程前拒绝。
- `tests/catalog.rs` @7 空 token 拒绝，按 A/B/A token 请求得到 A/B/A 模型，保 policy 与未知 billing；@76 取消目录读取不重放，日志恰一条 `models.list`、无 session.create、graceful exit。
- `tests/owned_runtime.rs` @7 空身份拒绝、第二会话 `SessionReserved`，显式 child 可正常停止；@42 缺失程序报 `RuntimeError::Configuration`、不触发 SDK discovery；@54 drop 无会话 owner 的合成子进程用 `child.pid` 留可核验线索，README 要求另查 PID 退出，不能把 marker 当独立退出断言。
- `tests/text.rs` @22 返回 `synthetic answer`，保已知/未知 token 数，单次 sendAndWait、graceful exit；@45 失败/缺失/不支持/带秘密的结果拒绝且不重放，错误无秘密；@80 坏输入 `TextError::InvalidRequest`，无 session.create；@102 deadline 与外部取消测试 owned child 的 relinquish 路径，单次发送，不把 RPC future drop 当真实服务停止证明。

### `gateway-local-data`（18）

- `src/devtest.rs` @38 默认 `$HOME/.ng`，opt-in 为 `.ng-devtest-4300`，显式 override 优先。
- `src/restore/tests.rs` @35 恢复先 staging，排他启动后发布，新旧分别留存；@67 预备中断可续做；@82 发布中断先回滚原数据再允许读者；@110 取消和中断 staging 都可重试；@126 拒绝穿越、大小写冲突、文件/目录冲突，未生成 `restore-pending`。
- `src/schema/tests.rs` @23 兼容升级与重复运行保旧字节、版本和 marker mtime；@45 transform 失败回滚原文件、删除新文件，重试迁到 2；@76 中断迁移在重试前恢复旧凭据；@103 活跃读者阻止不兼容迁移，版本仍 1；@120 较新/无效/锁定存储不重写，越界 owned path 拒绝；@139 未完成快照重试不保留陈旧缺失标志，原凭据仍在。
- `tests/paths.rs` @26 更新不改变默认数据根且不自动创建便携目录；@39 两 EXE 都优先已有便携根，核 local 运行环境；@64 显式绝对 override 保留，缺 HOME、相对 override 或不安全回退失败。
- `tests/startup.rs` @30 缺文件/字段保 UI 默认启用；@46 请求与编译能力组成 AND 门、不改配置字节；@63 无效/超限配置报错，不静默启用。

### `http2-go-compat`（5）

- `compat/tests.rs` @16 等长 Huffman 保 raw literal，第二次 Cookie 用索引 `0xbe`；@27 重复 header 各值独立索引，结果 `0xbf, 0xbe`；@42 未标记 encoder 保原策略，首、次结果相同且非兼容 literal；@53 可索引 sensitive 值但 Debug 不含 `synthetic`，重复值为 `0xbe`。
- `compat/transport_tests.rs` @5 限时执行兼容及默认两组，实际断言 @13–52：真实内存 H2 stream queue 的 preface 正确、帧负载 ≤16384，带 `GoCompatibility` 才出现指定 indexed-literal Cookie。
