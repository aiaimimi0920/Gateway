# Vitest 逐例审阅

下文以基线定义行为标识；同一行展开的参数分别指出。未列项不计作已审，未经运行的结论只表示读码。

## 更新当前 UI 的 HTTP 夹具

- `src/session/ManagementSessionProvider.rotation-http.test.tsx:15` 的提交与未提交两分支均验证真实 API 客户端的 grant 请求。只有确认新令牌已提交后才向它申请新 grant；未提交则保留旧 grant，不把后台路径缺少 mock 当成通过。
- `src/features/settings/NewSettingsExperience.test.tsx:30`：保留搜索、键盘进入网络页和焦点恢复，补上现行代理与局域网共享读取响应，不再以未覆盖的 HTTP 请求进入组件错误分支。

## 通用样式和登录入口

| 用例 | 结论 |
| --- | --- |
| `src/styles.test.ts:20` | 已收窄：保留 Gateway 到主题 token 及无 Provider 时 Canvas 回退；不以全仓十六进制黑名单判定主题。 |
| `:33` | 已退役：固定旧紫色和所有径向渐变的黑名单不属于现行用户行为；颜色桥由 token 合同保护。 |
| `:39` | 已退役：112px 和共享实现由旧 CSS 文本决定；实际下拉、Escape 回焦和方向键由 `AccountRoutingPoolSelect.test.tsx:26,61,73` 保护。未实测强制颜色或减少动效外观。 |
| `:53` | 已退役共享包内部样式断言；Gateway 对状态的消费保留在现金账单和路由载入用例。 |
| `:61` | 已改为验证真实 `@import` 的相对顺序；注释与共享表格内部规则不再充当证据。 |
| `:71` | 已退役无人调用的翻转权益卡；实际权益列表和配置写入由 `BrowserConsoleApp.groups` 保护。 |
| `:90` | 已收窄：存续的 `.nt-visually-hidden` 服务于读屏播报；不重测共享 tooltip 和工具栏布局。 |
| `:98` | 已合并：账号卡操作列的收缩约束并入真实卡片；保存接线保留于各个提交行为用例，非外观验收。 |
| `:103` | 已收窄：保留移动端导航可横滑和隐藏桌面按钮规则；去掉共享输入尺寸、旧 grid 和写死的侧栏宽度。 |
| `:122` | 已退役孤立的服务商卡双面等高；真实目录设置弹窗和回焦由组件及 Playwright 保护。 |
| `:138` | 已退役双面标题截断样式；当前长端点和模态框适配是不同对象。 |
| `:146` | 已退役只存在于孤立卡片的首页进度区坐标。 |
| `:151` | 已退役共享下拉颜色字符串；实际 listbox 键盘、checked 行为独立覆盖。 |
| `:157` | 已收窄：真实 `ProviderAccountCard` 仍有调用，保留其自身宽度及操作收缩，不保留旧服务商 grid。 |
| `:163` | 已更新：存续补号设置使用的宽窄网格规则仍受保护，退掉旧翻转面；不是实屏几何证明。 |
| `:170` | 已退役旧类名/动画黑名单；当前通知的挂载、告警和寿命由 `AppToast` 测试。 |
| `:175` | 已收紧 MS reveal 与 focus 到各自规则块，防止跨块误绿；不冒充原生 WebView2 运行。 |
| `src/features/console/cashBillingStyles.test.ts:5` | 已审、未改：旧类名与账单 DOM 重叠，现行滚动、长收据和视口仍需独立证据再精简。 |
| `src/features/auth/AuthBoundary.i18n.test.tsx:50` | 已迁移到生产 `ConsoleShellBoundary`：中文登录 → 设置选 English → 返回工作区后标题、密码标签和提交动作更新。 |
| 同文件 `:68` | 已迁移：生产检查态可见、无登录输入且不挂载已授权区域。原 wrapper 测试文件已退役。 |
| `ConsoleShellBoundary.test.tsx:16` | 已更正标题：未登录仍能通过原生 bridge 打开网络设置，不是保存真实连接设置。 |
| `:58` | 保留：会话错误的网络入口和已挂载的 `gateway:open-settings`。 |
| `:78` | 保留：消费挂载前请求并清掉 pending 状态，不同于监听事件。 |
| `:88` | 已补：登录后 workspace 和折叠 rail 一同移交。 |
| `AuthControls.test.tsx:35` | 保留：必填、autocomplete、Enter 和不改写提交原值。 |
| `:49` | 保留 busy/alert/禁止点击；前后身份稳定可再用 rerender 加强。 |
| `:60` | 保留：去空白比较确认但提交原值。 |
| `:75` | 保留创建 busy 与错误页 retry；创建分支目前证明按钮禁用。 |
| `:88` | 保留：真实显隐、焦点、失败草稿保留、取消及重开清值。 |
| `:113` | 保留：promise 未完成不可跳过操作，完成才关闭回焦。 |
| `DesktopWindowChrome.test.tsx:14` | 保留：无 bridge 时无原生控件、不截按键。 |
| `:20` | 已去掉私有样式；保留 `ready`、三个准确命令及无重复入口。 |
| `:36` | 已补：脱离 Chrome 节点后，快捷键和仍挂载拖拽区都不被截获。 |
| `:50` | 保留：拖拽区事件与工具栏的按键/分段选项隔离；非窗口实动。 |
| `AppShell.test.tsx:51` | 保留：键盘导航、选中态、DOM/焦点/草稿。 |
| `:72` | 保留标题、搜索分类及无 Back；改进候选为去掉旧副标题 class 负断言。 |
| `:105` | 保留：rail 折叠不换节点，Enter 恢复焦点。 |
| `:126` | 保留：刷新节点/标签稳定，busy 阻止重复调用。 |
| `:149` | 保留：主题标记和英文刷新标签，不当成登录国际化。 |
| `:163` | 保留：Tauri window mock 路径不同于 WebView2 注入。 |
| `TrayMenu.test.tsx:8` | 保留 Web/Tauri 菜单行为；待补精确开机启动 payload 和 Escape 结果。 |
| `src/features/console/BrowserConsoleApp.pool-actions.test.tsx:8` | 已补：删首池后幸存 credential 的 `keep` 精确移到新路径，不包含已删池或明文。 |
| `src/features/console/perplexityWebRoundtrip.test.ts:8` | 保留默认跳过的显式跨语言导出；纯解析的独立默认覆盖在 `perplexityWebMaterial.test.ts`，不会将前端通过写成 Rust 往返通过。 |

已执行：池删除请求 1/1；样式、登录、AuthControls、WindowChrome、权益池、选池和现金账单共 41 个独立目标实例，首次运行 40 通过、1 失败；将语言入口改成实际「设置」后，失败所在的边界文件复跑 6/6。其余套件不受该修正影响，无须空跑。

## 凭据、模型编排与费用确认

| 基线位置（`src/features/console/`） | 处置 |
| --- | --- |
| `CredentialGroupsWorkspaceActions.test.tsx:127` | 已更新：取消编辑与 Enter 打开确认都不能写，确认后只提交一次，且只改原权益池倍数。 |
| `CredentialGroupsWorkspace.test.tsx:159` | 已更正标题：断言 CSS 规则，不声称在 WebView2 实测滚动条。 |
| `CredentialTestScopeDialog.test.tsx:36` | 保留多选子池、保存目标、池和子池策略草稿隔离、无探针。 |
| 同文件 `:59` | 保留锁定单账号，保存和显式运行均绑定原卡片。 |
| 同文件 `:74` | 已更新：选中账号 `one`，切换范围及关闭继承都无写入，显式保存只提交该账号一次，仍无探针。 |
| `DimOAuthPanel.test.tsx:57` | 已校正标题：保存响应丢失且回执不可用，不据此声称服务器已经接受；禁重发、不报告已保存。 |
| `SunoMediaProbe.test.tsx:8` | 保留从普通探测入口进入音乐表单但无生成、保存或排程。 |
| 同文件 `:17` | 已更新：确认前零请求；确认后精确账号和 alias 的请求只发一次，不启动排程。 |
| `useCredentialDialogEditor.bedrock.test.tsx:10` | 已更新：三类认证模式经普通编辑器及后续仅元数据 Keep 后仍得到八条精确字段操作，含清除；保留显式合成导出。 |
| 同文件旧单 Key 负例 | 保留：不接受废止的提交流程，也不允许部分变更文档或 staged secret。 |
| `useCredentialDialogEditor.web-session.test.tsx:10` | 已更新：检查三个 Web 会话 secret patch 的精确路径和值，而非模糊查找字段。 |
| `useCredentialDialogEditor.qwen.test.tsx:93` | 已更新：整体比较换 Key 时不应受影响的另一账号，同时保留旧目录证据失效与路由所有权断言。 |
| `WorkspaceEmptyStates.test.tsx:9`（`false`） | 保留现行权益范围组件无 provider 时的两个紧凑空态、零写入。 |
| 同文件 `:9`（`true`） | 保留有 provider 但无可用模型时的独立空态。 |
| 同文件 `:20` | 保留模型链空态，不造 provider、不触发移动或选择。 |
| 同文件旧 serving-account 空态（锁定／未锁定） | 两例已退役：孤立组件无现行生产调用，不给失效 UI 补样式快照。 |
| `useCenteredPoolGrid.test.tsx`（2 例） | 已退役：空输入与溢出列的旧自动居中 hook 无生产调用。 |
| `usePoolScrollLoading.test.tsx`（5 例） | 已退役：旧滚动加载 hook 无生产调用；现行分页由 `ModelPoolWorkspace` 与浏览器端到端保护。 |

已执行：Suno 及相关探测文件 17/17；Bedrock 编辑器 2/2；账户及空态相关三文件 10 通过、1 个显式导出默认跳过；近期四个凭据文件第一次 21 通过、1 个新增断言失败（默认继承提交的是 `null`），改为显式关继承后与 Qwen 文件复验 9/9；前端 `tsc --noEmit` 已通过。兄弟目录历史工件不得参与 Vitest：使用 `apps/desktop` 工作目录加载仓库实际配置，从仓库根误跑的结果不计入。
