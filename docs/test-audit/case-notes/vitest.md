# vitest：用例断言索引

未标记改动的契约默认保留。这里记录静态审阅的实际断言和改进候选；最终采用的改动与运行状态见上一级台账。局部旧行号按审阅基线定位，不能据此认定候选已落盘或用例已在运行环境执行。

## 记录 4

第一批静态审查：按文件名顺序核对了 **55 个实例、16 个文件**，含 `it.each` 展开；未改文件、未运行测试。下文路径均相对于 `apps/desktop/src/features/console/`，缩写 `X:行` 指 `BrowserConsoleApp.X.test.tsx:行`。标为“收窄/下沉”的是候选，不等于已证明可直接删除。

### 优先处理的优化点

- **删除池测试没有验证标题宣称的 secret preservation。** `pool-actions:8` 只查提交文档中的 provider、路由、组成员（`:33–36`）；`waitForCommittedRouteDraft` 明确只返回 `document`（`BrowserConsoleApp.render-fixture.tsx:115–124`）。应给后一个池设置已有密钥的记录，断言原请求在删除前一个池后按新路径 `keep`，不发被删池的 secret 操作，且不携带明文；否则改标题，不把它算作密钥覆盖。`useCredentialDialogEditor.ts:442–448` 确实会过滤被删 provider 的待提交密钥编辑，这又是单独可测的分支。
- **布局应验结果，不应锁 CSS 文本。** `feedback:13–15` 的正则锁定 `54px`、`16px` 及声明顺序，不能证明真实布局。在已有浏览器布局测试中比较通知容器与标题栏的实际边界；jsdom 只验 `Gateway notifications` 语义容器。`i18n:143` 与 `draft:90` 的禁用侧栏语言按钮和 `.nt-rail__footer` 断言重复。
- **不应把 mock 产生的数据误记为服务商能力覆盖。** `google-web-json:29–33` 由 fixture 生成账号、runtime key 和模型；实测的是真实控制台向 API 发送 grant/revision，并把返回草稿纳入 CAS 保存，不是 Cookie 解析、登录或上游能力。五个浏览器入口组合和五个 JSON 组合均有映射价值，但不必全用完整壳重复跑：保留分支独特的全链路用例，把其余 `preset → family` 复用同一参数表，在专用新增账号组件/dispatch 层验证；保留至少一条从真实入口到 dispatch 的接线证明。`useGeminiManualAddSession.ts:189–218` 明确区分 browser 与 JSON。
- **刷新测试不要同时保留三套全壳忙闲断言。** `draft:130` 的禁用/解禁可以并入 `151` 的成功刷新（还要求最终发布）；`189` 留失败共用状态，`218` 留失败不清理旧诊断。`feedback:70` 保留焦点恢复和反馈位置，移除重复的忙闲断言。`useConsoleRouteData.ts:61–76,119–129,246` 是并发/发布拥有者；其 hook 测试 `useConsoleRouteData.test.ts:22,37,52,70,80` 覆盖安全发布和生命周期，并非完全替代手动刷新入口。
- **现有用例标题还有两处证据偏弱。** `groups:123` 是单账号成员选择后 AUTOSAVE，不应仅依标题推定跨池原子移动已覆盖；如果目标确实是 move，应检查同一提交中源池移除且目标池新增。`feedback:18` 验多个通知同时存在和无内联横幅，没有推进时钟验证“temporary”；期限应在 toast 自己的测试验，而非重复启动控制台。

### 逐项核对

| 文件与起始行 | 独有保护与处理建议 |
|---|---|
| `accounts:13` | 同修订且草稿相符时优先后端汇总，账号停用状态来自汇总；保留，去掉无关旧文案断言。对应 `useConsoleAccountSelectors.ts:70–89`。 |
| `accounts:104` | 旧汇总中的孤儿 provider/账号不得被渲染；保留，不与上一条合并，前者校验数据来源、此条校验可见范围。`accountLedgerSections.ts:341–388` 负责按实际 provider 建节。 |
| `accounts:176` | 同厂商的 Qwen API/Web 池独立显示；保留两个实际池断言，收窄旧 `Alibaba / Qwen` option 的历史实现断言。 |
| `accounts:216` | 新增账号贯通自动 ID、保存和 API Key secret patch；保留真实提交；自动 ID 边界已有 `credentialAutoId.test.tsx:25`，无需扩展壳层断言。 |
| `accounts:311` | 换密钥保留 ID、元数据及禁用状态；保留，和新增及纯改名不是同一失败模式。`useCredentialDialogEditor.ts:301` 另体现 Keep 不覆盖已暂存材料。 |
| `accounts:394` | 没有池时不能直接加账号，但可加服务商；保留禁用/启用接线，静态空态/旧入口文案可下沉或去重（`AccountsLedgerWorkspace.tsx:233`、`EmptyProviderLedger.test.tsx:21`）。 |
| `codex-actions:26` | 展开子行后显示权益组标签且调度开关反映账号状态；保留权益标签，基础展开/开关存在性由 `codex-library-rendering:48` 承担。 |
| `codex-actions:82` | 账号开关暂停显式 credential，而非整池；保留。把两个独立 `toContain` 改为同一 provider、同一 credential 的结构化断言，另断言另一账号未变。 |
| `codex-actions:131` | 单账号测试对话框固定账号，经 `probeProvider` 发目标作用域，不走 `probeCredential`，Esc 恢复焦点；保留独有的作用域/入口/焦点。`PilotActionDialog.tsx:22,95`。 |
| `codex-actions:199` | 改自动测试间隔后保存，随后一次聚合 probe 传池作用域、两个账号和 `AbortSignal`；保留运行接线，可把 V2 默认页签及“保存不改账号策略”的重复部分交给 `test-plans:9`，不要删运行断言。 |
| `codex-library-rendering:13` | 已有 Codex provider 但无账号时展示空库，不触发提交；保留 provider-specific 空展开，不等于没有任意 provider。 |
| `codex-library-rendering:48` | 多类别账号归于一棵展开树；保留 `aria-expanded` 和具体账号，删对 row 总数、旧 JS prompt、旧区域 CSS 的不必要耦合，除非明确列为产品契约。 |
| `codex-library-rendering:105` | 状态切换过滤活动/禁用池，且不保存；例子其实是 OpenAI，可改名移出 Codex 套件；与 `pool-view:16` 合并前核对后者是否也覆盖禁用反向筛选。`useConsoleAccountSelectors.ts:91–115`。 |
| `codex-library-stats:13` | 父子都从轮询显示 `32`，不请求单独用量；保留负请求断言和父/子接线。账号编辑页签/ID 和下一条可去重；排除“真实数据已轮询”解读。`useConsoleRouteData.ts:185–220`、`accountLedgerSections.ts:498–499`。 |
| `codex-library-stats:142` | 编辑所选账号保存仍是原 ID，关闭弹窗；保留。`accounts:311` 是替换密钥并维持禁用状态，不完全重复。 |
| `draft:33` | 相同 revision 的权威刷新也弃置暂存组，不自动提交；保留，独立于请求去重。 |
| `draft:61` | 干净、仅表单输入均不阻止离开，进入真实脏草稿才阻止；保留事件行为，不直接断言监听器实现。`useConsoleDraftPersistence.ts:69–79`。 |
| `draft:90` | 用户无侧栏语言按钮；与 `i18n:143` 合并，去掉 `.nt-rail__footer` 测试。 |
| `draft:101` | 成功的权威快照清理活动修复诊断；保留，与失败保留是相反路径。 |
| `draft:130` | 单次手动刷新禁用再启用；推荐并入 `151`，不丢弃成功路径按钮保护。 |
| `draft:151` | 多触发仅增加一次读取，并发布成功结果；保留计数与可见结果。 |
| `draft:189` | 合并失败时共用忙闲状态，并呈现错误；保留失败特例。 |
| `draft:218` | 权威刷新失败产生新错误，同时保留旧修复诊断；保留两者共存。 |
| `draft:246` | `1abc`、`-1` 不保存也不验证；科学记数法能保存；保留至少一条表单无副作用 + 成功保存，解析边界可在 `accountGroupDraft.ts:131` 下沉成表驱动；`EntitlementMultiplierControl.tsx:48–77` 仍需无效态和确认接线。 |
| `feedback:13` | CSS 静态正则位置断言；改浏览器几何约束，或明确只验 CSS 源码，不计布局实测。 |
| `feedback:18` | 多个独立错误在统一通知容器并存、无 stage banner；保留通道共存。fixture 只在本用例主动注入 inventory/pressure 失败，其余断言来源应显式安排或收窄。 |
| `feedback:39` | 只读告警且新增入口确实禁用、无提交；保留，比纯文案检查强。`useConsoleFeedbackToasts.ts:64–71`。 |
| `feedback:54` | 标准空态、无冗余指导；低价值，和 `accounts:394` 去重，如需验证设计机制放到 `AccountsLedgerWorkspace.tsx:233` 的组件层，不锁 `.n-empty`。 |
| `feedback:70` | 刷新错误走 toast、无 stage banner、焦点恢复；保留焦点和位置，收窄与 `draft:189,218` 重叠的刷新断言。 |
| `gemini-business:19` | Business browser 捕获后 JWT 走 secret patch；保留，属于不同的敏感材料分支；不证明 JWT 或上游登录实际有效。 |
| `gemini-canvas:19` | 自动轮询并合并两个 Canvas family 草稿；保留双 family 合并及选定 pool 断言。`useGeminiManualAddSession.ts:53–85,229–242`。 |
| `gemini-canvas:206` | 用户“继续”走 `completeGeminiAuthSession`，再读取和提交；保留，与自动发现成功不同。`useGeminiManualAddSession.ts:90–128`。 |
| `google-web-import:36` | AI Studio 浏览器按钮把 `aistudio-web-reverse` 映射到 `aistudio-web`；可把请求精确断言移入 `:57`，省掉重复全壳 render。 |
| `google-web-import:37` | Gemini Web 浏览器入口选中 `gemini-web-chat → gemini-web`，无 API Key 控件；映射和控件仍应验，可下沉至专用新增组件。 |
| `google-web-import:38` | Canvas 浏览器入口选中 `gemini-canvas-browser-relay → gemini-canvas`；有 `gemini-canvas:19` 的 provider-specific 完整流程，但全局通用入口仍需一条接线或组件映射，不能直接视为逐断言重复。 |
| `google-web-import:39` | Flow browser 将真实自定义池 ID 与 `flow-web` 同时交给 API；可下沉家族映射，别从 JSON 同名分支推定浏览器接线。 |
| `google-web-import:40` | Stitch browser 同样区分池 ID 和 `stitch-web` family；保留参数组合，可下沉；无真实登录或模型能力证据。 |
| `google-web-import:57` | AI Studio terminal response 不调 complete，合并 existing 和 new runtime key，补 `gemini-3.5-flash-lite` 路由；保留。 |
| `google-web-json:11` | AI Studio JSON 带原始输入/grant/revision，CAS 保留旧账号、不 poll/probe；目前没有专门断言新 runtime object key，可下沉参数化入口（不要声称验证了 key 持久化）。 |
| `google-web-json:12` | Gemini Web JSON 额外证明 `synthetic-private-cookie` 只进 `replace`，不进 document；保留完整链路并建议断言准确 patch 路径。 |
| `google-web-json:13` | Canvas JSON one-shot 与 Canvas browser 双 family 流程不同，但本行没有新 key 或专项差异断言；可保留 family dispatch 的组件参数测试。 |
| `google-web-json:14` | Flow 保留 runtime key 但不虚构模型或路由；保留完整链路及 `model_routes: []`。 |
| `google-web-json:15` | Stitch 有 `stitch-design` 路由与手选模型结构；保留完整链路；fixture 输入模型已知，不是发现能力测试。 |
| `groups:19` | 双击改名和倍率二次确认各自保存，倍率文案反映旧新值；`CredentialGroupsWorkspaceActions.test.tsx:99,127` 已验交互，可在这里保留最终文档和确认前不得提交。 |
| `groups:123` | 单账号成员变更穿过提交层；保留成员文档断言，去掉已由组件测过的中间选中态，或补源池/目标池证据对齐标题。`useAccountGroupEditor.ts:182–189,252–262`。 |
| `groups:195` | 新池、整池成员、模型开关/高级规则最后正确持久化；保留最终文档；点击路径已在 `CredentialGroupsWorkspaceActions.test.tsx:152,201` 单独验证，减少中间 DOM 重测。 |
| `groups:290` | Escape 后无提交，仍只有原已有池；交互与 `CredentialGroupsWorkspaceActions.test.tsx:99` 重合，只有全壳无提交独特。若保留，应通过受控时间越过 autosave 防抖，而不是仅即时检查。 |
| `i18n:143` | 中文默认 locale 和标题栏刷新接线；保留 locale + 可访问导航，去重 `draft:90`，避免用类名证明几何位置。 |
| `model-mapping:13` | 真实自动保存、重开、清除 map 字段且不运行 probe；保留持久化来回；`ProviderModelMappingDialog.autosave.test.tsx:11,54,80` 覆盖组件编辑/无挂载写入等细节。 |
| `model-mapping:78` | 保存失败但保留编辑，再次修改后提交且警告消失；保留后端回执与本地状态联动，不能用纯组件删除测试替代。 |
| `nvidia-cards:55` | 一次池级操作暂停/恢复全部显式账号，恰好两次提交；保留，独立于 `codex-actions:82` 的单账号作用域。 |
| `nvidia-cards:82` | 父视图显示继承模型和账号专有模型，兄弟账号不互相泄漏；保留，纯模型集合组合可归 `cardModelTraffic.ts`，壳只验一条父/子接线。 |
| `nvidia-cards:103` | 真实 UI 父行和详情起始显示 mock 返回 `47`，点击刷新后父行变 `48`；保留因刷新而变的断言，不与 `codex-library-stats:13` 的请求预算互替。 |
| `operations-toolbar:11` | 壳层搜索/排序按已载入请求工作，`1 / 2`、空结果、清空恢复，不再请求审计也不提交；保留服务端无调用及总量，列表排序/键盘节点更细分由 `OperationsWorkspace.adoption.test.tsx:26` 承担。`OperationsRequestPanels.tsx:71–85,136,236`。 |
| `pool-actions:8` | 取消无写入并恢复焦点，确认后保存且清理路由/组引用；保留，补上真正的密钥证据或改名。`providerRemovalDocument.ts:6,23–27`，`ProviderRemoveDialog.test.tsx:37` 的未确认时机不是同一覆盖。 |

**未逐项审完：28 个实例、10 个文件。** `pool-toolbars`（1）、`pool-view`（1）、`pool`（4）、`provider-settings`（4）、`qwen-target`（3）、`revision-conflict`（2）、`route-loading`（3：运维、密钥、设置）、`shell`（6）、`test-plans`（1）、无后缀 `BrowserConsoleApp.test.tsx`（3）。以上只用于索引和识别重叠，不计入已审批次。

## 记录 8

完成剩余 **28 个实例、10 个文件**的静态复核。两批共覆盖 `BrowserConsoleApp*.test.tsx` 的 **83 个实例**（含 `it.each` 展开）。未改文件、未运行测试。以下路径均相对于 `apps/desktop/src/features/console/`，`X:行` 指 `BrowserConsoleApp.X.test.tsx:行`。

### 三个专项结论

- **`pool-view:16` 不是状态筛选用例。** `:52–67` 操作的是“接入形式”的 OAuth/API 与搜索，未点击任何状态选项，且 Alpha/Beta 均没有停用安排。`codex-library-rendering:105,162–170` 才验证活动与禁用池双向切换、无保存。可以把状态实例迁入凭据池测试，但不能直接删除。`pool-view:69–80` 另验真正从服务商设置进入站点健康并选定官方适配器，是不同责任。
- **`groups:123` 已断言最终同一提交同时呈现两池成员结果。** `:184–192` 的 `toHaveBeenLastCalledWith` 要求 `group-a.provider_credential_ids: []` 和 `group-b.provider_credential_ids: ["acc-prod-1"]` 同时存在。前轮“未同时断言”的描述不准确。它没有证明原子移动：`:169–182` 先完成目标池的添加，再完成源池的取消，是两个独立 UI 操作，未对中间提交次数或快照设限。同时更正：`groups:290` 已在 `:297–304` 用假钟推进 **1300 ms** 再查无提交，不需补这一动作。
- **`pool-actions:8` 实际继承的是被删池的 provider-level 描述符。** `:11–18` 展开默认 `routeConfig` 却只替换 `document`；`BrowserConsoleApp.api-fixture.ts:122–134` 给它留下 `{ path: "/providers/0/api_key", configured: true, preview: "sk-***" }`，对应首位被删 `pool`，不是保留的 `other`。`pool-actions:33–36` 只断言文档，夹具也没有实际 vault（`BrowserConsoleApp.api-fixture.ts:4–16`）。可显式加被删 `/providers/0/credentials/1/api_key` 与保留 `/providers/1/credentials/0/api_key` 两个 configured 描述符；断言完整 `secretPatches` **只**含 `{ path: "/providers/0/credentials/0/api_key", operation: "keep" }`，不在文档中塞假明文。`credentialDocument.ts:393–441` 按稳定 provider/credential ID 重映射幸存者，跳过被删者；这个测试只能证明请求构造，不能证明真实 vault 持久化。

### 余下 28 个实例

| 实例 | 当前证据及优化候选 |
|---|---|
| `pool-toolbars:14` | 权益池 tab/search、模型状态/search 确实进入标题栏；模型状态被点选且非 drag region，发送未观测到 `drag`，筛选无提交（`:30–55`）。保留 portal 与拖动桥负断言；标题中的 `180px`/`44px` **没有断言**，应改名或移到浏览器几何测试。重复的 `.nt-credential-pool-header` 缺席断言不证明布局。 |
| `pool-view:16` | API/OAuth 切换、按大写域名搜索、空结果和无提交（`:52–67`）；真实设置入口可打开站点健康，`openai-status` 设置固定只读 URL（`:69–80`）。保留两个独有契约，可将官方 URL 细节下沉到 `SiteHealthAdapterFields.tsx:53` / 官方适配器组件测试；“single-row”“status”均未由当前断言证明。 |
| `pool:25` | 非身份子类 provider 的设置从默认容量 `100` 改到 `80`，启用自动补号/剔除，三字段进一次提交（`:96–124`）。保留，改按 provider ID 定位结构化布尔/容量断言，避免任意对象里的字符串命中。 |
| `pool:127` | 无直接驱动但有补号队列时，手动补号可用、手动剔除禁用；尝试打开自动剔除仍被拒绝，保存只启用 refill（`:222–241`）。保留两类能力非对称和副作用契约；完整 claim URL 是显示合同而非队列联调。 |
| `pool:244` | 管理 API 接两次相同 provider 请求，`created: true/false` 对应投递成功/已有未完成通知（`:322–348`；`useCredentialPoolActions.ts:181`）。保留前端映射；重命名可避免把后端去重算法说成已测试。 |
| `pool:351` | 先 preview，预览后没有旧 `pruneCredentialPool` 或提前 apply，选定后提交 `expectedRevision: "r1"`、`previewDigest: "digest"`、账号 ID 并展示回执（`:403–431`）。保留整个破坏性操作门槛，不以下层弹窗纯交互替代；这是 mock 回执，不是真归档。 |
| `provider-settings:24 [undefined]` | 无 preset 的 `openai_compatible` 可修改元数据，保存稳定 ID、路由和 secret `keep`，重开读到新 URL（`:13–16,26–40`）。保留作为自定义 provider 主流程；默认 tab 的外观断言可只跑一变体。 |
| `provider-settings:24 ["openai"]` | 同流程验证有 preset 的 API provider 接入可编辑目标。两条 fixture 只有 `preset` 不同；若将适配资格做成窄层参数测试，可只留一条全壳 CAS，但不能无替代丢掉类型变体。 |
| `provider-settings:43` | 错误 URL 阻止保存、取消恢复原 URL，未保存标签关闭后不渗入重开的表单（`:45–54`）。保留自动保存入口的无副作用证明，其余字段校验可下沉到表单。 |
| `provider-settings:57` | 普通错误显示保存失败，显式“重试保存”最终已保存（`:59–67`）。当前没有断言第二个请求的内容，标题“revision/secret flow”偏宽：补 `expectedRevision`、`Retry name` 和准确 `keep`，或改标题仅称显式重试。 |
| `qwen-target:26` | 普通 Qwen 父默认目标改变前必须确认固定旧目标；已有继承 credential 仍走原 endpoint，有覆盖的继续走原覆盖，两个 API key `keep`、CAS 版本不变且无 probe（`:28–46`）。保留材料受众边界，`qwenProviderEndpoint.ts:6` 是结构变更所有者。 |
| `qwen-target:48` | 取消不完整工作空间后重开仍为 `workspace-a`，无 commit/`probeCredential`（`:50–54`）；与普通 URL 取消不是同一个编辑器。标题“不 probing”也可补 `probeProvider` 以对齐。 |
| `qwen-target:56` | autosave 失败显示错误，重开仍见 pending 且提示尚未生效；继续修改后只更新父目标，两个账号目标不变（`:58–71`）。保留 staged/active 区分和重试后的受众边界。 |
| `revision-conflict:9 [false]` | API 409 后仅重试一次，基于 `r2-background`、合并后台 `expires_at: 20`，保留 secret 并能从重开表单确认（`:19–24,45–54`）。保留接线，合并矩阵由 `commitRouteDraft.ts:14–25` 与 `rebaseRouteDraft.test.ts` 分担。 |
| `revision-conflict:9 [true]` | 重叠改名不盲重试（只一次提交）、服务端标签保持 `Remote name`，本地输入仍为 `New name`，暴露冲突提示（`:35–43`）。与不重叠的通过路径独立，保留。 |
| `route-loading:12` | `getRouteConfig` 挂起和失败均可访问运维；显示运行负载与依赖，挂起时有请求详情输入/服务端筛选入口，失败不写配置（`:22–41`）。保留路由依赖隔离；去掉与运维自身套件重复的非关键展示断言。 |
| `route-loading:13` | 同一故障条件下密钥工作区仍有新建入口、搜索和排序，无提交（`:25–41`）。保留密钥独立入口；旧说明和 `.nt-console-toolbar` 的缺席不属于故障隔离。 |
| `route-loading:14` | 同一故障条件下辅助入口“设置”保持语言控件可达，无提交（`:14,25,39–41`）。`consoleNavigation.tsx:48` / `BrowserConsoleApp.tsx:127,197` 是独立分支；正常设置 smoke 不替代失败路径。 |
| `shell:16` | active repair 通过通知暴露具体 JSON 路径 `/providers/0/credentials/0/id`（`:40`）。`draft:101,218` 不验路径，`feedback:70` 只验错误文字；可把路径断言搬入已有诊断场景，减少完整启动。 |
| `shell:43` | `getAccountGroupSummary` 自定义拒绝通过 toast 反馈（`:45–53`）；与 `feedback:18` 已验的 `summary unavailable` 是同一通道。若关心功能而非透传文本，应把它改为“告警 + 本地快照真实可用”的断言，或并入多通道用例。 |
| `shell:56` | 三个管理工作区入口存在；六条旧名称与“原始文档”不可见（`:62–75`）。并未证明 “only”；建议限定管理导航分组检查实际允许清单，不把合法的运维/密钥入口一起排除，不锁一串旧文案。 |
| `shell:78` | 实际点击辅助设置可进主题、语言和设置分类（`:90–96`）；`route-loading:14` 是相同入口的故障路径。保留主题/分类或结构意义；“under divider”未测几何，品牌 class、旧 HUD 缺席可剥离。 |
| `shell:101` | 折叠/展开不卸载选中的导航节点，`aria-expanded` 和 `aria-current` 正确（`:111–126`）。标题 “persistent” 若指跨重挂载/重启，目前未验证；应改为保留 rail identity，或显式重挂载再验持久化。 |
| `shell:129` | 非 Codex 的两条真实配置行在统一树内分别显示组别、调度开关、测试/删除操作（`:191–204`）。保留介于通用组件和 provider 路由之间的接线；`:181–187,189` 多条历史文案缺席不必全锁住。 |
| `test-plans:9` | 保存 V2 pool 策略只改 provider 间隔，原本显式存在的账号策略不变，而且两个 probe 都不调用（`:14–16,27–37`）。有别于 `codex-actions:199` 的实际运行 probe 与“账户原本无策略”，应保留这两个差异，页签默认态选一处验。 |
| `BrowserConsoleApp.test.tsx:21` | LongCat 真配置行可见且缺遥测显示 `—`，不会显示 demo；可打开账号详情（`:63–70`）。关键是缺遥测不伪造，建议按业务列断言占位，不只数两个 `—`；详情默认页签可去重。 |
| `BrowserConsoleApp.test.tsx:73` | 自定义 provider 可创建禁空池，恰一次 autosave、无 `replace`；与 `backgroundDiscovery.test.tsx:16` 的纯创建、`EmptyProviderLedger.test.tsx:21,49` 的可显示/无伪账号重叠但不是同一层。保留一个真正提交边界，收窄历史字段缺席（`:95–119`）。 |
| `BrowserConsoleApp.test.tsx:122` | Gemini Web 合并多个内部 provider 的账号，Canvas 单独展开、Business 独立可见，内部 `/u/1/` 行不外露（`:171–181`）；`accountLedgerSections.ts:211–241` 是合并所有者。保留真实树分离接线；不锁未发生用户交互的无关视觉结构。 |

## 记录 10

只读审完 **8 个文件、41 个独立用例**（18 个样式、11 个 shell、12 个 auth），无剩余。以下结论是源码与断言核对，未运行 Vitest、浏览器或原生桌面，未改文件。路径相对 `apps/desktop/src/`。

## 样式：哪些可以退役，哪些仍需替代覆盖

最明确的历史债是三套翻转卡片。对 `ProviderLedgerCard`、`CredentialGroupCard`、`ModelPoolCardView` 的全 `src` 符号检索只找到各自定义，没找到调用点。当前凭据池在 `AccountsLedgerWorkspace.tsx:210` 挂载 `CredentialDirectory`，模型池在 `ConsoleModelWorkspace.tsx:88` 挂载 `ModelPoolWorkspace`，权益池成员在 `GroupDirectoryContent.tsx:29–49` 使用表格。**`ProviderAccountCard` 仍有生产调用**（`AccountsLedgerWorkspace.tsx:189`、`GroupDirectoryContent.tsx:50–51`），不能因旧卡片退役而连带删掉它的覆盖。

| `styles.test.ts` 用例起始行 | 审查建议与替代证据 |
|---|---|
| `:20` palette aliases | **保留收窄**。`styles/foundation.css` 的 `.neuro-root` 应把 Gateway 语义变量接到共享 palette，且无 Provider 时有 `Canvas` 回退；这是真实集成边界。不要把整个聚合 CSS 的拼写禁令等同于主题正确。`features/shell/AppShell.test.tsx:149` 仅验主题切换标记，不能替代颜色 token 验证。 |
| `:33` legacy purple / radial gradients | **退役精确旧色值黑名单**，如仍要保留“不绕过共享 palette”的设计治理，并入 `:20` 的语义约束。该测试既无法发现换一种写法的旧皮肤，也会误伤新界面其他合法用途的渐变。 |
| `:39` focus / reduced motion / group picker | **拆分**。共享包的媒体查询存在性应归包自身；本地 `112px`、退役 selector 黑名单不作行为门禁。已由 `features/console/AccountRoutingPoolSelect.test.tsx:26,61,73` 覆盖自定义 popup、Escape 回焦和方向键；实际 forced colors / reduced motion 尚无等价浏览器证据。 |
| `:53` status semantic aliases | **合并至消费方契约**。共享 `.n-tone-*` 与 `.n-notice` 私有 CSS 不在本仓重测。消费方已有 `features/console/AccessKeyCashDialog.test.tsx:134–146` 的账单状态与 badge，以及 `BrowserConsoleApp.route-loading.test.tsx:22` 的加载 `status` 与 Notice。颜色呈现仍需视觉验证，不能以 class 断言代替。 |
| `:61` cascade order | **更新**。`styles.css:1,27–37` 明确真实加载顺序，应验证有效 import 的相对顺序而不是注释 `/* Application shell and card surfaces`。共享 `.n-table-scroll` 私有规则与退役表格类名可移出；窄屏实际溢出尚无等价覆盖。 |
| `:71` flippable entitlement cards | **退役整条旧卡片断言**。`GroupDirectoryContent.tsx:29–49` 当前是范围切换、搜索、表格和分页；替代行为证据为 `features/console/BrowserConsoleApp.groups.test.tsx:123,195` 的移动账号、配置模型、自动保存。共享表头 sticky 若仍是验收项，另归实际表格滚动测试。 |
| `:90` tooltips / hidden heading | **拆分更新**。用真实消费者验证 accessible name、键盘和标题展示，不锁共享 tooltip 颜色或 toolbar 实现；`ModelPriorityList.tsx:23` 仍依赖 `.nt-visually-hidden` 作为 `role="status"`，不能把该 utility 当死样式。`AppShell.test.tsx:69,95–99` 覆盖当前可访问 heading，但不证明 visually-hidden 的渲染。 |
| `:98` autosave status / actions | **更新**。`ConsoleRouteWorkspace.tsx:149`、`ConsoleWorkspaceHeaderActions.tsx:35` 有真实 `role="status"`。将保存状态与可操作性作为测试目标；`BrowserConsoleApp.groups.test.tsx:123,195` 已验保存请求，但不替代状态播报或窄屏可点击。`ProviderAccountCard.tsx:222–224` 仍使用 `.nt-pool-card-actions`。 |
| `:103` input / account grid / navigation | **拆分**。旧 `.nt-entitlement-account-grid` 和共享输入精确 padding 不应阻断新 UI；导航收起、DOM 身份、键盘焦点已由 `AppShell.test.tsx:105–123`、`BrowserConsoleApp.shell.test.tsx:101–126` 覆盖。窄屏横滑、切换按钮隐藏和不溢出仍需要真实布局验证；不要保留 `186px/52px` 作为行为代理。 |
| `:122` fixed two-face header | **退役**。只守旧 `ProviderLedgerCard.tsx:112,223` 前后面结构。现行凭据树的设置入口、模态框、回焦由 `features/console/AccountsLedgerWorkspace.provider-card.test.tsx:36` 和 `../e2e/console.credentials.spec.ts:12` 覆盖；无需为新模态框补旧卡等高契约。 |
| `:138` two-face title truncation | **退役旧卡断言**；若保留长标题可用性，目标改到真实凭据行/设置入口，验证窄屏不溢出和完整可访问名。`../e2e/console.provider-settings.spec.ts:53–61` 只验长端点，不验长服务商标题。 |
| `:146` front progress placement | **退役**。`ProviderCardFrontBody.tsx:73` 只被孤立的 `ProviderLedgerCard.tsx:167` 调用。无需为删除的进度区补布局同义测试。 |
| `:151` shared popup colors | **合并**。`features/console/AccountRoutingPoolSelect.test.tsx:26–38,73–81` 已覆盖真实 listbox、checked 和键盘，不需固化共享包的高亮 CSS。若颜色/对比度是硬要求，仍需共享包或浏览器验证。 |
| `:157` `292px` provider grid | **退役旧 provider-grid 的 `292px` 断言，拆开仍在线的账号卡**。账号卡现于 `GroupDirectoryContent.tsx:50–51` 等位置调用；可在实际弹窗验证窄屏不溢出，而非要求精确 `292px`。 |
| `:163` wide/narrow provider settings | **删旧 `.nt-provider-card__face` 子断言，保留响应式意图并改测实际模态框**。`ProviderPoolAdapterBar.tsx:78`、`ProviderRefillCard.tsx:323` 仍使用对应 grid。`../e2e/console.provider-settings.spec.ts:9,53–61` 已验 320/1024 宽度、长链接与不溢出；没验宽屏并排/窄屏堆叠，若是硬要求，应补几何断言后再移除该部分。 |
| `:170` retired primitive / toast | **退役旧类名与动画黑名单**。`components/AppToast.test.tsx:12,47` 已覆盖主题内挂载及错误 alert/寿命，`features/console/BrowserConsoleApp.feedback.test.tsx:18,39,70` 覆盖通知和无冗余内联 banner。如果仍有共享组件迁移治理，将其单列，不要把旧字符串判定称为 UI 验收。 |
| `:175` WebView2 password reveal / focus seam | **保留收窄**。`styles/unified-design-system.css:264–269` 与 `styles/auth.css:139` 对应实际专用选择器；当前 `/input::-ms-reveal[\s\S]*display:\s*none;/` 可以跨到无关规则而误绿，应限定同规则块。`AuthControls.test.tsx:88–110` 只验证自定义显隐与焦点，不能证明 WebView2 没有第二个 reveal 或视觉焦点裂缝。 |

`features/console/cashBillingStyles.test.ts:5` — **拆分更新**。`AccessKeyCashDialog.tsx:190–204` 现在使用 `DataTable`；`AccessKeyCashDialog.test.tsx:134–153` 已验证标准 table、行标题、语义状态、原生 disclosure 展开保持，并有相同旧类名 DOM 检查。可去掉独立文件中的旧皮肤黑名单及重复检查；弹窗不出视口、表格内部滚动、长 receipt 标签换行仍是真契约。现有测试没有实际几何证据，不能把 `960px/680px/60dvh` 的删除当成完成验证。

## Shell：11 条

| 用例起始行 | 审查建议 |
|---|---|
| `features/shell/AppShell.test.tsx:51` | **保留**：Enter 激活、`aria-current`、焦点/DOM/草稿保留；`:63` 的 `n-navigation-item` 不必作为行为条件。实际 owner `AppShell.tsx:227–260`。 |
| `AppShell.test.tsx:72` | **更新**：保留同一 header 中的标题、搜索、分类及无返回动作；删除冗余 `.nt-settings-subheader` 不存在断言 `:100`。标题说「subheader」但 `:99` 明确是同一个 `header`；`onRefresh` 是通用 shell 插槽，真正设置页在 `BrowserConsoleApp.tsx:167–169`、`ConsoleShellBoundary.tsx:92–95` 都不传刷新，勿将夹具 `:97` 当产品要求。 |
| `AppShell.test.tsx:105` | **保留/可合并重复**：`aria-expanded`、同节点和键盘焦点是关键，`:115–116` 私有类可退；集成 `BrowserConsoleApp.shell.test.tsx:101–126` 重测收起路径，但此条有 Enter 恢复。 |
| `AppShell.test.tsx:126` | **保留**：同一刷新节点、稳定标签与 busy 阻止二次调用；owner `AppShell.tsx:326–334`。 |
| `AppShell.test.tsx:149` | **保留**：主题 provider 标记与英语 Refresh 可见；`:159` 的 `n-icon-button` 不必要。不是 auth 入口语言切换的替代。 |
| `AppShell.test.tsx:163` | **保留但注明 Tauri seam**：测试 `@tauri-apps/api/window` mock；实际 `App.tsx:109` 启用 `showWindowControls`，`AppShell.tsx:337` 接线。不同于下面 WebView2 注入 bridge。 |
| `features/shell/DesktopWindowChrome.test.tsx:14` | **保留**：无 bridge 无窗口操作、快捷键不被截获，owner `DesktopWindowChrome.tsx:18–20,50`。 |
| `DesktopWindowChrome.test.tsx:20` | **保留**：`ready`、三条 bridge 命令、无重复连接按钮；可去 `:31` 私有皮肤类断言。owner `DesktopWindowChrome.tsx:43,53–59`。 |
| `DesktopWindowChrome.test.tsx:36` | **保留并补断言**：现有清理只检 `keydown`，owner `DesktopWindowChrome.tsx:41–47` 同时注册、移除 capture mousedown；补卸载后拖拽不发送。此处未发现产品监听器泄漏。 |
| `DesktopWindowChrome.test.tsx:50` | **保留**：当前 `interactiveSelector` 防止拖拽接管真实工具栏输入，空白区拖动/双击分派不同动作（`DesktopWindowChrome.tsx:30–39`）。测试不是系统窗口真实移动证据。 |
| `features/shell/TrayMenu.test.tsx:8` | **保留并补精确命令断言**：`TrayMenu.tsx:19,28,42,47–74` 持有 Web/Tauri UI 管线；`main.tsx:42–48` 及 `main-tauri.tsx:36` 有生产入口。`:16–17` 只间接验证开机启动 UI，未精确断言 `tray_startup` payload；`:22` 发了 Escape 未验证关闭/回焦。不能冒充 Windows 原生菜单验证，另有 `../src-tauri/src/tray_popup/windows/tests.rs:11–23` 的菜单模型用例。 |

## Auth：12 条

| 用例起始行 | 审查建议 |
|---|---|
| `features/auth/AuthBoundary.i18n.test.tsx:50` | **迁到真实入口再退役原断言**。`AuthBoundary` 全 `src` 检索仅测试引用；生产 `main.tsx:55–66` 挂载 `ConsoleShellBoundary`，实际嵌入 `LoginPage` 路径在 `ConsoleShellBoundary.tsx:140–147`。迁入 `ConsoleShellBoundary.test.tsx` 或 browser E2E，使用 shell 的语言切换动作，验登录 heading、label、button 同步切换。不能只删除：当前 E2E 登录未验语言切换。 |
| `AuthBoundary.i18n.test.tsx:68` | **同样迁移**。生产检查中分支 `ConsoleShellBoundary.tsx:104–119` 有同一状态内容；在真实入口验证 checking heading / Notice，避免继续保护测试专用 wrapper。 |
| `features/auth/AuthControls.test.tsx:35` | **保留**：原生必填、password/autocomplete/name、Enter 原样传值，对应 `LoginPage.tsx:34`；E2E 成功登录没测空输入或空白字符。 |
| `AuthControls.test.tsx:49` | **保留、可加强**：当前直接渲染 busy，没有验证进入 busy 前后同一 label/节点；用 rerender 更贴合 `keeps ... stable`，保留 `aria-busy`、真实 alert、禁止点击。 |
| `AuthControls.test.tsx:60` | **保留**：`BootstrapPage.tsx:33–46` 特意 trim 比较确认值，但向会话交原 token；这不是普通成功 E2E 的重复。 |
| `AuthControls.test.tsx:75` | **保留、可加强**：`:78` 只验创建按钮 disabled，未实际模拟重复提交；`:79–85` 已验错误页 retry 的阻止与成功回调。对应 `BootstrapPage` 与 `SessionErrorPage` 两个入口。 |
| `AuthControls.test.tsx:88` | **保留行为，移除 `:94,96` 样式类**：初始焦点、显隐、失败保留草稿、取消回焦、重开清值和复原 password。`SecretConfirmDialog.tsx:36,51–102` 持有提交与控件。 |
| `AuthControls.test.tsx:113` | **保留**：延迟 promise 未完成时关闭/取消/输入/Escape 锁住，成功才关闭并回焦；不是成功回调 mock 的平行重复。 |
| `features/auth/ConsoleShellBoundary.test.tsx:16` | **保留并校正标题**：实际验证未登录可进入设置并向 `showSettings` 发 `category: "backend"`，不验证真实修改保存或连接；生产入口 `ConsoleShellBoundary.tsx:79–103`。 |
| `ConsoleShellBoundary.test.tsx:58` | **保留**：错误时网络入口与已挂载的 `gateway:open-settings` 两条接线，owner `ConsoleShellBoundary.tsx:48–58,74–76,131–139`。 |
| `ConsoleShellBoundary.test.tsx:78` | **保留**：消费挂载前 `__gatewayPendingSettings` 并清掉，不同于已挂载事件；测试 `:79–85` 证据直接。 |
| `ConsoleShellBoundary.test.tsx:88` | **保留、可补 rail**：已验登录后交接 `initialWorkspace`，生产 `ConsoleShellBoundary.tsx:60–66` 还交接 `initialRailCollapsed`，当前未断言；不要误写成两者已验。 |

直接可做的验证是定向运行这 8 个 Vitest 文件，并按替代位置补跑 `AccessKeyCashDialog`、`AccountRoutingPoolSelect`、`BrowserConsoleApp.shell/groups`；涉及真布局、强制颜色、减少动效或 WebView2 原生 reveal 的条目，须另做浏览器/原生验证，不能用 Vitest 绿灯替代。

## 记录 11

静态逐例审了 **96 个实例、14 个文件**，未运行测试、未改文件。边界：`AccessKeyCashDialog.test.tsx:57` 至 `AccountLibraryPager.test.tsx:115`，包含两端。**余集**从 `AccountRoutingPoolSelect.test.tsx:26` 起，按 ASCII 顺序到 `CredentialTestScopeDialog.test.tsx:74` 止；`Cursor*` 不在本分片。以下文件均在 `apps/desktop/src/features/console/`，行号为用例声明；参数化用例逐行列出。

**优先优化项：** `AccessKeyLedger.layout:109` 把 CSS 正则当成 44px/滚动条验收，`AccessKeyEditorLayout:36` 把修饰 class 当成真实宽度，二者应把像素/滚动断言迁到浏览器几何测试。`AccessKeyHeader:12` 与前者重复验证 portal，可合并但保留创建后焦点恢复、sort/create 仍在 stage 两个独有契约。`AccountLibraryPager:91` 模拟 `getComputedStyle`，有效保护的是“算法尊重 computed track 数”，不是实屏滚动条。未发现仅凭静态证据即可无替代退役的完整用例。

### `AccessKeyCashDialog.test.tsx`（8）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 57 · `paginates recent bills and resets the page when filtering status` | 保留：翻到第二页再筛选会重置页码，防止在有效筛选下显示伪空页。 |
| 73 · `shows frozen actual amounts and old-key IDs without recomputing from the tariff` | 保留：收据金额来自固化记录且保留旧 key ID，不由当前价目推算。 |
| 84 · `keeps unknown settlement distinct from zero and displays all lifecycle states` | 保留：「未结算」不能渲染为 0，生命周期标签不能折叠。 |
| 108 · `distinguishes loading, failure and a successfully read empty ledger` | 保留：加载、失败、真空账本三个不同状态。 |
| 121 · `aborts old requests and clears financial data when authorization is lost` | 保留：撤权清历史财务数据并 abort；不同于普通关窗。 |
| 134 · `uses standard rows, status and disclosures without refetching or replacing retained receipts` | 保留 disclosure 展开、节点/收据不因本地交互替换、仅一次读取；可移除纯样式依赖。 |
| 155 · `preserves the empty-filter status and the recent-history boundary` | 保留：本地筛空不等于空账本，近期窗口不承诺更老收据，也不补读。 |
| 168 · `aborts a pending read on close and ignores its late result` | 保留：关窗取消，迟回执不能恢复弹窗或滚动锁。 |

### `AccessKeyCashEditor.test.tsx`（3）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 13 · `creates a USD limit while retaining count and token quota choices` | 保留：新增请求发送货币上限，选择货币模式不删其他额度类型入口。 |
| 47 · `edits only the cap, shows settled/reserved/available and restores focus` | 保留：预算编辑只提交上限，已结算/保留/可用由快照显示，退出回焦。 |
| 104 · `does not reinterpret token totals as dollars or advertise an unsupported backend` | 保留：旧 Token 额度不能变美元，也不向不支持的后端展示该能力。 |

### `AccessKeyCopyButton.test.tsx`（2）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 9 · `shows a check and Copy only after success, then restores the copy icon` | 保留：`idle → busy → copied → idle`，一次复制；精确状态机宜留组件层。 |
| 32 · `does not show success on failure and releases the pending state` | 保留：失败不伪报成功并释放按钮；与成功定时复位不是同一分支。 |

### `AccessKeyEditor.test.tsx`（6）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 35 · `copies the actual key repeatedly after reopening without storing plaintext` | 保留：重开后实际再请求 `copyAccessKey`，local/session storage 都不含明文（`:49–60`）。 |
| 63 · `shows a copy error and does not copy a late response after leaving` | 保留：业务错误可见，离开后迟回执不能写剪贴板；不由纯按钮状态替代。 |
| 84 · `creates a limited key in the same request and rejects incomplete allowance` | 保留：不完整额度阻止创建；有效额度与创建同一次调用。 |
| 113 · `edits name, expiry, multiple groups and total allowance in the shared secondary dialog` | 保留：同一编辑请求序列化四项，不只验表单。 |
| 167 · `omits untouched quota and preserves time-pass restrictions` | 保留：未触及额度不构造写入，time-pass 约束不丢失。 |
| 185 · `validates nonnegative safe integer allowances without rounding` | 保留数值边界在纯测试，不在全壳重复所有非法输入。 |

### `AccessKeyEditorLayout.test.tsx`（4）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 10 · `maps confirm titles cleanly per locale without mixed-language Rotate密钥` | 保留：确认操作按 locale 输出完整标签，无中英拼接。 |
| 36 · `uses V2 modal widths (440/420/360), 26x24 more button, and 4-button u-btn-52 batch bar` | 更新：`:45–89` 只验 class 与入口，未测 `26x24`、实际宽度；保留四操作、危险语义及对话框入口，几何另测。 |
| 91 · `hides allowance input when unlimited and mounts typed allowance input with presets when limited` | 保留三种额度控件/预设切换；非法数值矩阵由纯测试承担，这里只需保留阻止写入的接线。 |
| 128 · `validates inline group chips and surfaces server save errors cleanly` | 保留本地 chips 与远端错误边界；可收窄与 `AccessKeysSection:27,157` 重复的基础输入路径。 |

### `AccessKeyGroupPicker.test.tsx`（4）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 21 · `keeps multi-selection open, supports keyboard navigation and consumes only its own Escape` | 保留：多选不关 popup，键盘选择与 Escape 不误关父弹窗。 |
| 45 · `searches long lists and allows removing unavailable selections` | 保留：长列表可搜索，已不可选的历史组仍可移除。 |
| 61 · `closes on outside interaction and locks when disabled` | 保留：外部点击关闭和禁用时拒绝交互。 |
| 71 · `keeps the 128-group ceiling while allowing deselection` | 保留：满额只禁增加，不禁反选。 |

### `AccessKeyHeader.test.tsx`（3）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 12 · `places key status and search in titlebar slots, omits redundant API address button, and restores create focus` | 与 `Ledger.layout:109` 合并 portal 断言；保留创建回焦这一独有动作。 |
| 47 · `sorts active keys first by default and supports creation time or name ordering without mutating source` | 保留各 comparator 分支；更新标题或加真实调用方不变证据：`:57–69` 对 `[...keys]` 排序并不能保证生产调用没有原地 `sort`。 |
| 74 · `filters derived key status via segmented pills without changing key lifecycle` | 保留：视图筛选不发 `setAccessKeyEnabled`，不与真正停用重叠。 |

### `AccessKeyLedger.layout.test.tsx`（5）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 17 · `renders single-line rows with progressive hover disclosure, selection column, and top-right pagination` | 保留表格选择、渐进详情和页控 DOM；真实单行/位置只能由浏览器验。 |
| 65 · `remeasures the ledger when clearing a search that hid the table` | 保留：搜索隐藏再恢复触发表格重新测量，不只是筛选结果变化。 |
| 91 · `hides local attribution inputs while retaining local creation defaults` | 保留：本地归属不露字段，但默认值不丢；可与 `AccessKeysSection:98` 共用 fixture。 |
| 104 · `formats activity in local month/day hour:minute and handles invalid dates` | 保留纯格式化与无效日期，避免依赖机器当前日期。 |
| 109 · `renders status and search in the unified 44px titlebar and stage bar below without nested scrollbars` | 更新/合并：`:124–129` 真验 portal 和 stage 分离，`:132–139` 只是 CSS regex；像素和溢出迁浏览器，portal 与 `Header:12` 只留一处。 |

### `AccessKeyLifecycle.test.tsx`（6）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 10 · `disables and enables the same key without revocation or rotation` | 保留：对同一 ID 停用/启用，不走撤销或轮换。 |
| 34 · `requires explicit deletion confirmation and removes only the selected row` | 保留：确认前无调用，删除只影响所选行。 |
| 60 `[inactive]` · `does not offer rotation for a inactive key` | 保留：显式 inactive 分支隐藏轮换，仍提供删除。 |
| 60 `[expired]` · `does not offer rotation for a expired key` | 保留：由过期时间推导不可轮换，而非依赖 inactive 响应字段。 |
| 71 · `keeps failed deletion visible and leaves the key intact` | 保留：删除失败仍保留行及错误，不伪报成功。 |
| 88 · `hides dead copy/edit controls on revoked keys and locks destructive actions in read-only mode` | 保留：撤销态回收复制/编辑入口，只读再限制破坏性动作。 |

### `AccessKeysSection.test.tsx`（13）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 27 · `requires a group, supports multiple inline groups and disables unavailable groups` | 保留多组实际提交；纯选择器的禁选与键盘细节留 `AccessKeyGroupPicker`。 |
| 57 · `edits a legacy key without losing other restrictions and restores focus` | 保留旧 key 其他约束及回焦，区别于常规批量字段序列化。 |
| 98 · `creates with local defaults, copies the key and does not persist plaintext in the browser` | 保留本地默认请求及首次成功回执；不要以该 localStorage 断言替代重开后二次请求测试。 |
| 157 · `keeps server identity fields explicit and retains form input after failure` | 保留服务端归属显式输入及保存失败不重置，区别于本地默认。 |
| 202 · `keeps all key states visible and requires confirmation before disabling` | 保留状态展示和确认前无写；与生命周期往返用例可共享 fixture，不删门槛。 |
| 234 · `paginates with top-right page-jump bar and searches across all pages` | 保留跨页搜索和跳页行为；“top-right”不当像素证据。 |
| 252 · `supports one-click invalid selection, batch delete with active-key guard, and batch editing` | 保留批量动作联动、active 删除守卫和实际 patch 目标；样式不在这里重复。 |
| 324 · `adds only filtered keys to the selection, including matches beyond the current page` | 保留：批选跨页但不包含非匹配，不等同于只显示匹配。 |
| 336 · `blocks duplicate submissions and discards a late secret after leaving the workspace` | 保留：创建单次写入且离开后不呈现迟到的 secret。 |
| 359 · `leaves read-only users unable to create keys` | 保留只读创建入口；若需验证绕过 UI 的风险，另断言 submit 无实际 create 调用。 |
| 366 · `reveals a replacement only after confirmed rotation and preserves keyboard focus` | 保留：确认决定轮换与新明文显示时机，焦点回归。 |
| 396 · `does not invent a key when a create response omits plaintext` | 保留：成功响应缺明文时不能伪造 key。 |
| 417 · `accepts legacy catalogs without granting inferred local defaults and preselects default group` | 保留：`storageMode` 缺省不推断本地授权，明确默认组仍可预选。 |

### `AccessKeysWorkspace.adoption.test.tsx`（22）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 33 · `keeps advanced management out of local mode and lazily mounts independent sections` | 保留：本地安全边界和惰性挂载，非样式。 |
| 53 · `preserves bundle serialization, failed drafts, explicit reset and stable fields on refresh` | 保留实际 bundle 请求和失败/重置；表单节点稳定不必在别处重复相同实例。 |
| 76 · `preserves affinity parameters, busy boundaries, failed reset data and explicit clear` | 保留精确会话键、模型与 access key 参数，以及失败后保留、明确清空；pending 节点由 `:197` 重复覆盖，可收窄一处。 |
| 98 · `rotates only explicit project input and keeps one-shot plaintext dismissible` | 保留：项目不靠推断，明文只在一次结果中可关闭。 |
| 114 · `preserves issue fallback, first verify scope and failed revoke diagnostics` | 保留签发默认、明确校验 scope、撤销失败错误（三种 API 路径）。 |
| 139 · `uses standard controls and stable bundle rows with unique field associations` | 保留节点稳定和唯一字段关联；标准 controls 不宜只靠 class 名认定。 |
| 164 · `retains action permissions without introducing draft submission on Enter` | 保留权限与键盘误提交边界，验证未调用创建。 |
| 178 · `keeps one-shot copy pending and failure truthful without hiding plaintext` | 保留这里特有的失败不丢一次性明文；纯复制 loading 样式/状态移组件即可。 |
| 196 · `keeps the 权益包 / 新建权益包 action node and label stable while pending` | 保留 bundle 写操作 pending 稳定节点、单调用和失败恢复；`n-loading` 可让位给语义。 |
| 197 · `keeps the 会话粘性与项目密钥 / 会话粘性 action node and label stable while pending` | 保留 affinity 读操作 pending 契约，或精确并入 `:76`，不再重复完整壳。 |
| 198 · `keeps the 会话粘性与项目密钥 / 轮换项目 API 密钥 action node and label stable while pending` | 保留敏感写操作不能在 busy 时重新可点，失败恢复同节点。 |
| 199 · `keeps the 用户凭据 / 签发凭据 action node and label stable while pending` | 保留签发分支的稳定节点、标签和错误恢复，不能从轮换推知。 |
| 200 · `keeps the 用户凭据 / 校验与吊销 action node and label stable while pending` | 保留 **verify** 请求 pending；参数标题没有证明 revoke pending 也覆盖。 |
| 221 `[ACTIVE]` · `preserves the status role of ACTIVE` | 保留：大写 `ACTIVE → success`，覆盖归一化。 |
| 221 `[enabled]` · `preserves the status role of enabled` | 保留别名 `enabled → success`。 |
| 221 `[revoked]` · `preserves the status role of revoked` | 保留终态 `revoked → danger`。 |
| 221 `[disabled]` · `preserves the status role of disabled` | 保留 `disabled → danger`。 |
| 222 `[expired]` · `preserves the status role of expired` | 保留 `expired → danger`。 |
| 222 `[pending]` · `preserves the status role of pending` | 保留 `pending → warning`。 |
| 222 `[suspended]` · `preserves the status role of suspended` | 保留 `suspended → warning`。 |
| 222 `[custom-state]` · `preserves the status role of custom-state` | 保留未知非空状态 `→ neutral`。 |
| 222 `[null]` · `preserves the status role of null` | 保留空状态 `→ neutral`，不与未知非空合并为一条。 |

### `AccountBillingDialog.test.tsx`（8）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 36 · `loads the real account and saves a string without changing other accounts` | 保留：按明确账号查询并提交字符串给 `saveMultiplier`，成功关闭；fixture 只证明请求作用域，不证明其他账号真实持久数据未变。 |
| 53 · `rejects invalid precision and treats blank as explicit reset` | 保留：非法精度无调用，留空发送显式重置。 |
| 73 · `requires re-reading after an uncertain write and never silently succeeds` | 保留：结果不确定不关闭，重新读取而非当作成功。 |
| 89 · `cancels stale reads when the account changes and aborts on unmount` | 保留两个资源边界：换账号和卸载，分别检查 signal。 |
| 106 · `reads only on open and restores keyboard focus after Escape` | 保留：关闭状态无请求，键盘关闭回焦。 |
| 116 · `blocks dismissal and duplicate writes while saving, without losing the loading name` | 保留：busy 时不能关闭/重复写，成功再关闭且标签不丢。 |
| 135 · `does not let locked or unauthenticated editors change account pricing` | 保留锁定和缺认证的无写证明。 |
| 147 · `shows an unresolved initial read as information, not a completed value` | 保留：未完成读取不能当作已知收费倍率，且不可写。 |

### `AccountGroupDialog.test.tsx`（5）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 28 · `reuses the edit layout and stages members locally until creation` | 保留：本地暂存成员，只有创建才提交完整 payload；“复用布局”不宜当实现合同。 |
| 55 · `focuses the ID field, traps focus, cancels, and restores the triggering button` | 保留完整键盘生命周期和取消无变更。 |
| 74 · `validates missing and duplicate IDs, and invalid multipliers before submitting once` | 保留：校验错误 ARIA、三类无提交，修正后只提交一次。 |
| 101 · `retains the form if the route owner rejects creation` | 保留写入被拒后仍可修正，不等于本地输入无效。 |
| 111 · `blocks mutations when locked even if the form receives a submit event` | 保留：程序化 submit 也无法绕过 UI 锁。 |

### `AccountLibraryPager.test.tsx`（7）
| 行 · 标题 | 保护点与建议 |
|---|---|
| 49 · `reserves one row for an entirely empty library` | 保留初始全空时一行、空态语义与可聚焦滚动区。 |
| 57 · `keeps one row when switching from a populated to an empty tab` | 保留切换为空仍只有一行；observer 不重置与 `:105` 重复，可集中到后者。 |
| 67 · `caps the viewport at two rows but keeps every account in the scroll region` | 保留 18 个账号仍在滚动区且没有假分页，并在切到空 tab 时保持由最大 tab 决定的两行。 |
| 78 · `updates the reserved rows when width changes, including on an empty tab` | 保留空 tab 按宽度窄/宽双向重算；observer 卸载断言可与 `:105` 去重。 |
| 91 · `uses actual CSS tracks rather than overestimating columns before the scrollbar gutter` | 更新标题或补浏览器测试：`:92–102` 注入 `"292px 292px 292px"`，确实保护算法按 CSS track 数而不是猜宽；不是真滚动条几何。 |
| 105 · `resets internal scroll on tab changes without recreating the observer` | 保留切换滚动归零、observer 不重建，卸载一次清理。 |
| 115 · `recalculates when the largest tab count changes` | 保留不改变当前 tab/宽度，仅最大组数量变更也触发重算的路径。 |

## 记录 12

本批只读审阅 **16 个直属测试文件、80 个参数展开后的用例**：79 个常规用例、1 个默认跳过的显式导出用例。没有改文件、运行浏览器、发付费请求或启动构建。文件与行号均相对 `apps/desktop/src/features/console/`，除非另标。

## 优先发现

- **Perplexity 不是未注册，而是默认跳过。** `perplexityWebRoundtrip.test.ts:7–19` 受 `GATEWAY_PERPLEXITY_MATERIAL_FIXTURE_PATH` 控制，符合 `apps/desktop/vitest.config.ts:3,36–40` 的 `ui-dom` 收集规则。Rust 对端也已注册（`tests/suite_provider_contracts.rs:79–80`），但 `tests/consolidated_suites/provider_contracts/perplexity_web_material_roundtrip.rs:21–26` 显式 `#[ignore]`。全跟踪树中该环境变量仅这两处引用，未见自动接线。建议把纯解析断言拆成默认运行的无文件副作用测试，把导出及 Rust 往返保留为显式集成验证；不能将常规绿灯记作跨语言往返通过。
- **Suno 有两个标题强于断言的放行用例。** `SunoMediaProbe.test.tsx:80–88` 的 `callFlow` 和 `credential-auto` 仅证明按钮可用、没有提前请求，没有点击确认后检查最终请求，也没有直接证明不存在凭据覆盖。应补可观察结果或缩窄标题。`SunoMediaProbeDialog.tsx:31–47` 才是实际的目标、模式、请求生成与确认门禁。
- **Suno/Udio 的关闭测试仅证明本地忽略晚到结果。** `useCredentialTestRuns.ts:10–36` 用 generation 失效，没有 AbortController；测试不能表述为停止上游任务或免扣费。两家共享的确认流程可抽夹具以降重复，但保留不同的模式、费用提示、结果边界和独立测试名。
- **部分负断言可以更精确。** `SiteHealthWorkspace.test.tsx:92–120` 验证 abort 和无 alert，尚应明确验证迟到成功也不替换原报告；`UdioMediaProbe.test.tsx:15–30` 验证没有 `<audio>`，不能单凭此证明没有另行下载。以上是断言边界，不是实测产品故障。

## 80 条逐例记录

同一行的参数化用例用 `行号/参数` 唯一定位；未注明更新的条目建议保留。

### 站点监控（24 条）

真实 owner：`SiteHealthProfileFields.tsx:26–108`（候选与权限）、`SiteHealthWorkspace.tsx:45,137–266`（工作区接线）、`useSiteHealthForm.ts:34–152`（表单/计划）、`useSiteHealthTelemetry.ts:23–75`（手动与轮询取消）、`siteHealth.ts:132`（文档写入）、`siteHealthSecretDraft.ts:77,141` 和 `siteHealthSecretPath.ts:6`（密钥定址）。

| 测试 | 每条用例的合同与处理 |
|---|---|
| `SiteHealthProfileFields.test.tsx` | `:29` 单末绑定不可移除、他计划占用不可选，操作保原节点和焦点；`:45` 多于六项使用可搜索选择器，缺失绑定取消后仍保留禁用行、Escape 回焦；**标题应写清保留的是候选行，不是继续绑定**，`:62` 写回的只剩 `g1`。`:65` 权限撤回关闭 portal、禁用原入口且无写入；`:77` 切共享模式保留原候选节点并禁用，切回解锁；`:91` 无效数字保留待验证原值/`NaN` 而不夹值——可把标题收窄到传值，不冒称已验原生浏览器阻止提交。 |
| `SiteHealthWorkspace.profiles.test.tsx` | `:96` 授权失败留在表单，重试有 busy 状态；`:117` 撤销 token 操作不是空字符串 replace；`:137` 编辑、刷新限定当前方案，远端分组与本地绑定分离；`:175` token 不进策略文档、单独 patch、撤权后清字段；`:210` 切方案 abort 旧请求，迟到响应不覆盖新报告；`:237` 删除确认、唯一方案可共享所有组；`:257` 新方案稳定独立 ID 且绑定互斥；`:279` 目标变更冻结未提交 token，保存和手动探测都阻止；`:304` 暂停/恢复只改所选方案并保存原策略。`:257` 若业务只要求稳定且唯一，可弱化 `health-[a-f0-9-]+` 生成格式，保留写回 ID 一致。 |
| `SiteHealthWorkspace.test.tsx` | `:52` 折叠不请求，展开读并展示，不依赖预设即可保存独立策略字段，关闭 abort；`:92` token 变化中断手动识别，补迟到成功不替换已知报告；`:124` 限定选定服务商，缺目标时不回退他站且禁止操作。 |
| `siteHealth.test.ts` | `:7` 添加/删除独立策略不改原文档或凭据；`:17` 仅原生 Codex，拒绝仿冒主机/不匹配目标，保留 true、false 和继承三态。 |
| `siteHealthProfiles.test.ts` | `:13` 保存保留计划、适配器和两类分组且 schema 拒绝明文 token；`:25` provider/profile ID 跟随重排，不能按数组槽位写 token。 |
| `siteHealthSecretDraft.test.ts` | `:42` 两层重排仍命中准确 provider/plan；`:62` 换目的地或换身份均不会误投未提交 token；`:74` 同源业务路径变化允许，适配器/认证/私网变化则隔离。此处与 profiles `:25` 保护不同函数层；可共用 fixture，勿合并掉调用边界。 |

### 搜索、目录与账户创建（6 条）

目录本地 owner：`providerCatalogCreation.ts:9`、`providerCatalogWorkflow.ts`；Together 的目标与同步归 `officialModelCatalog.ts:57,125`。

| 测试 | 每条用例的合同与处理 |
|---|---|
| `StitchWebCatalog.test.ts:8` | Stitch typed preset/认证族、特殊适配器、显式空账号和无默认路由；与 Flow 暂停状态分离。**更新标题**：「verified」只是目录 adaptation 标志，不是外部实测。 |
| `TavilyCatalogTemplate.test.tsx:12` | 固定 Tavily 调用/监控目标只读、创建时不索要 Key、空账号及仅搜索的 probe 策略/路由。保留 provider 特有值，类似搜索目录可共用断言夹具。 |
| `TogetherCatalogTemplate.test.tsx:18` | 目录选中后显示固定 API/状态站点；账号仅走原生 catalog discovery，不走 generic 请求。保留，但将 adaptation 状态标志与行为分开，避免产品标志调整阻断真实接线测试。 |
| `TogetherCatalogTemplate.test.tsx:83` | 双历史/现行 `/v1` origin、拒绝冒充目标、Key 走 secret patch、精确模型路由。保留，纯目标判断不是上游连通性证明。 |
| `TogetherCatalogTemplate.test.tsx:125` | `.xyz` 历史快照可读；同步清走旧托管项且保留手工路由。保留，非普通创建测试的重复。 |
| `unisoundCatalog.test.ts:12` | U Plan 固定目标、显式 Responses 路由、Key 不进草稿、拒绝非计划 Key 和非法 base URL；标题的“requests native account discovery”应按实际断言限为**声明发现配置**，没有发真实请求。 |

### 音乐探测（39 条）

真实 owner：`SunoMediaProbeDialog.tsx:18–49`、`UdioMediaProbeDialog.tsx:17–48`、`useCredentialTestRuns.ts:10–36`；模型约束另外由 `udioProbeModels.ts:9` 与 `sunoProbeModels` 实现。

| 测试 | 每条用例的合同与处理 |
|---|---|
| `SunoMediaProbe.test.tsx` | `:8` 开普通音乐窗，无自动任务/保存/网络调用；`:17` 先显示费用、不下载/转换及不保证退款提示，确认后只对精确账号/别名发一次，无调度。`:37/dirty` 未保存草稿阻止；`/revision` 草稿不匹配 active 阻止；`/disabled` 账号停用阻止；`/provider-disabled` 服务商停用阻止；`/missing` 账号缺失阻止；`/models` 无模型阻止；`/legacy` 缺专用 call flow 阻止；`/foreign` 外部目标阻止；`/mixed-targets` 混合目标阻止；`/invalid-mode` 未知 mode 阻止。`:60/provider` 服务商 browser-backed 仍需新确认；`/endpoint` 端点 browser-backed 仍需确认；`/credential` 账号 browser-backed 仍需确认，三条均验一次精确请求。`:80/callFlow` 兼容驼峰字段；`/credential-auto` 账号 auto 允许继承——两条都建议按上文补确认后的结果或缩窄标题。 |
| `SunoMediaProbe.consent.test.tsx` | `:8/prompt` 提示词变化撤销；`/mapping` 映射变化撤销；`/material` 账号材料变化撤销；`/revision` 基线不匹配撤销；`/dirty` 草稿变脏撤销；`/disabled` 停用撤销；六条均验无请求。`:27` 关闭丢弃迟到成功，只表示本地取消等待；`:39` 只显示精确账号失败，不混入外来成功、不渲染音频；若要单独保证没有文本评分 UI，增加明确的负断言。 |
| `UdioMediaProbe.test.tsx` | `:8` 开普通任务窗、无自动任务/保存/调用；`:15` 费用未知提示、确认后仅一次精确请求、无 `<audio>`/调度；勿把 DOM 负断言说成无下载流量。`:32/dirty` 草稿变化撤销；`/revision` active revision 变化撤销；`/grant` 授权上下文变化撤销；`/disabled` 账号停用撤销；`/foreign` 外部目标撤销；`/legacy` 移除专用 flow 撤销；`/mode` direct HTTP 模式撤销；`/models` 模型列表变化撤销，均无请求。`:46` 改 prompt 撤销，随后关闭不展示迟到结果；保留，但若以后拆分失败的诊断成本高，可分成两个独立行为用例。 |
| `udioProbeModels.test.ts` | `:4` 用 preset 而非可改 ID 识别；`:8` 仅配置过的 opaque 模型/别名，不凭空编目录；`:12` 所有映射必须过同一 128 字节规则，覆盖非法字符及长度边界。当前三条运行在 `unit-node`（`apps/desktop/vitest.config.ts:15`）；不能替代对原生运行时本身的边界测试。 |

### 遥测与显式跨语言夹具（11 条）

| 测试 | 每条用例的合同与处理 |
|---|---|
| `telemetry.test.ts` | `:109/false` 模型故障不连坐健康账号；`/true` 顺序反转仍同结果；`:120` 全阻断不捏造 available；`:124/credential` 账号级失败覆盖模型成功；`/null` 无作用域失败也保守保留；`:134` 多凭据共享账号指标只计一次；`:146` 未观测 `null` 与实际观测 `0` 区分；`:158` 共享 limiter 不扩散到每模型，同目标去重；`:174` 未轮询与成功空轮询区分；`:187` degraded-cooldown 及相对时间稳定，非法值不伪造标签。保留；presentation 例可搬到 `telemetryPresentation` 邻近，不改行为。 |
| `perplexityWebRoundtrip.test.ts:8` | 环境变量存在时导出三条由实际 parser 正规化的合成材料，检验 token 顺序和到期时间；Rust 对端重走 secret patch、YAML、脱敏、Keep 与 Session。处理见首节；本轮既未写 fixture，也未执行 Rust ignored 用例。 |

## 覆盖边界

按直属 basename **不区分大小写**从 `Site` 开始取值。本批达到 80 条上限，**65 个文件尚未逐条审阅**；不把先前检索到标题算作审阅。精确余量如下（组名表示该组下列全部直属测试）：

- `VertexExpressCatalogTemplate`、`VertexOAuthCatalogTemplate`、`VertexOAuthPanel`、`WebSearchApiCatalogTemplate`、`WorkspaceEmptyStates`、`XaiCatalogTemplate`、`YouCatalogTemplate`。
- `useAccioOAuth.lifecycle`；`useAccountDiscovery`（base、`.agnes`、`.commandcode`、`.qwen`、`.sensenova`）。
- `useCenteredPoolGrid`、`useConsoleActionIdentity`、`useConsoleController.archive-purge`、`useConsoleCredentialSelectors`、`useConsoleDraftPersistence`、`useConsoleEventSync`、`useConsoleProbeActions`、`useConsoleRouteData`、`useConsoleRouteDraft.session-binding`、`useConsoleStorageDraft`。
- `useCredentialDialogEditor`（`.agnes`、`.bedrock`、`.commandcode`、`.dim`、`.generic-key`、`.kiro-key`、`.luma-agents`、`.minimax`、`.product-session`、`.qwen`、`.routingGroups`、`.sap`、`.sensenova`、`.vertex-express`、`.vertex-oauth`、`.web-session`）；`useCredentialPoolActions`、`useCredentialProbeState`、`useCredentialPruneReview`、`useCredentialTestRuns`。
- `useCursorImport`、`useDimOAuth`、`useFreebuffLogin.lifecycle`、`useGeminiCredentialImport`、`useGeminiManualAddSession`、`useGeminiManualAddSession.json`、`useGrokOAuth.lifecycle`、`useKiroOAuth.lifecycle`、`useManagedOAuth.unavailable`、`useModelPoolEditor`、`useOperationsData`、`useOperationsData.availability`、`usePilotPolicyEditor`、`usePoolScrollLoading`、`useSiteHealthDraft`、`useTestPlanResults`、`useTestPolicyEditor`。
- `vercelFreeCatalog`、`vertexExpressModels`、`vertexOAuth`、`vertexOAuthAccess`、`zenmuxCatalog`。

直接验证这些建议时，先运行定向 Vitest（站点方案三层、Suno/Udio 同意与迟到结果、Perplexity 纯解析）；Perplexity 跨语言显式步骤单列，不把真实付费上游或本机浏览器运行混进单测回执。

## 记录 17

本批静态逐例核对 **85 个实例、11 个文件**，从 `AccountRoutingPoolSelect.test.tsx:26` 到 `ChatgptAuthorizationLink.cursor.test.tsx:33`，包含参数化展开。未改文件、未运行测试。**余集从 `ChatgptAuthorizationLink.freebuff.test.tsx:7` 到 `CredentialTestScopeDialog.test.tsx:74`**，不含 `Cursor*`。以下路径都相对于 `apps/desktop/src/features/console/`。处理意见是审查建议，未执行。

几项值得优先收窄：`AccountsLedgerWorkspace.library:91` 没测几何对齐；`CardModelList:144` 只验 CSS 源码；`CardModelList.disclosure:55` 是源码所有权门禁而非交互证据；`ChataibotMediaProbe:60` 未独立改变 revision ID；`ChataibotMediaProbe:124` 只测动作可用性，未执行调用。未发现可以无替代退役整条测试的证据。

### `AccountRoutingPoolSelect.test.tsx`（6）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 26 · `renders a themed popup and checked item, not a native option menu` | 保留自定义选单、当前项选中及打开不改值；不以 class 证明真实主题外观。 |
| 40 · `keeps raw group IDs lossless and closes after one selection` | 保留 `"pool:"` 原样与恰一次回调，选择后关闭。 |
| 51 · `preserves ungrouping as the original empty ID` | 保留 `""` 不变为 `null`、默认组或未触发回调。 |
| 61 · `cancels with Escape and restores focus without changing the group` | 保留 Escape 回焦且无变更。 |
| 73 · `supports arrow-key opening and keyboard selection` | 保留仅键盘也能发出 `"pool:"`，不与鼠标选择合并。 |
| 82 · `does not open or mutate locked and preview accounts` | 保留两个不可编辑来源都不开 popup、无变更。 |

### `AccountWorkspaceControls.test.tsx`（4）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 12 · `preserves the settings dialog and disables editing during a background lock` | 保留后台锁变化时不拆弹窗，同时冻结编辑。 |
| 25 · `keeps member row, operation node, and focus across selection and refreshed draft IDs` | 保留 DOM/焦点连续性，还验证回调从 `initial-row` 切换为 `saved-row`。 |
| 48 · `generates unique field associations even when editors share the same business ID` | 保留重复业务 ID 不产生 DOM 关联冲突，并保留无效状态关联。 |
| 63 · `keeps independent save errors visible alongside invalid fields without duplicating the same error` | 保留本地与远端错误并存、同一错误不重复。 |

### `AccountsLedgerWorkspace.library.test.tsx`（8）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 13 · `expands child accounts inline and opens per-account model traffic / settings dialog` | 保留树展开、账号目标及详情关闭后树仍展开；流量统计本身由其他测试承担。 |
| 52 · `separates source-path account libraries from independently assigned routing pools` | 保留来源库标签不冒充权益池、两种归属可独立呈现。 |
| 91 · `deduplicates default library/group pills and aligns child status columns across varying text lengths` | 更新标题：`:122–127` 验 `default` 标签不重复与两个状态存在，但只找了同一 CSS class，没测位置对齐；像素验收迁浏览器。 |
| 130 · `paginates >10 accounts per expanded provider and filters via search` | 保留 `21` 个账号可进第 3 页、搜索回到第 1 个且不保留之前行；不同于 `AccountLibraryPager` 的内部卡片滚动区。 |
| 150 · `shows account quota, provider aggregate quota, and hides the strip when quota is missing` | 保留父聚合、子账号额度、缺失值隐藏三态。 |
| 210 · `renders a categorized account only once when category data overlaps` | 保留重叠分类不重复同一账号；与 `:91` 标签去重不等价。 |
| 248 · `routes inline account row and detail actions through the existing account callbacks` | 保留精确 `managed-provider/acct-1` 的编辑、probe、调度、分组及删除回调；不把 stub 计为 API 实测。 |
| 294 · `offers account creation for an empty provider directory` | 保留空 provider 可按 `managed-provider` 打开首账号入口，和没有任何 provider 的禁用状态不同。 |

### `AccountsLedgerWorkspace.provider-card.test.tsx`（10）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 23 · `leaves the page title and its actions to the shell header` | 保留组件不重复渲染壳层标题/动作；可将重复文案断言收窄到区域/角色。 |
| 36 · `exposes provider settings in a modal and returns focus on Escape` | 保留设置入口和 Escape 焦点返回，不与独立设置 tab 渲染合并。 |
| 49 · `edits lifecycle policy and confirms delete or purge actions inside the app` | 保留 provider 级容量 `42`、补号/剔号回调和永久删除/清档确认前无回调（`:75–98`）；不证明归档或远端删除成功。 |
| 101 · `shows unsupported cloud purge as restricted without opening a delete dialog` | 保留无条件删除证据时限制打开、无清档回调，并呈原因。 |
| 119 · `preserves unavailable counts and read errors when cloud purge is also restricted` | 保留读失败、数量未知、删除限制同时出现；不能由上一条单原因替代。 |
| 135 · `cannot open purge confirmation against an uncommitted archive path` | 保留未提交路径不能获得破坏性确认。 |
| 145 · `returns focus to the destructive action after Cancel or Escape` | 保留两种取消路径回焦且不清档。 |
| 159 · `copies provider-scoped values and edits the storage password in the current draft` | 保留复制值的 provider 作用域、密码只交给指定草稿回调且不重新显示明文。 |
| 202 · `keeps dispatch and confirms whole-pool deletion without account editing` | 保留单账号调度与整池删除仍是不同回调，确认前不删；与全应用保存测试互补。 |
| 226 · `provides the same four actions for multi-account pools` | 保留多账号池仍有四动作，并验证 schedule/mapping 使用同一 `section`；不是单账号调度测试的重复。 |

### `CardModelList.disclosure.test.tsx`（3）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 15 · `uses independent standard disclosures with linked content and retained row nodes` | 保留折叠独立、关联可追踪、行节点保留。 |
| 38 · `preserves summary, content, focus and expansion across traffic and catalogue refresh` | 保留外部数据刷新时 summary、内容、焦点和展开状态不重置。 |
| 55 · `leaves disclosure skin, marker state and keyboard focus to the standard package` | 更新/迁治理门禁：`:59–63` regex 守的是禁止私有复刻 markup/CSS，不是用户键盘行为；运行交互证据用前两条。 |

### `CardModelList.test.tsx`（29）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 29 · `classifies unlisted Claude variants under Claude without rewriting IDs or guessing proxy namespaces` | 保留 Claude 前缀、排序、稳定原 ID 与代理命名空间反例。 |
| 41 · `renders screenshot Claude variants inside Claude and keeps unrelated models in other` | 保留实际 UI 接线的代表性 Claude/其他两组；完整族群留 `:29`。 |
| 55 · `groups only the reviewed Codex alias with OpenAI without changing model IDs` | 保留精确审过的别名、未审别名不猜归属。 |
| 63 · `orders OpenAI intelligence tiers across generations, not discovery order or traffic` | 保留排序合同与 unknown namespace；`:67–70` 精确列表相对输入次序能守排序，标题若要证明「不按流量」需另有带流量冲突的用例。 |
| 73 · `classifies every bare GLM prefix and declared GLM namespace without rewriting model IDs` | 保留裸前缀/审过的 namespace 两种来源及原 ID。 |
| 84 · `renders unlisted GLM models under the expandable GLM group` | 保留真实可展开 UI 接线，以一个代表项足够；完整前缀矩阵在 `:73`。 |
| 92 · `classifies GPT and Grok variants without changing IDs, ranks or unknown namespaces` | 保留 GPT/Grok 归属与原大小写、`x-ai` 和未知代理反例。 |
| 105 · `renders the discovered GPT and Grok models under OpenAI and Grok, not other` | 保留实际 DOM 两厂商分组；可与 `:41,84` 合成单个多厂商渲染用例，但要保留各自展开结果。 |
| 115 · `ranks known companies and models, never guesses unknown namespace ownership or adds capabilities` | 保留目录厂商/模型次序，未知不推断归属；能力只由本条实际输入及断言范围证明。 |
| 126 `[nvidia/nemotron-3-super-120b-a12b]` · `omits the organization namespace but preserves the model name in %s` | 保留真实 NVIDIA ID 去 namespace 后完整显示 `nemotron-3-super-120b-a12b`。 |
| 127 `[openai/gpt-oss-120b]` · 同标题 | 保留 OpenAI namespace 仅用于展示去除。 |
| 128 `[QWEN/qwen3.5-397b-a17b]` · 同标题 | 保留大写 namespace 与模型后缀。 |
| 129 `[nvidia/nvidia-nemotron-nano-9b-v2]` · 同标题 | 保留仅去斜杠外层，不误删模型名称自身 `nvidia-`。 |
| 130 `[gpt-oss-120b]` · 同标题 | 保留裸 ID 原样。 |
| 131 `[openai/future-unlisted]` · 同标题 | 保留未登记型号也能脱外层显示，展示与归属无关。 |
| 132 `[custom/model-v1]` · 同标题 | 保留未知 namespace 也能缩短展示，不因此赋厂商归属。 |
| 133 `[/model-v1]` · 同标题 | 保留空 namespace 反例原样。 |
| 134 `[custom/]` · 同标题 | 保留空模型名反例原样。 |
| 139 · `collects all unknown models in a single final other group without guessing ownership` | 保留全未知输入只建立一个 `other`；混合目录的末尾顺序已在 `:115`。 |
| 144 · `uses smaller, less-indented model names while keeping the metric columns aligned` | 更新：`:146–151` 仅匹配 CSS 字符串，真实缩进/字体/列对齐迁浏览器。 |
| 156 · `has no ambiguous alias or company entries in the release catalogue` | 保留目录数据完整性门禁，适合纯测试。 |
| 164 · `keeps credential/model attribution, unknown telemetry and zero observed traffic distinct` | 保留单账号 `100/90`、`300/200` 与池聚合 `410/290` 的具体归属，以及 unknown/0 区别。 |
| 194 `[zh]` · `omits successful-call evidence text in zh without removing model metrics` | 保留中文不显示冗余成功提示，仍有 metrics；可用可访问文本代替 `innerHTML` 正则。 |
| 194 `[en]` · `omits successful-call evidence text in en without removing model metrics` | 保留英文独立文案及 metrics，不能只跑中文。 |
| 207 · `separates total calls, recent quality and total success without reusing the recent rate` | 保留总调用、近期质量、全期成功率不可串用分母。 |
| 242 · `keeps hours from different days distinct and orders recent quality across midnight` | 保留跨天小时不能以同一显示标签合并，排序按实际时间。 |
| 262 · `shows one-line headings and weighted company totals even while collapsed` | 保留折叠仍显示加权分子/分母聚合和指标表头；「one-line」布局与数值契约分开。 |
| 291 · `does not turn partial company telemetry into complete totals or success` | 保留部分采集不伪装完整总量/成功率。 |
| 304 · `caps groups larger than 60 models initially and expands all rows on demand` | 保留初始行数上限及明确展开后完整可达。 |

### `CardModelList.tool-aliases.test.tsx`（1）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 5 · `keeps tool aliases out of rows, counts and totals without hiding concrete operation telemetry` | 保留 `search`、`fetch` 不重复成为行或贡献总量，`exa-search`、`exa-fetch` 的具体遥测仍可见。 |

### `CashDialog.test.tsx`（2）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 10 · `uses the owning theme, traps keyboard focus and restores the actual opener` | 保留主题所属与焦点围栏、真实 opener 恢复；账单弹窗的操作不替代共享容器测试。 |
| 32 · `keeps busy dismissal under the shared dialog owner and permits closing after completion` | 保留忙时关闭回调不触发、完成后恰一次；不以隐藏按钮作为唯一证据。 |

### `ChataibotMediaProbe.test.tsx`（16）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 22 · `opens the normal ChatAIBot image form without generating, saving or scheduling` | 保留正常打开专用图片表单，无 probe；保存/调度仅按实际入口缺席和现有回调证据认定。 |
| 29 · `requires a new cost confirmation each time and retains the configured alias and exact account` | 保留每轮独立确认，payload 保留 `my-image`、`credentialIds: ["exact"]`，第二次未确认不发送。 |
| 43 · `requires local images for editing, supports four-image merge, and clears hidden sources on operation changes` | 保留图片编辑输入门槛、四图请求与换操作不复用隐藏源。 |
| 60 · `invalidates pending consent on target, mapping, draft and revision changes` | 更新：`:64–73` 实际改变的是 revision-match 状态、映射、base URL；没有独立翻转 `draftDirty` 或确认中更换 revision ID。标题收窄，或补这些独立场景。 |
| 76 `[dirty]` · `blocks dirty before any cost authorization` | 保留未保存草稿初始锁定；区别于已开确认后撤销。 |
| 76 `[revision]` · `blocks revision before any cost authorization` | 保留 revision 不匹配初始锁定。 |
| 76 `[disabled]` · `blocks disabled before any cost authorization` | 保留账号禁用初始锁定。 |
| 76 `[provider-disabled]` · `blocks provider-disabled before any cost authorization` | 保留父 provider 禁用，即使账号本身仍可用。 |
| 76 `[missing]` · `blocks missing before any cost authorization` | 保留目标账号缺失不可回退到其他账号。 |
| 76 `[models]` · `blocks models before any cost authorization` | 保留无模型、无映射不能猜一个默认模型。 |
| 76 `[legacy]` · `blocks legacy before any cost authorization` | 保留缺当前 `call_flow` 契约的旧配置不默认放行。 |
| 91 · `rejects too many, oversized and unsupported local image files without sending` | 保留数量超限、`135001` 字节、MIME 不支持这三个不同边界；当前一轮循环共享状态，必要时各轮先清空以隔离。 |
| 102 · `cancels its local round on close and isolates late results` | 保留关闭回调与迟结果不呈现；`:109–111` 不是底层取消信号或远端费用已取消的证据。 |
| 113 · `renders only the exact account result and never treats foreign success as its own` | 保留 foreign `passed` 不覆盖 exact `failed`，精确账号归因。 |
| 124 `[callFlow]` · `uses the compiled provider flow for callFlow without treating a credential block as an override` | 更新措辞：验证 camelCase 同义配置能打开运行入口但未调用 API（`:127,131–132`）。 |
| 124 `[credential-auto]` · `uses the compiled provider flow for credential-auto without treating a credential block as an override` | 保留账号块 `special_adapter: "auto"` 不让父流入口消失；如需证明执行时选父流，增加有区分度的实际 payload 或下沉到选择函数。 |

### `ChataibotProbeImages.test.tsx`（3）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 20 · `aborts owned readers on replacement and ignores a late earlier file` | 保留替换中止旧 reader，迟到编码不能污染新选择。 |
| 34 · `unmount aborts local reads and never publishes encoded data afterwards` | 保留卸载后只观察到先前的 `[]`，无迟到发布。 |
| 44 · `rejects combined encoded-image overflow even if selected file metadata fit the raw budget` | 保留合计编码体积独立限制，不用文件原始大小用例替代。 |

### `ChatgptAuthorizationLink.cursor.test.tsx`（3）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 8 · `always exposes the validated Cursor link as a selectable fallback, even on an older native shell` | 保留有效链接、`noopener noreferrer`、只读可选文本和焦点选中；只证明 fallback 接线，未实际运行旧壳。 |
| 23 · `shows a native rejection and clears it for a new authorization without losing the fallback` | 保留原生失败事件提示与新授权清理旧告警，同时显示新链接。 |
| 33 · `never exposes a native-open or copy fallback for an unvalidated Cursor URL` | 保留含额外敏感 query 的无效 URL 不出链接或文本，打开操作禁用。 |

## 记录 18

本批静态审完 **14 个文件、77 个参数展开后的用例**。边界为 `VertexExpressCatalogTemplate.test.tsx` 至 `useCenteredPoolGrid.test.tsx`，包括 `useAccountDiscovery` 的基础文件和四个服务商分片。下一文件是 `useConsoleActionIdentity.test.ts`，未计入。没有改文件、跑测试或构建、使用浏览器；下文是源码与断言审查，不代表运行通过。路径相对 `apps/desktop/src/features/console/`。

## 最值得处理的发现

- **7 条旧卡片测试可从当前 UI 验收中退役。** 全 `src` 引用检索只找到 `useCenteredPoolGrid` 的定义和测试；`WorkspaceEmptyStates` 的三种被测组件则是仅测试引用，或只接到没有生产调用点的 `CredentialGroupCard` / `ModelPoolCardView`。当前模型目录的无模型、搜索无命中已有 `ModelPoolWorkspace.test.tsx:129–133`；当前权益池用 `GroupDirectoryContent.tsx:29–49` 的列表和空态。旧测试的 compact class 不能代表新页面的视觉表现，若当前权益池的空态文案/禁写是验收项，迁入实际列表再退旧覆盖。
- **目录权限栅栏有大段可合并的重复。** `useAccountDiscovery.ts:29–59` 是所有服务商共用的请求、授权撤回/续签与响应发布逻辑；`:69–85` 才有目录目标特例。Agnes、CommandCode、SenseNova 应保留各自精确 endpoint、请求形态和模型写回样例，公共栅栏可共享夹具或集中覆盖；Qwen 的 workspace/source 匹配与显式目标必须独立保留。
- **目录测试未证明不会碰错同名账号。** `refreshAccountDiscovery(providerId, credentialId)` 按 `providerId` 取目标，却在 `:97` 调用只带 `credentialId` 的 `discoverProviderModels`；后者在 `:71–72` 拿首个含该 ID 的 provider。当前样例均未覆盖冲突。未确认所有入口是否强制全局唯一，因此这是**待核实的风险**，不是已证实产品缺陷；若允许不同 provider 重用 ID，应加回归验证读取和写回绑定同一个 provider。
- **两处 OAuth 标题超出断言。** `VertexOAuthPanel.test.tsx:85–88` 只验未保存会话被回收后可以重开，不验任何未知保存；后者由独立的 `:70` 与 `:79` 覆盖。`:63–68` 验证未创建、没有 receipt，并非对既有 receipt 做秘密字段扫描。建议缩窄标题，或在已存在 receipt 的实际路径加内容断言。

## 目录、空态与布局：18 条

未注明调整的条目建议保留。目录的职责边界是 `ProviderCatalogDialog` 提交表单、`providerCatalogCreation.ts:9` 写草稿、`CredentialDialog` 编辑账号；这些用例都未接真实供应商。

| 用例文件 | 逐例证据及处理 |
|---|---|
| `VertexExpressCatalogTemplate.test.tsx` | `:21` 空 Key 池、无默认模型/路由或目录能力，文档创建拒绝篡改目标；`:35` UI 目标只读、重复池分配 `vertex-express-api-2`、不申请秘密授权；`:46` 受控字段被程序改写也拒绝提交并显示错误，和 `:21` 分别保护 UI 与文档入口；`:55` 普通 Key 字段、手工模型、稳定账号 ID，不调用官方或通用目录。四条保留。 |
| `VertexOAuthCatalogTemplate.test.tsx` | `:15` Full Vertex typed 空池，不猜 client、token、模型，也不开放目录；`:32` Project/Location 必填，派生只读 `eu` 目标、无授权申请；`:47` `ChatgptAuthorizationLink` 仅呈现合法 Google 授权链接，拒绝列表中的其余目标。三条保留；不将链接可见当真实 OAuth 成功。 |
| `WebSearchApiCatalogTemplate.test.tsx:12` | 固定 WebSearchAPI 目标与搜索适配器，无首账号/Key，站点监控不可用，草稿生成仅搜索策略与准确路由。保留监控不可用分支；同类固定目录可以共享夹具。 |
| `WorkspaceEmptyStates.test.tsx` | `:10/false` 无 provider 时显示初始指引与空模型；`:10/true` 已选 provider 但无模型显示另一空态；`:21` 空旧链不造 provider、不触发回调；`:31/false` 空 serving-account 区保持普通范围说明；`:31/true` 保持缩窄范围说明。**均属旧组件退役候选**：`:10` 挂旧 `EntitlementGroupScopeBoard` 卡片面，`:21` 挂旧 `ModelPoolChainBoard`，`:31` 挂当前没有生产调用的 `ModelPoolServingAccountsPanel`。不要为旧 `n-empty--compact` 复制新断言。 |
| `XaiCatalogTemplate.test.tsx` | `:13` `xai-api` 空池、无自动/全目录测试、无 Key 或默认模型路由；`:30` 精确手工模型 `grok-4.7`、不调用目录。保留；`:30` 只证明这两个 mock 未调用，不证明浏览器全局网络或 probe 流量为零。 |
| `YouCatalogTemplate.test.tsx:12` | 固定 `ydc-index.io` API、`you-status` 与状态站点，空池、不索取 Key、仅搜索且无评分。保留与 WebSearchAPI 不同的监控配置。 |
| `useCenteredPoolGrid.test.tsx` | `:7` `[16,28]` gap 和 `907/908` 列数边界；`:19` resize 仅改 CSS 变量、卡片节点不换、卸载 disconnect。**两条退役候选**：`useCenteredPoolGrid.ts:15–37` 有完整实现，但只在该测试被调用，不能当成当前页面 resize 证据。若以后恢复该布局，应补实际入口挂载验证，而不是保留精确旧卡宽度作门禁。 |

## OAuth：25 条

两家适配器都委托 `useManagedOAuth`（`useVertexOAuth.ts:13`、`useAccioOAuth.ts:13`；公共 owner `useManagedOAuth.ts:18`）。共有的轮询、receipt 与代际隔离可以集中，但保留实际 adapter 的错误映射、操作形态和表单边界。

| 用例文件 | 逐例证据及处理 |
|---|---|
| `VertexOAuthPanel.test.tsx` | `:24` 显式 client、可选密码输入；mock create 参数准确，表单清掉字段，显示返回的 redirect/listener；**仅验证服务端返回值的 UI 呈现，不证明确有 listener 绑定**。`:36/" bad"` 拒绝前空格；`/"bad "` 拒绝尾空格；`/"设备"` 拒绝非允许字符；`/1025 个 x` 拒绝超长；均禁按钮、不发 create。`:40` 固定已有 credential 与已存 quota，空可选客户端 secret 不进入请求。`:47` 自动回调不自动保存；明确保存后跨 revision 只完成一次。`:55` 手动回调可见输入清空，只恢复同一个显式操作，并携带续发 grant、原 revision。`:63` 续权后不重放私有 pending create，且当时 receipt map 为空；缩窄标题或补已存在 receipt 的内容验证。`:70` 未知保存关闭重开只查 receipt，不重建登录/重提交，成功只通知一次。`:79` `save_unconfirmed` 不重开、不取消已接纳操作。`:85` 未提交回收后允许显式重开；标题后半移至真正验证未知保存的 `:70/:79`。共 12 条。 |
| `useAccioOAuth.lifecycle.test.tsx` | `:24` 未保存会话不可用后置空并显示错误，不自动重建；用户显式操作才第二次 create。`:36` 已接纳保存的 receipt 丢失时跨重开仍冻结，不二次提交。`:56/accio_login_capacity + accio_login_rejected` 不是缺失会话；`/accio_login_unavailable + console_revision_conflict` 也不是缺失会话，两条都保留活动会话且不重建。`:69` 迟到 create 用原身份/原 grant 取消，不用新 client；`:80` 仍未保存的旧会话用旧 owner 最后续签的 grant 取消；`:89` 授权恢复不重放 pending create；`:96` 新 save mutation 淘汰旧 poll，不让状态从 importing 倒退；`:106` 卸载后晚到保存成功可从 receipt 恢复，既不重复提交也不通知旧 UI；`:118` 更旧 import 响应不复活已消费 receipt；`:129` 五次连续 poll 失败停下，恢复只发 GET；`:137` 慢 GET 不叠发、卸载 abort；`:145` 已有 16 条未解决 receipt 时拦第 17 次，连 save 请求都不发。共 13 条，建议保留。 |

## 账号目录：34 条

公共 owner `useAccountDiscovery.ts:24–59` 实现请求和失效，`:61–68` 区分通用探测与只读目录，`:69–85` 校验专用目录目标，`:89–109` 成功才写 editor。`replaceEditorDocument(..., true)` 只证明交给草稿保存链，不是后端已经提交。

| 用例文件 | 逐例证据及处理 |
|---|---|
| `useAccountDiscovery.agnes.test.tsx` | `:15` 已有账号走 `agnes-model-catalog` 并写正确账号草稿；`:26` 新 Key 仅用于读取，不写草稿；`:35/revision` revision 改变丢弃结果，`/editorText` 草稿变化丢弃，`/secretGrant` 撤权丢弃，`/managementToken` 换 session 丢弃；`:48` 同 session 换有效 grant 不丢结果。保留专用两例，后五条可复用公共栅栏夹具；`:48` 可补请求次数为一，排除取消后重发。 |
| `useAccountDiscovery.commandcode.test.tsx` | `:15` 精确 `commandcode-model-catalog` 和正常写草稿；`:26` 新 Key 只读、不进草稿；`:35/revision`、`/editorText`、`/secretGrant`、`/managementToken` 各自丢弃迟到结果；`:48` 同 session 续权恰一请求一写入。保留专用两例，后五条共享实现；`:48` 可作为公共续签测试的强断言样板。 |
| `useAccountDiscovery.qwen.test.tsx` | `:15` 读取具体 override 账号，草稿保留 native source + workspace；`:25` shared source 但 workspace 不符时，不改文档并报目标不匹配；`:32` 仅新 Key 配显式合法 draft 目标，拒绝非法 base 且不发第二次请求；`:41` dirty draft 不借 active 已存 Key 去取证据；`:46/revision`、`/editorText`、`/secretGrant`、`/managementToken` 分别拦晚到结果。保留前四条的目标特性；后四条可共享夹具。 |
| `useAccountDiscovery.sensenova.test.tsx` | `:15` 已有账号用 `sensenova-model-catalog` 并写草稿；`:26` 新 Key 只读，不进草稿；`:35/revision=r2`、`/editorText=已变化`、`/secretGrant=null`、`/managementToken=changed-manager` 均只发一次请求且零写入；`/secretGrant=renewed-grant` 一次请求且写入一次。保留专用两例，五条参数矩阵可迁公共覆盖。 |
| `useAccountDiscovery.test.tsx` | `:15` 已存 `credentialId`，仅成功替换草稿；这个通用成功用例目前用 `expect.any(String)`，可补精确 URL、`catalogOnly` 不误设。`:24` 失败不替换旧草稿并报错；`:32` 服务器回复 revision 与请求不符，不写草稿；`:40` 未保存编辑期间不请求；`:47` `/account-discovery` 明确 `catalogOnly: true`，只读、无草稿替换，拒绝不匹配 revision。五条保留。 |

以上 **18 + 25 + 34 = 77 条**。建议随后做的验证是先针对这 14 个 Vitest 文件运行定向用例，再用现行 `ModelPoolWorkspace` 与权益目录测试核对从旧卡片迁出的验收；真实 OAuth、供应商目录连通性及浏览器布局都不在本批证据内。

## 记录 21

本批静态审完 **16 个文件、83 个注册用例**：从 `useConsoleActionIdentity.test.ts` 到 `useCredentialDialogEditor.luma-agents.test.tsx`，完整收口于文件边界。**下一文件是 `useCredentialDialogEditor.minimax.test.tsx`，未审。** Bedrock 的一个注册用例内部遍历三种认证模式，按一个注册用例计。未改文件，未跑测试、构建、浏览器或网络。

下文路径相对 `apps/desktop/src/features/console/`。未标更新的条目建议保留；断言候选改进不是已复现的产品故障。

## 优先发现

1. **Bedrock 默认测试没有断言最终 SecretPatch 形状。** `useCredentialDialogEditor.bedrock.test.tsx:23–40` 遍历 bearer、长期 SigV4、临时 SigV4，验证草稿脱敏和路由存在，却只检查“有任意 `replace`”，计算出的 `secretPatches` 仅装进可选导出。建议三种模式改为独立 `it.each`，在默认测试断言各自必须和禁止的字段、路径、Keep 后取值；保留显式合成 fixture 导出与 Rust 往返。目前只确认 Rust 消费方存在（`tests/consolidated_suites/provider_contracts/bedrock_material_roundtrip_contract.rs:20`），未运行。
2. **Qwen 账号误归属仍是独立缺口，本轮未覆盖编辑器 Qwen 文件。** 本轮审到的 Kiro/Luma 都有稳定 ID、目标变更与无绑定保护；不能用它们替代 Qwen 或其他产品各自的目标合同。
3. **建议合并普通 Key 重复夹具，不合并专用合同。** Agnes、CommandCode、generic-key 都从 `useCredentialDialogEditor.ts:83,148–174` 到 `credentialDocument.ts:370` 验证稳定 ID、草稿脱敏和 metadata Keep。可以参数化共用夹具，但保留 Agnes catalog、CommandCode ZDR/并发上限和 generic 对照。Kiro/Luma 的专用 audience/目标绑定应继续单独覆盖。

## 控制台身份、同步、保存与探测：45 条

| 文件 | 逐例合同与建议 |
|---|---|
| `useConsoleActionIdentity.test.ts` | `:14/unmount` 卸载后旧请求及恢复永久无效；`/token` 换管理 token 后旧请求不可恢复；`/api` 换 client 后同样不可恢复。`:29` 只允许紧邻的一次撤权恢复，跨进一步变化即失效；`:41` 后发动作取代旧动作；`:50` host 身份迁移清除旧 save busy；`:58` 直接替换 grant 不允许借旧请求恢复。保留，与各调用方的异步接线测试不同；owner `useConsoleActionIdentity.ts:19`。 |
| `useConsoleController.archive-purge.test.tsx` | `:16/success` 归档清理成功至路由重读完成持续锁编辑，无意外提交；`/failure` 清理失败仍重读，锁保持到重读结束，无意外提交。`:33–47` 是控制器接线证据，不是后端文件真删/真保留的证据。两条保留。 |
| `useConsoleCredentialSelectors.test.ts` | `:7` 账户选项显示带访问类型的标签，不改源 label 或 ID；`:34` 所有目录 provider 有非空显示名，保持 ID 与输入文档；`:54` 旧 ChatGPT 模式按协议元数据区分，不靠旧名称。保留，owner `useConsoleCredentialSelectors.ts:31`。 |
| `useConsoleDraftPersistence.test.tsx` | `:8` grant 缺失不循环，恢复后同一秘密改动仅重试一次；`:39` 旧未完成 save 不挡重建 session，也不能解除新 save 锁或发布旧结果。建议 `:8` 补验第二次请求的 grant/revision/patch 仍属原预期，当前关键断言为调用次数 `:28–36`；owner `useConsoleDraftPersistence.ts:94,150–191`。 |
| `useConsoleEventSync.test.tsx` | `:9` stream 只订阅一次，SSE burst 合并、blocked 不刷新、hidden deferred 到 visible，卸载 abort；`:79` API 没有订阅方法时无副作用；`:94` 请求已开始但 dialog 阻止发布，解锁后补读。保留；若常见失败诊断成本高，可将 `:9` 分成 burst/可见性两条。真实控制器发布判断在 `useConsoleController.ts:420–423`。 |
| `useConsoleProbeActions.test.ts` | `:46` 切 provider 后 abort 旧只读请求、迟到结果不发布；`:64` 卸载后不发秘密恢复或错误/忙状态；`:78` 卸载后成功也不发布；`:92` 卸载后保留的 credential 回调不能新发请求；`:101/success` 迟到 provider 成功不发布；`/error` 迟到 provider 错误不恢复授权、不发错误/忙状态；`:123` 卸载后的 provider 回调不能新发请求；`:132` 手动批次仅接纳一次、卸载 abort client signal，**不证明上游任务终止**；`:151` StrictMode effect replay 后 credential/provider 两条仍可用；`:161/token` token 恢复到旧值仍不复活旧 provider 成功，`/api` client 恢复同理；`:177/token` token 恢复仍不发布旧 credential 错误或恢复授权，`/api` client 恢复同理；`:191/credential` 旧 credential 回调换身份后不授权新请求，`/provider` provider 回调同理，且 UI 恢复干净状态。15 条保留，可共享过期完成 fixture，不删跨结果与身份矩阵；owner `useConsoleProbeActions.ts:40`。 |
| `useConsoleRouteData.test.ts` | `:22` fallback/event 共用路由读取，发布时重新判断草稿安全；`:37` logout 后迟到快照不可发布、busy 清理；`:52` 同 token 重新登录必须新请求，不借旧响应；`:70` 卸载不执行 queued refresh 或 invalidate；`:80` 更早的读取不能覆盖已提交 revision；`:94/null` 登出立即清快照、非 busy；`:94/different-token` 换有效 token 立即清旧快照并显示新读 busy。保留，owner `useConsoleRouteData.ts:18`。 |
| `useConsoleRouteDraft.session-binding.test.tsx` | `:8` 目标改动后 preview 不输出待提交 session 密钥，严格 `parseDraft` 拒绝，恢复准确目标后可再生成 patch；`:25` 结构更新复用对象、只做必要 stringify，键入时不重序列化服务端文档。保留 `:25` 作为局部回归预算，不把 spy 次数当性能基准；owner `useConsoleRouteDraft.ts:227`。 |
| `useConsoleStorageDraft.test.tsx` | `:19` cloud storage 结构与首个 secret patch 一起 staging，正文脱敏；`:29` 缺授权时 archive 结构和密钥两者都不改，打开授权；`:37` 修改目标并输入新密钥后只留下新值；`:48` raw JSON 偷换目标时严格提交拒绝、preview 不带旧值，后续正常路径也不重新带回。保留；这里的“原子”限定草稿与 patch，不是云端真实写入。 |

## 凭据编辑器：38 条

共用提交 owner：`useCredentialDialogEditor.ts:83,148–174`；最终严格 patch 生成 owner：`credentialDocument.ts:370`。本批 fixture 都是本地合成输入。

| 文件 | 逐例合同与建议 |
|---|---|
| `useCredentialDialogEditor.agnes.test.tsx` | `:30` 新账号带 Agnes catalog，Key 单独 patch，替换保留 `stable` ID，草稿不带 Key 或 discovery job；`:45` autosave 前 metadata 改名不丢待提交 Key。保留 Agnes 特有 catalog，通用 Keep 可共享夹具。 |
| `useCredentialDialogEditor.bedrock.test.tsx` | `:10` 单条注册用例中，`bedrock_bearer`、`aws_sigv4`、`aws_sigv4_temporary` 都经普通编辑器 staging、metadata Keep、正文脱敏、保留路由；按优先发现补精确 patch 断言，不能只依赖可选导出。`:42` 拒绝旧单 Key 路径，草稿及 staged edits 均不更新；保留。 |
| `useCredentialDialogEditor.commandcode.test.tsx` | `:30` 精确手工模型、Key 单独 patch，替换保稳定 ID、无 discovery job；`:44` metadata 改名保留等待中的 Key；`:55` ZDR `required` 写 `x-cmd-zdr: "1"`、重开回读、取消时清 header 并保原 Key patch；`:69` `max_concurrent_requests: 3` 保存/回读，空值移除字段；`:83` 改一个 `zzz-api` 账号上限不覆写另一个，也不改 active fixture；**建议把 `:83` 移近通用并发上限测试，不因当前 filename 误删**。 |
| `useCredentialDialogEditor.dim.test.tsx:10` | DIM 专属 `dim_catalog`、原 `dim_oauth` 与稳定账号保留；不写通用 `model_catalog`，所有已存 OAuth 描述走 Keep，无 staged 替换；重开能读回。保留，标题的“publishes”应理解为本地草稿，不是后端已提交。 |
| `useCredentialDialogEditor.generic-key.test.tsx` | `:30` 正常 generic 账号稳定 ID、替换 Key 只写 patch；`:44` metadata 改名保留等待中的 Key。两条是专用绑定的反向对照，可与同类行共用 fixture。 |
| `useCredentialDialogEditor.kiro-key.test.tsx` | `:33` 静态 Key 绑定 `kiro-api-key`、目标与 `kiro_api_key`，正文无值/刷新/发现；`:41` metadata Keep 不丢第一笔 replacement；`:49` staging 后变更产品或有效目标，严格模式抛错、非严格 preview 不输出；`:58` Kiro 无绑定替换拒绝，generic 对照仍可用；`:67` 两层重排按稳定 ID 重定位，显式 Clear 取代 pending 值。五条保留，不能用普通 Key 夹具替代目标绑定。 |
| `useCredentialDialogEditor.luma-agents.test.tsx` | `:32` 生成 `lumalabs-api` + base + bearer 的绑定与独立 patch，正文无 Key/刷新/发现；`:39/null` 管理返回可空字段与空 flow 可兼容，`:39/全 auto flow` 同样允许。`:44/adapter=openai_compatible`、`/protocol_profile=lumalabs`、`/protocol_family=openai_chat`、`/headers.Cookie`、`/extra_body.realmId`、`/execution_mode=browser_backed`、`/call_flow.special_adapter=none`、`/call_flow.fingerprint_adapter=session` 分别原子拒绝外来配置，原文档与 edits 均不变。`:50` metadata Keep 保持 pending，显式 Clear 取代；`:58` staging 后改变 preset/base/auth/profile/flow 都拒绝严格生成且 preview 不出 patch；`:67` 两层重排精准定位，缺绑定替换拒绝。`:75/外部 baseUrl`、`/未知 manual model`、`/fetchedModelsText`、`/Web session 形式的 Key`、`/带空白 Key`、`/仅前缀 Key`、`/超长 Key` 分别原子拒绝。共 21 条，建议保留；`:58` 五个内部分支可参数化为独立报告，但会改变注册计数。 |

**核账：45 + 38 = 83。** 未覆盖 `useCredentialDialogEditor.minimax.test.tsx` 及其后的余集。后续可先跑本批 16 个 Vitest 文件；Bedrock 跨语言用例单独显式验证，不能用默认前端测试绿灯代签。

## 记录 22

本批静态逐例核对 **80 个实例、11 个文件**，从 `ChatgptAuthorizationLink.freebuff.test.tsx:7` 到 `CommandCodeCatalogTemplate.test.tsx:84`，含 `it.each` 展开。下一完整文件有 12 个实例，纳入会超过 90，故在此停止。**余集从 `ConsoleGlobalDialogs.accio.test.tsx:35` 到 `CredentialTestScopeDialog.test.tsx:74`**。未改文件、未编译、未运行测试。下列路径相对于 `apps/desktop/src/features/console/`。

需要纠正的证据口径：**`CohereCatalogTemplate:28` 只检查静态回执登记，未检验四模式真实验收；`ChatgptTokenCatalog:28` 调用 mock，不是向真实目录发请求；OAuth 链接用例证明 UI 不提供可点击的无效链接，不是对真实浏览器、系统启动器的执行实测。** 未发现可无替代退役的完整用例。

### `ChatgptAuthorizationLink.freebuff.test.tsx`（17）

| 行 / 参数 | 独有契约与处理 |
|---|---|
| 7 · `https://freebuff.com/login?code=synthetic` | 保留正常路径，授权参数保留且 `rel="noopener noreferrer"`。 |
| 7 · `https://freebuff.com/` | 保留允许同源根路径；当前政策不限定 `/login`。 |
| 7 · `https://freebuff.com:443/approve?code=synthetic` | 保留 HTTPS 默认端口规范化与其他同源路径。 |
| 13 · `javascript:alert(1)` | 保留非网络脚本 scheme 拒绝。 |
| 13 · `file:///tmp/approve` | 保留本地文件 scheme 拒绝。 |
| 13 · `http://freebuff.com/login` | 保留同 host 但降级到 HTTP 的拒绝。 |
| 13 · `https://freebuff.com:444/login` | 保留非默认端口拒绝，与 `:443` 正例成对。 |
| 14 · `https://freebuff.com.evil.test/login` | 保留后缀伪装拒绝。 |
| 14 · `https://freebuff.com./login` | 保留尾点 host 拒绝。 |
| 14 · `https://www.freebuff.com/login` | 保留子域不自动授信。 |
| 15 · `https://user:secret@freebuff.com/login` | 保留同源但含 userinfo 仍无可点击链接。 |
| 15 · `https://freebuff.com/login#fragment` | 保留非空 fragment 拒绝。 |
| 15 · `https://freebuff.com/login#` | 保留裸 `#` 拒绝，不能只查解析后的非空 hash。 |
| 16 · `https://codebuff.com/login` | 保留产品近名别域不能代替 FreeBuff。 |
| 16 · `https://auth.openai.com/oauth/authorize` | 保留另一受支持产品的认证域不能跨产品放行。 |
| 16 · query 含 `"x".repeat(8192)` | 保留超长输入整体拒绝；未验恰好上限的边界。 |
| 21 · `disables launch during mutation and exposes native launcher failure without changing the URL` | 保留 busy 隐藏链接，恢复后原生失败提示不改有效 URL；共享 launcher 事件生命周期可与主套件合并，FreeBuff 的入口状态仍需保留。 |

正例共用标题 `allows exact FreeBuff origin on server-issued approval paths: %s`；反例为 `never executes an unsafe or unrelated FreeBuff approval URL: %s`。`:17–19` 实际断言无链接且按钮 disabled；建议改为 “does not expose…” 以免夸大为真实启动验证。

### `ChatgptAuthorizationLink.test.tsx`（14）

| 行 / 标题或参数 | 独有契约与处理 |
|---|---|
| 8 · `allows only the fixed Grok authorization surface` | 保留精确 `https://auth.x.ai/oauth2/authorize` 正例，token 路径、相似 host、空 fragment、OpenAI origin 与脚本 scheme 反例；当前是同一 `it` 内循环。 |
| 18 · `javascript:alert(1)` | 保留 OpenAI 路径也拒绝脚本 scheme。 |
| 18 · `file:///tmp/oauth/authorize` | 保留本地文件不能打开。 |
| 18 · `http://auth.openai.com/oauth/authorize` | 保留本 host 的 HTTP 降级拒绝。 |
| 19 · `https://auth.openai.com.evil.example/oauth/authorize` | 保留相似域拒绝。 |
| 19 · `https://auth.openai.com:444/oauth/authorize` | 保留非默认端口拒绝。 |
| 20 · `https://user:secret@auth.openai.com/oauth/authorize` | 保留 userinfo 拒绝。 |
| 20 · `https://auth.openai.com/oauth/token` | 保留同源但非授权路径拒绝，区别于 FreeBuff 同源路径规则。 |
| 21 · `https://auth.openai.com/oauth/authorize#fragment` | 保留非空 fragment 拒绝。 |
| 21 · `https://auth.openai.com/oauth/authorize#` | 保留裸 fragment 分隔符拒绝。 |
| 22 · `https://auth.openai.com/oauth/%61uthorize` | 保留路径必须精确，不能按解码后的等价字符串放行。 |
| 23 · query 含 `"x".repeat(8192)` | 保留超长 OpenAI 链接拒绝。 |
| 31 · `disables the action while the OAuth session is changing` | 保留 busy 时 no-link/disabled，恢复后只显示原合法 URL；可与 FreeBuff 共用测试 helper。 |
| 39 · `reports native browser failures and removes its listener on unmount` | 保留失败事件提示和卸载监听器清理，不只验浮层可见。 |

反例共用标题 `rejects unsafe authorization URL %s`，除无链接外还验禁用动作和 `授权链接无效`；这是比只断言 validator 返回空更完整的 UI 安全边界。

### `ChatgptCatalogTemplate.test.tsx`（4）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 14 · `creates the fixed native Codex template without importing an account or enabling Basispoints` | 保留固定原生模板与一次提交，默认不导入账号、不启 Basispoints。 |
| 46 · `stages the imported token separately from the exact account header without a refresh token` | 保留 `Chatgpt-Account-Id` 精确账号头、token 单独暂存、没有虚构 refresh token，以及明确模型路由注册。 |
| 72 · `preserves an existing OAuth account's headers and refresh material during an ordinary edit` | 保留普通编辑不替换既有 OAuth 头和 refresh 材料，区别于导入新 token。 |
| 99 · `registers declared models idempotently without replacing route policies or other providers` | 保留重复注册幂等、共享路由的优先级 `7`/停用状态及其他 provider 不被重写。 |

### `ChatgptModelCatalog.test.tsx`（2）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 19 · `refreshes stored ChatGPT catalog without pretending catalog entries passed generation` | 保留真实前端客户端对目录 endpoint 的调用、声明和发现模型的并集、现有禁用路由属性保留；不是一次真实 generation。 |
| 31 · `keeps ChatGPT models unchanged when the catalog fails or has a stale revision` | 保留目录失败、revision 过期不替换草稿且报错；当前一个 `it` 覆盖两故障，可参数化改善失败定位但不删分支。 |

### `ChatgptOAuthPanel.test.tsx`（14）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 20 · `opens authorization on the operator device without asking the server to launch a browser` | 保留授权入口由操作员设备打开；无服务端 action 请求，未实开真实浏览器。 |
| 30 · `requires secret confirmation and never creates a session without it` | 保留缺授权时请求确认、无 session create。 |
| 37 · `polls authorization and saves only after explicit confirmation` | 保留轮询可 ready 但不会偷偷 import；用户确认才执行一次 `import`。 |
| 52 · `cancels an in-flight creation after the dialog unmounts` | 保留迟来的 creation receipt 触发同一 session 的 `cancel`，不会回报保存。 |
| 65 · `does not replay a pending authorization action after the provider changes` | 保留换 provider 后旧待授权动作不重放，create/act 均无调用。 |
| 73 · `does not import after the user cancels while waiting for save access` | 保留等待保存授权期间取消，只调用 `cancel`，不因后来授权而导入。 |
| 86 · `shows immediate progress while the authorized import is pending` | 保留 pending 立即见进度、确认成功后才 `onSaved`。 |
| 100 · `shows permission recovery failure inside the OAuth panel and retains the ready session` | 保留恢复权限失败不出面板、ready session 仍供后续重试、没有 action 泄出。 |
| 112 · `resumes an authorized import after secret access is renewed without asking for another login` | 保留更新 grant 后用 `"renewed"` 导入原登录，不要求新登录。 |
| 126 · `keeps checking ready sessions and allows a new login after expiry` | 保留 ready 阶段继续轮询，到期停止旧轮询并开放新登录。 |
| 141 `[保存到凭证池]` · `recovers when 保存到凭证池 races session expiry` | 保留保存与过期竞态，不误报成功。 |
| 141 `[取消登录]` · `recovers when 取消登录 races session expiry` | 保留取消与过期竞态，按已过期恢复而非锁住面板。 |
| 152 · `retains authorized material after a transient import failure` | 保留临时失败不丢已授权材料，再成功才发保存回调。 |
| 166 · `refreshes saved credentials when polling recovers a lost import response` | 保留丢响应后以旧会话轮询找回结果，恰一次保存通知，不重放 import。 |

### `ChatgptTokenCatalog.test.tsx`（5）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 28 · `reads the real catalog before token import and does not add hidden models` | 更新标题：`:31–33` 验真实编辑器先发 `{accessToken, accountId}` 给 **mock** 目录回调，只提交返回模型；不证明真实目录可用。 |
| 36 · `leaves a failed catalog import open without saving` | 保留新材料目录拒绝时不提交、不关窗。 |
| 44 · `refreshes an existing account by ID inside the editor and stages models until Save` | 保留已有账号只发 `credentialId`、结果先暂存、保存仍 `keep` 原秘密。 |
| 64 · `discards a late token catalog after close or secret-grant loss` | 保留关窗、撤权两种迟响应边界；当前循环可参数化以定位失败。 |
| 76 · `does not repopulate fetched models after the user deliberately clears the token catalog` | 保留显式清空不被重新发现或默认值覆盖，目录只请求一次。 |

### `ChatgptWebBrowserImport.test.tsx`（5）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 7 · `starts owned browser login without a port or page and returns material to the import owner` | 保留请求仅含 `{providerId, operation: "login", requestId}`，材料经指定 owner 回调；不是浏览器登录实测。 |
| 17 · `aborts pending capture when permission/provider context changes` | 保留 abort、同 request ID 向 owner 取消，迟材料不交回。 |
| 32 · `explicit cancellation aborts the request and asks the server to close only its login window` | 保留用户取消只针对拥有的 request，并中止本地调用；标题不应推断后台窗体真的关闭。 |
| 42 · `shows an explicit verification action, retains the login transaction, and only imports its final material` | 保留验证不是提前提交，各阶段沿同一登录事务，最终材料只回调一次。 |
| 72 · `a delayed verification acknowledgement cannot overwrite the later session-read phase` | 保留后发状态不被先发迟响应回写，区别于销毁后的迟结果。 |

### `ChatgptWebCatalog.test.tsx`（4）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 14 · `explicitly fetches an existing Web account by ID and stages fetched models without replacing manual models` | 保留 `credentialId: "account"`、手填和抓取 slug 同存、显式保存前不写。 |
| 31 · `allows manually specified Web models to be saved after a catalog rejection without claiming verification` | 保留已有 Web 账号在目录失败后可保存手填模型但不标已验证；不能用新 token 导入的失败预期替代。 |
| 47 · `imports browser-read model slugs while preserving manual models without another catalog request` | 保留抓取材料内已有模型时不追加目录请求，手填不丢。 |
| 67 · `refreshes Web catalog with the normal secret grant and revision fence, preserving disabled routes` | 保留真实客户端请求契约、grant 与过期 revision 守卫、现有共享路由仍 `priority: 7, enabled: false`。 |

### `CloudflareWorkersAi.test.tsx`（5）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 23 · `creates an empty Cloudflare pool without Account ID, Base URL or token fields` | 保留池先建空、账号专有材料不在 provider 模板输入、不生成路由。 |
| 41 · `imports the account-bound official directory without generation or cross-account evidence reuse` | 保留目录请求绑定账号目标，generic probe 不调用，手填模型保留，同目录应用幂等且跨账号证据不可复用。 |
| 61 · `edits a legacy inherited account but requires a fresh token when its Cloudflare ID changes` | 保留旧继承读写兼容，改账号受众不能用旧 token 探测或提交。 |
| 81 · `rejects non-account URLs and template placeholders rather than sending a token to them` | 保留目标校验，纯函数层不声称实际网络没有发送。 |
| 88 · `validates a replacement token with the same ASCII bounds as the sender` | 保留替换 token 的字符/边界规则；与 sender 是否一致以共享合同或可比对测试为准。 |

### `CohereCatalogTemplate.test.tsx`（4）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 28 · `records completion only after exact-account UI and four-mode live acceptance` | 更新为「绑定已登记的验收回执」。`:29–32` 只断言 `templateAdaptationComplete` 与固定 `evidencePath`、`verifiedAt: "2026-10-26T20:43:42Z"`、`flowVersion: 1`；未加载回执内容、运行实测或验证 “only after” 门槛。 |
| 35 · `creates an empty Cohere pool with locked native adapters, site health and one opt-in test` | 保留固定适配、站点健康默认合同、opt-in 测试与空路由。 |
| 61 · `imports Cohere through metadata-only discovery without generic generation` | 保留账号目录回调而不是通用 generation，目录结果经表单提交。 |
| 75 · `refreshes the exact Cohere account while preserving manual models and official origin binding` | 保留精确账号 refresh、官方 origin fence、目录合并手填；与新增导入是不同入口。 |

### `CommandCodeCatalogTemplate.test.tsx`（6）

| 行 · 标题 | 独有契约与处理 |
|---|---|
| 22 · `creates an empty CommandCode Provider API Key pool without guessed models or live acceptance` | 保留固定 API origin 与空模型/空路由，无虚假验收状态。 |
| 43 `[commandcode-live-text]` · `uses account catalog reads rather than generation probes and preserves manual choices: $models` | 保留普通目录模型用账号目录而非通用探测，保留手选模型及目录证据。 |
| 43 `[jev-synthetic]` · 同标题 | 保留只宣告 `/systemone` 的目录对象（`:16–17`）完整进入草稿，无生成探测；不证明该 endpoint 实际可调用。 |
| 61 · `rejects console, Raccoon, plaintext and lookalike origins for the Provider API pool` | 保留产品 origin 隔离、禁止 HTTP/仿冒 host。 |
| 70 · `keeps a failed catalog read open without saving the new Key` | 保留新 Key 目录失败时不提交、不关窗，与旧 Key `keep` 不同。 |
| 84 · `offers account ZDR as an opt-in and includes it in the saved draft` | 保留明确 opt-in 后发送 `commandcodeZdr: "required"` 且 `apiKeyOperation: "keep"`；不计为实际 ZDR 上游履约证明。 |

## 记录 26

本批只读审完 **15 个文件、98 个 Vitest 注册实例**，含 1 个默认跳过的显式样本用例。边界是 `useCredentialDialogEditor.minimax.test.tsx` 至 `useDimOAuth.test.tsx`；**下一文件为 `useFreebuffLogin.lifecycle.test.tsx`，不计入**。未改文件、运行测试、启动浏览器或构建。下文路径相对 `apps/desktop/src/features/console/`；`保` = 保留，`改` = 保留合同并改进断言或组织。

### 生产绑定与优先改进

- 凭据编辑、探测授权、凭据池写操作都不是孤立测试实现：`useConsoleController.ts:320,122,308` 分别挂载 `useCredentialDialogEditor`、`useCredentialProbeState`、`useCredentialPoolActions`。清理确认由生产 `useCredentialPoolActions.ts:31` 挂载；串行测试执行器由 `CredentialTestManager.tsx:27` 与 `CredentialTestDialog.tsx:56` 调用。Cursor、DIM 生产入口分别在 `ConsoleOAuthAuthentication.tsx:93,108`，面板在 `CursorImportPanel.tsx:7`、`DimOAuthPanel.tsx:10` 调用对应 hook。
- **Web session 默认用例只数三个 patch，不核对具体路径和值。** `useCredentialDialogEditor.web-session.test.tsx:25–31` 能防正文泄露和漏数量，但三个错误 patch 仍可能通过。建议按真实字段验路径、操作和对应材料；`:37` 的私有样本保留显式 opt-in，不纳入常规验收，也不要因测试存在就读取或记录私人凭据。
- **Qwen 的双账号测试标题强于断言。** `useCredentialDialogEditor.qwen.test.tsx:93–104` 验被改账号的旧目录失效、provider 汇总仍含其他模型、路由未改；没有直接比对另一个账号记录。建议补账号 `b` 的目标、模型选择与目录证据保持。它也**不覆盖**上批发现的 `useAccountDiscovery` 同名凭据 ID 归属风险；后者仍需在目录 hook 入口单独验证。
- **Cursor 两个释放用例可共用夹具，但不能把次序压成一个。** `useCursorImport.test.tsx:132` 是“成功读清除 unavailable 后再遭瞬断”，`:152` 是“旧缺失错误不能释放后来的未知网络结果”。二者都保留原 operation，但应各自明确触发顺序和一次旧错误迟到。未据此发现已发生的产品错误。

### 凭据编辑器：46 实例

| 测试文件 | 逐例账 |
|---|---|
| `useCredentialDialogEditor.minimax.test.tsx` | `:29 保`：普通 MiniMax 手工模型、稳定 ID、换 Key 只更新秘密 patch，正文无 Key 或发现任务。`:43 改`：metadata Keep 保留第一个 staged replacement；可与 SenseNova/generic 共夹具，保留 `MiniMax` 参数。 |
| `useCredentialDialogEditor.product-session.test.tsx` | `:9/false 保`：Freebuff 普通编辑保专用 agent 元数据、显式账号及独立 token patch。`:9/true 保`：目标被重定向时原子拒绝，不写文档及 edits。`:32 保`：Grok metadata-only 后 staged session 仍能生成 patch，正文不含 token。 |
| `useCredentialDialogEditor.qwen.test.tsx` | `:30 保`：新增账号不借其他账号的 fetched 目录当手工选择。`:41 保`：metadata Keep 保留原产品、base 与唯一 replacement；正文无秘密或发现任务。`:58 保`：继承父目标改变不重新绑定；严格提交拒绝，preview 不发该 patch。`:72 保`：Clear 取代旧 replacement，不再带旧值。`:83 保`：Keep 改目标先拒绝，草稿和 edits 不动。`:93 改`：换 Key 仅使本账号旧目录失效；补直接验证另一账号记录不变。 |
| `useCredentialDialogEditor.routingGroups.test.tsx` | `:36 保`：仅改 metadata 保留所有显式与继承的权益组关系。`:45 保`：拒绝已消失的目标；合法修改只迁移指定关系。 |
| `useCredentialDialogEditor.sap.test.tsx` | `:24 保`：稳定账号、部署 ID 与独立 Service Key patch；换 Key 不换 ID，正文不泄露。`:40 保`：metadata Keep 不丢尚未提交的 SAP Key。`:51/坏 JSON 保`、`/{}` **保**、`/伪装认证主机` **保**、`/区域不符` **保**：分别拒绝，空 patch、无新账号。`:61 保`：混合认证和证书租户不符均拒绝；合法 X.509 单独成 patch，正文无私钥或证书。 |
| `useCredentialDialogEditor.sensenova.test.tsx` | `:29 保`：手工模型与稳定账号、替换 Key 隔离正文；`:43 改`：metadata Keep 保留第一笔秘密；可与普通 Key 用例共享夹具。 |
| `useCredentialDialogEditor.vertex-express.test.tsx` | `:33/adapter 空字符串`、`/adapter=openai_compatible`、`/protocol_profile=false`、`/request_client_profile=browser`、`/call_flow=false` **均保**：拒绝非空非法覆盖，文档/edits 不动。`:39 保`：Express Key 精确绑定 audience，独立 patch，无刷新/发现污染。`:47/null`、`/全 auto flow` **均保**：分别接受管理返回的空字段和显式自动值。`:55 保`：Keep 保留 pending，Clear 替换。`:64 保`：产品、目标、flow 或 mode 变化时严格拒绝，preview 空。`:73 保`：两层重排用稳定 ID，缺绑定的 replace 拒绝。`:82/外部 baseUrl`、`/带资源路径的手工模型`、`/fetched 模型`、`/含空白的 Key` **均保**：各自原子拒绝。 |
| `useCredentialDialogEditor.vertex-oauth.test.tsx` | `:28 保`：metadata/手工模型可改，稳定 OAuth 身份、嵌套秘密路径仅 Keep。`:41/replace`、`/clear`、`/外部 baseUrl`、`/完整资源路径模型`、`/fetched borrowed` **均保**：普通编辑器拒绝改材料、目标或非法模型，不改文档/edits。`:46 改`：普通编辑器不能新增 Full Vertex 账号；补断言 staged edits 仍为空，与旁边拒绝用例一致。 |
| `useCredentialDialogEditor.web-session.test.tsx` | `:10 改`：生产编辑器将 Web session 材料分离成三个 patch，正文脱敏且无 discovery job；补逐字段断言。`:37 保，默认 skip`：仅显式设置 `GATEWAY_WEB_MATERIAL_INPUT_PATH` 才读取样本，检查解析材料齐全和 expiry 未来；不证明真实会话有效或线上登录。`:33–34` 的合成导出开关是另一条路径，不要混淆。 |

### 凭据池、授权恢复及测试执行：30 实例

| 测试文件 | 逐例账 |
|---|---|
| `useCredentialPoolActions.test.ts` | `:29/token`、`/api`、`/unmount`、`/restore` **均保**：四种失效后迟到 purge 不刷新、不提示；恢复旧值也不复活。`:43 保`：卸载后迟到错误静默。`:56 保`：旧 purge 完成不能清新 busy，只有当前操作触发刷新。`:73/token`、`/unmount` **均保**：保留的 purge 回调不发新请求。`:82/prune`、`/refill` **均保**：身份变化后各自迟到错误不写错误、自动化状态或刷新。`:102 保`：purge 完成不解除并发 refill 的锁。`:122 保`：未提交的归档路径不能用于 purge。`:132 保`：失败也刷新，因为持久化 barrier 可能已生效；只守 UI 的重读策略，不证明后端实际落盘。 |
| `useCredentialProbeState.test.ts` | `:7/forbidden,current=true 保`：非指定错误不恢复、不清状态；`/console_secret_access_required,current=false 保`：过期响应不清 grant 或探测结果；`/console_secret_access_required,current=true 保`：撤旧 grant、开授权框、推进 generation，清 busy 和旧结果。 |
| `useCredentialPruneReview.test.ts` | `:19 保`：打开仅 preview；确认 apply 精确携 revision、digest 和所选 ID，无自动重放。`:32/token`、`/api`、`/unmount`、`/close` **均保**：迟到 preview 不可应用。`:46 保`：草稿变脏或身份切换后旧 apply 回调无权提交。`:58 保`：apply 丢响应提示 `do not retry blindly`，禁止重试并刷新不确定状态。`:69 保`：关闭/替换 preview 失效旧 apply 闭包。`:83/token`、`/api`、`/unmount` **均保**：应用中的重复请求去重，过期 receipt 不刷新。 |
| `useCredentialTestRuns.test.ts` | `:11 保`：`free`/`plus` 串行，保留两条响应且 busy 正常结束。`:27 改`：关闭和授权失败分别不接纳第二 scope，可拆成参数实例；只证明不再发新请求，不代表停止已发上游任务。`:44 保`：整轮 deadline 后不接纳第二目标，显示 `本轮超时` 并释放 busy。 |

### Cursor 与 DIM：22 实例

| 测试文件 | 逐例账 |
|---|---|
| `useCursorImport.test.tsx` | `:31 保`：已有浏览器会话被观测为已持久化，只通知一次，不声称推理已验证；`:43 保`：手工 token 只进 POST，不进共享 operation 或 GET；`:50 保`：丢 POST 响应只查原 attempt、不重发，错误不带私有内容；`:62 保`：两个 panel 共用同步 ownership，最多一个 create；`:71 保`：后台成功跨多次 remount 只通知一次；`:82 保`：明确拒绝的 create 即使卸载也回收，不使重开 pending；`:92 保`：连续 GET 失败停止轮询，保 retained receipt，不当作退出登录；`:103 保`：revision/权限更新不改变已有 attempt 的绑定；`:110 保`：续 Gateway grant 只 resume 原 attempt，不发第二次 Cursor 登录；`:123 保`：不确定保存须显式确认才释放，永不自动 POST；`:132 改`：成功读确实清 stale unavailable，应保留后续瞬断与释放失败的单独顺序证据；`:141 保`：容量回收只清已结算，保未知/未通知；`:152 改`：旧缺失错误不可解除后来的未知状态，与 `:132` 共夹具但保留独立时序。 |
| `useDimOAuth.test.tsx` | `:22 保`：未保存会话不可用会释放，只有显式操作才再登录；`:35 保`：已受理保存的 receipt 被回收后冻结，重开不重复保存；`:55/dim_login_capacity + dim_login_rejected`、`/dim_login_unavailable + console_revision_conflict` **均保**：不是缺失会话，保活且不重建；`:67 保`：ready 不自动保存，一次显式保存可跨 revision 被观测；`:75 保`：等待续发 grant 的 create 不 rebase；`:82 改`：续授权只恢复所捕获回调，当前有“不含回调秘密”的序列化负断言；如要证明已经存在的 receipt 也脱敏，应先确认 map 非空再断言。`:91 保`：重开只观测未知保存，不重复 login/import；`:100 保`：明确 pre-save 身份拒绝不进入未知受理态。`useDimOAuth.ts:13` 委托 `useManagedOAuth`，这些 adapter 错误映射不应仅靠公共 hook 测试替代。 |

核账：**46 + 30 + 22 = 98**。本批没有发现没有生产调用、可无条件退役的整个测试文件；建议主要是压缩重复夹具、加强字段与异步边界断言。真实 OAuth、供应商连通性、后端持久化与跨进程状态均不在本批证据内。

## 记录 27

本批静态逐例审查 **99 个实例、12 个文件**，从 `ConsoleGlobalDialogs.accio.test.tsx:35` 到 `ConsoleGlobalDialogs.vertex-express.test.tsx:58`，含参数化实例。未改文件、未执行测试。**余集从 `ConsoleGlobalDialogs.vertex-oauth.test.tsx:33` 至 `CredentialTestScopeDialog.test.tsx:74`。** 以下文件均相对于 `apps/desktop/src/features/console/`，`X:行` 指 `ConsoleGlobalDialogs.X.test.tsx:行`。

### 优先修正的假绿风险

- **`freebuff:224` 没有验证活动确认被编辑撤销。** `:227` 先点“返回”关闭确认，`:228` 才修改手动模型；`:229–230` 实际只证明编辑后原列表入口消失、重读禁用、没有追加调用。应改标题，或在确认仍打开时通过真实宿主状态变更测试确认撤销和旧决策不可发送。
- **`freebuff:182` 标题覆盖面大于断言。** `:184` 只查 `FreeBuff 模型目录` 不出现，检查不了购买工具、设备工具意外挂载。可改为「不挂载目录」或对实际共用门禁的各工具加断言。两种参数都仍有价值。
- **`lobsterai:29`、`nous:29` 未断言回执可恢复。** `:32–35` 只验 `operations` 引用不变与脏草稿锁定，不能捕获 receipt 内容丢失。保留接线但改名；若要保留标题，应把可识别的回执放入 owner 并断言重开后可见。`grok:53` 同样应区分“owner/operations 对象身份隔离”与“回执内容恢复”。
- **`accio:81`、`freebuff:104`、`kiro:55` 是生产前端客户端接线 + mock transport。** 例如 `accio:83–93` 构造并解析合成响应，`accio:100–110` 证实请求体、刷新顺序和只一次导入，不证明外部真实 OAuth 或持久化。`suno-probe:18` 的在途分支只证明迟结果不显示、未重发（`:42–44`），未验证 transport 中止或远端取消。

### Accio（12）

| 位置 | 独有合同与处理 |
|---|---|
| `accio:35` | 保留：按保存的 Accio preset 命中，改 provider ID 不丢独立登录。 |
| `accio:41` | 保留：普通编辑不会自动进入重新授权；显式操作才携带稳定账号 ID，不调用普通保存。 |
| `accio:50` | 保留：旧录入是主动选择的独立路径，普通提交不会混入 OAuth 结果。 |
| `accio:62` | 保留：原 ID 的禁用账号普通编辑仍 `keep`，本地密钥变动阻止重授权。 |
| `accio:70 [editorLocked]` | 保留：编辑锁定时不给可执行授权。 |
| `accio:70 [draftDirty]` | 保留：草稿脏时授权不能使用不确定配置。 |
| `accio:70 [draftMatchesActiveRevision=false]` | 保留：revision 不匹配单独阻止。 |
| `accio:76` | 保留：相同显示身份的其他产品不误挂 Accio。 |
| `accio:81 [add]` | 保留：新增模式携带当前 revision、站点与端口，完成授权不刷新，显式导入一次后才关闭/刷新。可补请求体明确不含账号 ID，目前 `toMatchObject` 只断言公共字段。 |
| `accio:81 [edit]` | 保留：同流程明确绑定 `credentialId: "stable-id"`，不走通用账号保存。 |
| `accio:113` | 保留：`/import` 响应未知后，录入方式 disabled，无普通保存按钮或通用提交；不要外推已覆盖关闭重开。 |
| `accio:140` | 保留：恢复错误显示且重试精确交给 `"owner"`；busy、恢复中、关闭依次呈现，样式类不是核心。 |

### Cursor、Dim（6）

| 位置 | 独有合同与处理 |
|---|---|
| `cursor:34` | 保留：托管新增绑定 `providerId: "renamed"`、`expectedRevision: "saved-r1"`，重开复用 operations；保存回调刷新但不要求自动关 CredentialDialog。 |
| `cursor:42 [true]` | 保留：显式对 `stable` 重授权，真实配置描述符转为 `savedAccount.hasToken=true`，不出通用 API Key。 |
| `cursor:42 [false]` | 保留：缺材料时 `hasToken=false`，不根据账号存在性假设已配置。 |
| `dim:29 [dim-cn-oauth/china]` | 保留：CN preset 绑定 `china`、当前保存 revision 而非改名 ID 推断。 |
| `dim:29 [dim-global-oauth/global]` | 保留：全球 preset 与 CN 分开，不串授权站点。 |
| `dim:37` | 保留：编辑不自动授权，主动点击后携带稳定账号 ID。 |

### FreeBuff（27）

| 位置 | 独有合同与处理 |
|---|---|
| `freebuff:33` | 保留：设备检查非挂载副作用，重注册另经显式动作并带 owner/grant，不写普通表单、不刷新。 |
| `freebuff:54` | 保留：精确 preset 下浏览器批准与主动选的旧材料录入并存；打开不自动保存。 |
| `freebuff:66` | 保留：相同可变身份不使其他产品误得 FreeBuff 批准入口。 |
| `freebuff:71 [editorLocked]` | 保留：锁编辑器禁止批准。 |
| `freebuff:71 [draftDirty]` | 保留：脏草稿禁止批准。 |
| `freebuff:71 [draftMatchesActiveRevision=false]` | 保留：未与激活 revision 对齐禁止批准。 |
| `freebuff:77` | 保留：产品绑定旧材料通过普通表单提交，不冒充浏览器批准回执。 |
| `freebuff:104 [add]` | 保留：新增创建体含当前 provider/revision 而无编辑 ID；明确保存并收到成功才刷新/关闭。 |
| `freebuff:104 [edit]` | 保留：重授权创建体绑定 `stable-id`，成功不从普通编辑入口重复保存。 |
| `freebuff:116` | 保留：普通 metadata 保存是稳定 ID、禁用状态及 `keep`；未提交模型阻断重授权。 |
| `freebuff:124` | 保留：未知保存后拒绝切旧材料或重开绕过，不多发 `/import`，切 owner 隔离；无真实提交结果推定。 |
| `freebuff:137` | 保留：明确点击读取保存账号目录才发请求，绑定原账号及 revision，不自动应用模型、提交或刷新。 |
| `freebuff:152` | 保留：只暂存选中的稳定目录 key 与业务受众；普通保存才提交，无二次目录请求。 |
| `freebuff:177 [editorLocked]` | 保留：锁编辑器目录按钮禁用、无 transport。 |
| `freebuff:177 [draftDirty]` | 保留：脏草稿目录按钮禁用、无 transport。 |
| `freebuff:177 [draftMatchesActiveRevision=false]` | 保留：错误 revision 目录按钮禁用、无 transport。 |
| `freebuff:177 [autosavePending]` | 保留：自动保存未结时目录读也停下。 |
| `freebuff:182 [add/freebuff]` | 保留新增账号无存量目录；更新标题到实际断言的范围，或增测购买/设备工具。 |
| `freebuff:182 [edit/xai-api]` | 保留外产品编辑无 FreeBuff 目录；同样不外推到目录之外。 |
| `freebuff:193` | 保留显式读取 POST 带 `managementToken`、`secretGrant`、原账号/revision 和 `AbortSignal`；空回执不买、不保存、不刷新。 |
| `freebuff:206 [approve]` | 保留审阅不发送决策；确认后用原 `pendingId`、`quoteId`、账号/revision 和 `approve`。可为第二次调用补决策 endpoint 断言，不只检查 body。 |
| `freebuff:206 [cancel]` | 保留取消也必须明确确认，原报价精确绑定且只发 `cancel`；同样可补 endpoint。 |
| `freebuff:218 [editorLocked]` | 保留锁编辑器时购买读取无 transport。 |
| `freebuff:218 [draftDirty]` | 保留脏草稿时购买读取无 transport。 |
| `freebuff:218 [draftMatchesActiveRevision=false]` | 保留 revision 不符时购买读取无 transport。 |
| `freebuff:218 [autosavePending]` | 保留自动保存中购买读取无 transport，不能由目录守卫推定。 |
| `freebuff:224` | **更新**：覆盖的是手动模型编辑后先前已载入的报价列表失效，而非仍打开的确认失效。 |

### Grok、Kiro（20）

| 位置 | 独有合同与处理 |
|---|---|
| `grok:40` | 保留：“改名 provider”仍用保存 preset，传 owner/grant/revision；请求授权和保存后关闭/刷新接线。 |
| `grok:48 [editorLocked]` | 保留编辑锁不能授权。 |
| `grok:48 [draftDirty]` | 保留脏草稿不能授权。 |
| `grok:48 [draftMatchesActiveRevision=false]` | 保留 revision 不符不能授权。 |
| `grok:53` | 保留同 owner 在关闭重开不重置 operations，换管理身份得到不同 owner；按实际断言收窄「回执」措辞。 |
| `grok:62` | 保留只有明确操作才针对稳定账号重授权。 |
| `grok:69` | 保留可变 ID 与品牌不能把非 Grok preset 当成 Build OAuth。 |
| `kiro:48` | 保留精确 preset 展示 device authorization，无 API Key 新建表单。 |
| `kiro:55 [add]` | 保留明确检查授权、明确保存及一次刷新，新增不绑定原账号。 |
| `kiro:55 [edit]` | 保留流程对原账号重授权，客户端参数/传输时序由 stub 观察，不是远端设备登录。 |
| `kiro:87` | 保留授权型账号仍可保存普通 metadata、ID 和禁用不变，不能通过 bearer/API Key 字段改 OAuth 材料。 |
| `kiro:94 [editorLocked]` | 保留编辑锁不能启动 device authorization。 |
| `kiro:94 [draftDirty]` | 保留脏草稿不能启动 device authorization。 |
| `kiro:94 [draftMatchesActiveRevision=false]` | 保留 revision 不匹配不能启动 device authorization。 |
| `kiro:99` | 保留无关 preset 以及被猜成 API Key 的身份都不误挂授权。 |
| `kiro:103` | 保留 Native Key 普通新增、精确模型、无 OAuth/目录 transport。 |
| `kiro:118 [keep]` | 保留不触碰密钥的原账号 metadata 编辑。 |
| `kiro:118 [replace]` | 保留明确替换密钥仍用稳定账号 ID。 |
| `kiro:118 [clear]` | 保留明确清除而非误解为 `keep`，普通账号路径不调用 OAuth。 |
| `kiro:130` | 保留未授权替换只请求秘密访问，不保存、不主动揭示现有 Key、不发客户端请求。 |

### LobsterAI、Luma Agents、Luma OAuth、Nous（20）

| 位置 | 独有合同与处理 |
|---|---|
| `lobsterai:29` | **更新标题**：保存 authorization mode 决定入口，`renamed`、`saved-r1`、重开同一 operations，脏草稿禁用；未验回执内容。 |
| `lobsterai:37` | 保留显式触发后绑定 `stable`，此前不挂 Lobster panel。 |
| `luma-agents:31` | 保留 API Key 新增提交 `uni-1\nray-3.2` 与 `replace` 材料，不挂 OAuth/Web/目录。 |
| `luma-agents:41` | 保留仅已保存 Agents 账号出现 Files，本地编辑锁定，未主动发请求。 |
| `luma-agents:52` | 保留已保存但禁用账号没有可执行 Files。 |
| `luma-agents:55 [uni-unknown]` | 保留未知模型被拒。 |
| `luma-agents:55 [UNI-1]` | 保留大小写不规范化成已实现模型。 |
| `luma-agents:55 [models/uni-1]` | 保留不剥 prefix 将非精确 ID 放行。 |
| `luma-agents:55 [uni-1*]` | 保留不接受通配符。 |
| `luma-agents:55 [ray3.14]` | 保留近似但未实现的版本不自动接受。 |
| `luma-agents:59 [keep]` | 保留原 ID、禁用状态、名称及密钥 `keep`。 |
| `luma-agents:59 [replace]` | 保留明确秘密替换仍绑定稳定账号和普通保存。 |
| `luma-agents:59 [clear]` | 保留明确清除不变成替换或自动揭示。 |
| `luma-agents:67` | 保留无 grant 仍可普通 Keep，但添加材料必须重新申请授权、不先提交。 |
| `luma-oauth:29` | 保留既有 MCP provider 专用授权入口，不暴露 API Key 或模型表单。 |
| `luma-oauth:35` | 保留重授沿用登记且草稿脏时锁定。 |
| `luma-oauth:45` | 保留从通用新增账号选 MCP 能接到同一授权入口，不多一份通用保存。 |
| `luma-oauth:54` | 保留实际前端 transport 调用 `/luma-auth-sessions` 带原账号 ID，而非只验面板 props。 |
| `nous:29` | **更新标题**：改名不影响 preset 分派，重开复用 operations、脏草稿禁用；没有验证回执可见。 |
| `nous:37` | 保留编辑时先无面板，主动点击才选择稳定账号。 |

### Suno、Vertex Express（14）

| 位置 | 独有合同与处理 |
|---|---|
| `suno-probe:18 [consent]` | 保留同账号内容不变但 `r1 → r2` 时撤销未确认费用操作，未发 probe。 |
| `suno-probe:18 [inflight]` | 保留 revision 变更后旧在途结果不可见、调用仍一次；不是 abort 证据。 |
| `suno-probe:18 [grant-consent]` | 保留 grant 更换即撤销等待确认的同内容请求。 |
| `suno-probe:18 [grant-inflight]` | 保留换 grant 后无旧成功结果泄入新上下文，不声称取消收费。 |
| `vertex-express:33` | 保留有界精确 resource segment 按原文本提交，不经过 OAuth 或目录。 |
| `vertex-express:44 [models/foo]` | 保留拒绝多路径段、无提交/transport。 |
| `vertex-express:44 [x%2fsecret]` | 保留拒绝编码分隔符的非精确段。 |
| `vertex-express:44 [x#f]` | 保留拒绝 fragment 分隔符。 |
| `vertex-express:44 [x:generateContent]` | 保留拒绝附带方法后缀的模型段。 |
| `vertex-express:44 ["A".repeat(2049)]` | 保留超长不截断成另一个 ID、不提交。 |
| `vertex-express:50 [keep]` | 保留既有账号名称、禁用、稳定 ID 与保留秘密的普通写入。 |
| `vertex-express:50 [replace]` | 保留显式替换、稳定账号 metadata，不发目录请求。 |
| `vertex-express:50 [clear]` | 保留显式清除不会误提交为空替换，也不发目录请求。 |
| `vertex-express:58` | 保留 metadata Keep 不需 grant、不读明文；新材料无 grant 时请求授权而不执行普通提交。 |

没有找到适合**无替代退役**的用例。适合批量收窄的是标题和重复的 shared-host fixture；各产品 exact preset、稳定账号 ID、秘密访问和成功回执门槛应保留为独立可定位实例。

## 记录 31

本批只读审完 **15 个文件、108 个 Vitest 注册实例**，从 `useFreebuffLogin.lifecycle.test.tsx` 到 `useTestPolicyEditor.test.ts`，均在完整文件边界收口。未改文件、未运行测试或构建，未启动浏览器或网络。以下路径相对 `apps/desktop/src/features/console/`；`保`＝保留，`改`＝保留合同并加强断言，`退`＝可从现行 UI 验收退役。

**最明确的退役项：`usePoolScrollLoading.test.tsx` 的 5 条。** 全 `src` 符号检索只找到 hook 的定义和本文件测试，没有生产调用。现行凭据目录采用 24 行分页，而非无限追加：`CredentialDirectory.tsx:31,144–149`，已有 `../e2e/console.credentials.spec.ts:80–141` 覆盖实际翻页、搜索、展开状态。不应拿旧 observer 测试证明现行 UI 滚动正常；若将来重新接入无限滚动，再在真实入口恢复相关验收。

### 登录、导入与会话交接：78 条

Gemini 两个生产 hook 由 `useConsoleController.ts:272,293` 挂载。Freebuff、Grok、Kiro 分别由 `FreebuffLoginPanel.tsx:10`、`GrokOAuthPanel.tsx:12`、`KiroOAuthPanel.tsx:10` 调用，各自再委托 `useManagedOAuth`。公共时序可共享夹具，但各产品的允许动作、认证错误与 receipt 阶段必须保留。

| 文件 | 逐例账 |
|---|---|
| `useFreebuffLogin.lifecycle.test.tsx`（16） | `:21 保` 拒绝 callback completion，显式审批 poll 不重入。`:31/starting`、`/polling`、`/ready`、`/importing`、`/failed`、`/cancelled`、`/expired`、`/save_unconfirmed` **均保**：这八种非 `waiting_user` 状态不发审批动作。`:36 保` 续权只恢复所捕获的明确 poll；`:45 保` revision 变化取消捕获动作而不 rebase；`:52 保` 旧 GET 不覆写显式 poll 的 `ready`；`:59 保` 已接纳保存跨 revision 只查回执；`:66 保` 五次失败停读，恢复只发 GET；`:72/false 保` 保存前会话消失可释放；`:72/true 保` 保存接纳后消失仍保留不确定栅栏，不通知成功。 |
| `useGeminiCredentialImport.test.ts`（11） | `:54/unmount`、`/token` **均保**：失效后不执行恢复回退或发布状态。`:67 保` 草稿回退微任务执行前卸载，不提交或提示。`:77 改` 失败提交仅尝试一次并提示普通保存；补直接验合并草稿确实仍在，而不是只验 toast。`:88/aistudio-web`、`/flowmusic-web`、`/flow-web`、`/stitch-web` **均保**：目标变化各自不提交。`:95 改` 目前主要验无模型路由；补断言合成 Cookie 对象引用确实进入目标账号、模型选择仍为空。`:105/foreign-preset`、`/foreign-draft` **均保**：产品不符或生成草稿指向别池时拒绝合并。 |
| `useGeminiManualAddSession.json.test.ts`（12） | `:23 保` JSON、revision 和 grant 只提交一次，不启动 browser poll 或 completion。`:34/grant`、`/revision` **均保**：缺失时不发送秘密。`:40/grant`、`/revision` **均保**：进行中变化，结果不得应用。`:50/provider`、`/family`、`/draft`、`/waiting`、`/empty` **均保**：分别拒绝错误 provider、错误 family、错误草稿、未完成响应和空响应，且不转入浏览器轮询。`:63 保` grant 同值恢复不能复活旧导入；`:73 保` 秘密上下文失效后，迟到错误不污染新 UI。 |
| `useGeminiManualAddSession.test.ts`（12） | `:35/close`、`/unmount`、`/token` **均保**：已失效的 create 结果不应用。`:49 保` 更旧 create 最后返回也不能替换新 dialog；`:62 保` 关闭后不应用 in-flight refresh；`:74 保` 关闭后 completion 错误静默；`:89 保` 活跃 refresh 错误可见但不使 fire-and-forget 拒绝；`:99 保` 卸载清除定时 poll；`:115 保` 相同 waiting 状态持续读取，成功后停；`:139 保` 一次活跃读失败后可继续 poll；`:157 保` 已完成状态不被更旧 pending 回读覆盖；`:173 保` 手动 completion 进行中暂停轮询并去重，完成后恢复读。 |
| `useGrokOAuth.lifecycle.test.tsx`（11） | `:24 保` 保存前会话被回收，仅允许主动重启；`:36 保` 保存 receipt 消失，不解重复保存栅栏；`:59 保` 迟到 create 用原 API/grant/revision 取消；`:73 保` 换身份清旧登录用旧 owner 最新 grant；`:83 保` 续权前 revision 变更使显式 create 作废；`:92 保` 旧 poll 不回滚较新 mutation；`:103 保` 卸载后保存响应可由重开面板恢复；`:118 保` 五次连续失败停止，仅显式恢复；`:126 保` 更旧 import 不复活已消费记录；`:141 保` 续权后执行后来捕获的 cancel，不重放较早 import；`:151 保` 已知保存前拒绝跨重开可恢复，不作为已接纳的未知保存。 |
| `useKiroOAuth.lifecycle.test.tsx`（14） | `:23 保` 缺失保存前会话不自动创建；`:35 保` 保存已接纳而回执不可用，重开仍保持栅栏。`:55/kiro_login_capacity + kiro_login_rejected`、`/kiro_login_unavailable + console_revision_conflict` **均保**：这两种组合不误识别为会话丢失。`:68 保` 拒绝 callback completion 并串行显式设备 poll。`:80/registering`、`/ready`、`/failed`、`/cancelled`、`/expired` **均保**：非 `waiting_user` 不发设备 poll。`:86 保` 续权只恢复捕获的一次 poll；`:96 保` 旧 GET 不盖设备操作结果；`:105 保` 保存接纳后跨 revision 只读、不重导入；`:114 保` GET 失败有界，恢复不重复设备操作。 |
| `useManagedOAuth.unavailable.test.tsx`（2） | `:22 保` 公共 hook 在确定的保存前会话丢失后停止，只允许显式重启；`:29 保` 未知保存遇丢回执及重开仍不重提交。这两条是共享状态机合同，不替代 Freebuff/Kiro/Grok 的产品错误映射。 |

### 模型池、运维、策略与轮询：30 条

生产 owner：`useConsoleController.ts:97,298,380` 分别挂载运维、Pilot 策略、模型池；`useConsoleRouteDraft.ts:97` 挂载站点健康草稿；`CredentialTestDialog.tsx:60` 与 `CredentialTestManager.tsx:29` 挂载结果读取；`useProbeScheduleEditor.ts:36` 调用测试策略编辑器。旧无限滚动例外见上。

| 文件 | 逐例账 |
|---|---|
| `useModelPoolEditor.test.ts`（1） | `:7 保` `__proto__`、`constructor` 模型映射写为自身可序列化字段，不改对象原型、旧输入或误关映射。不能用普通模型名 roundtrip 替代。 |
| `useOperationsData.availability.test.tsx`（4） | `:41 保` server schema 保留 SQLite readiness；`:48 保` SQLite 仍加载本地请求，不调 PostgreSQL-only 接口；`:72 保` 配置 PostgreSQL 后真实 DB 错误继续显示，不伪装为不支持；`:90 保` 能力来源失败，不猜可用性，但本地审计仍读。 |
| `useOperationsData.test.tsx`（3） | `:24 保` 同一操作清 draft 和 applied filter 后按默认重新加载；`:38 保` 非连续跳页不污染已缓存的连续首页；`:49 保` 请求面板不等待 primary batch，独立开始读取。 |
| `usePilotPolicyEditor.test.ts`（6） | `:11 保` 新增凭据身份类别保留既有策略字段与源文档；`:39 保` provider 不存在时返回错误、不写存储路径；`:55 保` 改 client profile 不改 pool 或凭据，恢复选择可回原值；`:72 保` flow-only fingerprint 从读取到写回再读出都保留其他 flow 字段；`:96 保` camelCase flow 编辑保持兼容；`:111 保` session-owned flow 禁止通过普通 API fingerprint 改写，草稿不替换。 |
| `usePoolScrollLoading.test.tsx`（5） | `:9 退` 24 行增量追加、搜索/排序重置、删除收缩、过期回调失效；`:63 退` 挂旧 scroll owner、续订 observer、到底释放；`:80 退` resize 替换 root，搜索/卸载后旧 observer 失效；`:101 退` 无界 auto-overflow 不算视口；`:111 退` body auto-overflow 仍用 document viewport。均为未接入 hook 的测试，退役不等于删除现行分页回归。 |
| `useSiteHealthDraft.test.tsx`（5） | `:49 保` 授权后 token 只进入专用秘密 patch，不进入 editorText/doc；`:67 保` 未授权不改文档，撤权丢弃待提交秘密；`:92 保` raw editor 换目标拒绝严格提交，preview 不泄露；`:113/replace 保` 明确 Keep 去掉 staged replacement；`:113/clear 保` 明确 Keep 去掉 staged clear；两条均不再输出非 Keep patch。 |
| `useTestPlanResults.test.ts`（5） | `:11 保` 详情展开不改变 summary 样本，反复展开替换而非增长缓存；`:25 保` 单 provider/详情读失败保留已有 provider 数据及已读计划；`:46 保` summary 与展开详情自动刷新且不叠发，在途读不重复占用；`:70 保` 编辑禁用时忽略旧响应，恢复只用新数据；`:84 保` hidden 不继续排 poll timer，visible 后补读。 |
| `useTestPolicyEditor.test.ts:6`（1） | **保**：合法多目标配置只有一次文档替换；非法批次不产生任何额外写入，不留部分生效结果。该处是前端草稿原子更新，不是服务端事务验证。 |

核账：**78 + 30 = 108**。上一批余集中的 **5 个文件未审**：`vercelFreeCatalog.test.ts`、`vertexExpressModels.test.ts`、`vertexOAuth.test.ts`、`vertexOAuthAccess.test.ts`、`zenmuxCatalog.test.tsx`。没有把这些文件的标题检索计入审阅。

## 记录 32

静态审查覆盖 `ConsoleGlobalDialogs.vertex-oauth.test.tsx:33` 至 `CredentialDirectory.test.tsx:107`，按 `it.each` 展开共 **107 例**，均在文件边界收口。另抽查了下一文件的 WebView2 声明。未改文件，未运行测试或构建。以下路径均相对于 `apps/desktop/src/features/console/`；未标注调整的条目建议保留。

### 优先修正的证据缺口

- `CredentialDialog.bedrock.test.tsx:52–62`：标题承诺清除 **all typed material**，但区域切换只检查 `AWS Access Key ID`，模式切换只检查未事先填过的 `Bedrock API Key`，提供商切换也只检查通用 `API Key`。这些断言不能证明 IAM Secret、STS Token 或先前输入真的被丢弃。建议填充后切回原模式或提供商，并检查原字段或最终提交载荷。
- `CredentialDialog.bedrock.test.tsx:64–70`：本例是新增态撤权，没有验证标题后半句“metadata-only existing edits keep”；那是 `:72–81` 的契约。撤权例建议收窄标题，补 `onSubmit` 未调用及其他已填密钥字段清空。`:72–81` 只检查 `apiKeyOperation: "keep"`，若要证明“不转换旧账号”，还需断言没有提交新认证材料。
- `CredentialDialog.models.test.tsx:53–72`：真实覆盖同一个状态节点、与按钮相邻、表单子节点数稳定及换 Key 后清空。`below` / `reserved slot` 是布局说法，这里没有测量位置或预留高度。建议按 DOM 契约改名。
- `ConsoleGlobalDialogs.vertex-oauth.test.tsx:50–68`：两个参数都验证首请求路径、`/import` 一次、保存后刷新，而没有断言出站载荷中的 Client ID、revision、`targetCredentialId`。模拟响应自行按 `mode` 填写目标 ID，不能证明编辑请求确实发往 `stable-id`。建议补请求载荷断言；不把它记作线上 OAuth 通过。
- 额外抽查 `CredentialGroupsWorkspace.test.tsx:159–163`：只有 CSS 文本正则，不能证明 WebView2 “never renders a vertical scrollbar”。应保留为 CSS 防回归、收窄标题；实际滚动条另需真实 WebView2 验证。

### 逐例台账

**`ConsoleGlobalDialogs.vertex-oauth.test.tsx`（8）**

- `:33` 改名提供商仍由 Full Vertex 类型选择专用登录；不显示通用 Key 和保存；非 Full Vertex 不显示专用按钮。
- `:38` 无密钥权限也可按 `stable-id` 保存 `keep`；重新授权显示同一 ID 和已存 Quota Project。
- `:46 editorLocked` 编辑锁禁用 Client ID 和登录；`:46 draftDirty` 脏草稿同样禁用；`:46 draftMatchesActiveRevision` revision 不匹配同样禁用。
- `:50 add` 新增经 session、回调、导入，回调未触发刷新，确认保存后刷新并关闭；更新请求断言，见上。
- `:50 edit` 经独立重新授权入口走同一链路，无普通表单提交；更新稳定目标出站断言，见上。
- `:70` 手动模型改动后禁止进入重新授权。

**`ConsoleWorkspaceHeaderActions.test.tsx`（2）**

- `:24` 已保存状态省去标签及容器，新增仍能派发一次。
- `:33` 保存中、待处理和未应用变更仍各有反馈。

**`CredentialDialog.accio-focus.test.tsx`（1）**

- `:9` 打开后聚焦 Accio 登录入口，Escape 关闭且焦点归还 opener，普通 `onSubmit` 未调用。建议标题不要声称验证 OAuth 提交未调用：夹具只是无处理器的 `type="button"`。

**`CredentialDialog.bedrock.test.tsx`（6）**

- `:32` 空 Bedrock 模板无虚构模型；生成配置保持 `bedrock-converse`、显式凭证策略和空模型路由。
- `:42` 不展示通用 Key；临时 IAM 材料不完整不提交，补齐后提交 `aws_sigv4_temporary` 和 STS Token。
- `:52` 区域、模式、提供商切换的材料清理；更新证据，见上。
- `:64` 新增中的撤权清理和重新申请权限；更新标题和否定断言，见上。
- `:72` 无权限的旧账号修改模型时仍提交 `keep`；补“不转换”载荷证据。
- `:83` 即使注入 API 分类器，Bedrock 也不暴露可用的通用目录或协议刷新。

**`CredentialDialog.controls.test.tsx`（9）**

- `:22` inventory 刷新保留草稿节点和焦点，并拦截新增 ID 冲突。
- `:33` 外挂关联保存按钮可提交，保留 disabled、旧模型和 `keep`。
- `:41` 每账号并发上限 `3` 可提交，`0` 被拦截。
- `:56` 锁定时仍可取消、返焦、清除编辑会话且不提交。
- `:72` 关闭使目录请求的 `AbortSignal` 中止；迟成功不写入重开页面。与 `models:127` 可合并，但需同时保留实际 abort 和双来源清空。
- `:83` 后台编辑器关闭时不抢前景权限对话框的焦点。
- `:101` 并存密钥输入具有不同的 ID 和各自的标签关联。
- `:111` 揭示期间保留按钮、输入和可访问状态；撤权中止请求，迟结果不回填密码、不调用 `onLoaded`。
- `:131` 目录加载中保持拉取和保存操作的可访问名称。

**`CredentialDialog.discovery-lifecycle.test.tsx`（7）**

- `:35` 自动续 secret grant 不关刷新窗、不重发请求；仅显式保存将 discovery 与 `keep` 暂存一次。
- `:69 secretGrant` grant 被撤销时中止、显示可操作错误、不写编辑文档；`:69 managementToken` 管理 token 改变时同样隔离；`:69 client` client 更换时同样隔离。
- `:82 revision` revision 变化后拒绝迟成功；`:82 editorText` 本地编辑文本变化后同样拒绝迟成功。
- `:93` 调用者取消后不重放已取消的协议 probe。

**`CredentialDialog.grok-reauth.test.tsx`（2）**

- `:20` 重新授权支路不接受普通表单提交；元数据支路仍按 `stable-id` 保存名称、disabled 和 `keep`。
- `:33` 本地表单有改动时，不允许直接切到重新授权覆盖草稿。

**`CredentialDialog.kiro-reauth.test.tsx`（3）**

- `:7 replace` 重授权专用账号拒绝残留/程序触发的替换请求，不提交、不关闭。
- `:7 clear` 同样拒绝清除密钥请求。
- `:21` 认证 renderer 暂缺时不回退成普通新增；直接触发表单提交也被拦截。

**`CredentialDialog.models.test.tsx`（12）**

- `:28` 单一品牌标签，去掉多余账号字段。
- `:37` 目录写入左侧来源而不覆盖手工模型；保存去重并集且不重复拉取。
- `:53` 状态节点、DOM 相邻关系和换 Key 后清空；调整布局承诺，见上。
- `:75` 目录失败后可仅保存手工模型，不隐式重试。
- `:86` 改模型来源时保留隐藏的旧名称和端点。
- `:102` 没有目录实现时，不冒用通用协议发现。
- `:110` 自定义账号按 `credentialId` 获取目录，不走协议探测，保存手工与目录合并结果。
- `:127` 关闭后迟响应不提交，重开后拉取和手工来源都为空。与 `controls:72` 可合并，但不得丢失双来源断言。
- `:144` 切换提供商清掉模型来源和隐藏端点覆盖。
- `:158` 用户明确清空已有模型后保存三个空来源字段，不重拉，不继承旧选择。
- `:172` 非法精确模型 ID 不允许提交。
- `:180` 撤权中止官方目录请求，迟结果不能触发提交。

**`CredentialDialog.nous.test.tsx`（2）**

- `:6 true` Nous 的长模型 ID 经真实表单路径可提交。
- `:6 false` 相同长 ID 在非 Nous 路径不提交。

**`CredentialDialog.product-session.test.tsx`（6）**

- `:27` 专用材料写入 `sessionMaterial` 的 `grok-web` 类型，不走通用 Key 或 OAuth。
- `:38` 切换提供商丢弃已加载材料，不漏入 API 字段或提交。
- `:45` 切换之后不接受旧提供商的迟文件结果。
- `:53` 撤权清除已加载材料及未完成粘贴。
- `:61` 存量会话账号改元数据，无需重导，提交 `keep`。
- `:71` 存量会话账号可以主动申请权限，同时仍能按 `keep` 保存。

**`CredentialDialog.provider-names.test.tsx`（1）**

- `:9` OAuth/Web 显示名应可区分，但当前选中值仍是原持久化提供商 ID。

**`CredentialDialog.qwen-catalog.test.tsx`（7）**

- `:27` 存量目录请求仅含 `{ credentialId: "a" }`，不发送 Key 或草稿 URL，保存保留原生目录。
- `:40` 替换 Key 拉目录携带精确新 Key、提供商和目标；正确绑定的结果在提交时保留。
- `:57` 不允许保留旧 Key 又改目标，并且不发探测请求。
- `:67` 撤权使迟结果不能进入表单提交。
- `:77` 不匹配账号目标的目录不能覆盖手工来源或旧拉取结果。
- `:89 close` 关窗中止原生目录并拒绝迟结果；`:89 parent` 父级变化同样中止并拒绝。

**`CredentialDialog.qwen.test.tsx`（4）**

- `:10` 继承目标保持继承，不能用 `keep` 将 Key 带到另一目标。
- `:49` 显式覆盖与继承可往返；不展开默认目标，也不把前一会话编辑状态带入重开。
- `:68` 不完整目标不可提交，允许显式 `replace`/`clear`，同时撤掉过期拉取模型。
- `:91` 普通 Qwen 产品不误走通用发现或其他官方目录，正常保存仍可用。

**`CredentialDialog.storedTools.test.tsx`（3）**

- `:11` 工具使用已存身份；本地改动阻止工具入口，不提交或改写模型。
- `:19 {mode:"add"}` 新增态不挂载存量工具；`:19 {open:false}` 关闭态也不挂载。

**`CredentialDialog.test.tsx`（16）**

- `:33` OAuth 新增只走 OAuth 保存入口，不走普通提交。
- `:46` 导入现有 Codex token 需要明确身份和权限，具备条件才提交。
- `:70` 从导入切回 OAuth 清除已输入 token。
- `:83` 清空后不能提交旧 token，切换提供商也不能携带。
- `:106` 没有密钥权限只申请权限，不提交导入。
- `:117 basispoints` 保存 `basispoints` 不替换秘密；`:117 native` 保存 `native` 不替换秘密；`:117 inherit` 保存 `inherit` 不替换秘密。
- `:126` 紧凑表单不添加额外开关且仍保存 `enabled: false` 和 `keep`。与 `controls:33` 元数据载荷重叠，可归并；保留紧凑表单与外挂按钮各自断言。
- `:135` 独立展开各协议，只显示对应的已验证模型。
- `:148` 揭示真实 Key 不把动作当成替换，不调用 discovery。
- `:160` 直接改 Key 后按替换材料刷新一次，保存对应 discovery。
- `:171` 通过存量 ID 刷新不揭示密钥，失败保留旧结果。
- `:180` 存量账号协议发现传入配置模型，无需揭示 Key。
- `:192` 无权限不发揭示；关闭后忽略迟揭示。
- `:207` V2 分段切换 OAuth/Token 和路由组胶囊可用，未触发普通提交。

**`CredentialDialog.web-session.test.tsx`（13）**

- `:30` 独立文件导入，正确进入 Web 保存路线；不走 OAuth 或 Codex/通用模型目录。
- `:49` 无 secret grant 不读文件。
- `:54` 替换文件被拒后不能提交前一个有效材料。
- `:65` 切换提供商屏蔽迟文件读取。
- `:75` 撤销 secret grant 清掉已加载材料。
- `:83` 原生浏览器材料通过 Web owner 的 `login` 导入，保存预期账号和材料；不调用 OAuth/目录。
- `:97` 无 grant 时禁用原生登录，且不引导安装扩展。
- `:103` 提供商列表和揭示 callback 刷新不丢已捕获材料。
- `:117` 改本地账号 ID 不取消捕获，完成后提交新 ID。
- `:132` 关闭重开不继承已捕获会话，也不能直接提交。
- `:144` 实际编辑目标改变则中止待处理捕获；与 `:117` 是互补契约。
- `:155` 切 JSON 中止浏览器捕获、用相同 `requestId` 取消 owner 请求并拒绝迟结果。
- `:173` 反向切到浏览器隔离迟文件读取并清除已加载文件材料。

**`CredentialDirectory.test.tsx`（5）**

- `:8` 两级树表的提供商与账号统计独立。
- `:50` 提供商操作、状态筛选与锁定时的派发约束。
- `:67` 保留完整名称、品牌和两个未观测账号，暂无调用数据不显示为可用性结果。
- `:91` 仅收到用户选择后挂载相应提供商设置，未选择不调用 renderer。
- `:107` 自定义兼容元数据可分类，不改名旧标签。

下一批从 `CredentialGroupsWorkspace.test.tsx:55` 开始；除上述 `:159` 定点核查外，未将该文件计入完整审查，`CredentialGroupsWorkspaceActions.test.tsx` 至 `CredentialTestScopeDialog.test.tsx` 也未计入本批。

## 记录 36

本批按 ASCII 文件名顺序，从 `CredentialGroupsWorkspace.test.tsx:55` 到 `FlowmusicWebCatalog.test.ts:7`，共 **102 个实例**（展开 `it.each`）。全部路径相对于 `apps/desktop/src/features/console/`。只读静态审查，未修改、未运行测试；以下没有标注更新的用例建议保留。

### 优先修正的断言缺口

- `CredentialGroupsWorkspaceActions.test.tsx:127–149`：标题要求 Enter **加二次确认**才改倍率，但只在 Escape 后断言回调未触发（`:136`）；Enter 后直接点击确认，最后只检查 `toHaveBeenCalledWith`（`:149`）。若回归为 Enter 提前改值、仍弹窗、确认后又改一次，本例仍可绿。补确认前零调用及确认后恰好一次。
- `CredentialTestScopeDialog.test.tsx:74–81`：确实调用 `selectOptions` 并验证未探测，但选后只检查若干节点不存在，没有检查实际选中值或保存目标；处理器丢失、不更新目标也可能绿。补选择值及 `onSave` 指向 `one`；保留 `onProbe` 零调用。
- `CredentialGroupsWorkspace.test.tsx:159–163`：只有 CSS 文本正则，能锁定 `overflow`/滚动条样式，不能证明 WebView2 永不绘制竖滚动条。按 CSS 契约改名；实体渲染另测。
- `DimOAuthPanel.test.tsx:57–68`：保存请求以 `Error("response lost")` 结束，没有模拟明确获知“服务端已接受”。可靠契约是**保存结果不明且回执不可用时，不解锁、不重试、不报成功**，建议改名，避免把传输不明记作已接受。
- `FlowmusicWebCatalog.test.ts:26–29`：`templateAdaptationComplete` 与静态回执字段只能证明登记存在，不能独立证明远端生成或能力验收。建议明确区分模板约束与登记断言。

### 逐例台账

**`CredentialGroupsWorkspace.test.tsx`（8）**
- `:55` 空工作区支持就地创建，回调一次。
- `:64` 锁定态禁用空工作区创建。
- `:69` 水平页签、简明计数和开关，关闭时无警示横幅。
- `:86` 默认池没有删除按钮，关闭时不显示警告；警告断言和 `:69` 重复，可只保留一处。
- `:107` 锁定禁止写操作，仍允许导航和查看。
- `:123` 一个搜索入口过滤凭证与模型，清空后复原。
- `:159` 页签条和列表的溢出 CSS；更新标题，见上。
- `:166` 可见池位上限 4；后排池可提升至第 4 位，`+N` 搜索派发正确 `row-5`。

**`CredentialGroupsWorkspaceActions.test.tsx`（6）**
- `:99` 双击改名并聚焦；新建输入 Escape 丢弃，Enter 提交 `Team Pool`。
- `:127` 编辑倍率 Escape 不提交，Enter 进入 `1.5× → 2.4×` 的确认；补提前/重复提交断言。
- `:152` 双粒度新增，以及池/账号两级启禁和移除分别派发。
- `:201` 模型级开关、逐模型的高级池和账号规则派发到指定模型。
- `:247` 模型映射浮层的触发、下拉挂载和滚轮行为；保存映射与启用分别派发。
- `:293` 已有四池时新建输入占第 4 位并聚焦，胶囊总数仍是 4、现有 tab 为 3；与工作区 `:166` 的后排池晋升不同。

**`CredentialPruneDialog.test.tsx`（5）**
- `:18` 打开不执行，只提交显式选中项。
- `:29` 取消及焦点归还遵循共享 modal 生命周期。
- `:46` 显示部分失败，既有回执不能再执行。
- `:58` 批量选择有界，脏态和执行中阻断操作，错误保持可见。
- `:78` 标准状态与紧凑空态，无凭据不会冒充已提交成功。

**`CredentialRemoveDialog.test.tsx`（2）**
- `:11` 保留仅修改草稿的风险提示，确认完成由应用方处理。
- `:23` 取消不删，焦点回到账户操作入口。

**`CredentialTestDialog.test.tsx`（6）**
- `:34` 视图模式/遥测变化仍复用表单，保留未完成模型、测试项和临时输入。
- `:51` 继承开关与作用域往返不混淆各自草稿。
- `:74` 保存策略保留粘贴的多行 prompt。
- `:88` 配置编辑中既不读结果也不发探测，切 IQ 面板才读。
- `:100` 账号行入口的 IQ 历史只读锁定账号。
- `:113` 反馈占位保持，错误优先，不输出空提示。

**`CredentialTestManager.safety.test.tsx`（4）**
- `:52` 删除失败留在确认框；初始焦点在取消，撤权禁删除不禁取消。
- `:75` 删除成功、触发器消失后焦点落到“添加”，仅删除指定计划。
- `:85` 保存失败保留原编辑器并报错，不执行。
- `:95` 执行时可关闭；迟响应不触发下一池或加载结果，焦点回入口。

**`CredentialTestManager.test.tsx`（7）**
- `:56` 打开列表、展开本计划结果、切模型摘要，不发送调用。
- `:75` 新增与同 ID 编辑，回列表后确认删除。
- `:104` 按已存计划 ID 执行，不换成临时或继承策略。
- `:117` 退出编辑保留顶层 tab 的键盘焦点。
- `:128` 新编辑器不串读其他计划的共享结果。
- `:139` 池标题和七列；编辑器只有配置。
- `:156` 展开空计划的结果读取保持静默。

**`CredentialTestPlanFields.test.tsx`（5）**
- `:22` 取消勾选自定义模型不移除候选或抢焦点。
- `:31` 清空选择后仍记住显式加入的候选，不提交非法待输入值。
- `:45` 超过六个模型转标准可搜索多选，既有选项不重挂载。
- `:59` 勾选切换保留测试项详情 DOM。
- `:70` 临时 prompt 按 UTF-8 字节限额，不依赖 `maxlength`。

**`CredentialTestPlanHeader.test.tsx`（4）**
- `:41` 整池和子集语义不同，内联选项不重挂载。
- `:66` 多账户选择可保存和还原，换目标保留编辑过的策略。
- `:90` 多目标用可搜索下拉，Escape 只关下拉。
- `:105` 勾选所有列出的子池不等于整池成员资格。

**`CredentialTestScopeDialog.test.tsx`（3）**
- `:36` 紧凑作用域选择器展开多子池；仅保存 `free`/`plus`，还原独立间隔草稿且不探测。
- `:59` 账号卡入口锁定 `two`，没有改账号/范围的入口，保存及探测都限定该账号。
- `:74` 从池入口切账号模式不探测；补所选 ID 的可观察结果，见上。

**`CursorCatalog.test.tsx`（3）**
- `:13` Cursor 仅显示显式启用凭据，不改变其他提供商的默认规则。
- `:23` 模板只建空的导入专用池，不造凭据或通用路由。
- `:33` 目录入口可提交，但无通用 API Key、模型、探测、工作流控件。

**`CursorImportPanel.flow.test.tsx`（2）**
- `:34` 不填邮箱也可一步发起浏览器导入；一次精确创建请求，显示授权链接且未保存。
- `:59` 创建被拒显示失败，不伪装等待浏览器或触发保存。

**`CursorImportPanel.test.tsx`（6）**
- `:15` 手动密钥仅显式提交，提交后即清空，区分无材料状态。
- `:28` custody 过期不等同账号注销或推理可用。
- `:34` 凭证持久化成功不推断可路由或模型调用成功。
- `:43` 重新授权参数为 `undefined`，不把展示名当邮箱约束。
- `:48` 已验证为不同身份时不显示替换成功。
- `:57` Cursor PKCE 链接仅允许固定授权入口和精确公共参数。

**`CursorProbeDialog.test.tsx`（4）**
- `:26 probe` 账号 probe 显示专用说明，不问 prompt、不发 API。
- `:26 provider-probe` 提供商 probe 同样只说明。
- `:26 provider-schedule` 配置计划同样不误接普通调用；三个入口都可关闭。
- `:40` 混合提供商分区仍走正常管理器。

**`DeepseekCatalogTemplate.test.tsx`（2）**
- `:13` `deepseek-api` 空池、单一 opt-in 模型、无自动测试。
- `:30` 只导入手工声明的模型，不进行发现或探测。

**`DimCatalogPanel.test.tsx`（15）**
- `:18` 挂载零请求；显式读取精确存量账号，只有明确应用才暂存目录。
- `:31 revision` 拒绝外来响应 revision；`:31 providerId` 拒绝外来响应提供商；`:31 credentialId` 拒绝外来响应账号。三例均不应用。
- `:37 site` 拒绝异站目录；`:37 client_id` 拒绝不同客户端目录；`:37 subject` 拒绝异主体目录。
- `:43 {expectedRevision:"r2"}` revision 变化中止并丢迟结果。
- `:43 {managementToken:"other"}` 管理权上下文更换中止并丢迟结果。
- `:43 {secretGrant:null}` 撤权中止并丢迟结果。
- `:43 {disabled:true}` 变为禁用中止并丢迟结果。
- `:43 {binding:null}` 绑定消失中止并丢迟结果。
- `:43 {client:{request:vi.fn()}}` 更换 transport 持有者中止并丢迟结果。
- `:53` 显式取消与卸载均中止实际读取信号。
- `:63` 恢复授权不自动读取，需再次明确发起；诊断不泄漏上游信息。

**`DimOAuthPanel.test.tsx`（5）**
- `:22` 没有默认 Client ID/回调，显式登记后按保存的 `china` 站点创建授权。
- `:30` 用户信息不冒充 ID token 验签；不会自动保存，保存按钮单独出现。
- `:39` 禁用态无创建请求；此组件例验证的是接收 `disabled`，不证明 owner 如何推导草稿安全。
- `:44` 未保存会话被服务端回收后恢复表单，移除旧手动回调，未自动重开。
- `:57` 保存结果不明且回执丢失时持续锁定，不重发、不报成功；更新标题。

**`EmptyProviderLedger.test.tsx`（3）**
- `:21` 新建空池仍在账号库可见，可向 `nvidia` 显式加首账号；调度开关未因此变可用。
- `:41` 非空但账号行被筛掉的提供商不能按空池复活。
- `:49` 两个目录入口都保留 `legacy::default`，同时不为显式空池捏造账号。

**`EntitlementMergedSelection.test.tsx`（1）**
- `:10` 合并显示的池移除 A 时不能顺带写入兄弟提供商 B。

**`EntitlementScopeControls.test.tsx`（7）**
- `:40` 最多六个提供商仍用原生 checkbox，更新不替换焦点节点。
- `:60` 大集合切标准可搜索多选。
- `:89` 目录刷新后缺失提供商仍排除，下拉变更不能复活它。
- `:102 2` 小型内联路径保留整域动作并重置模型页码；`:102 10` 大型多选路径同契约。
- `:124` 真实空范围不造选择器或 pager。
- `:133` 共用分页控件的回调精确、边界禁用、按钮节点稳定。

**`ExaCatalogTemplate.test.tsx`（1）**
- `:12` 空 Exa 池固定搜索/状态适配器与站点，无通用 Key，模型路由只来自模板；测试为搜索专用、无评分。

**`FlowWebCatalog.test.ts`（1）**
- `:8` Flow Web 与 Producer 认证分类分开，生成显式凭证空池、无模型路由、`flow_web` adapter，不挂已适配回执。

**`FlowmusicAccountImport.test.tsx`（1）**
- `:6` `flowmusic-web` 登录和 JSON 导入都路由到 `selected-pool`；无权限先申请，明确导入后清空 JSON。

**`FlowmusicWebCatalog.test.ts`（1）**
- `:7` `direct_http` 复用 Producer，仅 `producer_music` 与 `producer:standard`；自动测试和健康探测关闭，单条不评分器乐用例，回执只算静态登记。

下一批从 `FreebuffCatalogPanel.test.tsx:20` 开始；本批未计入 Freebuff 实例。

## 记录 37

本轮按完整文件审阅 **17 个文件、108 个 Vitest 登记实例**：`features/console` 最后 5 个文件共 45 条，`api` 顶层 11 个文件共 61 条，另有 `api/schemas/modelHealthRecovery.test.ts` 2 条。`it.each` 按参数展开，测试体内部循环不另计；本批未见显式跳过。处置为 **保留 104、改 3、退役候选 1**。未改文件，未运行测试、构建、浏览器或网络。未与其他分片的 API 台账交叉去重。

## `apps/desktop/src/features/console`：45 条

下列位置均相对此目录。未单独标注的条目建议**保留**。

- **`vercelFreeCatalog.test.ts`（4）**：`:7` 默认只登记零价模型，启用额度档扩充路由时保留既有 `["other", "vercel"]`；`:23` **改**，保留零价／额度／档外三类的代表性正负例，但不宜把 `2` 和 `19` 的全目录数量当永久行为合同；`:33` 按账户档过滤已保存模型，非 Vercel 不受影响；`:43` 复制账户保留月额度档与模型，Vercel、Kilo 托管目标不可编辑。实现见 `vercelFreeCatalog.ts:39`。
- **`vertexExpressModels.test.ts`（2）**：`:9` Express 使用受限单段模型 ID，接收 2048 字符，拒绝非法段，标准策略仍接受 `Exact.Model/Version`；`:19` 同一限制贯穿账户测试计划和模型映射写入，拒绝 `models/foo`、接受 `gemini-contract`。实现见 `providerModelId.ts:19`、`credentialTestPolicyDocument.ts:114`、`providerModelMappingDocument.ts:24`。
- **`vertexOAuth.test.ts`（28）**：
  - `:11` 四条：`global` 使用全局主机，`us-central1` 使用区域前缀主机，`us`、`eu` 分别使用各自的 `.rep.googleapis.com` 主机；每条均断言精确路径与反解。**其中 `global` 一条建议改**：当前四条输入均没有 `quota_project`，`without quota headers` 不是实际断言；可用有额度项目的输入验证其不进入基础 URL，并将四条共用标题改为只声明所测的 URL 合同。其余三条保留。
  - `:17–20` 十四条，分别拒绝并返回 `null`：`project` 为 `""`、`"a/b"`、`"%2e"`、`"a?x"`、`" a"`、`"x".repeat(257)`；`location` 为 `""`、`"Global"`、`"-us"`、`"us-"`、`"us.invalid"`、`"x".repeat(53)`；`quota_project` 为 `""`、`"quota\r\nheader"`。
  - `:22` 身份必须由 typed preset 和 `auth_mode` 决定，不凭 ID 猜测，同时拒绝非官方主机、查询参数、错误 EU 主机形式；`:30` 新授权只从 base 取项目和位置，稳定 ID 重授权保留已存额度目标，拒绝 ID 缺失或目标不匹配；`:36` 元数据编辑允许原对象 `keep`，手填模型允许 2048 字符，拒绝资源全路径、编码斜杠和 2049 字符。
  - `:41–43` 六条分别拦截 `apiKeyOperation: "replace"`、`"clear"`、`apiKeyValue: "manual-token"`、外来 `baseUrl`、借用 `fetchedModelsText`、借用 `chatgptAccountId`；`:45` 通用编辑器不能新增 typed OAuth，legacy Vertex 仍走原分支。标题中的 retarget 不单独当作此例证据，改 base 的直接证据在 `:41–43`。入口见 `vertexOAuth.ts:34,42`。
- **`vertexOAuthAccess.test.ts`（9）**：`:23` 四条 `google-agent-platform`、`google-agent-platform-official-api`、`vertex-gemini`、`vertex-official-api` 分别识别 typed OAuth，去掉 auth mode 或换 OpenAI preset 就是 API；`:31` 两条 `console`／`extracted` 分别验证池和账户表都按真实 OAuth 元数据筛选、能搜到 `full-oauth`、不改输入；`:47` 普通账户 provider 下拉使用同一身份；`:61` 两条 `true`／`false`，只允许同 revision 的 active summary 补足身份，不改草稿。两个构建入口均有生产调用，不是单纯重复：`useConsoleAccountSelectors.ts:9`、`accountManagementViewModel.ts:38`。
- **`zenmuxCatalog.test.tsx`（2）**：`:13` 目录选 ZenMux 填官方 base 并提交空模型模板，账户表单用带取消信号的目录发现而非通用保存，保存接收 `modelCatalog`；`:38` 创建空池且无自动测试／模型路由，Key 只走独立秘密字段、不进路由草稿，保存后使用精确 `vendor/Exact` 并拒绝错误目录来源。应用端见 `officialModelCatalog.ts:125`。均不证明真实上游发现。

## `apps/desktop/src/api`：63 条

下列位置均相对此目录。未单独标注的条目建议**保留**。

| 文件 | 实例与独有合同 |
|---|---|
| `client.multipart.test.ts`（1） | `:6` 二进制 `FormData` 原样传给 fetch，不设置 `content-type`，校验同源 URL、management/grant 两个请求头及 `redirect: "error"`、`credentials: "omit"`、`cache: "no-store"`、`referrerPolicy: "no-referrer"`；不宣称已经测到真实浏览器生成的 multipart 字节。 |
| `client.redirect.test.ts`（6） | `:9` 的 `301`、`302`、`303`、`307`、`308` 分别验证客户端拒绝且重定向目的 handler 未被访问；`:33` 普通 JSON 仍能成功，并实际传入强制不跳转的 fetch 选项。 |
| `client.test.ts`（10） | `:18` token 只进头不进 URL；`:45` **改**，测试只断言 `GatewayResponseValidationError` 类型，标题却称有 schema diagnostics，宜补诊断内容断言或收窄标题；`:59` 的 `401`、`403` 分别通知会话所有者并清当前 token；`:89` 的 `401`、`403` 分别只使候选验证失败，不通知、不清当前 token；`:101` 的 `401`、`403` 分别在 HTML 错误正文下仍保留 HTTP 错误和正确会话 token 的认证通知；`:133` 304 返回同一已验证对象、不重验，并按 token 隔离 ETag；`:192` 超出 64 项淘汰最老项而保留新项。生产证据 `client.ts:27,107,136–156`。 |
| `console-credentials.test.ts`（7） | `:27` SQLite refill 队列允许 `streamKey: null` 且保持启用；`:42` 库存响应保留来源路径和缓存剩余比例；`:103` 带管理头读取自动化状态、run、prune、purge，观察各自回执；`:173` 读取补量需求及 `user_requested` 发布回执，两个返回结构均不暴露 `claimToken`；`:268` 单凭据 probe 使用 POST、双头、空正文；`:315` provider 全账户 probe 使用双头并保留多条 `probePoint`；`:377` 单凭据用量带原样 credential ref、时间窗与 limit，解析聚合计数。 |
| `console-gemini-auth.test.ts`（5） | `:16` AI Studio 离线导入 JSON 与 `expectedRevision` 在正文，独立 grant 在头；`:28` AI Studio 走托管会话合同并保留 `targetFamily`，断言返回没有 `bundle`（不是逐项 cookie 泄漏检查）；`:46` 手工完成走 canonical POST，保留 session ID 和提示；`:81` Gemini Canvas 创建带管理头和正确输入，解析 `waiting_user`／`gemini-canvas`；`:125` canonical GET 解析 `succeeded` 及两份生成草稿。生产完成入口 `console/credentials.ts:111`。 |
| `console-route-config.test.ts`（6） | `:15` canonical route-config GET 管理头及 revision/source；`:50` account-group summary 保留 revision、显式 `enabled: false` 及 provider/账户 vendor 元数据；`:124` 验证草稿正文与 grant，回传 alias 和 `requiresRepair: false`；`:187` revisions 列表解析 active；`:219` revision 详情保留管理头、非 active 与 `hasArchive`；`:257` commit 正文与独立 grant，解析新 revision。实现见 `console/route-config.ts:19,34`。 |
| `console-sections.test.ts`（4） | `:32` **退役候选**：只锁住 `Object.keys(createConsoleApi(client))` 的完整插入顺序；`console.ts:20` 是聚合入口，本次在桌面生产源码未找到依赖该对象枚举顺序的消费者；这不等于已证明其他外部消费者不存在。`:111` 管理凭证即可对编码后的 Key ID 执行启停 POST 与 DELETE；`:135` query 保留 `0`、`false`，过滤空值并给 analysis samples 默认 `limit=100`；`:161` rotate/revoke/affinity/verify 路径正确编码，revoke 和 verify 保留显式 `null` 正文。 |
| `credential-test-results.test.ts`（1） | `:5` 只调用一次编码后的 `/providers/pool%2Fname/probe/results`，使用带 `scope`、token、grant 和 signal 的只读 POST，不触发运行接口；mock 只证明请求构造，不证明真实浏览器 Origin。生产路径 `console/credentials.ts:136`。 |
| `events.test.ts`（11） | `:13` fetch-SSE 管理头、无 URL token、不跟跳转且不发 referrer；`:43` 已取消不打开流；`:57` 干净 EOF 可重试；`:75` 的 `401`、`403` 分别是 fatal、通知并清会话；`:107` 的 `408`、`423`、`424`、`425`、`429` 分别进入可重试错误路径（不证明已重连成功）；`:136` 畸形事件是 fatal schema error，不继续重连。实现见 `events.ts:57,71–93`。 |
| `model-traffic-totals.test.ts`（3） | `:12` `includeModelTotals=true` 与近期行数/时间限制并存；`:25` 老服务器省略 `retainedModelTotals` 时保持 `undefined`，不声称统计完整；`:29` retained counters 与抽样总量分离并拒绝越界样本。实现见 `console/credentials.ts:179`、`schemas/audit.ts:67`。 |
| `schemas.test.ts`（7） | `:14` 规范化 bootstrap 兼容默认；`:27` 接受 `success` 和 `ok` 两种成功 envelope；`:38` 规范化事件 ID 与缺失 data；`:49` legacy account 缺 `enabled` 时默认 `true`；`:73` audit 缺失 breakdown 规范化为空数组；`:95` 空 access catalog 规范化；`:108` 缺余额规范化为 `null`。对应生产 schema 见 `schemas/core.ts:11`、`schemas/audit.ts:67`、`schemas/access.ts:86`。 |
| `schemas/modelHealthRecovery.test.ts`（2） | `:8` 单 probe 兼容无恢复字段并保留 `stale_health`；`:14` assessment 保留 case 级 `stale_configuration`，不提升为整计划恢复。生产 schema 见 `schemas/credentialTests.ts:10`。 |

本分片未纳入 `api/console/` 下 **13 个测试文件**（`accio-auth`、`credential-prune`、`cursor-auth`、`dim-auth`、`freebuff-auth`、`freebuff-purchases`、`grok-auth-device`、`grok-auth`、`kiro-auth`、`lobsterai-auth`、`luma-auth`、`nous-auth`、`vertex-auth`）；未核算其剩余登记实例，也不推定其他分片未覆盖。

## 记录 40

本轮收口 `apps/desktop/src/api/console` 前 **8 个完整文件、102 个 Vitest 登记实例**。13 个文件按参数展开共有 **160 条**，超过本轮约 90–110 条的额度，因此没有再纳入 `apps/desktop/src` 的非 API 目录。建议 **保留 98、改 4、退役 0**。未修改文件，也未运行测试、构建、浏览器或网络。

以下文件均相对 `apps/desktop/src/api/console/`；没有特别标记的实例建议**保留**。这些是请求构造、响应校验或取消语义的本地证据，不证明真实供应商授权、购买或部署。

| 文件（实例数） | 逐例合同与处置 |
|---|---|
| `accio-auth.test.ts`（11） | `:15` Accio 独立根路径，创建发送显式 `clientId`、`loginSite`、`callbackPort`、`utdid`，不借用 Grok 身份字段；动作绑定原 revision 与授权，只有 `complete` 发送 callback，GET 不发送 grant。`:32–40` 九条分别拒绝错 `providerId`、错 `expectedRevision`、错 session `id`、错 `targetCredentialId`、错 `credentialId`、成功但缺 `savedRevision`、成功但缺 `credentialId`、`claimed`、`fake-success`。`:43` 挂起请求在 `30_000` ms 被取消，已取消的轮询信号生效，移除监听且不残留 timer。 |
| `credential-prune.test.ts`（2） | `:6` `/prune/preview`、`/prune/apply` 是两个编码 provider ID 的 management-only POST；只有 apply 带 `{ expectedRevision, previewDigest, credentialIds }`。`:21` **改**：已验证 `quota_exhausted` 非法、1025 项 preview／129 项 receipt 超限、`removedCount: -1` 非法，以及 `commit_unconfirmed` 可带 `null`；标题的 `ambiguous receipt counts` 比实际断言更宽，宜收窄为计数取值范围，不把跨字段一致性算作已测。生产 schema：`../schemas/credential-prune.ts:3–18`。 |
| `cursor-auth.test.ts`（3） | `:8` **改**：既有断言覆盖创建 URL、owner/grant、错 provider、错 revision、错目标账户和三项成功事实为 `false`；标题称绑定 `original attempt`，但没有独立修改回执 `id`，也未单独验证成功缺 `savedRevision`。生产两条分支都存在（`cursor-auth.ts:31–34`）。`:18` legacy `expectedEmail` 可选但提供时原样发送；`:24` 无 email 重授权绑定原 `credentialId`，不接受按新 attempt 派生的账户。 |
| `dim-auth.test.ts`（16） | `:15` 独立 DIM 根、显式 `site`／client/scopes/loopback 输入而无 `clientSecret`，仅 `complete` 带 callback，GET 无 grant。`:29` 两条分别拒绝创建回执把 `site` 改成 `"global"`、把已登记端口 `43567` 改成 `43568`。`:32–38` 十三条分别拒绝 `site: "foreign"`、`identityAssurance: "verified-account"`、`fake-success`；redirect 的 `localhost`、端口 `0`、`65536`、前导零 `043567`、路径 `/other`、查询 `?code=c`；外来 provider、revision、目标账户；以及 `succeeded` 缺 `savedRevision`。 |
| `freebuff-auth.test.ts`（29） | `:14` 独立 approval 会话，`poll/cancel/import` 只发送原 revision 与 grant，无 callback/token/device 字段，GET 无 grant 或正文。`:30–37` 十七条分别拒绝错 provider、revision、session ID、目标凭据、结果凭据；成功缺保存 revision、成功缺凭据；`exchanging`、`fake-success`；`pollIntervalSecs` 为 `-1`、`1.5`、`Number.MAX_SAFE_INTEGER + 1`；`expiresInSecs` 为 `601`、`-1`；非法 `loginUrl`、超长 `loginUrl`、257 字符 `errorCode`。`:40–43` 十条分别接受 `starting`、`waiting_user`、`polling`、`ready`、`importing`、`succeeded`、`save_unconfirmed`、`failed`、`cancelled`、`expired`，不借用 callback 状态。`:47` 一条验证回执不暴露意外的 `authToken`、`fingerprintId`、`fingerprintHash`，这里是剥离字段，不是拒绝整份回执。 |
| `freebuff-purchases.test.ts`（25） | `:11` 只读已保存账户，显式 `approve/cancel` 发送原绑定、`pendingId` 和 `quoteId`；`:23` 真实 API client 构造同源 POST、双头、`no-store`、`redirect: "error"`、`credentials: "omit"`，底层 fetch 仍是 mock。`:33` 三条分别拒绝外来 `revision`、`providerId`、`credentialId`。`:37–46` 十四条分别拒绝非法 `pendingId`、非 v4 `quoteId`、非法 `requestId`、63 字符 `callerFingerprint`、大写 `requestSha256`、多余 `authToken`、负 `walletSpend`、字符串 `claimEarned`、含换行 `modelKey`、`sessionPrice` 为 `null/-1/Infinity/NaN`、meter 多余 `deviceKey`。`:48` **改**：三种重复 ID 都有两行独立负例，但 `Array(17).fill(row)` 同时超限和重复，宜改成 17 行唯一有效 ID，单独钉住 `.max(16)`（`freebuff-purchases.ts:18–22`）。`:57` 保留零价及省略的可选 meter 字段，不把缺失布尔值补成 `false`。`:62` 四条分别拒绝 `{ delivered: false }`、`{ delivered: true, purchased: true }`、`{}`、`null`，且只提交一遍。 |
| `grok-auth-device.test.ts`（4） | `:10` 创建 `authorizationFlow: "device"` 不带 `redirectUri`，读取用户码，poll 带 grant 与原 revision，即使调用者传了 callback 也不写入正文；不证明 HTTP 重定向策略。`:20` 三条分别拒绝空 `userCode`、零 `pollIntervalSecs`、负 `expiresInSecs`；共同使用的 `pollAfterSecs: 0` 是合法值（`grok-auth.ts:11`），不混淆三个负例。 |
| `grok-auth.test.ts`（12） | `:15` loopback 的 `automaticCallback: true` 与手动会话字段缺失分别保留；`:24` 创建及 `complete/cancel/import` 绑定 owner/grant/revision，仅 `complete` 带 callback，GET 保留 owner 不带 grant；`:43–50` 七条分别拒绝错 provider、revision、session ID、目标凭据、结果凭据、成功缺保存 revision、成功缺凭据；`:53` 创建拒绝未知终态 `fake-success`；`:58` 挂起请求达 `30_000` ms 取消且释放 timer；`:69` **改**：当前从未调用 `abort()`，只证明请求完成后移除外部监听；若要保留标题的取消传播合同，应另在请求挂起时触发外部取消并断言传入 transport 的信号及 rejection。 |

`managed-auth.ts:16–45` 表明部分供应商共享请求和绑定逻辑，但各自仍拥有 schema、状态集和授权输入。不能因为负例同名，就把供应商接线或 schema 当作重复覆盖。

**尚未纳入台账的 API 文件：** `kiro-auth.test.ts`（16）、`lobsterai-auth.test.ts`（8）、`luma-auth.test.ts`（16）、`nous-auth.test.ts`（4）、`vertex-auth.test.ts`（14），共 **58 条**。下一批可把这 58 条与非 API 目录的 32–52 条完整文件合并；本轮未给非 API 目录记账。

## 记录 41

本批按 ASCII 文件名从 `FreebuffCatalogPanel.test.tsx:20` 到 `FreebuffPurchasePanel.test.tsx:88`，完整覆盖 **113 个登记实例**：目录 25、会话认领 36、设备 24、登录 10、购买 18。`it.each` 展开计数，测试体内 `for` 不另计。以下路径相对于 `apps/desktop/src/features/console/`；仅静态审查，未改文件、未运行测试。未标注更新的用例建议保留。

### 优先核对的断言缺口

- `FreebuffLoginPanel.test.tsx:70–74`：标题称明确拒绝后“允许重试”，实际只检查保存按钮是否存在，再检查 GET 后未自动重发。按钮存在但禁用，甚至点击无效，仍可能通过。建议正例验证显式再次点击恰发一次保存；反例保留无保存入口、不自动重发。
- `FreebuffClaimPanel.test.tsx:72–76`：三个参数都只检查“原记录已保留”的提示和请求次数。若同时错误渲染最终退款，现有断言不一定失败；若 UI 丢掉记录但文字未变，也可能绿。补原记录仍可见、无最终退款/收尾成功状态。
- `FreebuffClaimPanel.test.tsx:139–143`：证明失败后不再提供原确认、无自动重发且不显示私密错误；未走“再次明确读取后才恢复”的正向路径。建议增加重新读取前后的对照，或缩短标题。
- `FreebuffPurchasePanel.test.tsx:81–86`：标题称刷新清除打开的确认，但测试先点“返回”关闭确认，再刷新。只能证明刷新不重开；建议另在确认仍打开时触发允许的刷新入口，若产品不允许，则收窄标题。

### 逐例台账

**`FreebuffCatalogPanel.test.tsx`（25）**
- `:20` 挂载不发请求；只有明确业务目标和客户端才发精确目录读取。
- `:30` 以下每项均独立中止旧读取并丢弃迟响应：`credentialId: "other"`（换账号）、`providerId: "other"`（换池）、`expectedRevision: "r2"`（换 revision）、`managementToken: "other"`（换管理上下文）、`secretGrant: "other"`（换 grant）、`secretGrant: null`（撤权）、`disabled: true`（禁用）、`client: { request: vi.fn() }`（换 transport）。
- `:42` 显式取消和卸载确实中止信号；不服从中止的旧 transport 也不能回填。
- `:53` 各自禁读且无请求：`disabled: true`、`expectedRevision: ""`、`managementToken: null`。
- `:57` 缺 grant 仅申请权限；恢复不自动重试。
- `:62` 分别拒绝错绑的 `revision`、`providerId`、`credentialId`、`businessOrigin`、`client`。
- `:68` display DTO 分别拒绝 `handle`、`fetchId`、`apiKey`。
- `:72` 改目标/客户端清空旧结果；读取失败不泄漏上游诊断。
- `:81` 恢复显式已存业务目标，不借另一目标或在挂载时读取。
- `:91` 每份目录快照都需要重新明确选择；确认只应用校验后的展示响应和选择项。

**`FreebuffClaimPanel.test.tsx`（36）**
- `:19` 挂载不发请求；无需选择当前模型即可显式读取本地原认领，已移除的旧模型仍能定位。
- `:33` 展示持久化运行事实与 13 SDK credits；`FINISH` 已接受不是已结算，不提供重放。
- `:40` 已知的此前额度和当前发送结果未知分开呈现。
- `:49` 持久化 run schema 分别拒绝 `runId: "private-run"`、`clientId: "private-client"`、`sealed: "private"`、不一致 `totals: { totalSteps: 1, directCredits: 0, totalCredits: 13 }`、`phase: "model_pending"`、`finishHttpStatus: null`、`runIdRecorded: false`。
- `:61` 打开确认不写；确认显示原 attempt，POST 精确绑定池、账号、revision 和 `attemptId`，零退款按真实零显示，完成后无再次结束入口。
- `:72` 三个非最终回执独立覆盖：`refund: null`、`refundPending: true`、`inGrace: true`（后两例 `refund: 0`）。均提示保留、无重放；补实质界面断言，见上。
- `:78` 以下每项独立撤销原 attempt 确认且不写：`providerId: "other"`、`credentialId: "other"`、`expectedRevision: "r2"`、`managementToken: "other"`、`secretGrant: null`、`disabled: true`、`savedBusiness` 切 `https://www.codebuff.com` / `cli`。
- `:85` 停止等待只中止客户端等待，不宣称回滚；迟结束被忽略，旧确认不能再用。
- `:95` 恢复 grant 不重放；不借未保存的业务目标。
- `:102` revision 变化使读取中止并丢弃迟日志，后续卸载也中止。
- `:109` 分别拒绝异 `revision`、`providerId`、`credentialId`、`businessOrigin`、`client` 的日志，不提供结束入口。
- `:113` journal/end schema 拒绝携密和内部矛盾的回执，不把无效数据解析为成功。
- `:121` 历史列表呈现有界页面，翻页透传唯一返回的 opaque cursor，保留原认领。
- `:132` 分别拒绝异 `attemptId`、`modelKey`、`revision`、`credentialId` 的结束结果；不显示收尾成功、不重放。
- `:139` 上游失败内容脱敏，旧结束确认被消费，不重放；补下一次显式读取的正向断言。

**`FreebuffDeviceTools.test.tsx`（24）**
- `:21` 显式检查设备；打开范围确认不写，批准后才注册并显示已保存。
- `:38 stored` 已存设备重新注册显示“保留旧记录”，携对应确认数据，失败不泄漏、不自动重试。
- `:38 unconfirmed` 未确认设备提示不保证幂等，用与 `stored` 不同的确认数据；重开不重试。
- `:56` 以下各自撤掉待确认注册、无写请求：`providerId: "other"`、`credentialId: "other"`、`expectedRevision: "r2"`、`managementToken: "other"`、`secretGrant: "new"`、`secretGrant: null`、`disabled: true`、`client: { request: vi.fn() }`。
- `:66` 每例独立拒绝不可信设备状态：`revision`、`providerId`、`credentialId`、`businessOrigin`、`client` 的绑定不符，以及 `apiKey`、`keyId`、`sealed` 携密字段。不开放重新注册。
- `:73` 恢复 Grant 不自动查设备，明确点击才读一次。
- `:79` 停止等待中止信号但不冒充回滚，迟写结果不得显示保存成功；再次在途写入卸载也中止。
- `:96` 分别在 `disabled: true`、`expectedRevision: ""`、`managementToken: null` 下禁用设备检查且不发网络。

**`FreebuffLoginPanel.test.tsx`（10）**
- `:25` 浏览器批准、显式轮询和保存分别操作，不把凭据材料交给前端。
- `:41` 关闭取消未保存会话，但不发送撤销已受理导入的动作。
- `:50` 模糊保存跨关闭/重开保留，只查原回执、不重导入。
- `:62` `save_unconfirmed` 保持锁定；卸载不取消、不重发、不报成功。
- `:70 freebuff_login_save_rejected` 明确准入前拒绝后显示保存入口，不自动重发；补显式重试可执行。
- `:70 unknown` 不明错误不恢复保存入口，继续查询也不重发或报成功。
- `:77` 分别在 `disabled: true`、`expectedRevision: ""`、`managementToken: null` 下不允许创建登录。
- `:81` 明确点击取消后显示终态，并恢复开始登录的操作。

**`FreebuffPurchasePanel.test.tsx`（18）**
- `:18` 不自动读取/批准；明确查看完整冻结报价、请求绑定信息及“不锁价”提示，返回不写。
- `:28 approve` 查看→批准才发送精确决定一次；“批准决定已交付”不等于购买/生成成功。
- `:28 cancel` 取消也需明确确认，向同一决策合同发送 `cancel` 一次并显示取消决定已交付。
- `:41` 八个变更独立撤销报价与确认且不写：`providerId: "foreign"`、`credentialId: "foreign"`、`expectedRevision: "r2"`、`managementToken: "new-owner"`、`secretGrant: null`、`secretGrant: "new-grant"`、`disabled: true`、`savedBusiness` 切 `https://www.codebuff.com` / `cli`。
- `:49` 恢复 grant 不重放待购读取，未保存业务目标不可借用。
- `:56` revision 变更中止且隔离迟读取，卸载也中止后续读取。
- `:64` 停止等待允许“决定可能已交付”，不宣称取消，不重放，不接受迟成功；在途决定禁用相邻目录和本地会话操作。
- `:74 Error("synthetic-private-token")` 不泄漏异常内容，决策交付未确认，旧批准入口被消费。
- `:74 { status: 409, code: "freebuff_purchase_quote_expired" }` 过期同样不能沿用确认或自动重新交付。
- `:81` 缺失的可选额度信息显示四项“未知”；刷新断言需收窄或增强，见上。
- `:88` 拒绝外来读取，不暴露可用于决策的行。

下一批从 **`FreebuffSessionPanel.test.tsx:19`** 开始；本批未计入该文件或后续文件。

## 记录 44

本轮审阅 **29 个完整文件、149 个 Vitest 登记实例**：收完 `api/console` 的 **5 文件／58 条**，另审非 API 的 **24 文件／91 条**。建议 **保留 144、改 5、退役 0**。`it.each` 按参数计数，测试体内循环不另计；未修改文件，未运行测试、构建、浏览器或网络。

## `apps/desktop/src/api/console`：5 文件／58 条

以下未标注「改」的实例均建议保留。这里验证的是前端请求构造、回执校验和取消语义，不是真实供应商联调。

| 文件 | 实例与独有合同 |
|---|---|
| `kiro-auth.test.ts`（16） | `:15` Kiro 创建发送显式 directory/scopes 与 grant；`poll/cancel/import` 仅带原 revision 和 grant，不带 callback；GET 无正文、无 grant。`:31–36` 十二条分别拒绝错 provider、revision、session ID、目标凭据、结果凭据；成功但缺保存 revision、成功但缺凭据；`exchanging`、`fake-success`；负 `pollIntervalSecs`、`expiresInSecs: 601`、129 字符 `userCode`。`:39` 三条分别接受 `registering`、`polling`、`save_unconfirmed`。生产入口 `kiro-auth.ts:23`。 |
| `lobsterai-auth.test.ts`（8） | `:10` 使用独立托管浏览器会话根，创建正文只有绑定参数，import 正文只有 revision，GET 不发 grant；**改**：标题的 `owner-bound` 没有对应 header 断言，宜补 owner 与 mutation grant，或收窄标题。`:17–19` 七条分别拒绝错 provider、revision、目标凭据、外部 redirect、非预期的 `portal#/other` 授权地址、成功缺保存 revision，以及回执中的 `accessToken`。生产入口 `lobsterai-auth.ts:14`。 |
| `luma-auth.test.ts`（16） | `:14` 创建走 Luma 根、显式 client 和 redirect，不借用 `scopes/site`；`complete` 独有 callback，GET 无 grant。`:29–32` 八条分别拒绝 `localhost`、端口 `0`、`65536`、前导零 `043567`、路径 `/other`、`?code=c`、结尾 `#`、HTTPS loopback。`:34` 单独拒绝有效形状但从 `43567` 改为 `43568` 的注册回执。`:38–40` 六条分别拒绝 `fake-success`、错 provider、revision、目标凭据、成功缺保存 revision、错 session ID。生产入口 `luma-auth.ts:20`。 |
| `nous-auth.test.ts`（4） | `:6` 创建使用 owner 和显式 grant，poll 正文只有 revision，GET 不带 grant；schema 接受标准设备回执但拒绝夹带 `accessToken`，不是悄悄剥离。`:16` 三条分别拒绝外来 provider、过时 revision、缺保存事实的 `succeeded`。生产入口 `nous-auth.ts:15`。 |
| `vertex-auth.test.ts`（14） | `:16` 创建走独立 Vertex 根、保留 snake-case `quota_project`，仅 `complete` 发送 callback，GET 不带 grant。`:29–33` 十二条分别拒绝错 provider、revision、session ID、目标凭据、结果凭据、成功缺保存 revision、成功缺凭据、`fake-success`，以及 loopback 的 `localhost`、端口 `65536`、HTTPS、路径 `/evil`。`:35` 挂起创建在 `30_000` ms 取消，已取消的轮询也拒绝，零残余 timer；未断言监听移除。生产入口 `vertex-auth.ts:22`，共享绑定及清理见 `managed-auth.ts:20–45`。 |

## 非 API：`apps/desktop/src` 下 8 文件／31 条

| 文件 | 实例与独有合同 |
|---|---|
| `App.controls.test.tsx`（5） | `:29` 启停触发各自回调，运行中显示 `RUNNING`；`:42` 三条分别在 `busy: true`、`isTauriAvailable: false`、`canStartGateway: false` 时禁用且不触发启动；`:51` 显示实际启动错误和先保存草稿提示，关闭委托应用状态。 |
| `components/ActionTooltip.test.tsx`（1） | `:23` 提示出现时仍保留按钮的动作／行上下文可访问名 `Edit account Alpha`。 |
| `components/AppToast.test.tsx`（4） | `:12` 通知挂在当前 light theme 的 portal host；`:20` 两条共存且只关闭被点的一条；`:37` 普通通知自动消失；`:47` 错误具有 assertive alert，生存期比普通消息长，详情和错误标题各自到期。生产入口 `components/AppToast.tsx:39`。 |
| `features/DesktopPanels.test.tsx`（6） | `:12` API 输入更新委托状态层，合法请求可发送、不合资格禁用；`:25` 显示 `401 / 4ms`、真实失败内容及请求 profile；`:38` 日志回调接线，路径缺失禁用相应操作而保留诊断复制；`:54` 模型表保留 owner 回退、行键和读取操作；`:69` HTTP 200 的 degraded readiness 与健康 liveness 不混淆，保留诊断和刷新；`:82` launcher 按运行态区分启停及回调，不复活 `Headless-first` 文案。 |
| `features/account/ConsoleAccountWorkspace.test.tsx`（4） | `:15` 托管登录打开授权页且使用 `noopener,noreferrer`，状态读取失败后恢复 polling，确认身份后可打开账号中心并退出；`:108` 启动刷新失败保留已确认账户；`:131` 接收合法待授权 URL，拒绝外站、旧站、账号中心域、错误路径、错误／重复 state 和 fragment；`:156` 用户可见错误不暴露内部 `NAccount` 品牌。生产入口 `features/account/ConsoleAccountWorkspace.tsx:42`。 |
| `features/config/ConfigPanel.test.tsx`（4） | `:18` 编辑环境键不重建输入或丢焦点；`:27` 修改 runtime role 保留端口和其他 profile 字段，管理 token 仍为密码输入；`:44` profile/template ID 与导入、导出及 native/busy 资格接线；`:65` 重复渲染的字段具有不同 ID／radio group，并各自关联校验错误。 |
| `features/config/ProfileFields.test.tsx`（1） | `:7` 两种响应式控件各自关联 role 错误；更新只发送 `runtimeRole`，清除错误保留同一 select 和焦点。 |
| `features/connection/useDesktopConnection.test.tsx`（6） | `:12` StrictMode 下只启动一次本机连接；`:25` 嵌入设置只加载配置，不连接／起 sidecar；`:34` 不可用远端保持选中，重试不回退本地；`:50` 配置加载失败只执行加载命令；`:58` 测试不应用，切换失败保留正在使用的地址；`:73` 编辑草稿清理旧成功／错误反馈，不调用 native 或改活动地址。生产入口 `features/connection/useDesktopConnection.ts:11`。 |

## 非 API：`apps/desktop/src/features/settings` 下 16 文件／60 条

| 文件 | 实例与独有合同 |
|---|---|
| `AboutSettings.test.tsx`（5） | `:34` 查公开版本不发管理凭据，说明中的 `<script>` 只显示文本，不调用 native；`:66` 限流报错而非宣称已是当前版本；`:71` native 自动检查保存不自动开启下载／重启；`:90` 仅走固定目录 native 动作，更新要确认且不影响远程服务器；`:107` dev／手测包不开放安装。 |
| `BackendConnectionForm.test.tsx`（1） | `:8` 显示、复制活动 URL，未改、空及 `99999` 不可保存，合法端口／远程草稿可保存；**改**：当前没有按钮 “fixed-right” 的布局断言，标题宜只声明所测行为。 |
| `ConsoleSettingsWorkspace.test.tsx`（3） | `:39` 默认常规不读取 LAN，进入网络后显示可复制 API 地址、代理和 LAN，不挂管理密钥行；`:57` 主题／语言各自持久化，不挂无效 Web 行；`:67` LAN 保存期间切换语言仍锁定分类，完成才解锁并只保存一次。生产入口 `ConsoleSettingsWorkspace.tsx:32`。 |
| `DesktopPreferences.test.tsx`（4） | `:25` native 写入只带规定偏好；`:37` 保存失败保留已确认值并隐藏私有错误；`:57` 程序调用仍能保存 `sleepMode: "display"`；`:69` 未完成保存期间不重入，接受确认后的 autostart。 |
| `EmbeddedDesktopSettings.test.tsx`（6） | `:45` 受信 child 直接显示控件、不起第二 shell／tabs 或连接；`:54` 保存向父级报告同 revision 的 busy true/false，期间控件禁用；`:74` child 无后端日志控件／目录调用；`:81` 打开连接页不应用，失败保持页面与活动地址且隐藏 native 私有错误；`:100` 继承 console locale/theme；`:106` 保留文档接受新 revision 的类别／语言／主题，忽略旧 revision。 |
| `GatewayBackupSettings.test.tsx`（4） | `:52` 导出密码一致才提交，未配置不展示上传／下载；`:74` 导入先预览，不隐式 restore，暂存期间锁定导出且可取消；`:96` 配置对话框校验必填项，尚未检查远端，不虚报连通，配置后显示上传／下载；`:132` 卸载取消 pending 导出，晚到响应不会保存文件。 |
| `GatewayDiagnosticsSettings.test.tsx`（5） | `:30` 两条 `desktop=false/true` 各验证同一后端日志路径、加载／保存保留天数、导出内容，不打开本机设置；`:63` 换后端丢弃旧导出；`:93` 保存失败保留已确认天数并隐藏私有路径；`:103` 导出 pending 时阻挡第二种导出，卸载取消且晚响应不下载。 |
| `GatewayLanSharingSettings.test.tsx`（5） | `:17` 后端默认开，保存确认前 UI 不提前翻转，不写本地伪状态；`:33` 失败保留已确认值且脱敏；`:43` 后端不可用不伪造开启、禁用切换；`:52` **改**：验证 pending 锁定、卸载 signal abort 和解锁，但 `:65` 解析晚结果后没有断言，宜检查不追加交互回调或收窄标题；`:68` 四个退役网络设定的 ID 和关键词都不进入搜索目录。 |
| `GatewayProxySettings.test.tsx`（4） | `:20` 测试未保存草稿而不偷存，真实保存后提示重启并重置按钮；`:43` 读取失败后禁用模式且不露私有错误；`:50` HTTPS bracketed IPv6 解析并按原形传回测试接口；`:65` 非自定义模式自动保存，卸载取消 pending。 |
| `ManagementSecuritySettings.test.tsx`（7） | `:14` 内联双槽、密码输入，无旧管理弹窗，空槽不可直接开启；`:25` 关闭最后活动槽后重新初始化，断言到重新初始化，不单独证明后端已进入 passwordless；`:33` 新增第二槽的明文仅进调用，成功清空输入、不留 localStorage；`:43` 失败保留确认态及可重试草稿，不露私有错误；`:53` 编辑／保存锁导航，卸载后的回执不触发 login 并释放锁；`:67` 超两把旧密钥时明确阻止写入，不静默截断；`:75` 旧后端缺能力时明确提示和禁用。 |
| `NewSettingsExperience.test.tsx`（6） | `:30` 搜索可跨分类键盘定位、聚焦目标，零结果和 Escape 有反馈；`:46` 退役字体、更新粒度、隐私／采集相关项不进 UI/搜索；`:77` 现行五个标准 tab、键盘导航和双向 ARIA 关联；`:94` 长选项／多选项的 disabled select 不伪造选中值；`:117` 非法存储大小、字重和注入字体回落安全值；`:128` 存储不可用时更新返回失败，不伪装已保存。 |
| `SettingsImplementation.test.tsx`（2） | `:15` 浏览器用分段主题／语言控件，只挂共享分类；`:34` native 分类嵌到当前内容区域，不启独立 settings window，加载和禁用状态随宿主握手变化。 |
| `SettingsParity.test.tsx`（1） | `:11` 浏览器只有 5 个共享 tab；箭头循环仅走可见 tabs，两端都能回绕，不与仅验证 ARIA 关联的用例等同。 |
| `WindowSettingsBridge.test.ts`（3） | `:19` settings show/hide 走编码 layout 的 fetch，不导航；窗口 minimize 才走 `gateway-window://control/minimize`；`:35` resize burst 只保留一个在飞请求，最终派发最新 pending hide；`:49` 阻止请求时发 `gateway:settings-error`，不回退到会闪动的导航。 |
| `gatewayDiagnosticsApi.test.ts`（3） | `:6` 只请求选中 backend，token 只进 header，PUT 不跟跳转；`:20` 传输超时与外部取消分别生效，不误取消 owner，清理 timer；`:37` 拒绝不支持的下载响应，不把任意文件名当合法导出。 |
| `managementKeysApi.test.ts`（1） | `:7` 同源 list/add/revoke/edit/reveal，管理头及各动作正文分离，新密钥不进 URL。 |

**下一起点：** `apps/desktop/src/lib/http.test.ts`。本分片按目前清单尚余 `lib` 2 文件／5 条、`platform` 1 文件／7 条、`session` 10 文件／49 条、`state` 1 文件／5 条、`theme` 1 文件／3 条、`utils` 1 文件／1 条，合计 **16 文件／70 条**；这些剩余项本轮只盘点登记声明，未审核断言。

## 记录 45

本批从 `FreebuffSessionPanel.test.tsx:19` 到 `LumaInferenceCatalog.test.tsx:30`，按 ASCII 文件名在完整文件处收口，覆盖 **163 个登记实例**（展开 `it.each`，测试体内循环不另计）。路径均相对于 `apps/desktop/src/features/console/`，仓库文档除外。只读静态审查，未修改、未运行测试。未标注调整的用例建议保留；本批没有找到足以证明现行合同已取消、可直接退役的整例。

### 优先处理的证据缺口

- **Kiro 正向重试可能假绿**：`KiroOAuthPanel.test.tsx:76–81` 的 `kiro_login_save_rejected` 只断言保存按钮存在，再验证自动检查未重发；按钮禁用或点击不派发仍可能过。保留 `unknown` 拒绝自动重发的反例，正例增加再次显式点击后、向原会话恰发一次保存的断言。
- **别把配置绿灯当运行验收**：`KiloFreeCatalog.test.tsx:13–36` 验证匿名路由生成和无 Key，不发模型请求；“callable”应表述为“配置生成匿名路由”。现行匿名调用实证另见 `docs/providers/roadmap.md:138`，且 `docs/providers/kilo-free.md:3,6` 明确工具续轮未验、路由限 `kilo-auto/free`。`GeminiCanvasTemplate.test.ts:47–60` 同样只验证三类默认路由及手动来源，不证明文本、图片、语音都能真实生成，建议去掉标题中的 “working”。
- **上传前端用例不证明上游 presign**：`LumaFilesPanel.upload.test.tsx:33–41` 检查 multipart metadata 的 `user_id`、`expires_at` 及结果展示，无法单凭这例确认上游执行了 presign。保留小文件元数据走上传通道，收窄标题；上游 presign 合同应由拥有该调用的层验证。
- **Gemini/Groq 可合并测试骨架，不退役任何提供商实例**：两文件 `:53–64`、`:67–75`、`:91–102` 的成功/失败对称，应保留分别发送 `gemini-api`/`groq`、各自内部端点及不调用 `generic` 的独立输出；仅参数化重复夹具和操作序列。

### 逐例台账

**`FreebuffSessionPanel.test.tsx`（25）**
- `:19` 只在显式选中已存模型后检查；挂载不读、不购买。
- `:34` 十个单独失效输入均中止旧检查并隔离迟响应：`providerId:"other"`、`credentialId:"other"`、`expectedRevision:"r2"`、`managementToken:"other"`、`secretGrant:"other"`、`secretGrant:null`、`disabled:true`、换 `client`、`savedBusiness` 切 `https://www.codebuff.com`/`cli`、`savedModelKeys:["other"]`。
- `:46` 显式取消和卸载均中止，不响应取消的 transport 也不能回填。
- `:54` 不借未保存目录目标，恢复 grant 不自动发网络。
- `:61` 独立拒绝错绑的 `revision`、`providerId`、`credentialId`、`businessOrigin`、`client`、`modelKey`。
- `:66` 三例分别区分余额不可用、`sessionPrice:null` 无报价、`sessionPrice:0` 仅参考价而非锁价或扣款证据。
- `:74` 活动会话标为未认领；只检查、不发 admission/heartbeat/end。
- `:80` schema 拒绝携密字段、残缺/非法状态、非法金额及观察时间，不能用默认零掩盖。
- `:89` 候选仅来自精确已存账号，不从继承项或无关模型补足。

**`GeminiCanvasTemplate.test.ts`（6）**
- `:14` Web 和真实 Canvas 是两个空模板，不造凭据或路由。
- `:31` 新池不合并，凭据捕获协议各自保持。
- `:42` 按实际 preset 分类，不信展示名。
- `:47` 注册文本、图片和语音的默认配置，手动来源而非模型发现；更新标题，见上。
- `:63` 显式空模型选择刷新后仍为空，不补媒体路由。
- `:73` 刷新浏览器状态保留手动模型和已禁用路由。

**`GeminiCatalogTemplate.test.tsx`（4）**
- `:27` 创建官方 adapter 锁定的空池，默认探测有界且需 opt-in。
- `:53` 首账号仅目录发现，输入 `gemini-api` 和材料，不走通用生成。
- `:67` 通过 Gemini 内部目录端点刷新精确账号，保留手工模型，不伪造 verified-model 证据。
- `:91` 发现失败不保存、不关窗，不回退生成。

**`GeminiManualAddDialog.test.tsx`（7）**
- `:33` 初始进入对话框，Tab 不逃逸。
- `:45` Escape 关闭并恢复入口焦点。
- `:55` 授权进度为 polite live status。
- `:62` AI Studio 不出现 Canvas 完成信号。
- `:77` JSON 进度不伪装浏览器启动。
- `:87 button` 关闭按钮回焦；`:87 overlay` 点击遮罩关闭也回焦。

**`GeminiWebTemplate.test.ts`（6）**
- `:16` 捕获 Cookie 仍由既有 secret patch owner 管理。
- `:31` 只经 secret patch 提交，不含空的行内占位密钥。
- `:60` 新 Gemini Web 池保持 Web 登录导入支路。
- `:77` 混合池优先 Web 捕获，纯旧池不丢旧捕获。
- `:94` 捕获后注册 Web 会话别名，不声称真实模型目录。
- `:109` 重应用保留模型来源、禁用路由和其他账号。

**`GoogleWebAccountImport.test.tsx`（17）**
- `:10` 九个独立路由，均把 `renamed-pool` 和用户输入名称透传给专用登录，不出现通用 Key/保存：`gemini-web-chat`→`gemini-web`；`gemini-web-chat-modular`→`gemini-web`；`gemini-canvas-browser-relay`→`gemini-canvas`；`gemini-canvas`→`gemini-canvas`；`gemini-canvas-program-relay`→`gemini-canvas`；`gemini-canvas-chat`→`gemini-canvas-chat`；`aistudio-web-reverse`→`aistudio-web`；`flow-web`→`flow-web`；`stitch-web`→`stitch-web`。
- `:34` 禁用不发起导入，API preset 不假冒 Web。
- `:44` 切换提供商清除账号标签。
- `:54` 模型选择编辑保留存量凭证，分别覆盖 `aistudio-web-reverse`、`gemini-web-chat`、`gemini-canvas-browser-relay`、`flow-web`、`stitch-web`。
- `:70` 收集 JSON 需 grant；切方式、撤权或换提供商清除材料。

**`GoogleWebJsonField.test.tsx`（8）**
- `:7` 粘贴仅显式提交才导入，之后清临时材料。
- `:18` 分别拒绝 `not-json-private-secret`（非法 JSON）、`JSON.stringify({ provider:"gemini-web" })`（外来材料）、`"x".repeat(65537)`（超限），不回显原文。
- `:27` 文件选择只读取，不抢跑导入。
- `:37 unmount` 卸载丢迟文件读；`:37 disable` 禁用同样丢弃。
- `:49` 不显示可能包含秘密的回调异常。

**`GrokOAuthDevicePanel.test.tsx`（8）**
- `:21` device 创建无 redirect；展示公开授权码，明确检查才 poll，ready 不自动保存。
- `:42` 不把 code-flow principal 默默丢弃后进入 device grant。
- `:49` 独立拒绝 `https://evil.invalid/device`、`https://accounts.x.ai.evil.invalid/device`、`http://accounts.x.ai/device`、`https://auth.x.ai@evil.invalid/device`、`https://accounts.x.ai/device#private`。
- `:54` 服务端长间隔由 UI 控制检查按钮，不以自动 HTTP token poll 消耗间隔。

**`GrokOAuthLoopbackPanel.test.tsx`（1）**
- `:19` 明确请求 loopback 接收；显式保存前只读状态。

**`GrokOAuthPanel.test.tsx`（10）**
- `:30` 明确 Client 参数，准确打开授权 URL，经手工回调。
- `:43` consent 选择不覆盖必须项 principal。
- `:52` ready 不保存；确认为成功后只刷新一次。
- `:64` 保存响应遗失只轮询原回执，不再提交。
- `:74` 未确认不伪造成功或自动重试。
- `:83` complete/cancel 与 create/import 同样受 grant 续期约束。
- `:98` 仅服务端明确 grant 拒绝才恢复明确触发的 import。
- `:106` revision 变化禁 complete/import；cancel 仍使用会话捕获的原 revision。
- `:114` 关闭/重开凭证框保留模糊保存。
- `:125` 准入前明确拒绝后 ready 回执仍能用，不自动重试。

**`GroqCatalogTemplate.test.tsx`（4）**
- `:27` 官配 adapter 锁定和有界 opt-in 测试，不造账号。
- `:53` 首账号输入 `groq` 和材料，只走目录。
- `:67` Groq 内部目录端点刷新精确账号，手工模型与已验证证据不混淆。
- `:91` 目录失败留在表单，禁止提交、关闭或回退生成。

**`JinaCatalogTemplate.test.tsx`（1）**
- `:10` 两个旧入口收为一空池，保留两种不评分操作测试。

**`KiloFreeCatalog.test.tsx`（2）**
- `:13` 匿名模板生成唯一模型路由，不要求或写入 Key；不是运行调用烟测。
- `:39` Vercel 输入 API Key 后月额度模式及推荐模型不被覆盖；可迁到对应模板文件，不退役。

**`KiroApiKeyCatalogTemplate.test.tsx`（4）**
- `:20` 静态 Key 空池不造模型、凭据、别名、自动测试。
- `:39` 固定 runtime 可建多实例，不索取 secret grant。
- `:51` 手工模型 ID 原样保留，不用 Key 做通用或官方发现。
- `:65` 程序化篡改 runtime target 也不创建池。

**`KiroOAuthCatalogTemplate.test.tsx`（3）**
- `:18` 存明确 profile 的 OAuth runtime 空池，不存 Key/OAuth 材料。
- `:33` 添加前明确 profile，业务 region 从它导出，不索取密钥权限。
- `:49` 不匹配/不支持 profile 拒绝，不回退目录或 US East。

**`KiroOAuthControls.test.tsx`（2）**
- `:9` 五个标准选项稳定，不替操作者选 scope/directory。
- `:35` 授权时选中控件不卸载而禁用，重授权不新增 Machine ID 字段。

**`KiroOAuthPanel.test.tsx`（12）**
- `:31` 不造 directory、最小 scope、machine；定时 GET 不附带 POST。
- `:43` Identity Center directory 不替代推理 Region。
- `:52` 分别拒绝 `""`、`"device"`、`"a".repeat(63)`、`"a".repeat(65)`、`"设备"`。
- `:57` grant 续期只继续捕获的 poll，不重新绑定上下文。
- `:65` 不自动保存，模糊保存可在重开后恢复原回执。
- `:76 kiro_login_save_rejected` 保存入口重新出现但无自动重发；补显式重试断言。
- `:76 unknown` 不明失败不解锁重试，不报保存成功。
- `:84` `save_unconfirmed` 在关闭时不取消或重发，保持锁定。

**`LinkupCatalogTemplate.test.tsx`（1）**
- `:12` 固定 adapters 的 Linkup 空池，搜索专用、不评分测试。

**`LobsterAiOAuthPanel.test.tsx`（4）**
- `:14` 不借注册信息，启动浏览器授权后只在明确保存时写。
- `:25` 重开保留保存不确定性，不重复导入。
- `:34` 挡旧上下文保存，不允许手填 Key 替换同一稳定账号。
- `:41` 授权前需要已保存草稿和 secret grant。

**`LumaAgentsCatalogTemplate.test.tsx`（4）**
- `:25` 独立 Agents 空池，不猜模型、秘密、生成策略。
- `:38` 保留明确 alias，拒绝外部目标模型或 endpoint。
- `:46` 只读固定目标，可重复建池，不要求 secret grant。
- `:56` 程序化修改目标同样阻止提交。

**`LumaAgentsMediaProbe.test.tsx`（15）**
- `:28` layering 使用精确 `uni-1`、所选 layer resolution；可空可选 prompt。
- `:42` layering 切换清旧来源，超长指导被拒，不换其他图片模型。
- `:59` 正常入口打开精确账号媒体表单，不生成、不保存、不排程。
- `:66` 每一次精确账号生成均须新费用确认。
- `:81` 视频模型、时长、清晰度只用于明确载荷；选择不发送。
- `:92` 编辑必需来源，提交仅明确给出的来源。
- `:101` reframe 必需视频来源，确认携比例和真实视频模型。
- `:115` 禁竖屏 1080p；换操作清图片来源。
- `:131` 精确账号视频编辑自动 conditioning，不留会被忽略的尺寸控件。
- `:146` 手动改 strength 生效，切操作不沿用 reframe 来源。
- `:160` 目标配置变动使旧费用确认失效。
- `:169` 脏草稿、停用账号或缺模型都不能提交。
- `:176` 其他产品仍是默认文本计划，不误开收费媒体表单。
- `:181` URL、generation/file ID、inline 值有界，不实际拉来源。
- `:190` 视频 URL/inline 保留 MIME，图片或 ID 投影不受影响。

**`LumaAuthorizationLink.test.tsx`（1）**
- `:6` 只打开固定 Luma MCP 授权面。

**`LumaFilesPanel.test.tsx`（12）**
- `:26` 上传后从 pending 明确刷到 ready 才能复制；删除需确认。
- `:47` 每页显式读取，只透传 opaque cursor。
- `:55` 分别在 `expectedRevision`、`managementToken`、`credentialId`、`providerId`、`secretGrant` 更换时中止并丢迟文件结果。
- `:65` scope 变脏清除待删除确认和选中文件。
- `:74` grant 到达不会自动上传。
- `:80` 空/超限文件在读取或联网前被挡。
- `:89` 写入结果不明不重放，不显示原始错误，旧 ready 元数据失效。
- `:99` 拒绝异账号/文件元数据；卸载终止仍在途 I/O。

**`LumaFilesPanel.upload.test.tsx`（4）**
- `:22` 大文件以 `FormData` binary 发送，metadata 精确绑定存量账号及 revision，只请求一次。
- `:33` 小文件也带明确的 `user_id`、`expires_at`；收窄上游 presign 声称。
- `:44` 已过期 TTL、控制字符、未知大文件 MIME 在网络前被拒。
- `:57` 换账号中止 binary 上传，迟响应不写 `file_id`，清用户标记。

**`LumaInferenceCatalog.test.tsx`（2）**
- `:11` 独立 Luma inference 空池，不带媒体模型或自动收费探测。
- `:30` 固定 inference target 与 Agents 媒体、MCP 各自分开。

下一文件为 **`LumaMcpCatalogTemplate.test.tsx:23`**；不要按默认不区分大小写的排序跳到 `LumalabsMediaProbe.test.tsx`。

## 记录 49

本批从 `LumaMcpCatalogTemplate.test.tsx:23` 到 `ModelPoolWorkspace.test.tsx:194`，按 ASCII 文件名在完整文件处收口，覆盖 **184 个登记实例**（展开 `it.each`，测试体内循环不另计）。路径均相对于 `apps/desktop/src/features/console/`，注明仓库路径的除外。只读，未修改、未运行测试。未标注调整的条目建议保留；本批未找到有现行合同依据可整例退役的用例。

### 优先修正的证据缺口

- **视频 reframe 缺比例可能假绿**：`LumaMcpCreationOptions.test.tsx:45–51` 的唯一负例同时带 `http` URL 和已选 `16:9`；切为 HTTPS 后仍保留比例并成功。完全移除必填比例校验仍可能绿。补 HTTPS + 空比例的独立负例，并检查确认请求含确切比例。
- **分页重置标题超出刺激范围**：`ModelPoolWorkspace.test.tsx:71–84` 只改变 `poolView.query`，没有从非首页改变 vendor/status。保留 48 行与搜索分页契约，另加两个独立筛选参数或收窄标题。`:87–113` 也只验证分页、vendor 和新增同属 toolbar，未测物理单行布局。
- **注册可重新准备只测按钮**：`LumaRegistrationPanel.test.tsx:91–95` 在 `expired` 后只检查重新准备按钮启用，没有点击并验证新 prepare、旧 `/start` 未重播。正向可恢复性目前未证；与 `:67–76` 已存在的实际重新准备交互可共用夹具。
- **“不花费”是动作边界，不是供应商计费实证**：`LumaMcpCreationOptions.test.tsx:19–31` 只发 mock `prepare`；`LumaMcpCreationPanel.test.tsx:24–40` 验证 `start` 有明确 `chargeConfirmed` 并展示未结算 credits，不证明上游未扣费。后者建议在准备后断言恰好一条 `prepare`，结束时锁定完整 `prepare → start → read` 序列和唯一 `start`；当前按位置抽查，请求尾部多发未必被抓住。
- **动态模型矩阵不是独立发布清单**：`LumaMcpCreationModels.test.tsx:18–23` 从 `Object.keys(mcpModels)` 生成案例，且 `kind` 期望也来自同一对象；配置中丢失模型会使该行直接消失、错误分类也未必出红灯。保留其转换断言；若需要守住发布模型集合/分类，应以独立期望表锁定。来源为 `lumaMcpCreationModels.ts:2,8` 与 `manifests/luma-mcp-creation-models.json:2–557`。

### 逐例台账

**`LumaMcpCatalogTemplate.test.tsx`（5）**
- `:23` 固定且仅凭据的空 MCP profile，不附模型、探测、secret。
- `:31` 改 endpoint、模型或启用通用 workflow 时拒绝，不产生推理路由。
- `:43` 新增不修改既有 Web、Agents 账号或路由。
- `:51` 普通目录可建空池，不需要 secret grant，不挂不支持的配置 tab。
- `:66` 提交前校验 MCP endpoint；切回普通模板恢复普通 API 控件。

**`LumaMcpCreationModels.test.tsx`（23）**
- `:18` 逐项验证有效、转换类型及精确模型的 16 个实例：`bytedance_seedream`、`bytedance_seedream_5_flash`、`bytedance_seedream_5_pro`、`google_nano_banana_2`、`google_nano_banana_2_1`、`google_nano_banana_2_lite`、`google_nano_banana_pro`、`ideogram_4_5`、`ideogram_4_6`、`ideogram_vector`、`luma_ray3_14`、`luma_ray3_14_hdr`、`openai_gpt_image_1_5`、`openai_gpt_image_2`、`openai_gpt_image_2_5_flare`、`openai_gpt_image_2_5_sunburst`；另 `luma_ray3_2`、`luma_uni_1` 两例验证默认不生成 `options`。矩阵边界见上。
- `:25` 仅显示所选 Nano Banana 支持项，显式 `false`、`0` 不被省略。
- `:39` Flash 尺寸校验；切模型不携带旧字段。
- `:48` Ideogram 质量、尺寸须兼容；参考素材按输入顺序。
- `:56` HDR 与旧 Ray 帧组合保持明确，不混用。
- `:67` URL 和存量 asset 引用合并按每模型限额校验。

**`LumaMcpCreationOptions.test.tsx`（3）**
- `:19` GPT Image 2 的 `high`、`4K`、`webp` 和参考 URL 精确进入单个 `prepare`，不触发 `start`。
- `:34` 切视频编辑后必须给来源，图片质量不串入；保留 `video/mp4` 和 `flex_2`。
- `:45` HTTP 来源拒绝、HTTPS 来源可 prepare；“缺比例拒绝”需另证。

**`LumaMcpCreationPanel.test.tsx`（5）**
- `:24` 准备包含 prompt 和 `budgetCredits:20`；显式确认后提交同一 task，读回结果链接及 9 credits 未结算；补精确动作序列。
- `:42` 提交结果不明仍保留 task ID，隐藏原始错误，只允许查结果，不自动重试生成。
- `:52` `read`、取消 run、结束 session 为独立动作，序列为 `read/cancel/end`。
- `:59` 授权到达不自动重放；换账号中止旧请求、迟结果不能恢复旧 task ID。
- `:69` 正常运营台账可显示、复制 MCP task ID，费用缺失显示未知。

**`LumaMcpCreationRecovery.test.tsx`（4）**
- `:22` revision 变化保留 task ID，只在明确点击时用当前账号上下文读原任务。
- `:39` grant 变化保留输入 ID；实际换账号则清空。
- `:52` 拒绝旧响应 revision 与外来 task 绑定，保留请求 ID。
- `:64` 配置更新隔离在途旧结果，不自动重试。

**`LumaMcpCreationReuse.test.tsx`（5）**
- `:26` 可按已就绪图片 asset 复用，不要求公网 URL；新作仍需预算和确认。
- `:48` 被选图作为 GPT 引用，切账号清复用状态。
- `:60` 存量视频按资产 ID reframe，不编造 MIME、不请求其 URL。
- `:70` 拒绝混合来源、重复 handle、合并引用超限。
- `:78` 获授权后保留编辑草稿，不自动提交。

**`LumaMcpCreationReview.test.tsx`（19）**
- `:23` 原审阅文本不解释为脚本；图片作为媒体；仅确认后发送原 `invocationId`、fingerprint 与用户 JSON。
- `:39` 八例分别阻断 `unsupported`（不支持类型）、`format`（不支持格式）、`media`（不安全媒体）、`page`（未定位完整审阅）、`delivered`（已交付）、`unconfirmed`（交付不明）、`ended`（已结束）、`session-ended`（会话已结束），均无答复派发。
- `:52` 新问题到达后清旧 JSON 和同意状态。
- `:60` `approve`、`confirm`、`text_input`、`select` 四种各走显式 JSON，按原 fingerprint 发一次；`confirm` 额外显示不可撤销语义。
- `:73` 使用正常管理请求、精确 `respond` 载荷；换账号 abort 并隔离旧问答。
- `:92` 分别拒绝 `[]`、`["other"]`、`["a1","a1"]`、`{ids:["a1"]}`；无发送。

**`LumaMcpToolsPanel.snapshot.test.tsx`（11）**
- `:36` 下载包含完成读取的合同字段，不含账号等标识、不另发请求。
- `:66` 各自令已完成导出失效：`expectedRevision`、`managementToken`、`secretGrant`、`providerId`、`credentialId`、`disabled`、`client`。
- `:73` 重读先取消旧导出；取消及迟结果不能恢复旧快照。
- `:84` 注解缺失保持未知，真实空目录允许导出。
- `:93` 拒绝无效注解；下载异常不暴露或触发重读。

**`LumaMcpToolsPanel.test.tsx`（13）**
- `:18` 存量账号授权入口只有显式操作才读取工具。
- `:31` 缺权限先请求，grant 到达不重放。
- `:37` 请求权限被拒不读、不暴露拒绝详情。
- `:46` 拒绝错绑响应，不展示上游错误体。
- `:54` 分别隔离 `expectedRevision`、`managementToken`、`secretGrant`、`providerId`、`credentialId` 变化后的迟结果。
- `:63` 关闭中止读取，不重叠、不自动补试。
- `:70` 必须是存量账号及干净配置。
- `:76` 空工具目录不捏造模型或工具。
- `:82` 连接改变清已完成结果，区别于 `:54` 的在途样本。

**`LumaMediaProbeDialog.video-controls.test.tsx`（5）**
- `:25` 合法 reframe position 仅在明确账号扣费确认后提交。
- `:36` 非法 position 阻断，而非静默省略。
- `:47` 支持的 HDR、单 guide、手动信号可组合，不加自动 conditioning。
- `:64` 拒绝重复 guide 帧位置，保留成对 guide 顺序。
- `:79` prompt、存量 Key 或草稿条件变动使待扣费确认失效。

**`LumaModelsPanel.test.tsx`（12）**
- `:18` 明确读模型及选择项，不生成、不改账号。
- `:32` 需要 secret grant；授权提示被拒可安全处理。
- `:37` 分别隔离 `expectedRevision`、`managementToken`、`credentialId`、`providerId`、`secretGrant` 变动后的迟模型。
- `:46` 不暴露上游错误，不接受异账号响应。
- `:53` 费率未知不显示免费，错绑模型详情被拒。
- `:60` 手动停止不重试，卸载也中止。
- `:68` grant 到达不自动读，上游 markup 不作为页面渲染。
- `:76` 真实空列表不捏造默认模型。

**`LumaOAuthPanel.test.tsx`（8）**
- `:34` 只有明确选框后才发送 offline consent。
- `:40` 登录、回调、保存分开，未自动 import 或查工具。
- `:52` 手动回调材料立即清空，不写入保留回执。
- `:60` 等新 secret grant 时不重绑定旧 create。
- `:67` 对话框关闭取消尚未保存的授权会话。
- `:72` 模糊保存跨重开不重放，确认回执后才成功。
- `:82` 未保存会话被回收时可显式重启，保存回执遗失则不允许。
- `:93` revision 变化仍可查询已受理的保存，不重新 create/import。

**`LumaRefreshPanel.test.tsx`（7）**
- `:28` 明确确认 refresh，观测原账号结果。
- `:39` import 回执丢失跨重开保留，不重复发送。
- `:48` 终态未确认后恢复保存进程，不重新 import。
- `:58` 先请求 secret grant，不能隐式 refresh。
- `:64` grant 被拒只显示错误、不发请求。
- `:71` 准备可取消，再次准备须显式触发。
- `:78` 成功后另开明确 refresh 使用当前 revision。

**`LumaRegistrationPanel.test.tsx`（8）**
- `:24` 刷新型注册与之前仅 code 的回执分开。
- `:34` prepare、确认、明确采用注册结果是独立步骤，之后才登录。
- `:50` start 结果模糊时跨关闭保留，重开只 GET。
- `:61` 已回收回执找不到也不重播 start。
- `:67` grant 到达不自动提交；旧 revision 禁 start，按新 revision 重新准备才恢复按钮。
- `:78` 错配注册响应不暴露外来 client，不继续提供旧确认。
- `:85` 已存账号无注册入口；锁定草稿入口禁用而非可用。
- `:91` 到期后重新准备按钮启用；补点击后的实际请求。

**`LumaTaskPanel.test.tsx`（12）**
- `:18` 点击才发一次读，绑定存量账号，不使登录失效。
- `:31 0` 实际零 credits 不等于未知；`:31 12.5` 保留小数实值。
- `:36` 请求权限但不自动重放；安全处理拒绝。
- `:43` 分别在 `credentialId`、`providerId`、`expectedRevision`、`managementToken`、`secretGrant` 变化时 abort 并隔离迟响应。
- `:52` 换 task ID 或关闭中止在途读，不重叠。
- `:59` 拒绝异 task ID，不展示原始错误。
- `:65` 禁用账号中止、不能新读。

**`LumalabsMediaProbe.test.tsx`（14）**
- `:8` 普通 Luma Web 入口打开正确表单，不生成或排程。
- `:15` 单配置 alias 每次收费都需新确认，不能从生成推断模型健康。
- `:32` 十例分别使旧同意失效：`dirty`、`revision`、`grant`、`disabled`、`foreign`、`legacy`、`mode`、`models`、`mapping`、`material`。
- `:49` 只展示精确账号的中性图片事实，忽略其他账号成功，不报已恢复模型健康。
- `:63` prompt 变化撤销旧同意；关窗后拒绝迟结果。

**`MiniMaxCatalogTemplate.test.tsx`（3）**
- `:15 minimax-m-plan` 全球 `https://api.minimax.io/anthropic` 固定，无猜测模型或正式回执。
- `:15 minimax-m-plan-cn` 国内 `https://api.minimax.cn/anthropic` 固定，独立同契约；参数来源 `minimaxCatalog.ts:5–6`。
- `:34` 显式 subscription Key、手工模型可保存，不走通用或官方发现。

**`MistralCatalogTemplate.test.tsx`（7）**
- `:15` 默认 Vibe 模板不要求 Key 或测试模型。
- `:32` Studio 与 Vibe 独立空池，不自动测试。
- `:58 mistral-api` 旧 preset 手工模型导入不探测；`:58 mistral-studio-api` Studio 同合同；`:58 mistral-vibe-api` Vibe 同合同。
- `:73 mistral-studio-api` 精确存量 Studio 走官方目录；`:73 mistral-vibe-api` 对应 Vibe 独立官方目录路径。

**`ModelDisplayName.test.tsx`（2）**
- `:10` 展示格式仅改显示，识别配置 alias 和 mapping。
- `:21` 显示样式选择即时生效并持久化偏好。

**`ModelHealthRecoveryNotice.test.tsx`（3）**
- `:9` 历史记录缺恢复证据时不补。
- `:14` 写入不明不显示恢复成功。
- `:20` 生成通过但路由健康过期时，仍显示路由健康过期。

**`ModelPoolControls.test.tsx`（3）**
- `:13` 保持逐行作用域节点、未知排除项及页边界；精确派发移动。
- `:39` 取消勾选后仍挂载仅 editor 的映射候选；锁定或保存中可关窗。
- `:59` 删除确认取消优先；锁定撤销确认，触发器移除后退焦工作区。

**`ModelPoolModelDialog.test.tsx`（6）**
- `:33` 必填、通配符、命名冲突及提供商要求校验；只提交精确顺序。
- `:58` 加未选择 provider、重排不更换原行节点，支持清空。
- `:79` 搜索 40+ 候选、保留缺失候选；Escape 只关相应搜索。
- `:108` grip 指针拖动与键盘上下键均能重排优先链。
- `:141` 撤权禁写不禁取消，焦点回外部触发器。
- `:174` 虚拟模型允许仅有 fallback；禁会形成环的目标。

**`ModelPoolWorkspace.test.tsx`（6）**
- `:71` 105 行夹具只呈现每页 48 行，搜索及清搜索恢复正确页；vendor/status 重置未覆盖。
- `:87` toolbar 容纳 vendor、分页、新增；搜索溢出项目后提升 Mistral 并过滤。不证明实际同一物理行。
- `:116` 模型行显示 channel flow、fallback 尾部与计数，抑制内联通知；匹配为空与目录为空分开。
- `:136` 展开渠道与 fallback 两层、禁环；移动、移除、编辑、重置和禁用派发到指定模型。
- `:175` 双击就地改名精确提交一次，`editorLocked` 禁用写控件。
- `:194` 前置 grip 支持指针重排第三行目标位置，不依赖原生 HTML `draggable`。

下一文件：**`NousCatalogPanel.test.tsx:16`**。本批未计入 Nous 或后续文件。

## 记录 51

已审完剩余非 API、非 console 的 **16 个文件／70 个 Vitest 登记实例**，建议 **保留 68、改 2、退役 0**。另盘点了独立 Tauri Cargo、Node、Python、PowerShell 入口及易误报的通过口径。全程只读，没有运行测试、构建或浏览器；以下数量为静态登记数，不是执行通过数。

## Vitest：16 文件／70 条

路径相对 `apps/desktop/src/`。除标注「改」的两条外，均建议保留。

| 文件 | 逐例合同 |
|---|---|
| `lib/http.test.ts`（3） | `:7` profile 端口 `45123` 生成精确 loopback origin；`:11` 成功 HTTP 的畸形正文仍返回 schema 错误；`:22` readiness 的 `status` 必填，不把缺字段的 2xx 当就绪。 |
| `lib/tauri.test.ts`（2） | `:19` Desktop adapter 的实际方法、参数到 Tauri command 映射，以及 `loadProfile` 返回值；`:55` **改**：排序后对照固定方法名集合，只证明 wrapper 暴露形状，不能证明「每个 desktop command」均有效。宜收窄标题，或补上未在 `:19` 覆盖的方法委派断言。 |
| `platform/hostAdapters.test.ts`（7） | `:15` browser 用 `window.location.origin`、`/ui` basename 且无 sidecar 生命周期；`:24` Tauri 用指定 loopback、hash 路由及 native capability；`:34` Tauri 从 profile 端口派生 origin 并提供 profile 命令；`:44` 无 profile/origin 拒绝；`:48` 按给定构建目标确定性选择 adapter；`:58` host 边界装配路由上下文；`:69` 拒绝非 loopback 的 Tauri API origin。 |
| `session/ManagementSessionProvider.credentials.test.tsx`（4） | `:13` grant 仅在内存，不写 session/local storage；`:33` 撤销内存访问后用原 token 自动恢复，不持久化新 grant；`:60` rotation pending 保留原 token，成功才更新 storage；`:86` 显式退出调用 logout、清 token 并转未认证。 |
| `session/ManagementSessionProvider.devtest.test.tsx`（7） | `:15` 本机 devtest 验证通过才免输密码；`:26` 手测模式选定的测试 key 不沿用先前隔离密码；`:36` `true`／`undefined` 两条分别要求登录且不预先 verify；`:44` `https://gateway.example`／`http://127.0.0.1.example:4400` 两条分别禁止给远端和伪 loopback 发送测试 key；`:52` 服务端拒绝时进入 error 并显示实际拒绝。 |
| `session/ManagementSessionProvider.host-origin.test.tsx`（4） | `:15` origin 切换清旧内存身份，持久化会话按 origin 隔离，切回仍需 verify；`:59` 忽略旧 origin 的迟到登录成功；`:87` 忽略旧 origin 的迟到认证错误；`:117` 忽略旧 origin 的迟到 grant，不开放 secret access。 |
| `session/ManagementSessionProvider.passwordless.test.tsx`（2） | `:9` login-required build 仍对合法公开 marker 做服务端 verify 后进入会话，再确认 secret access；`:19` 过时 marker 被拒后不进入 console，也不请求 grant。 |
| `session/ManagementSessionProvider.rotation-http.test.tsx`（2） | `:15` `committed=true/false` 两条分别模拟响应丢失但已提交／未提交；都只 rotate 一次、候选不进 URL，只在候选获证实后更新当前状态和 storage，未提交保留旧会话并报告失败。这里使用 HTTP mock，不证明真实服务端提交。 |
| `session/ManagementSessionProvider.rotation-recovery.test.tsx`（3） | `:12` 已提交但响应丢失时仅做一次候选 verify，`notifyAuthenticationFailure: false`，恢复新会话及 grant、不重复 rotate；`:33` 退出与候选 verify 竞争时不复活会话；`:53` 读回途中换 host 不恢复旧服务端身份，也不写新 token。 |
| `session/ManagementSessionProvider.secret-expiry.test.tsx`（3） | `:16` 到期前用原 token 续期，不再索密码或持久化 grant；`:32` 续期失败仍在到期时撤销权限，重试有间隔；`:49` 超过浏览器 timer 上限时重新调度，单个挂起续期不重叠，迟到有效结果能恢复。 |
| `session/ManagementSessionProvider.test.tsx`（5） | `:15` bootstrap 状态返回前无登录表单；`:58` 恢复版本化会话时严格先 bootstrap status 再 verify token；`:86` 同 host 的 Suspense 揭示懒加载 console 不重复初始化或验证；`:107` bootstrap 成功后 token 可持久化，验证失败可重试而不再 bootstrap；`:162` bootstrap 已提交但响应丢失时重新读取状态并验证原输入。 |
| `session/managementTokenRotation.test.ts`（14） | `:10` `""`、`"中文密钥"`、`"with space"`、`"line\r\nbreak"`、`"x".repeat(4097)` 五条分别在写入及验证前拒绝；`:17` `400/401/403/409/429` 五条分别保留原错误，不读回、不重复写入；`:25` 不确定服务错误时只验证一次候选；`:32` 候选失败时保留原写入错误；`:42` 已过时操作不发送候选；`:49` 5 秒读回超时取消信号并清 timer。 |
| `session/useAutomaticSecretAccess.test.ts`（5） | `:14` 首次登录凭据复用、回传内存 grant；`:23` 到期前续期且卸载后不再触发；`:33` 忽略旧登录身份的回执，传输失败到 30 秒才重试，卸载后停止；`:50` 过期撤销但不与挂起续期重叠，当前身份的晚回执仍可恢复；`:65` 极短 TTL 和非法 grant 不造成重试自旋。 |
| `state/useGatewayDesktopState.test.tsx`（5） | `:103` 不可达已有后端时保存默认 profile 并只调用一次打包 sidecar 启动；`:113` **改**：当前只等 `fetchGatewayHealth` 被调用，然后立刻断言未启动，可能没越过异步自动启动决策点；宜先等探测完成及初始化稳定再断言；`:121` 改 profile 清旧 probes，保存并读回后清脏状态及 busy；`:143` 保存失败保留草稿、活动 profile 与错误反馈并释放 busy；`:159` 重置默认草稿不删除持久化 profile。 |
| `theme/UiThemeProvider.test.tsx`（3） | `:18` 空配置即使系统浅色也默认 Neuro dark，手选 light 正常持久化；`:32` `"light"`／`"system"` 两条分别保留已有模式及其解析后的 light。 |
| `utils/documentVisibility.test.ts`（1） | `:4` 隐藏挂载不轮询；重新可见只恢复一个调度；隐藏清 timer，恢复时不增倍。 |

## 独立 runner 清单与假绿边界

### Tauri Cargo：独立 workspace，59 个源码 `#[test]`

主 `Cargo.toml:11–17` 排除 `apps/desktop/src-tauri`，该 manifest 独立声明 `[workspace]`（`apps/desktop/src-tauri/Cargo.toml:26`），库名 `neuro_gateway_ui_lib`（`:10`）。对应独立入口是 `cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --lib`，不是主 workspace 的 `--workspace`。已核到的 CI Tauri 命令是 **`cargo check`**（`.github/workflows/ci.yml:423,622`）；没有在 workflows 找到针对这个 manifest 的 `cargo test`／nextest。编过不能计为这 59 条通过。

完整源码分布，路径相对 `apps/desktop/src-tauri/src/`：

- `connection/`：`authorization_browser_cursor.rs` 2、`authorization_browser_lobster.rs` 1、`authorization_browser_tests.rs` 11、`chrome.rs` 1、`idle_reaper.rs` 1、`local.rs` 2、`panel.rs` 3、`panel_request.rs` 3、`presentation.rs` 3、`settings.rs` 3、`window.rs` 2。
- 其余：`desktop_settings.rs` 3、`logs.rs` 3、`logs/rotation.rs` 1、`process/tests.rs` 8、`profile/tests.rs` 3、`sleep_prevention.rs` 2、`startup_arguments.rs` 1、`state.rs` 1、`tray_popup.rs` 1、`tray_popup/windows/tests.rs` 2、`updates/model.rs` 1、`updates/releases.rs` 1。

至少最后两条 Windows tray 测试依赖 `#[cfg(windows)]` 模块（`tray_popup.rs:5–6`、`tray_popup/windows/mod.rs:6–7`）；其他平台的登记/运行数不能当作 Windows 完整值。一律不把 Tauri Rust 单测算成实体 WebView 或原生桌面验收。

### Node、Python、PowerShell

| 类型 | 独立入口及边界 |
|---|---|
| Node 批跑 | `node --test scripts/tests/*.test.mjs` 匹配 **296 个 Git 跟踪文件**，与 Vitest、Playwright 不同。CI／Windows 构建／tag release 分别见 `.github/workflows/ci.yml:233,351`、`build-windows.yml:122`、`release-tag.yml:168`。`scripts/package.json:11` 的 `test:effective-lines` 是其中两文件的定向入口；`.github/workflows/security.yml:64` 明列五个 security/quality 文件，也是子集，不另计全量。 |
| Node glob 外 | `apps/desktop/scripts/render-brand-icons.test.mjs:73–84`（3 条图标合同）、`tools/cursor_sdk_operator/metadata.test.mjs:48`（参数矩阵注册）；另有显式 `node --test tools/luma/web-worker-check.mjs`（`:126,134,144,155`，本机 Chromium + 合成服务，属于另列的 opt-in runner，不并入已审 Playwright）。`tools/verify-cursor-coding.mjs` 是独立证据 CLI（`docs/providers/cursor-responses-tools.md:60`）；`tools/cursor_remote/{capture_coding_test,coding_fixture,scenario_cases}.mjs` 中的 Node 测试字符串是生成/验证用夹具，不另算普通 Node runner。 |
| Python | `python tools/run-python-tests-fast.py --jobs 4` 的主测试入口及 `docs standalone_ci` 子集见 `.github/workflows/ci.yml:303,339,486`；`tests/python/test*.py` 静态匹配 82 个跟踪文件，CI 的 `unittest discover` 定向入口另见 `:530,545`。此外 `tools/packaged-provider-fixture/test_*.py` 有独立 8 文件：`test_commandcode_hosted.py`、`test_sap_catalog.py`、`test_sap_peer.py`、`test_sap_stored.py`、`test_sap_stored_stream.py`、`test_sensenova.py`、`test_sensenova_media.py`、`test_systemone_fixture.py`。部分有 `unittest.main()`，不可假定逐个直接运行其余文件也会收集用例；独立 `run_*.py` 则要求真实 package 与 evidence 目录，不能拿夹具单测替代（该目录 `README.md:27–75,125,164–179`）。 |
| 独立 PowerShell 断言脚本 | `scripts/tests/test-gateway-dev-entrypoint-contract.ps1`（入口脚本与 Compose 的静态合同）；`tests/powershell/test-console-live-functions.ps1`（本地 fixture 完成/请求记录及退出断言）；`tools/test-desktop-update-handoff.ps1`（合成成功及失败回滚）；`tools/test-desktop-update-package.ps1`（检验结果、`prepared` marker 和隔离的归档约束）。未找到这些四条在 workflows 里的直接调用，不能随主 CI 宣称已过。`src/credential_pool_automation/driver/script_contract/closed_input.ps1` 由 Rust `include_str!` 载入（同目录 `fixture.rs:30`），不是额外独立 runner。 |
| PowerShell 发布／运行验收 | `tools/smoke-gateway-packaged-runtime.ps1`、`tools/smoke-gateway-ui-release.ps1`、`tools/smoke-gateway-local-storage.ps1`；前两者接入 Windows 和 tag release（`build-windows.yml:277–281`、`release-tag.yml:206–210`）。`smoke-gateway-packaged-runtime.{integrity,runtime}.ps1` 是 dot-source helper，不另计。另有 `verify-gateway-docker-stack.ps1`、`verify-gateway-recovery.ps1`、`verify-gateway-release-candidate.ps1`、`verify-gateway-line.ps1`／`run-gateway-line-evidence.ps1`，以及 `tools/luma/check-{desktop,postgres,web-session-redis}.ps1`；这些应按实际子步骤和产出计证据，不与所调用的 runner 重复计数。未重复纳入已审 console E2E 的两个 PowerShell 包装器。 |

**最容易形成假绿的路径：**

- `smoke-gateway-packaged-runtime.ps1:44–46` 的 `-IntegrityOnly` 校验后直接 `exit 0`，没启动服务；`smoke-gateway-ui-release.ps1:395–399` 不加 `-LaunchUi` 只校验工件，加了也只短启，不等于 UI 操作验收。
- `verify-gateway-recovery.ps1:143` 有 `-DryRun`，`verify-gateway-line.ps1:240–241` 有 `-ListOnly`；release candidate 可跳 Python／line／Rust／release build／browser workers，runtime smoke 还须显式 `-IncludeRuntimeSmoke`（`:202–273`）。只看总退出码会把未执行步骤算绿。
- Node 有显式跳过：ChatGPT 原生两文件限定 Windows 且 `GATEWAY_TEST_NATIVE_CHROME=1`；Gemini `creation-real` 缺 Chromium 跳过，`state-refresh-browser` 另要求 `GATEWAY_TEST_OFFLINE_BROWSER=1`；Suno 三个 CDP 文件及 Udio CDP 依赖浏览器和 evidence 目录；release security 的两个 Bash 用例在无相应 Bash 时跳过；POSIX 权限用例与 closed-input Node fixture 也有平台互斥。证据见对应 `scripts/tests` 文件的 `skip` 声明。**零失败不能代替记录执行数、跳过数和开关。**

**下一起点：** 桌面 Vitest 余项已清零。如继续逐例收口，先从 `apps/desktop/src-tauri/src/connection/authorization_browser_cursor.rs` 起按独立 Tauri 的 59 个源码测试分批审；本轮对它们只盘点登记和平台边界。Node/Python 大套件本轮同样仅盘点 runner、跟踪文件范围和可见的假绿条件，未声称审完各实例或穷尽所有条件分支。

## 记录 55

本批从 `NousCatalogPanel.test.tsx:16` 到 `QwenProviderEndpointSettings.test.tsx:68`，按 ASCII 文件名在完整文件处收口，共 **244 个登记实例**（展开 `it.each`，测试体内循环不另计）。以下文件均相对于 `apps/desktop/src/features/console/`，注明仓库路径的除外。仅静态审查，未改文件、未运行测试。未标注调整的实例建议保留。

### 优先处理的断言

- **确切数组顺序把合法新增也变成红灯。** `ProviderCatalogDialog.test.tsx:106–144` 以 `toEqual` 锁死全部 26 个 `TEMPLATE_ADAPTATION_RECEIPTS` 的顺序，标题却只禁止历史 canary 被当成新验收。建议退掉**顺序快照断言**，保留历史项排除、关键 `acceptanceBasis`、完成徽记与登记一致等有业务含义的校验。不建议退役整例。
- **两个 CSS 测试不能声称测到实际滚动。** `OperationsRequestAttribution.test.tsx:146–160` 检查固定宽度字面量及 `min-width`/`width`/表头背景；`:284–294` 检查媒体查询里外层 `overflow: hidden` 和内层尺寸。都没测任何 viewport、`scrollWidth` 或实际滚动对象。保留为 CSS 策略防回归，收窄标题；真实桌面有无滚动条另验。
- **品牌矩阵的“本地”证据不够独立。** `ProviderBrandIcon.test.tsx:20–23` 从 `providerBrandAssets` 自己取测试参数和 `src` 期望，改成远端 URL 后仍可能绿；`:32–41` 只在八个代表品牌上排除 `http(s)`。当前资产确实静态导入（`providerBrandAssets.ts:1–29`）；建议将禁远端属性推广到完整矩阵，若需禁止品牌丢失再用独立名单守护。
- **别误删现役兼容性保护。** `QwenDashscopeCatalogTemplate.test.tsx:9–23` 封的是旧模板 ID `qwen-dashscope-openai`，不是禁用普通 DashScope 产品；现行 `qwen-api` 在 `docs/providers/roadmap.md:159` 明确保留。两例适合保留为目录与 UI 的防复活契约。`ProviderRemoveDialog.test.tsx:11–15` 验证 React/React DOM 依赖解析身份，建议迁到桌面依赖集成契约，而非当删除交互证据；没有证据支持直接删掉保护。

### 逐例台账

**`NousCatalogPanel.test.tsx`（10）**
`:16` 显式读、另行应用才暂存；`:25` 独立拒绝异 `revision`、`providerId`、`credentialId`；`:30` 独立隔离 `expectedRevision:"r2"`、`managementToken:"other"`、`secretGrant:null`、`disabled:true`、`binding:null` 后的迟目录；`:38` 授权恢复仍需再次读取，上游诊断不外露。

**`NousOAuthPanel.test.tsx`（9）**
`:23` 明确 client、device poll 和保存，状态 GET 不换 token；`:36` 模糊保存跨重开恢复、不重复 import；`:46` revision 变化不偷偷重新绑定显式操作；`:53` 分别拒绝 `https://evil.invalid/device`、`https://portal.nousresearch.com.evil.invalid/device`、`http://portal.nousresearch.com/device`、`https://x@portal.nousresearch.com/device`、`https://portal.nousresearch.com/device#secret`、`https://portal.nousresearch.com:444/device`。

**`NvidiaCatalogDialog.test.tsx`（5）**
`:21` 新账号先走 NVIDIA 目录、不走通用发现；`:36` 目录失败不能保存新账号；`:49` 普通编辑持久化目录元数据并同步账号、池、路由；`:77` 保留未验证证据，成功调用由指标表示、不新增说明；`:95` 账号卡与池卡继承目录来源，不据此改可用性。

**`NvidiaCatalogTemplate.test.tsx`（2）**
`:14` 锁定的标准模板可建空池、不导入账号；`:48` 新增独立 NVIDIA 池不修改既有 provider/凭据。

**`NvidiaModelCatalog.test.tsx`（4）**
`:15` 仅刷新目录拥有模型和路由成员，不改手工规则或他账号；`:28` 用保存的 NVIDIA 目录 endpoint，不走生成探测；`:39` 目录重新包含旧声明默认模型时幂等；`:47` 目录失败或 revision 过期保留 last-good 草稿。

**`OAuthControls.test.tsx`（5）**
`:31` 字段关联唯一、编辑不换 DOM/焦点；`:47` 原生 fieldset 禁用和秘密专用限额；`:56` 标准可见选文件按钮、重置 input、显式导入；`:79` ChatGPT 文件限额及解析错误不回显输入；`:94` clipboard 真实 resolve/reject 决定提示，不替换授权字段。

**`OpenAiCatalogTemplate.test.tsx`（4）**
`:27` 锁定官方 adapters、空池、有限 opt-in 测试；`:53` 导入走该目录、不走批量生成；`:67` 刷新精确账号，保留手工模型、不伪造验证证据；`:91` 失败不关窗、不保存、不回退生成。可与 Gemini/Groq 参数化重复操作，但保留各自端点和载荷。

**`OpenRouterCatalogDialog.test.tsx`（7）**
`:41` 导入仅目录、禁止通用生成发现；`:51` 存量 seed-only 账号用保存 Key 升级，保持 enabled；`:61` 显式刷新失败保留 last-good；`:70` 卸载中止导入；`:83` 持久化元数据、手工模型和路由策略，不碰 secret 或启用状态；`:104` 卡片展示未验证目录及刷新支持；`:114` 外来提供商/非官方覆盖来源拒绝且不改文档。

**`OpenRouterCatalogTemplate.test.tsx`（2）**
`:14` 空池固定官方 URL 与 adapters；`:49` 添加不破坏现有 provider、凭据、路由。

**`OpenRouterModelCatalog.test.tsx`（2）**
`:10` 专用模板只调用 metadata GET，不走生成；`:24` 旧 OpenRouter 生成型发现任务替换为目录 metadata。

**`OpencodeFreeCatalog.test.tsx`（2）**
`:15` 匿名路由无需账号或 grant；`:49` 匿名与 Key 池独立，拒绝覆盖目标。

**`OperationsAnomalyPanels.test.tsx`（4）**
`:71` 本地真实观测优先于不可用服务端卡；`:95` 未完成及失败不记健康；`:123` 区分 SQLite 故障、提供商 breaker 与未用依赖；`:151` incidents、修复和导出独立呈现。

**`OperationsLumaTask.test.tsx`（6）**
`:13` 本地请求已取消仍可展示供应商事实，不推定本地成功或零扣费；`:20` 独立忽略 `null`、`{}`、`id:"../unsafe"`、`usage:{credits_charged:-1}`；`:23` 仍兼容缺少媒体验收事实的旧回执。

**`OperationsNavigation.test.tsx`（2）**
`:39` 方向键及 Home/End 只切一个活动面板，目标有标签；`:69` 各状态不重复说明、能力 chip 或快照文案。

**`OperationsRequestAttribution.test.tsx`（9）**
`:17` 行内只显示提供商及简洁 Gateway 失败，悬浮展开跳过账号与原错误；`:97` 实际失败账号排序在拒绝候选之前；`:146` 表宽及不透明表头 CSS，非滚动条实测；`:163` 每页 25 行、可跳页、过滤变化重置；`:207` 摘要与分页同容器、按需读未载服务端页，不证明物理同行；`:246` 可直接访问跳到的页、不填补中间页；`:263` 头部数据不变不重试失败页；`:284` 桌面媒体查询的内外层滚动 CSS 策略；`:297` 行内时分秒、悬浮全日期、异模型提示和 Cache/Speed/Cost/Status 字段。

**`OperationsRequestFilters.test.tsx`（3）**
`:40` 少用字段和自定义状态仍可输入，不边改边提交；`:58` 统计填过的高级字段，重置草稿不查询；`:83` 锁定/加载时连表单 submit 也被阻断。

**`OperationsUnified.test.tsx`（4）**
`:12` 摘要及筛选不捏造缺失指标；`:31` 行内用审计确认的 provider，悬浮账号/失败，保留抽屉明细；`:66` 只汇总给定 audits，未知 token 保持未知；`:76` 分组柱图与时间线切换不填假用量。

**`OperationsWorkspace.adoption.test.tsx`（6）**
`:10` 请求台账优先、不恢复移除的诊断 disclosure；`:26` 排序、读状态、指标刷新保留请求行与键盘焦点；`:43` 不在 incidents 查询中的到期告警仍展示动作 key；`:55` 三个服务端视图独立、稳定 incident 目标及截断/自动化语义；`:87` 清除搜索控件跨空、编辑、禁用保持；`:98` 改标准空态不丢异步空结果广播。

**`OperationsWorkspace.test.tsx`（8）**
`:99` 最新请求优先，原上游失败可在原处展开；`:117` 按模型、提供商及请求身份筛选已载记录，重置不写服务端；`:137` 保留读错/通知，不复活诊断面板；`:145` local-only 无数据库 incident 操作；`:149` 显式搜索/排序不改摘要徽记、错误和写入目标；`:170` 可操作 incident 排序不改输入，逐行写锁有效；`:223` V2 工具栏各自打开负载依赖和服务端请求筛选；`:288` 不可用不算健康，重置已应用筛选而非草稿。

**`PerplexityCatalogTemplate.test.tsx`（2）**
`:12` 空 `perplexity-api` 池只有 opt-in Sonar；`:28` 手工账号导入无需发现或自动探测。

**`PerplexitySearchCatalogTemplate.test.tsx`（1）**
`:17` Search 空池与 Sonar chat 分开，仅搜索、不评分测试。

**`PilotNvidiaProbePanel.test.tsx`（2）**
`:10` 实际生成回复与模型 endpoint 可见，不冒充只做健康检查；`:22` 批量操作说明真实有限生成。

**`PilotProviderSchedulePanel.test.tsx`（1）**
`:5` 统一字段报错呈现不改变原输入字符串及合法性。

**`PoeCatalogTemplate.test.tsx`（3）**
`:24` 锁定 adapters 的空池和有限 opt-in 测试；`:54` Key 导入只做目录读取；`:68` 精确账号目录更新和路由持久化不制造已验证证据。

**`PoolDirectory.test.tsx`（5）**
`:17` 展开目录，保留路由操作、限制目录规模；`:32` 任意重排只提交一次，保留 disabled 及未知字段；`:49` 键盘可重排，锁定不可写；`:60` entitlement 池 tab、账号树和模型 scope；`:71` 250px 规则只作用文本输入，不把 Switch 套进去（样式作用域回归）。

**`ProviderAccountCard.test.tsx`（3）**
`:95` 发现入口在账号编辑器而非卡片；`:102` provider-default 账号只展示创建动作；`:120` 四项直接动作和独立头部编辑入口。

**`ProviderAccountLibrary.test.tsx`（4）**
`:34` 单行 ChatGPT 库换零账号 Plus 不塌；`:43` 初始 tab 空时仍按最大 tab 预留两行；`:54` 用最大子组数而非总和；`:62` 非 ChatGPT 且无子组/账号保留一行。

**`ProviderBrandIcon.test.tsx`（36）**
- `:20` 23 个独立 asset 实例均检查 `img.src` 和 `aria-hidden`：`anthropic`、`azure`、`cohere`、`deepseek`、`exa`、`google`、`groq`、`jina`、`linkup`、`longcat`、`mistral`、`openai`、`openrouter`、`perplexity`、`poe`、`qwen`、`suno`、`tavily`、`together`、`udio`、`websearchapi`、`xai`、`you`；加强本地来源断言，见上。
- `:26` 未知 provider 回退离线字母 `C`，不伪造商标图片。
- `:32` 八个独立视觉映射，均检查无远端 URL 的装饰性图片：`jina→jina`、`exa→exa`、`linkup→linkup`、`you→you`、`websearchapi→websearchapi`、`tavily→tavily`、`openrouter-secondary→openrouter`、`chatgpt→openai`。
- `:44` 四个独立解析：`custom-pool/jina-reader/Reader→jina`、`custom-pool/openai/OpenRouter→openrouter`、`custom-pool/chatgpt-codex-oauth-official-api/OAuth→openai`、`codex/openai/Codex→openai`。

**`ProviderCatalogDialog.accio.test.tsx`（1）**
`:7` Accio 模板分配唯一 ID、目标不可改、不要求首账号。

**`ProviderCatalogDialog.controls.test.tsx`（6）**
`:37` 刷新库存保留草稿、节点、焦点并重新校验冲突；`:56` 隐藏 tab DOM、映射草稿、IQ 题库和测试编辑状态保留；`:80` 复选框稳定，保持关联及清空语义；`:106` 身份变化清暂存存储秘密，提交仍需权限；`:140` 锁定可取消，重开丢草稿；`:156` 被另一对话框替代不抢焦点。

**`ProviderCatalogDialog.iteration.test.tsx`（4）**
`:9` 同类切换保留草稿，不匹配则自动选首模板；`:49` 当前选择不在新类时选该类第一项，可与 `:9` 归并但保留匹配/不匹配两个分支；`:73` prototype 风格的模型名按普通键处理；`:107` 映射来源非法时，其他 tab 也不能提交。

**`ProviderCatalogDialog.qwen.test.tsx`（2）**
`:10` 显式 Qwen region/workspace 方可建空 provider；`:27` 切别的模板再回来不复用之前目标。

**`ProviderCatalogDialog.test.tsx`（10）**
`:21` 标准模板隐藏 LongCat 并保留 OpenRouter，不断言用户已有 LongCat 不可用；`:26` Flow 显示暂停未完成但可独立创建；`:44` Escape 关闭、回焦、不提交；`:57` 自定义空池不需首账号或权限；`:77 openai-api` 技术字段锁定、指定 OpenAI adapter；`:77 codex-oauth` 锁定且覆盖其首账号/Key 控件分支；`:77 gemini-web` 锁定且无通用 Key；`:92` Azure resource URL 可编辑、固定 flow 只读；`:99` ArrowRight/End 导航及焦点；`:106` 验收来源及状态 UI 保留，退掉顺序耦合，见上。

**`ProviderLifecycleActionDialog.test.tsx`（6）**
`:17` 四例分别要求明确确认并由应用完成：普通 `prune`“归档失效号”、永久 `prune`“彻底删除失效号”、`enable-permanent-delete`“开启彻底删除”、`purge-archive`“清空账号归档”（7 个）；`:36` 取消不改生命周期或删除；`:46` 应用开始操作后触发器禁用，退焦到卡片。

**`ProviderLifecycleControls.test.tsx`（5）**
`:16` 取消时禁用的 policy opener 改回卡片焦点；`:31` 受控更新保持原生 switch DOM/焦点；`:49` 内联校验关联、后台锁更新不替换输入；`:71` 复制完整 endpoint，clipboard resolve 才报成功；`:88` clipboard 失败可见，缺 endpoint 禁用。

**`ProviderLifecycleField.test.tsx`（24）**
- `:12` blur 不提交，取消丢数字编辑。
- `:29` 分别接受 `"0"`、`"1000000"`、`String(Number.MAX_SAFE_INTEGER)`；`:40` 分别拒绝 `"-1"`、`"1.5"`、`"9007199254740992"`、`""`。
- `:52` 校验上下限交叉边界；`:62` 普通拒绝编辑保留到取消，秘密草稿不保留；`:77` 另一字段 autosave 不清当前未完成编辑；`:93` 撤权清 secret editor；`:106` max/min 缺省分别 100/1，不改已有值。
- `:110` 分别拒绝 `https://storage.example.test/pool`、`http://storage.example.test/pool` 作为未定义云协议。
- `:113` 分别接受 `/srv/gateway/pool`、`C:\Gateway\pool`、`\\server\share\pool` 作为文件系统路径；这是解析契约，不代表本机热资源允许放网络盘。
- `:116` 分别拒绝空串、`data:text/plain,test`、`file:///etc/passwd`、`a\nfile`、`relative/path`、`/tmp/../secrets`。

**`ProviderModelMappingDialog.autosave.test.tsx`（4）**
`:11` V2 500px 映射框有 footer 动作、挂载不写；`:54` 删除只影响指定行，其他来源保持；`:80` 非法来源草稿不关窗、不保存旧映射；`:106` 非法/超限不 autosave，持久化错误可见。

**`ProviderPoolDialogs.test.tsx`（5）**
`:21` 多目标 autosave，关闭无额外写；`:41` 统一配置面板，custom prompt 只在显式 run 时发；`:115` 紧凑计划字段仍校验并需明确保存；`:153` Escape 回焦、遥测刷新不丢映射链接；`:180` 搜索/过滤映射来源和目标，不丢隐藏选择。

**`ProviderRemoveDialog.test.tsx`（3）**
`:11` app 与 UI package 解析同一 React/React DOM；建议迁测试归属。`:18` 锁定仍可取消，回真实触发器；`:37` 应用未确认完成之前不关窗、不报成功。

**`ProviderSiteHealthSettings.test.tsx`（4）**
`:10` Escape 回焦，重开清未保存设置；`:43` Escape 只取消内层确认，撤权仍允许关闭；`:82` 暂停保留布局/表单，删最终计划回旧 tab；`:113` 统一 provider 设置内联托管，不嵌第二个 dialog。

**`ProviderStorageConnectionDialog.test.tsx`（7）**
`:11` S3 明确配置，秘密独立提交；`:27` HTTP 必须明确确认警告；`:39` 暂时保存忙不清未完成 secret，取消不写；`:56` existing auth 不显示真实内容，身份变化后只发明确 clear；`:81` 换协议清旧字段及未完成认证；`:95` 替换 WebDAV 密码须用户名，错误关联对话框；`:105` 保存禁掉 opener 后回同卡翻转动作。

**`QuickOAuthPanel.test.tsx`（3）**
`:65` 目录 `quick-oauth` 绑定预期模型及明确 OAuth 定义；`:87` 手动回调分两步、凭据需显式保存；`:130` 未保存会话不可用后解锁登录。

**`QwenDashscopeCatalogTemplate.test.tsx`（2）**
`:9` 旧 ID 不可从 `id`/`providerId`/`preset` 创建，且不算已适配；`:16` UI 同样隐藏旧 ID，仍可见 Mistral Studio、Vibe 和 xAI 邻项。

**`QwenProviderEndpointSettings.test.tsx`（7）**
`:23` 重验来源快照，无关 rerender 不覆盖本地输入；`:32` 撤销写权限关闭并丢弃编辑；`:39` 拟修改 audience 时重新确认；`:47 {credentials:[]}` 空父池允许首个默认；`:47 {credentials:[{id:"override",base_url:base}]}` 只有明确覆盖的存量账号同样可加首个父默认；`:54` 旧父级材料拦截、无关 storage 密码不拦；`:68` Coding Plan 不开放普通目标编辑。

下一文件为 **`QwenSessionBinding.test.ts:19`**，未计入本批。

## 记录 59

本批从 `QwenSessionBinding.test.ts:19` 到 `credentialIqSummary.test.tsx:51`，按 ASCII 文件名收口，共 **239 个登记实例**。展开 `it.each`，测试体内循环不另计。以下路径均相对于 `apps/desktop/src/features/console/`。仅静态审查，未改文件、未运行测试。未标注调整的实例建议保留；本批没有找到足够依据整例退役的现行行为保护。

### 优先收紧的断言

- `accountDiscovery.test.tsx:73–78` 标题称“不等待慢 discovery”，但实际精确契约是创建 provider 时**根本不调用** discovery。建议改名；可与 `:62–70` 合并操作序列，保留立即提交、关闭及零发现请求。`:81–90` 只证明迟结果不执行 `done`；未观察 `AbortSignal`，不能证明 transport 已取消。建议区分“迟结果隔离”与“中止请求”。
- `chatgptWebMaterial.test.ts:26–38` 六例都验证拒绝，但错误脱敏只检查 `codex-token` 和 `Injected` 两个字面量。因此日期、过长 token 等参数即使被错误消息回显，也可能仍绿。建议每例用不同哨兵值并检查实际输入不出现在错误中。
- `StitchWebCatalog.test.ts:8–21` 的“verified”由 `templateAdaptationComplete` 静态登记支撑；此测试不提交 Stitch 任务、不能证明远端设计可用。保留独立产品、adapter、无模型路由及 Flow 暂停的断言，标题明确是目录/登记契约。
- `cashBillingStyles.test.ts:5–20` 是 CSS 文本契约：固定宽度、换行、滚动区尺寸及移除旧样式名；不证明真实桌面无溢出。保留这层用途，不把绿灯当 WebView 验收。

### 逐例台账

**`QwenSessionBinding.test.ts`（8）**
`:19 "exact-UA"` 保留原 UA、token、Cookie 的绑定；`:19 undefined` 可省 UA，不补默认。`:24` 五例分别拒绝 `replace`、`delete`、`case`、`provider`、`add` 造成的暂存会话重绑定。`:35` 旁路普通解析也不能省略 Perplexity 必需 UA。

**`RiverCatalogTemplate.test.tsx`（3）**
`:19` 新 call-flow 空池不冒充实测；`:41` 只导 River 目录、保留手工选择，不造模型成功；`:60` 异来源拒绝，失败保留导入窗。

**`SapAiCoreBedrockImages.test.tsx`（1）**
`:11` Bedrock 图片能力只绑定明确 deployment 和 resource group。

**`SapAiCoreCatalogTemplate.test.tsx`（14）**
`:17` 限制 Azure origin 与 deployment path。`:27 sapBase`、`:27 sapAzureBase` 分别建立明确 deployment 空池，不自动请求。`:53 sapBase/sapKey` 拒绝 Azure key、接受当前绑定；`:53 sapAzureBase/sapAzureKey` 反向拒绝。`:75` 查询须显式启动，结果不自动选，查询秘密不入草稿。`:115` 在指定 URL 和稳定 API version 上明确启用才持久化图片。`:138 resource group`、`:138 protocol` 各自 abort 在途查询并丢迟结果。`:164` `o3-mini` reasoning 绑定明确部署及 preview API。`:191` native stateless Responses 只依当前 deployment 绑定显式启用，切绑定撤掉关联选项。`:257` Orchestration 固定模型，不带 Chat API version。`:284 manual`、`:284 catalog` 各自保存 Bedrock Converse，无 Azure 特有项；目录分支须明确选择且不持久化查询 Key。

**`SapAiCoreOrchestrationDiscovery.test.tsx`（1）**
`:11` 明确选择 Orchestration 部署，不自动选模型、不保存查询 Key。

**`SenseNovaCatalogTemplate.test.tsx`（4）**
`:19` 订阅 Key 空池无猜模型或实时验收；`:40` 账号目录读取不生成，保留手工项；`:58` Token Plan 拒绝控制台、Raccoon、明文及仿冒 origin；`:67` 目录失败保持对话框，不保存新 Key。

**`SiteHealthProfileFields.test.tsx`（5）**
`:29` 内联候选及焦点稳定，保护最后绑定、阻止占用组；`:45` 超六候选用搜索多选，取消后保留缺失候选；`:65` 撤权关闭且禁用 portaled selector；`:77` 全组共享切换保留内联组列表；`:91` 保留原生数字校验，不截断或默认化输入。

**`SiteHealthWorkspace.profiles.test.tsx`（9）**
`:96` 授权失败和重试留在监控表单；`:117` 撤销暂存 token 操作，不发送空 replacement；`:137` 编辑和刷新只影响选中 profile，本地绑定与远程组分开；`:175` replacement token 不写策略文档，撤权清本地秘密；`:210` 换 profile 中止旧手动刷新、不混迟结果；`:237` 删除须确认，一份结果可向全组共享；`:257` 计划 ID 独立稳定，不重复绑定同一组；`:279` 目标变化隔离未提交 token，不发手动探测；`:304` 仅暂停选中计划并保留策略，可恢复。

**`SiteHealthWorkspace.test.tsx`（3）**
`:52` 展开前不轮询，无需模板即可独立保存策略字段；`:92` token 改变取消发现并拒绝迟 UI 更新；`:124` 设置绑定所选 provider，不回退其他站点。

**`StitchWebCatalog.test.ts`（1）**
`:8` `stitch-web` 独立于 Gemini，空凭据/路由、`stitch_web` adapter、已登记且 Flow 仍暂停；收窄“verified”表述。

**`SunoMediaProbe.consent.test.tsx`（8）**
`:8` 分别因 `prompt`、`mapping`、`material`、`revision`、`dirty`、`disabled` 变化使待确认授权失效；`:27` 关闭停止本地等待，迟音乐结果不呈现；`:39` 只呈现精确账号的中性结果，无文本评分、无音频载荷。

**`SunoMediaProbe.test.tsx`（17）**
`:8` 正常入口不自动生成、保存或排程；`:17` 新费用同意后只发一个精确 alias，不排程。`:37` 十例各在付费同意前阻断：`dirty`、`revision`、`disabled`、`provider-disabled`、`missing`、`models`、`legacy`、`foreign`、`mixed-targets`、`invalid-mode`。`:60` `provider`、`endpoint`、`credential` 三种绑定模式均须新明确授权。`:80` `callFlow`、`credential-auto` 两例分别保证确认后发送精确音乐载荷。

**`TavilyCatalogTemplate.test.tsx`（1）**
`:12` 固定 adapters 的空 Tavily 池，仅搜索、不评分测试。

**`TogetherCatalogTemplate.test.tsx`（3）**
`:18` 目录官方 v1、`together-status` health、账号只同步目录；`:83` 两官方 v1 origin 均接受、仿冒拒绝，同步目录模型可加入路由；`:125` 旧 `.xyz` 快照刷新不把失效的托管模型变为手工路由。

**`UdioMediaProbe.test.tsx`（11）**
`:8` 普通任务表单不生成、不排程、不声称可播放；`:15` 单配置 alias 每次需新同意，不抓取或播放音频。`:32` `dirty`、`revision`、`grant`、`disabled`、`foreign`、`legacy`、`mode`、`models` 八例分别撤掉旧同意；`:46` prompt 变更撤旧同意，关闭不接受迟结果。

**`VertexExpressCatalogTemplate.test.tsx`（4）**
`:21` 独立静态 Key 空池，无猜模型/OAuth/目录；`:35` 固定只读目标，多实例无需 grant；`:46` 程序化改目标同样拦截；`:55` 普通 Key 和精确手工模型，不发目录请求。

**`VertexOAuthCatalogTemplate.test.tsx`（3）**
`:15` 有类型的 Full Vertex 空池不猜 client/model；`:32` 明确 project/location 派生不可编辑目标、不请求秘密权限；`:47` Vertex 只接受固定 Google 授权目的地。

**`VertexOAuthPanel.test.tsx`（12）**
`:24` 明确 Client ID、可选私有材料、展示真实 listener；`:36` 分别拒绝 `" bad"`、`"bad "`、`"设备"`、`"x".repeat(1025)`，不 trim 或借默认；`:40` 稳定账号及 quota 不变，空可选 client secret 不发；`:47` 自动回调不保存，受理保存跨 revision 只确认一次；`:55` 清手动回调，仅以续 grant 恢复捕获的显式动作；`:63` 私有 create 等待时不重绑定，回执不含 client 材料；`:70` 关闭重开只查原保存，不另建登录或 import；`:79` `save_unconfirmed` 不取消、不解锁保存重试；`:85` 未保存会话确已被回收可明确重开，不明保存不可重开。

**`WebSearchApiCatalogTemplate.test.tsx`（1）**
`:12` 固定 adapters 的空 WebSearchAPI 池，仅搜索、不评分测试。

**`WorkspaceEmptyStates.test.tsx`（3）**
`:9 false` 无 provider/model 时紧凑空态；`:9 true` 有 provider 无 model 走独立紧凑空态；`:20` 空链路不捏造提供商、不派发动作。

**`XaiCatalogTemplate.test.tsx`（2）**
`:13` `xai-api` 空池不自动批量探测；`:30` 明确手工模型导入不向其他目录发送 Key，也不探测。

**`YouCatalogTemplate.test.tsx`（1）**
`:12` 固定 adapters 的空 You search 池，不评分搜索测试。

**`accessKeysTypes.test.ts`（3）**
`:14` 逗号/空白范围列表标准化；`:22` trim key 字段但保留所选 bundle ID；`:52` bundle 字段可空、凭据时长 fallback 有边界。

**`accountCardQuota.test.tsx`（3）**
`:29` 规范明确/推导的剩余比率，不泄漏非法数；`:36` 缺 reset 用不换行占位，真实时间格式化；`:42` 最多两个窗口，显示账号数和明确 USD 余额。

**`accountCatalogIndex.test.ts`（2）**
`:6` 账号分组保持展示顺序；“one pass”若无读次数或复杂度观测不算性能证明；`:28` 空目录得空索引。

**`accountDiscovery.openrouter.test.ts`（2）**
`:4` 旧 OpenRouter OpenAI preset 允许明确发现；`:13` 无关 preset 或模糊地址不解锁。与专用 OpenRouter 模板只走目录不矛盾，保留旧入口保护。

**`accountDiscovery.test.tsx`（8）**
`:19` 保留 24 条 alias 尝试证据、超限拒绝；`:26` 保留扩展探测 outcome，不推断可路由；`:38` protocol 证据经解析与账号刷新无损；`:62` provider-only 立即提交关闭、不发现；`:73` 慢 discovery 夹具从未被调用，建议与 `:62` 收敛；`:81` 关闭后迟响应不能执行 `done`，不证明 transport abort；`:93` 现有通用池以 provider root 加 Key、不发现；`:106` 单账号刷新不丢继承模型与禁用/优先级策略，无 secret 入公开文档。

**`accountManagementViewModel.test.ts`（10）**
`:64` 台账行有 provider、组、probe；`:93` 搜索/分组/provider/enabled 筛选；`:107` Gemini 内部 provider 投影为三个操作者渠道；`:120` 活跃目录删除 provider 后过滤旧摘要账号；`:164` 同逻辑 Gemini 渠道覆盖所有归属 provider；`:203` 组目录与候选不引入 provider buckets；`:243` 用量按组聚合、排除非成员；`:293` 无逐账号用量时组指标保持 null；`:310` 池作用域计整个 provider 池，不只已纳入账号；`:337` 组及逐模型读 provider-account resolver，不从成员卡倒推。

**`amdRadeonCatalog.test.tsx`（2）**
`:30` `amd-radeon-api` 锁目标，首账号校验 `rc-` Key；`:78` 仅接受官方 AMD Radeon 目录来源并导入模型。

**`availabilityWindows.test.ts`（4）**
`:8` 半小时空缺不当失败、不复制计数；`:19` 稀疏历史补成最多八个半小时并保留加权总计；`:30` 无流量不捏造，兼容旧 time-only 标签；`:39` 本地时间跨午夜不吞半小时。

**`backgroundDiscovery.test.tsx`（5）**
`:16` provider-only 不排队、不建秘密；`:30` 新 Key 排队，普通编辑保留旧任务；`:49` 后台结果不触发全局忙，脏草稿不轮询；`:66` 迟轮询不盖编辑或换会话；`:85` console SSE 到达即时刷新，卸载中止。

**`bedrockLongModels.test.tsx`（7）**
`:19` 完整 ARN 及 fetched/manual 所有权保存、重开保持；`:28` 不信 provider ID 后缀，普通模型字节上限不放宽；`:38` 长 ARN 不扩大稳定计划/case ID；`:53` 依据真实 transport 上下文，不信被覆盖 preset；`:66` 普通 controller 修改元数据不造 discovery；`:81` 凭证对话框可提交完整 ARN、不强制换 secret；`:93` mapping autosave 原样保留长上游目标。

**`bedrockMaterial.test.ts`（10）**
`:19` `bedrock_bearer`、`aws_sigv4`、`aws_sigv4_temporary` 分别仅暂存自己的 secret edits 并清旧别名。`:31` mode/audience/region/flow/refresh 变化后拒绝旧暂存材料，原始 JSON 编辑也不绕过；`:42` 新账号不能借父级共享秘密；`:48` runtime/FIPS 区域集精确，拒绝冲突/非 ASCII；`:57` 复制账号只用公开 region 和精确 mode；`:68` 跨产品导入原子拒绝、不改来源；`:74` 账号精确区域覆盖不改 provider 元数据；`:84` 只识别 AWS 精确 taxonomy，不读继承属性。

**`cashAmount.test.ts`（3）**
`:7` 美元微单位解析无二进制舍入；`:15` 拒绝额外精度、负数、科学计数和不安全整数；`:37` pending 不归入 spent，兼容旧 wire。

**`cashBillingApi.test.ts`（2）**
`:9` 编码 ID，仅 patch 目标账号，支持明示移除默认；`:31` 不精确金额、未知状态及超大响应拒绝。

**`cashBillingStyles.test.ts`（1）**
`:5` CSS 保留标准表与边界、不恢复遗留 key-table skin；只算文本策略验证。

**`catalogFirstAccount.test.ts`（3）**
`:11` provider/routing/account 一起建，secret 不入路由 JSON；`:21` provider-only 可建，缺 Key/重复账号拒绝；`:28` 有类型的 vendor 授权不降为通用 Key 字段。

**`chataibotProbeModels.test.ts`（2）**
`:4` alias 依据精确账号 allowlist，不猜 entitlement；`:10` 随机多 target 映射不能只挑方便的一项冒充绑定。

**`chatgptPool.test.tsx`（1）**
`:7` 六个 ChatGPT 订阅类别独立持久化，不自动造凭据。

**`chatgptWebMaterial.test.ts`（12）**
`:11` 正规化 worker 材料，丢 debug/raw；`:19` token expiry 优先于更长的浏览器会话到期。`:26` 六例分别拒绝 Codex token shape、CRLF cookie、非法 `expiresAt`、仅 `expires` 无 `expiresAt`、空 UA、131073 长 token；加强逐参数脱敏。`:41` 公开文档不含 secret，按稳定身份重基 secret patch；`:56` 拒绝导入 Codex OAuth；`:61` 替换 canonical `Cookie` 前清原小写路径；`:72` 无 `sessionId` 的 worker 仍接受并清旧秘密。

**`clineCatalog.test.ts`（1）**
`:8` Cline Chat-only 上游不造免费模型、不默认生成收费路由。

**`commandcodeEndpoints.test.ts`（5）**
`:13 /messages`、`:13 /responses` 各保留其 native-only 模型；`:25` 普通目录应用/JSON 保存仍保留路由；`:37` 旧目录读取不造路由；`:42` 拒绝外来、缺失、未知、重复声明。

**`commandcodeZdr.test.ts`（3）**
`:10` 未指定字段不改，父级 ZDR 不清；`:17` 仅正规化本账号 header，不影响其他产品；`:24` 复制不带 secret 但保留隐私要求。

**`commitRouteDraft.test.ts`（5）**
`:28` token-refresh 实际冲突仅做一次新 CAS；`:39` 不重放冲突字段或盖轮换 secret；`:50` 可重基无关编辑，不改暂存 Key 的目标；`:61` 一次重试上限且网络故障不重试；`:72` 获取最新 revision 期间换登录/Gateway 不重放。

**`consoleRefreshSingleFlight.test.ts`（3）**
`:21` 同 API 会话并发共用在途刷新；`:38` 换会话或已 settle 后开新调用；`:62` 拒绝后释放以允许明确重试。

**`consoleRouteFeedback.test.tsx`（5）**
`:19` 标准 notice 以文本呈现诊断；`:29` fallback 摘要与无效草稿按 warning 可见；`:39` 刷新保留诊断身份/节点，只清已解决项；`:51` 全部 ID 独立可见且英文信息完整；`:61` 无故障不补说明。

**`credentialAuditLedger.test.ts`（1）**
`:29` NVIDIA 各账号调用不串入 provider rollup。

**`credentialAutoId.test.tsx`（2）**
`:14` 顺序 `<providerId>-<nextNumber>` 跳冲突、识别自定义；`:25` 未触碰自动随 provider，手改后锁定，空 blur 再自动填。

**`credentialDocument.delete.test.ts`（2）**
`:6` 仅删指定显式凭据及其组身份；`:57` 删最后显式账号时组回迁 provider default。

**`credentialDocument.secret-patches.test.ts`（3）**
`:6` 依稳定 ID 重基 keep，移除已删账号，加入新 Key replacement；`:77` 新账号支持明确 Key clear patch；`:110` 重基保留在途秘密操作，后续账号编辑可覆盖。

**`credentialDocument.test.ts`（4）**
`:7` 按 provider 身份新增首账号并迁旧默认组；`:78` 拒绝跨 provider 重复 ID；`:108` 新 provider/首账号可加入既有或新模型路由；`:174` 创建时重复 provider/账号身份均拒绝。

**`credentialDocument.update.test.ts`（4）**
`:6` 按稳定 ID 修改且保留未知字段；`:70` 显式与 default 账号的计划更新均不修改输入；`:128` provider 计划应用至其池内账号；`:189` 无显式账号时计划存 provider。

**`credentialGroupCardSnapshot.test.ts`（2）**
`:47` 预计算稳定卡片字段和 provider 选择；`:59` 无指定时翻译 fallback 并默认选择全部 provider。

**`credentialIqSummary.test.tsx`（4）**
`:19` IQ 使用难度权重，只显示明确为观测性的比率；`:28` 旧、不完整或未评分证据不折算 IQ/免费用量；`:42` IQ 为零不出 Infinity，分开账号与 provider 证据；`:51` 原题库扩到十二题不静默打开额外付费调用。

下一文件为 **`credentialModelSelection.test.tsx:22`**，未计入本批。

## 记录 64

本批从 `credentialModelSelection.test.tsx:22` 到 `providerCatalogCreation.test.ts:93`，按 ASCII 文件名在完整文件处收口，共 **346 个登记实例**：177 处注册语句，展开矩阵后 346 例，其中 1 例按环境条件跳过；测试体内循环不另计。以下路径相对于 `apps/desktop/src/features/console/`。只读静态审查，未修改、未运行测试。未标注调整的实例建议保留。

### 确认的候选

- **拆除目录列表的精确顺序快照，不删目录合同。** `providerCatalog.test.ts:13–35` 已单独验证唯一 ID 和分类，随后又用 `expect(ids).toEqual(...)` 锁定整份名单及顺序。合法新增或调序也会失败，而目录排序并非标题所述唯一性合同。建议单列退役/暂停产品、必要模板与分类断言；若 UI 顺序另有规范，在实际排序 owner 检验。
- **条件夹具不能算后端 roundtrip 通过。** `perplexityWebRoundtrip.test.ts:7–19` 仅在提供 `GATEWAY_PERPLEXITY_MATERIAL_FIXTURE_PATH` 时校验并写出合成 JSON，没有调用后端。保留为显式夹具导出入口，或归入消费它的跨端套件；缺变量是跳过，不是通过。
- **品牌存在性与来源证明应分层保留。** 本批 `providerBrandAssets.test.ts:16–40` 有独立 provenance 清单、公开许可证及文件 hash/惰性内容证据；不宜用上一批 `ProviderBrandIcon.test.tsx:20–23` 的渲染 `src` 等值检查替代。两层不重复：一个锁产物，一个锁 UI 投影。
- **旧产品禁止重新创建与兼容读写不同。** `providerCatalog.test.ts:37–49` 检查 LongCat/Muyuan 不出现在创建目录，同时保留同身份自定义 provider 的兼容分类；不建议因旧模板退役而把二者一起删掉。

### 逐例台账

**`credentialModelSelection.test.tsx`（9）**
`:22` reload 保留 fetched/manual 所有权和重叠，手工新增进路由；`:34` 刷新只更新 fetched，不把目录当成功调用；`:42` 通用协议和 ChatGPT 目录各保留 manual；`:53` 编辑子集或显式留空不复活整目录；`:69` 明确手工开户不触发生成发现；`:82` 精确 ID 有界，拒绝通配/控制字符；`:89` 旧账号打开再保存保留有效继承；`:98` 非目录模板模型仅声明；`:107` 卡片投影不复活父级继承。

**`credentialTestPlansDocument.test.ts`（5）**
`:11` 同作用域存两计划，不碰秘密/旧三层；`:22` 非法 scope/name、重复批次、缺 owner 原子拒绝；`:34` 不完整原始 JSON 不进编辑器；`:44` 已存计划覆盖范围内全部启用账号、不叠旧 override；`:56` 旧执行载荷保持，整轮超预算拒绝。

**`credentialTestPolicyDocument.test.ts`（4）**
`:14` 继承旧池设置并使用运行时精确候选；`:20` 三层解析，改父对象不动子、ID、secret；`:38` default account override 独立保存且拒绝异 owner；`:46` 三层并存时多子池原子保存。

**`credentialTestSelection.test.ts`（3）**
`:11` 同名账号跨 provider 不合并；`:19` 下层 override 计入全局调用上限；`:29` 混合手动回合保留各目标已存策略。

**`credentialTestSummary.test.ts`（4）**
`:15` 可调用但错答与失败、不支持、未运行分离；`:23` 未评分或未运行不推 IQ/失败；`:29` 按 provider/account/plan 去重取最新轮；`:35` 旧结果展开仍精确绑定账号。

**`declarativeProviderSpec.test.ts`（2）**
`:26` 默认 base、models endpoint 和模板值标准化；`:33` HTTPS origin 严格匹配，拒绝仿冒、query、明文。

**`defaultAccountGroup.test.ts`（2）**
`:15` fallback 包含无分配的旧、禁用及默认账号而不写文档；`:26` 成员变化重算 fallback，配置组设置保留。

**`dimCatalog.test.ts`（1）**
`:5` 两个 DIM 产品隔离，不造模型、秘密或自动付费探测。

**`dimModelCatalog.test.ts`（8）**
`:7` 声明不等于验证调用，旧目录分类为 fetched；`:16 site`、`:16 client_id`、`:16 subject` 独立拒绝各维度错绑；`:20` replacement、改账号名或目标时不借存量身份；`:27` 显式空目录保留 manual；`:32` shared text editor 不拆分或 trim opaque ID；`:38` 重复或携密 wire 拒绝整份数据。

**`displayLabel.test.ts`（3）**
`:10` 展示层修复一次/重复 Latin-1 误解码；`:17` 正常 Unicode、非法字节及超长值不猜；`:24` 自定义 provider 与测试 scope 仅修显示、不改文档。

**`freebuffBusiness.test.tsx`（11）**
`:23` 暂存稳定模型键，不改 token 操作、manual 所有权或源文档；`:29` `[]`、`["locked"]`、`["foreign"]`、`["*"]`、`["new","foreign"]` 分别拒绝；`:32` 外来 provider、外来 credential、`apiKeyOperation:"replace"` 分别禁止借目录；`:35` 普通编辑器协调模型/路由并保留无关账号数据；`:56` 仅识别确切账号的目标，不能移到新/异产品。

**`gatewayHealthAdapters.test.tsx`（10）**
`:13` 只提供网关项目及官方服务，不列内部 reader；`:26` `new-api-perf-summary`、`model-status-all`、`channel-health`、`model-status-embed`、`model-health-slot`、`sub2api-v2` 各自映射展示族，加载不改旧 policy/auth，明确改选才换 adapter/audience；`:45 sub2api`、`:45 sub2api-v2` 均要求数字 remote group；`:50` 扩展专属旧 schema 不伪装 New API/One API 身份。

**`kiroAuthorizationUrl.test.tsx`（16）**
`:7` 分别接受 AWS `us-east-1` 含公开代码、`eu-west-1.api.aws`、`view.awsapps.com/start/` 含公开代码的验证链接。`:14` 分别拒绝 `javascript:`、明文 AWS URL、AWS 后缀仿冒、异站、非默认端口、userinfo、`/not-root`、fragment、Builder 域根路径、任意组织 start、前导空白、超长 query。`:23` 固定 Builder ID Start 允许，不授予任意组织 Start 验证页身份。

**`lobsteraiCatalog.test.ts`（6）**
`:11` 可见订阅空池不造模型/自动调用；`:19` 暂存账号目录并保留 manual 与未知能力；`:29` 重复模型、`contextWindow:0`、`accessible:false` 三份目录各拒绝；`:30` 仅允许官方 fragment 路由和精确 loopback 回调。

**`lumaAgents.test.ts`（33）**
`:14` 明确 native 身份、可空字段和受支持 alias 可用。`:21` 独立核验最终账号表面：`headers.Authorization`、`refresh_token`、`discovery`、`discovery_job`、`model_catalog`、`session_auth`、`auth_token`、`request_client_profile`、`execution_mode`、`endpoint_execution_modes`、`extra_body`、`balance_path`、不匹配 `call_flow`、fetched `model_selection`、外来 `supported_models`。`:28` 非默认端口、query、userinfo、HTTP、App Web origin、额外路径六例均不能捕获 Key audience。`:32` 账号覆盖不能遮住异 provider flow；`:37` Key 精确边界及普通 Keep/Clear；`:44` `luma-api-中文`、DEL、换行、`wos-session` 四例不是该 Key；`:47` 控制器暂存前拒绝异产品材料；`:51` 删掉的身份不按数组槽重绑定；`:57` 改名按 preset 识别媒体；`:61` 复用旧 Web ID 仍保持 Agents 品牌；`:64` 改 pool ID 不获得浏览器身份。

**`lumaInferenceCredential.test.tsx`（2）**
`:14` 拒绝媒体 Key 和外来目标，不猜前缀、不发现；`:22` 普通 editor 可保存、重开、保留暂存替换与明确 clear。

**`lumaMcp.test.ts`（2）**
`:7` MCP 由明确 metadata 决定，不由展示名或共用域名；`:13` 只读所选账号注册。

**`lumaVideoProbeDraft.test.ts`（3）**
`:5` 当前操作不用的 conditioning/guide/position 不序列化；`:13` 未指定 tuning 未知、禁用 signal tuning 省略；`:26` 最多 64 个完整不重的 guide pair，拒绝非法帧索引。

**`lumalabsProbeModels.test.ts`（3）**
`:4` 据 preset 区分 Web 与 Agents；`:8` 仅提议已配置可调用标识，不造目录；`:12` 使用 256 字节通用限制，不误用 Udio 限制。

**`mimoCatalog.test.ts`（2）**
`:7 mimo-api` 锁 `https://api.xiaomimimo.com/v1`、拒绝 Token Plan 目标；`:7 mimo-token-plan` 锁 `https://token-plan-cn.xiaomimimo.com/v1`、拒绝通用目标；两例均守独立 preset/空模型及显式声明。

**`modelCompanyFamilies.test.ts`（58）**
`:4` 以下 **56 个独立实例**，每例把原模型 ID 原样归入所列公司：
- `openai`：`gpt-image-next`、`dall-e-next`；`anthropic`：`claude-next`；`xai`：`grok-next`。
- `google`：`Gemma-Next`、`google/diffusiongemma-next`、`nano-banana`、`google-nano-banana-pro`；`meta`：`meta-llama/llama3.1-8B`、`muse-spark-next`。
- `nvidia`：`nvidia/llama-9-nemotron-next`、`nvidia/nemotron-new:free`；`mistral-nvidia`：`nv-mistralai/mistral-nemo-12b-instruct`。
- `mistral`：`codestral-next`、`voxtral-next`、`labs-leanstral-next`、`ministral-next`；`minimax`：`MiniMax-M3`、`abab5.5-chat`。
- `zai`：`智谱/GLM-5.2`；`ibm`：`ibm/granite-next`；`microsoft`：`microsoft/kosmos-next`；`bytedance`：`doubao-seed-next`、`seedream-next`。
- `inclusion`：`Ling-3.1-Flash`、`inclusionai/ring-next`；`stepfun`：`stepfun-ai/step-next`；`sensetime`：`SenseNova-next`；`meituan`：`longcat-next`；`poolside`：`laguna-next`。
- `typesafe`：`jev-latest`；`tencent`：`xophunyuanocr`；`qwen`：`xop35qwen2b`；`01ai`：`01-ai/yi-large`。
- `abacus`：`abacusai/dracarys-llama-next`；`adept`：`adept/fuyu-next`；`ai21`：`ai21labs/jamba-next`；`aisingapore`：`aisingapore/sea-lion-next`。
- `baai`：`baai/bge-m3`；`bigcode`：`bigcode/starcoder2-15b`；`databricks`：`databricks/dbrx-instruct`；`sarvam`：`sarvamai/sarvam-m`。
- `snowflake`：`snowflake/arctic-embed-l`；`stockmark`：`stockmark/stockmark-next`；`upstage`：`upstage/solar-next`；`writer`：`writer/palmyra-next`；`zyphra`：`zyphra/zamba2-next`。
- `jina`：`jina-embeddings-v4`；`iflytek`：`spark-x2.5-4b`；`luma`：`uni-1`、`ray3.14`；`suno`：`chirp-v3-5`；`udio`：`udio-music`；`elevenlabs`：`elevenlabs-music-v1`；`ideogram`：`ideogram`；`midjourney`：`midjourney-7`。
`:39` 已审核精确模型/命名空间 alias（含 `:free`）归声明 owner；`:50` 工具、匿名别名、冲突 namespace 或子串不冒充开发方。

**`modelDisplayCatalog.additional-families.test.ts`（6）**
`:4 moonshot` Kimi 变体归 Kimi；`:4 xiaomi` MiMo 变体归 Xiaomi；`:4 google` Gemini 变体归 Google；`:4 agnes` Agnes 变体归 Agnes，各保留原 ID。`:17` 已列和未列 Kimi 合并稳定公司组；`:23` 冲突命名空间、无关与畸形 ID 不猜。

**`modelDisplayCatalog.deepseek-qwen.test.ts`（2）**
`:4` 新 DeepSeek/Qwen 变体归组不改能力 ID；`:17` 任意子串或冲突 namespace 不推 owner。

**`modelRouteDraft.test.ts`（4）**
`:6` 改 pre-route 目标不改调用方 source；`:19` 重命名保留旧和目标 entitlement；`:26` prototype 风格键是自有数据、不改原型；`:51` fallback 改写/清除及直接、多跳、alias 环校验。

**`nousCatalog.test.tsx`（3）**
`:15` 独立 Nous，无猜测模型或自动付费测试；`:23` 普通 editor 暂存长精确 ID，OAuth secret Keep 保留；`:45` 拒绝有损 ID、重复和异账号目录。

**`officialHealthAdapters.test.tsx`（8）**
`:12` 固定 origin 不覆盖独立准入设置；`:28` 真实 select 一次应用 preset；`:36` 新公开 preset 隐去不需 secret 控件；`:42` 已存 token 保留有权显式清除；`:48` Codex 继承不捏造百分点；`:54` Qwen 公告覆盖范围明确、空公告不算健康；`:68` Azure region 适用性不等同健康或部署可用；`:76` 丢未存明文不取得清除已存 secret 的权限。

**`opencodeCatalog.test.ts`（2）**
`:9 opencode-api` Metered 独立 OpenAI/目录 URL 及 Key，拒绝 Go 目标；`:9 opencode-go-api` Go 独立 URL/目录及兼容旧 Key，拒绝 Metered 目标；各自验证目录模型保留到更新。

**`operationsListView.test.ts`（4）**
`:15` 多词、空白和中文匹配不改输入；`:22` 按实际时刻排序，未知双向均最后；`:30` 不索引隐藏 payload、跟踪和凭据 ID；`:41` 过滤详情仍保留 totals、错误、加载和 opaque payload。

**`perplexityWebIntegration.test.tsx`（10）**
`:24` Web 空池独立于 Sonar；`:33` 普通材料字段要求原 UA，只发标准化数据；`:46` token/Cookie 仅入 secret patch，保留 UA 和最早 expiry；`:52` storage-state Cookie 最早过期贯穿 apply/commit；`:62` 分别拒绝 `changed`、`deleted`、`duplicate`、`inherited`、`expiry`、`api-pool` 导致的暂存材料变异。

**`perplexityWebMaterial.test.ts`（32）**
`:12` 明确 token 标准化但 shape 不是登录证明；`:18` 只投影固定站点 Cookie，不保存 profile/localStorage；`:24` 连续分片按序拼接、不解码、到期收紧。`:29` 十四例分别拒绝：非 secure、`/rest` path、裸域 `perplexity.ai`、仿冒域、恰到当前时间、零 expiry、partitionKey、缺 expiry、重复 cookie、单独 `.1`、完整 cookie 加 `.0`、`.00`、`.0` 加 `.2` 断片、仅 `cf_clearance`。`:39` 接受 host-only www 和未知 session-cookie expiry；`:42` 去掉 raw header 无关 Cookie，拒绝重复身份/未验证分片。`:49` 十二例分别拒绝：分号 token、换行 token、换行 UA、纯空白 UA、1025 长 UA、16385 长 token、`perplexity-api` 产品、`apiKey`、异 `base_url`、`refresh_token`、非法 2 月 30 日、已过期时间。`:59` 限文件/Cookie/分片数量，拒绝混用 storage/header。

**`perplexityWebRoundtrip.test.ts`（1，条件注册）**
`:8` 三种合成材料标准化并写出后端消费夹具；没变量跳过，本例不执行后端。

**`pilotPoolPolicy.test.ts`（1）**
`:4` ID 正规化冲突保留同类别首个策略，不改输入。

**`poolCardView.test.ts`（2）**
`:18` 公共模型 metadata 检索/排序不改 routing chain；`:34` entitlement 快照保持配对，不搜索私有 note。

**`providerAccessKind.test.ts`（4）**
`:6` 协议 metadata 优先，后缀只加一次；`:16` 类型与搜索交集不改 provider；`:28` 共享旧 executor/profile 的原生 Kiro Key 仍归 API；`:34` Accio、FreeBuff、Canvas 的 channel label 保持真实产品身份。

**`providerAccioCatalog.test.ts`（1）**
`:8` Accio OAuth 独立空池，不混旧账号或虚构路由。

**`providerBrandAssets.test.ts`（25）**
`:16` shipped asset 与 provenance 清单相符，并保留第三方许可；`:23` 完整许可确实在公开资产目录。`:30` 每文件独立验证 provenance、hash、惰性内容：`anthropic.svg`、`azure.svg`、`cohere.svg`、`deepseek.svg`、`exa.svg`、`google.svg`、`groq.svg`、`jina.png`、`linkup.svg`、`longcat.svg`、`mistral.svg`、`openai.svg`、`openrouter.png`、`perplexity.svg`、`poe.svg`、`qwen.svg`、`suno.svg`、`tavily.svg`、`together.svg`、`udio.svg`、`websearchapi.svg`、`xai.svg`、`you.svg`（登记见 `apps/desktop/src/assets/provider-logos/sources.json:3–201`）。

**`providerBrandLabel.test.ts`（6）**
`:6` 用实际站点品牌而非 slug；`:19` 去路由噪音；`:39` ID 比品牌信息更多时仍分开展示；`:45` 未知品牌优先手填 label；`:55` fallback vendor 名再 tidied ID；`:68` 部署 provider 独立 label。

**`providerCallFlow.test.ts`（9）**
`:13 auto`、`:13 openai`、`:13 anthropic`、`:13 gemini`、`:13 cohere` 各验证格式独立于 fingerprint 保存；`:19` Basispoints 按 executor-owned 身份，不声称通用 API profile 生效；`:28` 编辑指纹不重置其他 flow；`:38` 旧 fingerprint 写入不造 flow；`:43` 旧目录草稿序列化不新增 flow。

**`providerCardMetrics.test.ts`（12）**
`:16` 精确 78/25/37/60 池分布；`:31` 状态超过容量及零容量正规化；`:44` 禁用不推未知状态；`:48` 未观测配置凭据算占用不算健康；`:57` 不可用指标仍不可用；`:64` 聚合显式并发、成本、五分钟窗口；`:91` 无声明上限仍显示实时并发，不造 ceiling；`:109` 显式计数优先保留真实零；`:120` 卡片选四窗前按时间排序；`:131` 每半小时一单元，不碎成比例片；`:149` 同 provider 账号聚合成功窗不按模型拆；`:166` quota 缺失不造数。

**`providerCardSnapshot.test.ts`（1）**
`:34` 类别重叠去重，保持卡片聚合身份稳定。

**`providerCardVisual.test.ts`（8）**
`:12` 可对目录不提供模板的媒体/Web 表面分类；`:43` 有模板沿目录类别；`:67` 第三方 OpenAI compatible 走目录分类器；`:88` 未知类别回 mainstream；`:98` 已知渠道用本地图标、未知离线回退；`:129` label 取单一字形并跳标点；`:137` 每类别都有翻译 label；`:152` 自定义 ID 的 `nvidia-openai` 仍用 NVIDIA 品牌。

**`providerCatalog.test.ts`（5）**
`:9` `azure-api` template/preset 相同，空 URL 和模型；`:13` 内置分类及唯一性保留，建议退掉整份顺序快照；`:37` 旧 LongCat 模板不在创建目录和相关 ID/preset；`:43` Muyuan preset 移除，但同身份自定义配置仍可分类；`:52` 普通兼容 provider 用 generic protocol profile，不假冒官方 OpenAI。

**`providerCatalogCreation.test.ts`（13）**
`:18` 可见空池不造 default account 或测试目标；`:28` 旧隐式账号不改；`:32` 持久化实际 adapter/fingerprint/mapping/policy，UI-only 字段不入文档；`:45 gemini_web`、`:45 gemini_canvas`、`:45 chatgpt_web`、`:45 aistudio_web` 各选择已有专用 preset，不冒充验收；`:52` 仅匹配实际 health 产品，不把品牌所有服务算进去；`:57` 只提供后端允许的 driver；`:62` 边界、题目、health auth 校验；`:67` 仅提供 WebDAV 密码时要求用户名；`:85` secret 不入 route JSON，commit 时解析重排行；`:93` 认证目标改动拒绝，已删 owner 不生成 patch。

下一文件为 **`providerCatalogHealthDefaults.test.ts:25`**，本批未计入。

## 记录 72

先更正上一批：`providerCatalog.test.ts:19–34` 使用 `expect.arrayContaining([...])`，不是目录顺序快照。合法增项和调序不因此失败；应保留唯一性、分类、核心模板子集合同。`ProviderCatalogDialog.test.tsx:108` 才精确匹配 `TEMPLATE_ADAPTATION_RECEIPTS` 数组。

本轮按 ASCII 顺序完整回执到 `useAccountDiscovery.sensenova.test.tsx:35`；下一批从 `useAccountDiscovery.test.tsx:15` 起。后续到 `zenmuxCatalog.test.tsx` 已检出注册声明，但未完成逐例正文核对，不计为已审。以下文件均在 `apps/desktop/src/features/console/`。除单列建议更新的断言外，建议保留；未改文件、未运行测试或构建。

### 目录、连接和路由

| 文件与注册行 | 实例与独有合同 |
|---|---|
| `providerCatalogHealthDefaults.test.ts:25,34,38` | `:25` 对支持的 22 个模板分别保护健康监测默认开启、账户自动测试不开启、创建结果携带公开健康策略；`:34` 同 22 个实例逐一保护显式关闭优先且不改变默认值；`:38` 单例遍历不支持的模板，并明确要求 `websearchapi` 在其中，不伪造官方适配器。两矩阵的 22 个模板为 `chatgpt`、`anthropic`、`gemini-api`、`azure-api`、`cohere-chat`、`groq-openai`、`nvidia-openai`、`together-api`、`deepseek-api`、`mistral-studio-api`、`mistral-vibe-api`、`xai-api`、`perplexity-api`、`openrouter-openai`、`poe-openai`、`linkup`、`tavily`、`perplexity-search`、`you`、`exa`、`jina`、`custom-api-provider`。证据：`providerCatalogWorkflow.ts:37–49`、`providerCatalog.ts:129–379`、`providerSearchCatalog.ts:3–109`、`togetherCatalog.ts:4–5`。**建议更新**：`test.ts:24–27` 用生产映射选择实例且用同一映射期待 adapter；删掉一条映射可使两个实例消失并进入“不支持”断言。保留行为断言，另以独立映射固定预期支持名单。 |
| `providerCatalogIdentity.test.ts:8,20,25` | `:8` 单例遍历模板，按根 ID、`-2`、`-3`、`-4` 分配，拒绝模板级单例；`:20` `[" pool ", "pool-2", "pool-4"]` 仍选空洞 `pool-3`；`:25` `openai`、`custom-api-provider` 逐一验证两实例及账户独立、同一路由可引用两者。 |
| `providerCatalogNames.test.ts:8,29` | `:8` 76 个目录实例，逐一验证 `providerId` 约定、中英显示名非空、本地化创建不改身份/preset、不生成账户；`:29` 不重复身份且不重写已有 provider、路由。**建议更新**：`:26–27` 创建期望引用同一模板，不能独立冻结允许格式内的 ID 或 preset 漂移；`:10–13` 的显式特例和格式约束仍有独立价值。 |
| `providerConnectionSettings.test.ts:21,27,40,43` | `:21` 只改公开标签，身份、账户和优先级不变；`:27` 继承或同地址账户分别按所有权处理失效证据，其他账户、路由、分组和其他 provider 不变；`:40` 逐一拒绝 `""`、`file:///tmp/target`、`https://user:secret@example.com`、`https://example.com?q=secret`、`https://example.com/#x`；`:43` 拒绝过期快照和专用目标重写，但允许保留原目标的改名。 |
| `providerGrokCatalog.test.ts:8` | 独立空 Build 池，不重写 API/Web 材料或默认路由。 |
| `providerModelMappingDocument.test.ts:9,16,26,32` | `:9` 保留仅 fallback 和失去最后直接 provider 的路由；`:16` 单/多目标的不同字段、去重、读取和清空；`:26` 本地真实热度优先于 fallback；`:32` 原子删除池及引用、保留其余池/分组/源文档、生成对应凭据补丁，缺失 ID 报错。 |
| `providerPoolView.test.ts:15,22,31` | `:15` 搜索站名、ID、域名，不按账户文本过滤或裁掉站内账户；`:22` 保留默认顺序，名称正反序、可用性、成功率、请求量分别排序，未知值合同；`:31` 旧表也按整站保留账号组。 |
| `providerProductCallFlow.test.ts:22,43,55,71,81` | 四个矩阵各九例：`accio→accio`、`kiro→kiro`、`freebuff→freebuff`、`grok_web→grok`、`qwen_web→qwen-web-chat`、`chataibot_web→chataibot`、`lumalabs_web→lumalabs`、`suno_web→suno`、`udio_web→udio`（`:8–13`）。`:22` 绑定 preset，不造账户/API 指纹；`:43` 已保存指纹为 `auto` 或缺省也锁定专用流；`:55` 自定义产品投影真实 preset，不用过时 API 编码；`:71` 旧 provider 身份仍归属其 preset；`:81` 可编辑 ID 或可选 Basispoints preset 不可用来推断会话。 |

`providerCatalogNames.test.ts:8` 的 76 个实例按来源核对，以下不是对显示顺序的断言：

- `providerCatalog.ts:96–355` 20 个内联模板：`bedrock-api`、`qwen-api`、`kiro-api-key`、`vertex-express-api`、`chatgpt`、`openai`、`anthropic`、`gemini-api`、`azure-api`、`cohere-chat`、`groq-openai`、`nvidia-openai`、`deepseek-api`、`mistral-studio-api`、`mistral-vibe-api`、`xai-api`、`grok-oauth`、`perplexity-api`、`openrouter-openai`、`poe-openai`；同段导入五个 `kiro-oauth`、`vertex-oauth`、`lumalabs-api`、`lumalabs-inference-api`、`lumalabs-mcp`。
- `providerSearchCatalog.ts:3–109` 七个 `linkup`、`tavily`、`perplexity-search`、`you`、`exa`、`jina`、`websearchapi`。`providerCatalog.ts:357–379` 展开后 27 个：`kilo-free`、`vercel-ai-gateway`、`river-api`、`together-api`、`zenmux-api`、`mimo-api`、`mimo-token-plan`、`amd-radeon-api`、`opencode-api`、`opencode-go-api`、`opencode-free`、`agnes-api`、`minimax-m-plan`、`minimax-m-plan-cn`、`sensenova-token-plan`、`commandcode-api`、`sap-aicore-chat`、`cloudflare-workers-ai`、`dim-cn-oauth`、`dim-global-oauth`、`nous-portal-oauth`、`lobsterai-session`、`quick-oauth`、`cursor-remote-oauth`、`unisound-u-plan-api`、`cline-api`、`custom-api-provider`。
- `providerWebCatalog.ts:5–33` 九个 `accio-oauth`、`antigravity-oauth`、`stitch-web`、`flow-web`、`chatgpt-web`、`gemini-web`、`gemini-canvas`、`aistudio-web`、`flowmusic-web`，再加下文八个会话产品。`providerSessionCatalog.ts:24–29` 的每个非空 anchor 在标准目录均存在，因此 `providerCatalog.ts:382–385` 的分流不漏实例。

### 会话材料与产品合同

八个会话产品来自 `providerSessionProducts.ts:2–19`：`grok-web`、`qwen-web`、`chataibot-web`、`lumalabs-web`、`suno-web`、`udio-web`、`freebuff-web`、`perplexity-web`。

| 文件与注册行 | 实例与独有合同 |
|---|---|
| `providerSessionBinding.test.ts:12,24` | `:12` `provider-map`、`credential-map`、`refresh-endpoint`、`refresh-client`、`session-auth`、`expiry`、`callFlow`、`authMode` 逐一禁止重定向已暂存材料；`:24` 替换身份清掉旧 refresh token。 |
| `providerSessionCatalog.test.ts:10,31` | `:10` 八产品分别精确选执行器，不虚构账户或模型；`:31` 模板无重复、新品牌不得混进 Gemini 插入块。 |
| `providerSessionMaterial.test.ts:10,18,23,28,40,43,47,57,68,78,82,92,97,103` | `:10` 八产品分别接受最小材料，Suno、Perplexity、Luma、FreeBuff 另有专属字段；`:18` 提取 Cookie 的值而非整条头；`:23` 保留 Udio 分片，不造 bearer；`:28` 17 个独立拒绝实例：产品错配、token 含分号、Cookie/token 不一致、重复 Cookie、CRLF、过期、非法日期、`refreshToken`、`baseUrl`、`headers`、`authSeed`、缺产品对象、数组、`null`、嵌入 `sso=`、UA 控制字符、`24:00`，保护不回显样本；`:40` `suno-web`、`lumalabs-web`、`freebuff-web` 各缺专属字段即拒绝；`:43` UTF-8 字节上限及坏 JSON；`:47` 以保存 preset 别名而非可变 ID 识别；`:57` token/Cookie 不进编辑 JSON，保留元数据，按稳定 ID 重定位补丁；`:68` 依次拒绝 `xai-api`、仿冒域、HTTP、用户信息、带查询的 redirect 路径、`grok_web` flow、`openai_compatible` adapter，源文档不变；`:78` 账号覆盖目标也校验；`:82` 分别复查 `destination`、`product`、`realm`、`flow`、`shared-auth`；`:92` Qwen 不沿用旧恢复身份；`:97` Udio 分片清理旧 `api_key` 和旧 Cookie/token；`:103` 逐原始大小写清 Cookie/Authorization 路径。 |
| `providerSessionTarget.test.ts:6,15,21` | `:6` 八产品接受序列化 `null` 的可选地址，仍校验目标归属；`:15` 分别拒绝 `""`、`1`、`false`、`https://foreign.invalid`、`https://studio-api-prod.suno.com?redirect=foreign`；`:21` 两层均无地址时拒绝。 |
| `providerStorageConnection.test.ts:7,10,16,19,23,29,36` | `:7` 只序列化公开元数据；`:10` HTTP 必须显式确认且地址不含 URL 凭据；`:16` 分别拒绝 `../escape`、`/absolute`、`a/../escape`、`%2e%2e/escape`、`a\\b`、`a\u0000b`；`:19` S3 bucket/region 独立于密码必填；`:23` 首次连接补丁及重排后身份归属；`:29` 换协议丢弃过时 Keep；`:36` 替换 S3 凭据时不填未配置的可选 token。 |
| `providerVerificationRegistry.test.ts:6,16` | `:6` 实测证据索引不含秘密，暴露已验产品族；`:16` 失败、缺失证据不升级为通过。 |

### Qwen、草稿合并和界面

下列区域矩阵使用 `qwenEndpoint.ts:2–6` 的六值：`cn-beijing`、`ap-southeast-1`、`ap-northeast-1`、`eu-central-1`、`us-east-1`、`cn-hongkong`。

| 文件与注册行 | 实例与独有合同 |
|---|---|
| `qwenCatalogOwnership.test.tsx:18,35` | `:18` 元数据 Keep 往返旧原生目录，保留归属、路由和其他账户；`:35` 仅保留当前 Key、身份、公开目标三者匹配的替换证据。 |
| `qwenEndpoint.test.ts:20,26,30,42,59,66,71,76,82` | `:20` 六地区分别往返明确 workspace；`:26` 分别拒绝 `""`、`trial`、`Trial`、`-a`、`a-`、`a.b`、`a_b`、`a/b`、`a%2fb`、`a b`、`a\nb`、`"a".repeat(64)`；`:30` 不默认地区，拒绝外部产品、端口、歧义 URL；`:42` 纯创建复验，不造账户/模型/路由/秘密；`:59` 比实际生效目标而非 inherit/override 表示；`:66` `replace`、`clear` 分别保留手工归属但撤旧发现；`:71` 清除发现值，不洗成手工；`:76` `replace`、`clear` 各可修复原本坏目标，Keep 不可；`:82` 复制只带公开目标及手工选择。 |
| `qwenMaterialBinding.test.ts:18,30,37,47,54,64` | `:18` `parent`、`override`、`auth`、`preset` 分别导致补丁拒绝且无敏感预览；`:30` 普通 Qwen replacement 必须绑定而通用 API 不变；`:37` 重排按稳定 ID、纯继承表示变化可接受；`:47` 公开元数据修改不重新授权；`:54` 真正目标/产品/auth 优先于 ID 后缀；`:64` 即便显式覆盖秘密补丁，真正 commit owner 仍复验最终文档。 |
| `qwenModelCatalog.test.ts:13,22,31,39,52,56` | `:13` 六地区显式实例分别验证动态目录绑定；`:22` 缺失、非规范、错配绑定及固定来源漂白；`:31` 旧原生目录读作发现值，既不洗成手工也不复制证据；`:39` 仅用于精确普通产品和生效账户目标；`:52` 不打开错配目录；`:56` `ap-southeast-1`、`cn-hongkong` 各防共享源串 workspace。 |
| `qwenProviderEndpoint.test.ts:18,27,34,40,51` | `:18` 六地区各改默认、不迁移已有账户或证据；`:27` 只有实际继承账户需显式同意；`:34` `credentials: []`、仅含 `override` 两例均可初始化空 parent，因为没有账户继承未知目标；`:40` 不重写暂存绑定，最终构造器按不变的有效目标接受；`:51` 快照过期、身份/目标畸形、父材料及非显式产品均原子拒绝。 |
| `rebaseRouteDraft.test.ts:20,40,46,53,60,68,78,90,102` | `:20` 远端重排/新秘密下保持身份；`:40` 不删已轮转密钥的 owner；`:46` 不把暂存 Key 重放到远端改过的目标；`:53` 分别拒绝带新轮转 Key 的本地 `base_url`、`auth_mode` 改动；`:60` 元数据/模型改动与远端 token 刷新可合并；`:68` 保留新 owner 暂存 Key；`:78` `keep`、`replace`、`clear` 分别保护共享密钥的继承目标；`:90` 继承轮转秘密的账户仍可编辑显示/模型；`:102` `replace`、`clear` 分别防嵌套数组错比他人秘密。 |
| `requestClientProfile.test.tsx:16,26,46,56,69,92,106,122,132` | 依次保护：旧值默认且不碰独立设置/账户；完整 profile 及锁；创建序列化；卡片修改不动账户；设置内挂载并随关闭移除；camelCase 不造重复别名；不覆盖会话指纹/歧义别名；专用 adapter 即便自动指纹仍识别会话归属；站点会话控件显示为锁定。 |
| `requestWait.test.ts:6,12,21` | `:6` `300`、`600`、`900` 分别写入有界秒数；`:12` 自动默认不写，保留长等和显式退出；`:21` 普通创建链路持久化选项。 |
| `routeDraftMerge.test.ts:4,12,19,26,34` | `:4` 合并不相交字段及远端刷新元数据；`:12` 重排后按身份合并，保留双方独立新增；`:19` 本地优先重排与远端字段编辑并存；`:26` 三个冲突实例：同标签两边编辑、删除对远端编辑、路由数组重排对远端成员变化；`:34` 原型样式别名作普通数据，同时保留字段删除。 |
| `secretPatchDraft.test.ts:10` | 首条匹配优先、复合键互不覆盖、源数组不变。 |
| `sessionMaterialRoundtrip.test.ts:9` | 单例投影八个合成材料；`9–37` 只有配置输出路径才写夹具，文件本身不启动后端。保留夹具投影，证据不得记为真实后端已验。 |
| `siteHealth.test.ts:7,17` | `:7` 独立增删站监控，不改变账户或源草稿；`:17` 只认原生 Codex，保留 `true`、`false`、继承的账户选择。 |
| `siteHealthProfiles.test.ts:13,25` | 保存文档保留 profiles、adapter、local/remote groups；重排补丁按 provider/profile ID 而非数组槽。 |
| `siteHealthSecretDraft.test.ts:42,62,74` | 两层重排仍命中正确 token；未提交 token 不重放到新目标/新身份；比较按 origin 而非业务路径，仍封锁 adapter、auth、私网变化。 |
| `telemetry.test.ts:109,120,124,134,146,158,174,187` | `:109` `false`、`true` 分别覆盖模型失败的两种观测顺序，其他可用模型仍可用；`:120` 全阻断不虚构可用；`:124` `"credential"`、`null` 分别保留账户级/未分域失败；`:134` 共用账户只计一次；`:146` 未观测区别于零流量；`:158` 共享限流不摊到各模型且不重复目标；`:174` 无轮询区别于成功空轮询；`:187` 降级冷却措辞及确定性相对时间。 |
| `udioProbeModels.test.ts:4,8,12` | 按 preset 而非 ID；保留显式不透明模型/别名且不编造目录；每个允许映射遵守原生 binder 的 128 字节上限。 |
| `unisoundCatalog.test.ts:12` | 创建 U Plan、首 Key 受保护、走原生账户发现。 |

### 登录与目录发现

| 文件与注册行 | 实例与独有合同 |
|---|---|
| `useAccioOAuth.lifecycle.test.tsx:24,36,56,69,80,89,96,106,118,129,137,145` | `:24` 保存前会话找不到时不自动重登；`:36` 已接受保存但收据丢失，重开仍禁止重复；`:56` `["accio_login_capacity", "accio_login_rejected"]`、`["accio_login_unavailable", "console_revision_conflict"]` 各不误识别为会话丢失；`:69` 迟到创建按原身份/grant 取消；`:80` 未保存登录按旧 owner 最新 grant 取消；`:89` grant 恢复不迁移原创建；`:96` 旧轮询不能覆盖新保存；`:106` 卸载后成功可恢复而不重发；`:118` 旧响应不能复活已消费收据；`:129` 连续失败有上限，恢复只发 GET；`:137` 慢 GET 也不重叠；`:145` 未解决收据已有 16 份即在发保存前拒绝第 17 份。 |
| `useAccountDiscovery.agnes.test.tsx:15,26,35,48` | 现有 Agnes 走专用目录 handler、按正常保存流暂存；新 Key 只进请求不进文档；`revision`、`editorText`、`secretGrant`、`managementToken` 分别封锁旧响应；同管理会话的 grant 续签例外允许完成。 |
| `useAccountDiscovery.commandcode.test.tsx:15,26,35,48` | 与上面成组，但分别绑定 CommandCode 真实 handler/分派，独有产品接线仍要验证；新 Key 不进文档；`revision`、`editorText`、`secretGrant`、`managementToken` 四例封旧响应，同会话续签保留进行中的读。 |
| `useAccountDiscovery.qwen.test.tsx:15,25,32,41,46` | `:15` 精确刷新 override 账户并保存真正目录来源及 workspace 绑定；`:25` 共享源但 workspace 不匹配时原子拒绝；`:32` 明确暂存目标只可配新 Key；`:41` 不拿现有 Key 为未保存编辑取证；`:46` `revision`、`editorText`、`secretGrant`、`managementToken` 分别封旧响应。 |
| `useAccountDiscovery.sensenova.test.tsx:15,26,35` | `:15` SenseNova 走专属 handler、正常暂存；`:26` 新 Key 不进文档；`:35` 五个实例：`["revision","r2",false]`、`["editorText", JSON.stringify({ ...doc, aliases: { changed: "manual" } }), false]`、`["secretGrant",null,false]`、`["managementToken","changed-manager",false]`、`["secretGrant","renewed-grant",true]`。前四封旧响应，最后只允许同会话续签。 |

## 记录 77

已只读审查 `apps/desktop/src/features/console/` 下，从 `useAccountDiscovery.test.tsx:15` 到 `zenmuxCatalog.test.tsx:38` 的 ASCII 顺序区间，共 51 个文件、230 处测试定义，其中 41 处 `it.each`，另有一处条件注册的私有样本测试。下表按定义和参数实例列出行为断言；函数体内的循环不计作独立注册。未改文件，未运行构建或测试。

**建议默认保留。** 有明确证据的调整候选仅两项：可合并重复 fixture 而不删产品实例；可移置一个与所在文件无关的通用编辑器用例。条件私有样本可保留，但未配置时不得计为通过。

### 目录发现、请求身份与草稿

| 文件 | 注册行、实例与合同 |
|---|---|
| `useAccountDiscovery.test.tsx` | `:15` 刷新按存储的 `credentialId`，只替换成功草稿；`:24` 失败保留文档并报 `offline`；`:32` 不同 revision 响应不得替换；`:40` 已有未保存编辑时不发请求；`:47` 自定义目录调用 `/v1/internal/gateway/console/account-discovery` 的独立只读操作，返回模型不写编辑文档。 |
| `useConsoleActionIdentity.test.ts` | `:14` `unmount`、`token`、`api` 各永久失效，旧请求既不当前也不可恢复；`:29` 仅紧邻的被撤销 grant 可恢复；`:41` 同一上下文只有最新操作有效；`:50` host 身份变化清除旧 `save` busy；`:58` grant 被直接换成另一个值不得恢复。 |
| `useConsoleController.archive-purge.test.tsx` | `:16` `success`、`failure` 均需在 purge 和路由刷新全程锁编辑，刷新后才解锁，期间没有配置提交。 |
| `useConsoleCredentialSelectors.test.ts` | `:7` 访问方式限定的账号选项不改源标签/ID；`:34` 单例遍历全部目录 provider，选项 ID 保留、显示名非空、源 JSON 不变；`:54` legacy ChatGPT 依协议元数据区分模式，不猜旧显示名。 |
| `useConsoleDraftPersistence.test.tsx` | `:8` 未授权期间零重试，重新授权后仅补发一次；`:39` 旧会话迟到结果既不挡新保存，也不发布路由或清掉新会话的 busy。 |
| `useConsoleEventSync.test.tsx` | `:9` SSE burst 合并，阻塞和隐藏时不刷新、恢复可见后追赶，清理时 abort；`:79` `subscribeToConsoleEvents` 缺失时不刷新；`:94` 已启动刷新因对话框不能发布，解锁后必须再追赶。 |
| `useConsoleProbeActions.test.ts` | `:46` 切 provider abort 原读并丢迟到结果；`:64` 卸载后凭据错误不恢复权限、不发布；`:78` 卸载后凭据成功不发布；`:92` 卸载后的旧凭据回调不发请求；`:101` `success`、`error` 两实例均不触发 provider 发布、错误、busy 或恢复；`:123` 卸载后旧 provider 回调不发请求；`:132` 手工 batch 只准入一次、卸载 abort 且不把 `Aborted` 当用户错误；`:151` StrictMode effect replay 两类 probe 仍可用；`:161` `token`、`api` 分别撤销后复原也不能复活 provider 结果；`:177` 两种复原同样不能恢复旧凭据错误；`:191` `credential`、`provider` 两类旧回调换身份后都不发请求。 |
| `useConsoleRouteData.test.ts` | `:22` fallback/event 共用一次读，发布前仍复查草稿安全；`:37` logout 丢旧快照并清 busy；`:52` 同 token 恢复也另起一读，以新结果为准；`:70` 卸载后队列不启动；`:80` 旧读取不能覆写已提交 revision；`:94` `null`、`"different-token"` 都立即清空已发布快照，唯后者进入新读 busy。 |
| `useConsoleRouteDraft.session-binding.test.tsx` | `:8` 失效材料不进渲染预览，真正 commit 路径抛 `目标地址`；恢复原目标再允许原补丁。`:25` 实测 `JSON.parse`/`JSON.stringify` spy 次数：结构化替换零 parse、一次 stringify；手输 parse 一次；后续渲染不重复 parse/stringify（`:56–73`）。 |
| `useConsoleStorageDraft.test.tsx` | `:19` 云连接结构和首条密码补丁原子生成，公开文档无密码；`:29` 无 grant 时既不能改连接结构也不能改秘密；`:37` 新目标不能继承第一份未提交密码；`:48` 原始 JSON 改地址也被最终提交拒绝，预览不显示旧秘密。 |

### 凭据编辑器

文件名前缀均为 `useCredentialDialogEditor.`。

| 文件后缀 | 注册行、实例与合同 |
|---|---|
| `agnes.test.tsx` | `:30` 独立 Agnes 目录及 Key 补丁，替换保持 `stable`，文档无 Key/`discovery_job`；`:45` 元数据编辑保留正在等 autosave 的 Agnes Key。 |
| `bedrock.test.tsx` | `:10` 一例内部跑 `bedrock_bearer`、`aws_sigv4`、`aws_sigv4_temporary`，各验证精确 `replace`/`clear` 补丁、路由、区域和 metadata Keep，公开文档不含材料；仅存在 `GATEWAY_BEDROCK_MATERIAL_FIXTURE_PATH` 才导出合成件（`:55–56`），并非后端实测。`:58` 旧通用单 Key 入口被拒绝，文档与 staged edits 都不部分落地。 |
| `commandcode.test.tsx` | `:30` 独立 Key 补丁、保留 ID 和手工模型；`:44` metadata Keep 保留未保存 Key；`:55` `x-cmd-zdr` Required 往返并可清除，不换 Key；`:69` `max_concurrent_requests` 写入、读回、清除；`:83` 对 `zzz-api` 调用通用 `updateExplicitCredential`，只改一账号并保持另一个手工限额及原文档（`:84–94`）。建议可移置 `:83` 到通用编辑器测试，行为保留；这例不依赖 CommandCode。 |
| `dim.test.tsx` | `:10` 普通编辑器写 `dim_catalog`，不误写 `model_catalog`，保留原 `dim_oauth`、稳定 ID 和 OAuth 秘密 Keep。 |
| `generic-key.test.tsx` | `:30` 基准 `openai_compatible` 账户的独立 Key 补丁及稳定替换；`:44` metadata Keep 保留未保存通用 Key。 |
| `kiro-key.test.tsx` | `:33` 捕获 `kiro-api-key`、目标和 `kiro_api_key` 绑定，公开文档无 Key/refresh/discovery/OAuth；`:41` metadata Keep 保留第一份 Key；`:49` 改产品或目标时严格拒绝、预览空；`:58` 专用 Key replacement 必须绑定，通用 API 不变；`:67` 重排按稳定双 ID，Clear 取代暂存 Key。 |
| `luma-agents.test.tsx` | `:32` 绑定 `lumalabs-api`、目标和 `bearer`，Key 仅进补丁；`:39` `null`、三个 adapter 均 `"auto"`，这两种管理 API 序列化均可保存。`:44` 八例原子拒绝：`adapter: "openai_compatible"`、`protocol_profile: "lumalabs"`、`protocol_family: "openai_chat"`、`headers.Cookie`、`extra_body.realmId`、`execution_mode: "browser_backed"`、`special_adapter: "none"`、`fingerprint_adapter: "session"`。`:50` Keep 保留，Clear 取代；`:58` 目标或产品变更严格拒绝、预览不泄材料；`:67` 重排按 ID、缺捕获绑定拒绝；`:75` 七个输入在暂存前原子拒绝：外部 URL、手工 `uni-unknown`、发现 `uni-1`、`wos-session=web`、`luma-api-two words`、`luma-api-`、`luma-api-` 加 4096 个 `x`。 |
| `minimax.test.tsx` | `:29` 以 `minimax-m-plan` 的独立实际 preset 验证 Key 补丁、模型和稳定替换；`:43` 未 autosave 前 metadata Keep 保留原 MiniMax Key。用例与通用版本结构相同，但 fixture 确实选择产品 preset（`minimax.test.tsx:9–14`、`generic-key.test.tsx:11–15`）。可合并共用 fixture，不建议删产品实例；`agnes`、`commandcode`、`sensenova` 同理保留各自入口。 |
| `product-session.test.tsx` | `:9` `false` 正常暂存 FreeBuff 元数据和独立补丁且无 `discovery_job`，`true` 重定向时文档和 edits 均不变；`:32` Grok 会话暂存在后续 metadata Keep 中保留且不进 JSON。 |
| `qwen.test.tsx` | `:30` 新账户不继承别人的 fetched 为手工；`:41` metadata Keep 保留原 staged Key 和 `qwenBinding`；`:58` 继承 parent 改靶不重新授权，严格拒绝、预览空；`:72` Clear 取代未提交 Key；`:83` Keep retarget 在文档/秘密变化前拒绝；`:93` 换 Key 撤销旧 fetched 证据，其他账户、共享模型/路由不被覆盖。 |
| `routingGroups.test.tsx` | `:36` 只改元数据保留显式及继承分组；`:45` 消失的分组拒绝，存在时只改显式指定项。 |
| `sap.test.tsx` | `:24` deployment ID 建号，Service Key 独立补丁、替换 ID 不变；`:40` metadata Keep 保留原 Key；`:51` `"{bad"`、`"{}"`、`synthetic.authentication.eu10` 换伪造域 `evil.authentication.eu10.evil`、`eu-central-1` 换 `us-east-1` 四例不暂存；`:61` X.509 混合认证/租户不匹配拒绝，正确证书私钥下发为受保护 Service Key 而非公开字段。 |
| `sensenova.test.tsx` | `:29` SenseNova 专属 preset 下测试独立 Key 补丁、模型与稳定替换；`:43` metadata Keep 不丢未提交 SenseNova Key。 |
| `vertex-express.test.tsx` | `:33` 五个显式坏 override 原子拒绝：空 `adapter`、`"openai_compatible"`、`protocol_profile: false`、`request_client_profile: "browser"`、`call_flow: false`。`:39` 捕获 Express 目标绑定，公开 JSON 无 Key/refresh/discovery；`:47` `null`、三个 adapter 均 `"auto"` 两实例可正常补丁；`:55` Keep 保留、Clear 取代；`:64` 产品/目标/flow/mode 改变时严格拒绝且预览空；`:73` 按稳定 ID 重排、无绑定拒绝；`:82` 外部 URL、`manualModelsText: "models/foo"`、`fetchedModelsText: "gemini-contract"`、`apiKeyValue: "two words"` 四例均不改草稿/材料。 |
| `vertex-oauth.test.tsx` | `:28` 元数据/手工模型不改变 OAuth 身份、嵌套描述符全为 Keep；`:41` 普通表单 `replace`（`"manual"`）、`clear`、外部 URL、`"models/full-path"`、fetched `"borrowed"` 五例拒绝且原子；`:46` 普通表单不能添加 Full Vertex 账户。 |
| `web-session.test.tsx` | `:10` 真实 editor owner 的精确三条补丁 `api_key`、`extra_body/sessionId`、`headers/Cookie`，公开文档无秘密/`discovery_job`；仅显式 opt-in 导出合成件（`:37–39`）。`:42` 私有 worker 样本 `it.skipIf(!process.env.GATEWAY_WEB_MATERIAL_INPUT_PATH)`，仅断言 token/Cookie/UA 存在且未过期，不证明对外可用；本轮未供样本、未运行。 |

### 凭据操作、探针与授权导入

| 文件 | 注册行、实例与合同 |
|---|---|
| `useCredentialPoolActions.test.ts` | `:29` `token`、`api`、`unmount`、`restore` 下迟到 purge 成功不刷新、不 toast；`:43` 卸载后迟到错误不发布；`:56` 旧 purge 不清新 busy；`:73` `token`、`unmount` 的旧回调均不执行；`:82` `prune`、`refill` 各对迟到错误不更新状态/刷新/toast；`:102` purge 完成不解锁进行中的 refill；`:122` 归档路径未保存时阻止 purge 并警告；`:132` purge 失败仍刷新，因为持久 barrier 可能已提交。 |
| `useCredentialProbeState.test.ts` | `:7` 三实例：`forbidden/current=true→not-required`，`console_secret_access_required/current=false→stale`，`console_secret_access_required/current=true→recovered`。只有第三个清 grant、开弹窗、升 generation、清 busy/result（`:29–41`）；前两个保留现态。 |
| `useCredentialPruneReview.test.ts` | `:19` 打开只预览，明确 apply 携带 `expectedRevision`、`previewDigest`、勾选 ID 且不自动重放；`:32` `token`、`api`、`unmount`、`close` 各丢迟到预览；`:46` 草稿脏或身份变动后旧 apply 禁用；`:58` 丢回执不盲重发、刷新不确定状态；`:69` preview 关闭或替换也废弃旧 apply；`:83` `token`、`api`、`unmount` 三例均去重待处理 apply，丢迟到回执、不刷新。 |
| `useCredentialTestRuns.test.ts` | `:11` `free`、`plus` 串行并保留每条响应；`:27` 关闭或授权失败都不准入第二 scope；`:44` 整轮截止后不准入下一目标，报 `本轮超时`。 |
| `useCursorImport.test.tsx` | `:31` 自动观察已保存浏览器会话，不二次 OAuth/保存，推理仍 `not_checked`；`:43` 手工 token 只入 POST，不随共享记录/GET；`:50` POST 丢响应按同 `attemptId` 查，且报错不回显私有 payload；`:62` 双挂载共享同步所有权；`:71` 卸载后成功、重挂只刷新一次；`:82` 已明确拒绝的迟到创建可清理；`:92` 五次读失败暂停但保留待处理记录；`:103` revision/权限变化不换原 `r1`；`:110` grant 续签仅 resume 原 attempt；`:123` 明确确认才释放不确定记录，不重 POST；`:132` 成功读取清除旧 unavailable 标志；`:141` 容量到限只回收 settled，保留未知/未通知项；`:152` 新的未知网络失败不能用旧 unavailable 标志放行。 |
| `useDimOAuth.test.tsx` | `:22` 保存前明确缺会话可释放，只允许用户另起；`:35` 已保存收据丢失仍保留防重；`:55` `["dim_login_capacity","dim_login_rejected"]`、`["dim_login_unavailable","console_revision_conflict"]` 均不清会话；`:67` ready 不自动保存，显式准入保存跨 revision 只一次；`:75` 等续 grant 的创建不重绑定；`:82` 续权仅重放捕获的 `complete`，receipt 不保存 callback 私料；`:91` 重开继续未知保存不重登/重导，最终只通知一次；`:100` 明确保存前身份拒绝不是已受理的不确定保存。 |
| `useFreebuffLogin.lifecycle.test.tsx` | `:21` 不接受 callback，主动批准查询串行；`:31` `starting`、`polling`、`ready`、`importing`、`failed`、`cancelled`、`expired`、`save_unconfirmed` 八例各拒绝主动 poll；`:36` 新 grant 只恢复捕获的主动 poll；`:45` revision 变化废弃待补权操作；`:52` 旧 GET 不覆盖主动 poll 的 ready；`:59` 已受理保存跨 revision 只读不重导；`:66` 五次失读暂停，恢复只 GET；`:72` `false` 未准入则释放会话/记录，`true` 已准入则保持记录、不确定及暂停，两者不报告已保存。 |
| `useGeminiCredentialImport.test.ts` | `:54` `unmount`、`token` 分别抑制旧 fallback toast/路由发布；`:67` microtask 前卸载不应用 draft fallback；`:77` 完成态只应用一次，持久化失败交正常保存；`:88` `aistudio-web`、`flowmusic-web`、`flow-web`、`stitch-web` 四类改目标各拒绝合并/提交；`:95` Flow Cookie 保存不编造生成路由；`:105` AI Studio 的 `foreign-preset`、`foreign-draft` 各在合并和保存前拒绝。 |
| `useGeminiManualAddSession.json.test.ts` | `:23` JSON/revision/grant 一次提交，不启浏览器轮询；`:34` 缺 `grant`、`revision` 各不提交；`:40` 两者任一变化各丢结果；`:50` `provider`、`family`、`draft`、`waiting`、`empty` 五类坏响应不应用、不 poll；`:63` 旧 grant 字符串恢复不复活旧请求；`:73` secret context 撤销后不发布迟到错误。 |
| `useGeminiManualAddSession.test.ts` | `:35` `close`、`unmount`、`token` 各丢迟到创建；`:49` 更早返回的请求不能替换较新的对话框；`:62` 关闭后不应用在途 refresh；`:74` 关闭后不报完成错误；`:89` 活跃 refresh 异常有可见错误，后台 promise 不抛出；`:99` 卸载清定时器；`:115` waiting 即使没变化仍轮询，成功后停止；`:139` 暂时失败可重试，无需改变 session 状态；`:157` 旧 pending refresh 不回退已完成；`:173` 手工完成在途暂停 poll、拒绝重复动作，完成后恢复。 |
| `useGrokOAuth.lifecycle.test.tsx` | `:24` 保存前会话被回收后只允许显式重登；`:36` 已保存回执丢失保持防重；`:59` 迟到创建按原 API/grant/revision 取消，不能发给新 owner；`:73` 身份变化清旧 login，使用旧 owner 的最新 grant；`:83` 等授权时 revision 变则撤销创建；`:92` 旧轮询不覆盖新 mutation；`:103` 卸载后保存回执续接只通知一次；`:118` 五次连续失败停止、显式恢复；`:126` 旧 import 响应不能复活已消费记录；`:141` grant 续后执行取消而非重放 pending import；`:151` 明确保存前拒绝在重开页面恢复到 ready，允许以后显式提交。 |
| `useKiroOAuth.lifecycle.test.tsx` | `:23` 预保存缺会话不自动建；`:35` 已接受保存跨重开且缺回执仍防重；`:55` `["kiro_login_capacity","kiro_login_rejected"]`、`["kiro_login_unavailable","console_revision_conflict"]` 各不误清会话；`:68` 拒绝 callback、显式设备 poll 串行；`:80` `registering`、`ready`、`failed`、`cancelled`、`expired` 五例不发 poll；`:86` 续 grant 只恢复捕获设备 poll；`:96` 旧 GET 不覆写显式 poll；`:105` revision 变化后继续读已受理保存而不重导；`:114` 连续 GET 有界，恢复不重发设备动作。 |
| `useManagedOAuth.unavailable.test.tsx` | `:22` 共享 hook 的确定缺失停止读、仅显式重开；`:29` 通用已受理的未知保存保留记录且不重复提交，重开及 resume 仍只读。保留：此处直接调 `useManagedOAuth` 并用独立策略 fixture（`:12–18`），与各产品包装层的接线覆盖不是同一入口。 |

### 运营数据、策略和尾部产品

| 文件 | 注册行、实例与合同 |
|---|---|
| `useModelPoolEditor.test.ts` | `:7` `__proto__`、`constructor` 写为自有可序列化键，不改原型或源模型映射，也不误关窗。 |
| `useOperationsData.availability.test.tsx` | `:41` 服务器 SQLite dependency 解析保留；`:48` SQLite 有本地审计但不发 PostgreSQL-only 请求；`:72` 配置 PostgreSQL 时真实查询错误不得伪装成不支持；`:90` 能力源失败不猜支持，仍读本地审计。 |
| `useOperationsData.test.tsx` | `:24` 同事件清 draft/applied filters 后用默认条件重新请求；`:38` 跳到远页只返回目标范围，首屏连续数据不变；`:49` 主批尚未完成，请求面板已启动。 |
| `usePilotPolicyEditor.test.ts` | `:11` 新增类别保留旧类别字段/源值；`:39` provider 缺失时失败且不写 storage-path 草稿；`:55` profile 改写/清除不动池状态或凭据；`:72` 真实卡片及 ledger 往返 flow-only fingerprint；`:96` 同路径保留 camelCase；`:111` 专用会话 flow 拒绝 API 指纹编辑，不替换草稿。 |
| `useSiteHealthDraft.test.tsx` | `:49` 已授权监控 token 只进 secret patch；`:67` 授权前文档不变，过期丢秘密；`:92` raw-editor 改监控目标或认证后严格拒绝，预览无旧 token；`:113` `replace`、`clear` 两种 pending edit 均被显式 Keep 撤销，不能暗中应用。 |
| `useTestPlanResults.test.ts` | `:11` 展开报告不改聚合样本，重复展开是替换不是累加；`:25` provider 摘要或细节刷新失败不抹已有结果；`:46` 摘要与展开项自动刷新、不重叠 pending reads；`:70` 编辑暂停/disable 丢旧响应，恢复采新结果；`:84` 隐藏时不重排 timer，恢复可见重新读。 |
| `useTestPolicyEditor.test.ts` | `:6` 有效多目标只 commit 一次，混入无效目标不产生额外或部分写入。 |
| `vercelFreeCatalog.test.ts` | `:7` 默认零价格模型，不默认付费项；添加可计费路由保留既有 provider 优先级。`:23` 2 个零价格、19 个 Free Credit；`openai/gpt-5-mini`、`google/gemini-2.5-flash`、`moonshotai/kimi-k2.7-code` 只在 Credit，`openai/gpt-5.4-mini` 不在；这些是体内断言、不是实例。`:33` 账户 tier 过滤模型，只影响 Vercel；`:43` duplicate 保留 monthly credit，Vercel 和 Kilo 受管 URL 都锁定。 |
| `vertexExpressModels.test.ts` | `:9` 允许 2048 字符单资源段，拒绝坏段，不改变通用模型语法；`:19` 账号测试计划与 mapping 都用 Express 规则，`models/foo` 不通过，`gemini-contract` 通过。 |
| `vertexOAuth.test.ts` | `:11` `global`、`us-central1`、`us`、`eu` 各导出规范 host/path 且不带 quota headers；`:17` 14 个目标拒绝实例：project 为 `""`、`"a/b"`、`"%2e"`、`"a?x"`、`" a"`、257 个 `x`；location 为 `""`、`"Global"`、`"-us"`、`"us-"`、`"us.invalid"`、53 个 `x`；quota_project 为 `""`、`"quota\r\nheader"`。`:22` 识别 typed OAuth，不猜 ID 或 legacy，拒绝外域/查询/非规范 host；`:30` 新授权从 base 导出，稳定 ID 重新授权保留 quota target，缺 ID/目标不匹配返回 `null`；`:36` Keep 和精确手工模型合法，不动材料；`:41` `replace`、`clear`、`apiKeyValue: "manual-token"`、外部 URL、`fetchedModelsText: "borrowed-model"`、`chatgptAccountId: "borrowed-account"` 六例禁止从元数据表单改材料；`:45` 通用入口不能增/改 Full Vertex，legacy 不变。 |
| `vertexOAuthAccess.test.ts` | `:23` `google-agent-platform`、`google-agent-platform-official-api`、`vertex-gemini`、`vertex-official-api` 各须 typed `vertex_user_oauth`，空 auth 与普通 OpenAI 不是 OAuth；`:31` `"console"` / `buildConsoleCatalog`、`"extracted"` / `buildRouteAccountCatalog` 两路径在卡片/表格均按身份查找、源不变；`:47` 普通账号 provider 选项也区分 Full OAuth、Express API、legacy API；`:61` `true` 同 revision 可叠加 active summary 身份，`false` 不可，均不写 draft。 |
| `zenmuxCatalog.test.tsx` | `:13` UI 选择 ZenMux 得到固定 `https://zenmux.ai/api/v1`，专用目录 Key 表单带 AbortSignal、不走通用模式；`:38` 空池无账户、模型和 route；Key 独立出补丁，目录添加后保留精确 `vendor/Exact`，OpenAI foreign source 拒绝。 |

本批与上一批的分界无重叠，末尾已抵 `zenmuxCatalog.test.tsx`；没有把私有样本、合成夹具导出或 hook/mock 断言记为真实产品联调。

## 记录 106

**历史基线与旧回执相差 58 例，涉及 11 个文件。其中 56 例在现行源码中仍存在，另 2 例已被当前工作树删除。** 基线共 480 文件／3196 注册实例；非 console 的 72 文件／424 实例均有逐例回执，没有更早的非 console 缺口。

以下为 10 个整文件缺口。路径均相对于 `apps/desktop/src/features/console/`；本轮已静态核对实际断言，未运行 Vitest。

| 文件及位置 | 实例 | 核对到的契约 |
|---|---:|---|
| `AccessWorkspacePrimitives.test.tsx:8–42` | 4 | 三种文案的复制成功、状态复位及失败提示。 |
| `AccioAuthorizationLink.test.tsx:6–17` | 12 | 两个允许的 Accio 登录地址保留状态参数；其余十个输入无链接且按钮禁用。 |
| `AccioOAuthPanel.test.tsx:29–107` | 19 | 显式登录参数、设备与端口边界、稳定 ID 重授权、续发 grant 时保留已提交回调、保存确认只触发一次、结果不明时防重复提交，以及仅明确拒绝才允许重试。 |
| `AgnesCatalogTemplate.test.tsx:19–78` | 4 | 空池不猜模型、不伪造实测；目录读取不调用生成；国际站校验；读取失败不保存 Key。 |
| `AiStudioWebCatalog.test.ts:5–18` | 1 | AI Studio Playground 与 Gemini Web／Canvas 独立；创建结果无 Key、无模型路由。 |
| `AnthropicCatalogTemplate.test.tsx:27–102` | 4 | 官方适配器锁定；仅目录发现；按指定账号更新且保留手工模型；拒绝非官方来源及失败回退。 |
| `AntigravityCatalog.test.ts:8–23` | 1 | 独立 OAuth 模板，执行器拥有指纹，不允许改为 `codex_cli`，不提前标记适配完成。 |
| `AntigravityOAuthPanel.test.tsx:7–37` | 6 | 专有导入 API、官方授权链接、取消请求；五个非法输入不渲染链接并报错。 |
| `AvailabilityHeatmap.test.tsx:7–30` | 3 | 服务商／账号单元格仅显示时间、调用数和成功率；英文提示一致，无数据时不编造时间。 |
| `AzureCatalogTemplate.test.tsx:16–43` | 2 | 保留 Azure 的认证和运行时归属；显式部署名不会将 Key 发往 OpenAI 目录或通用探测。 |

`vitest-baseline.json:10208–10215` 中的 `preserves the serving-account scope explanation (narrowed: false/true)` 没有旧回执。`git --no-optional-locks diff HEAD -- apps/desktop/src/features/console/WorkspaceEmptyStates.test.tsx` 证实当前工作树删除了对应的 `it.each([false, true])`。现行文件仅剩 `WorkspaceEmptyStates.test.tsx:9–27` 的 3 例，均由回执 `[58]` 覆盖；未找到那 2 例迁移到其他测试的证据。不应将它们计入现行漏审，也没有恢复删除。
