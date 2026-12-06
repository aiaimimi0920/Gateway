# node：用例断言索引

未标记改动的契约默认保留。这里记录静态审阅的实际断言和改进候选；最终采用的改动与运行状态见上一级台账。局部旧行号按审阅基线定位，不能据此认定候选已落盘或用例已在运行环境执行。

## 记录 2

已核对 `c4a385c5` 下匹配的 **5 个跟踪文件、41 个用例**，无剩余文件。只读，未修改、未构建。实际运行 `development-quality.test.mjs` 和 `security-ci-policy.test.mjs`，**16/16 通过**；另 25 个包含文件系统或浏览器池模拟夹具，仅静态核验。

### 可直接处理的问题

1. **锁定打包失败用例可能误绿。** `scripts/tests/locked-worker-dependencies.test.mjs:69–90,106–143` 多处只断言 `status !== 0`；`spawnSync` 超时或启动失败时 `status` 为 `null`，也会通过。统一断言 `result.error === undefined`、`result.signal === null`、`result.status === 1`，再匹配分支特定 `stderr`。`112–119` 标题将两个契约混在一起，实际 manifest 和 lock 同时改为 `^8.21.0`，只验证非精确版本；`121–127` 才验证 manifest/lock 分歧。保留两例并把前者改名。`106–110` 未放置开发祖先，也只验证缺失 peer；应改名，或增加已锁且实际安装但 `dev: true` 的 peer 作为另一个分支，明确 `productionGraph` 不接受它。`56–67` 声称排除 dev，但没安装 `dev-only`、也没断言目标不存在；补源包和目标 `ENOENT`。
2. **证据先于 release 拒绝的静态测试可误绿。** `scripts/tests/development-quality.test.mjs:87–98` 用 `indexOf(a) < indexOf(b)`，删掉上传步骤会得到 `-1 < 正数`。应先验证上传、拒绝步骤均存在，再比较所属 job 内的顺序；OSV SARIF 也同改。现行先后关系见 `.github/workflows/security.yml:112–122`、`.github/workflows/osv-scan.yml:68–90`。`wait-for-processing: true` 被该用例、`security-ci-policy.test.mjs:25` 重复断言；若集中 OSV 契约，可放到后者的 SARIF 身份用例（`:30–42`），并绑定上传步骤。
3. **容量生命周期用例没验证标题里的 LRU 排序。** `gemini-canvas-browser-pool.capacity-lifecycle.test.mjs:6–22` 只有一个 idle，只能证明忙项不被踢、idle 真正关闭；保留并改名，或将容量设为 `3`、增加另一个较新的 idle、断言它未关闭。纯选择算法用例已有两个 idle（`gemini-canvas-browser-pool-capacity.test.mjs:33–41`）。两层不宜整例合并：生命周期还验证注册表和 `browser.close()`（实现 `scripts/gemini-canvas-browser-pool-context.mjs:280–295,323–335`）。
4. **其他静态断言易受排版影响或比标题弱。** `security-ci-policy.test.mjs:144–153` 应按 ecosystem 对应校验目录和周频/上限，而不是全局搜索目录、数三段配置；缺失当前根的判断可按已跟踪依赖所有者补齐。`:57–64` 只看 lock，不执行 async TLS；保留依赖政策并改名，或单独测真实 async 证书路径（实现 `scripts/gemini-canvas-browser-pool-tls.mjs:89–91`）。`:44–55` 枚举三个 Cargo lock；建议复用同文件 `covered` 的 Cargo 子集，防新增 lock 遗漏。`:131–141` 的 Gitleaks 文件名逐字绑定 `8.24.3`，会因合法升级失败；若版本本身不是固定安全政策，验证明确版本下载、同一归档经过严格哈希校验和 `--redact=100`，而非固定旧版本。静态 `uses`/步骤匹配应限定 job/step，避免评论、旁路步骤或任意后缀满足断言。

### 逐例记录

下列文件均在 `scripts/tests/`；行号即用例位置。

- **`development-quality.test.mjs`（5）**：`:8` 产品门禁与 advisory 隔离，Linux/Windows 各自保留构建、nextest/smoke，前端失败传到覆盖汇总；保留，`Setup formatter` 的 pin 断言限定该 step，不扫整个后缀。`:41` 两条 Windows/release 路径 npm 审计，正式 release 格式门禁，Docker 两个严格默认；保留，Docker 分别绑定 desktop/scripts 的 stage 而非仅数两次，并区分 Dockerfile 默认与 `docker.yml:126,149` 的调用者覆写。`:56` 格式化差异、空 diff、执行/解析失败；保留，新增第二 formatter 和 git 各自失败的 stub，目前 `[1,2,127,null]` 全在第一个 formatter 提前终止，未覆盖实现 `scripts/development-quality.mjs:12–21` 后两个失败位置。`:66` 行数报告独立复扫、状态/字段不一致拒绝；保留，当前报告与 validator 共用 `summarizeRows`/`evaluateRows`，这里验证一致性不是算法正确性。`:87` 上传顺序和严格调用者门禁；保留并修上述误绿/重复断言。
- **`gemini-canvas-browser-pool-capacity.test.mjs`（5）**：`:12` 默认 `4`、下界 `1`、小数取整；保留，标题“safe hard limit”易误读为安全上界，`resources.mjs:6–11` 未限定上界。`:20` 纯函数验证留有一个空位与计入 pending 后拒绝 `429`；保留。`:33` 乱序输入排除更旧 busy 后选择最旧 idle；保留。`:43` 超容量时一次选足两个并排序；保留，不同于单个淘汰。`:54` 删普通内层 clone、拒删根和普通外部路径；保留，标题不应暗示已验证真实解析后的链接边界，`resources.mjs:41–58` 只做词法路径核对。
- **`gemini-canvas-browser-pool.capacity-lifecycle.test.mjs`（4）**：`:6` 保留 busy、注册成功新项、关闭淘汰项的 CDP 浏览器；改标题或扩 fixture，如上。`:24` 全忙拒绝不发起连接、不遗留 pending、不关闭旧项；保留。`:38` 连接未完成时已占容量，结算后 pending 清空；保留，与上一例中已就绪 busy 不同；可补同样的 `error.code`。`:60` TTL 只清过期且不忙，保留过期 busy 和未过期项；保留，与容量策略是独立触发器（`context.mjs:306–320`）。
- **`locked-worker-dependencies.test.mjs`（16）**：`:38` 四根包、排除根杂项、移除源树后二次导入；保留，二次导入验证隔离，不是重复。`:56` 实际覆盖嵌套闭包、回边与排除嵌套未锁包；补 dev 断言。`:69–81` 六个展开项均保留并改为精确退出/诊断：`missing`＝安装包缺失（`locked-worker-dependencies.mjs:20–22,67`）；`version`＝安装版本不一致（`:73`）；`dev`＝选中的生产边指向 dev 包（`:66`）；`unlocked`＝必需依赖不在 lock（`:62–64`）；`traversal`＝非法包名（`:8–11,31–32`）；`unresolved-worker-import`＝复制成功但 worker 不能解析依赖（`verify-browser-runtime.mjs:16–23`）。`:83` 源 scoped 祖先 junction，保留并匹配 `worker runtime contains a linked path`，避免测试只因被替换路径缺包而通过。`:93` 缺失可选安装包、缺失可选 peer、安装的必需 peer 加入闭包；保留。`:106` 缺必需 peer；保留、收窄标题或扩 fixture。`:112` 非精确顶层版本；保留、改名。`:121` manifest 和 lock 根分歧；保留。`:129` 目标祖先 junction 拒绝且外部未落文件；保留。`:138` 包内部递归遇链接拒绝；保留，标题宜写 `linked entries`，现 fixture 是目录 junction，不是文件链接。`:146` 无 worker 依赖的精简 fixture 可跳过；保留，可补无目标 `node_modules` 断言，锁定 `packageLockedWorkerDependencies(...):118` 的早退。
- **`security-ci-policy.test.mjs`（11）**：`:16` OSV 锁覆盖集合与扫描参数/失败语义；保留，专点 `go.mod` 也是防止将 `go.mod` 从两套文件筛选同时删掉，不宜仅因集合断言就删。`:30` workflow revision 的 scanner、输入 ref 的目标、仅 standalone SARIF 与完整报告；保留，绑定步骤字段替代紧邻文本/完整表达式的排版依赖。`:44` `spin` 撤回版本防回退；保留、从 `covered` 取 Cargo 锁。`:57` selfsigned 主版本/锁一致及排除 node-forge；保留、改标题或补运行契约。`:66` Rust/JS Tauri API/CLI 精确锁定且 major/minor 一致；保留，允许各自 patch 变动。`:84` Security/CodeQL action SHA 和四类事件；保留，收窄到 `on`/`uses`，OSV SHA 已在另一用例覆盖。`:98` CodeQL 只读 plan、输出喂矩阵、查询与报告类别；保留，实装 `.github/workflows/codeql.yml:16–29,32–34,47–64`。`:111` 语言级队列和只取消 PR、禁止全局并发队列；保留，实装 `codeql.yml:35–38`。`:116` Job 写权限和超时；保留，标题若意在所有 local jobs，现漏 CodeQL plan、security secrets、OSV，应补或缩标题（`codeql.yml:19,42–46`、`security.yml:45,73–85`、`osv-scan.yml:23–27`）。`:131` secret scanner 脱敏、只读、完整历史、验证下载及严格 gate；保留，替换固定文件名断言。`:144` Dependabot 的生态、目录、周频和有界 PR；保留、按 ecosystem 断言，工作流自检接线属另一条独立契约（`security.yml:64`）。

未发现应直接删除的整例。确认有交叉的部分是 OSV 的同一条 `wait-for-processing` 断言；Gemini 两层分别覆盖选择纯函数和资源生命周期，不是整例重复。

## 记录 9

本分片已查完：`scripts/tests/security*.test.mjs` 跳过上轮的 `security-ci-policy.test.mjs` 后，只有 **3 个文件、30 个顶层用例**，无剩余。Node 实跑 **28 通过、0 失败、2 跳过**；跳过的是 Windows 未配置 `GATEWAY_TEST_BASH` 时的两个 Bash 测试。无源码修改、无构建、无真实扫描或发布操作。

### 建议优先修正

- **归档负向场景互相污染。** `security-release-gates.test.mjs:274–281` 先破坏 Docker 回执，再破坏 Windows 归档，却没恢复 Docker 回执。现在 Windows 先验所以通过（`.github/workflows/release-tag.yml:272–282`）；两项合法调换顺序就会导致第二场景先报 Docker。每个负例用独立夹具或恢复基线，再断言独立错误。
- **扫描器退出码测试中有一项不会到达目标分支。** `security-report.test.mjs:88–94` 的 `status: 127` stub 填的是干净报告；即使不检查无效退出码，也可因为干净报告与退出码不一致而抛错。纯 `validateExit` 已直接覆盖非法退出；集成测试应分别用有效报告+指定执行错误，并匹配 `Tool could not complete`、`Scanner reported an execution error`、缺文件、坏 JSON 等预期失败。`:85–86` 另建议断言失败没有写入新 `status.json`。
- **依赖审阅的真实图证明未被测试。** `security-release-triage.test.mjs:50–73` 正反路径注入 `proveGraph`；传错扫描根那一项在匹配不到 lock 时就返回，实际也不调用 `graphMatches`（`scripts/security-release-triage.mjs:89–93`）。保留规则单测；若要覆盖确认过的图证明，单独隔离测试 `graphMatches` 的现有文件摘要与配置限制（同文件 `:52–70`），使用仓库夹具，不执行 Cargo。
- **多处门禁静态断言重复，但不能把两种证据当成等价。** `security-release-gates.test.mjs:65–73` 已覆盖所有 workflow `uses`，与上轮 `security-ci-policy.test.mjs:84–96` 的 Security/CodeQL SHA 断言和 `development-quality.test.mjs:98` 的 OSV SHA 断言重合。建议在全量用例保留 SHA，其他用例保留各自触发器与步骤接线。Windows build exact guard 在 `:87,140,187` 反复调用；Docker exact guard 在 `:96,344,372` 重复，`enforce_findings` 也重复。可各自集中一处；保留负向合同自校验和可读的真假表，但后者仅模拟选定表达式，**不**证明 GitHub Actions 的语义与事件路径。Windows 真假表 `:196` 的四种 `ref` 完全未参与表达式，去掉这个无意义维度；引用限制已有单独用例。
- **有几个标题超出实际断言。** `security-release-gates.test.mjs:157–169` 验证隐藏文件白名单及上传范围，没验证这些文件入校验清单；改标题，或单独核对校验清单覆盖。`security-report.test.mjs:133–149` 直接传 `"strict"`，没走 CLI 默认（`scripts/npm-audit.mjs:27–32`），改标题为显式 strict/advisory，或用隔离 stub 验证无 mode 的 CLI 默认。该用例两次共用 `report.json`，末尾文件内容只能证明第二次写入；分别使用报告路径并分别检查。

### 逐例记录

行号均相对于 `scripts/tests/` 中所列文件。

**`security-release-gates.test.mjs`（20）**

| 行 | 目的和结论 |
|---|---|
| `37` | Reusable Security 的输入 ref、解析步骤及输出 SHA 接线；保留。对应 `.github/workflows/security.yml:48–60`。 |
| `49` | 依赖扫描 ref、Gitleaks 目标 SHA 均取 policy 输出；扫描脚本不从目标 ref checkout；保留，与 `:37` 的输出定义相邻但不重复。 |
| `61` | 声称分离 standalone/caller 并发组，实际上只查一段前缀；保留政策，绑定实际 `concurrency.group` 字段，标题避免暗示已执行 GitHub 调度验证（`security.yml:34–36`）。 |
| `65` | 全仓工作流外部 `uses` 提交 SHA 静态政策；保留为唯一全局所有者，明确本地 action 和 `docker://` 被排除。 |
| `75` Windows | gate 的权限、依赖、扫描 SHA 与 event SHA 校对在 checkout 前；保留，exact guard 去重。对应 `build-windows.yml:54–60`。 |
| `75` tag release | 连同 `verify_source` 门禁、严格 findings、扫描 SHA 与 release event SHA、保留 checkout 隔离；保留。对应 `release-tag.yml:89–93`。 |
| `75` Docker | 以扫描 SHA checkout，PR 只 advisory；保留，发布策略契约已重复断言 findings 和 exact guard。 |
| `109` | `test`/`release` 都以指定 `RUST_MIN_STACK` 跑完整 workspace nextest，且覆写只用于测试；保留（`build-windows.yml:206`、`release-tag.yml:182`）。 |
| `117` | Windows main PR 无过滤、默认 `scan_only`、Security 始终跑但严格 findings 仅用于显式构建 dispatch；保留。整个 workflow 的一级缩进键数组严格等序（`:124–125`），与验收无关的排序/新增合法字段会误红；按 `on` 和 `jobs` 分段校验。 |
| `133` | 包装要依赖同 revision/attempt 的 build+test、按 artifact ID 拉取、验证完才上传；保留（`build-windows.yml:228–252`）。目前测试只匹配 `$sha -cne ...`，还应绑定扫描/构建/测试三个 SHA 确实输入检查。 |
| `157` | 候选包白名单、阻断 reparse points、仅 Windows 上传开 hidden files；保留，改标题或补校验清单覆盖。 |
| `172` | 对 guard 静态检测器做负向自校验；保留，mutations 用具名场景、先断言实际发生变更再检查拒绝。 |
| `185` | Windows guard 的结果、就绪、事件、输入类型真假表；保留可读证据，去掉无效 ref 维度；不是平台执行。 |
| `211` | 只有 verified event 走 tag 发布，发布边界隔离写权限并复核 tag 指向；保留。末尾 Windows/Docker 的 `github.sha` 建议移到各自 caller 用例。对应 `release-tag.yml:288–321`。 |
| `242` | Bash 真实验证两种回执、文件名和损坏字节；保留，隔离两种负例，本机未跑。 |
| `284` | Bash 加 mock `gh` 校验 tag、main 祖先关系、API 失败与 rehearsal 分支；保留，本机未跑。成功分支只看 `mode`（`:333`），可补 `version` 精确值及失败不产出成功输出。 |
| `353` | Docker publish 允许事件/ref、严格 npm 审计及 PR 模式；保留，现用两处 `if` 和一处 `push: true` 的全局计数（`:338–340`），应查具体登录/发布步骤，不以计数代替对应关系（`.github/workflows/docker.yml:99,138–149`）。 |
| `357` | Docker policy 检测器的多个负向合同校验；保留，具名并逐项确认 mutation 生效。 |
| `370` | Docker job 是否能进验证：扫描必须成功，且只有 PR 可忽略 findings；保留并收窄标题。它没有运行 publish step 的事件/ref 判定，只计算 `docker` job guard。 |
| `384` | reusable policy 运行 coverage/publication 合同；保留，改成按命令参数分别验证，避免仅因两个文件换序或中间插入另一个必测文件误红。实装 `security.yml:64`。 |

**`security-release-triage.test.mjs`（3）**

| 行 | 目的和结论 |
|---|---|
| `16` | 历史审阅按 commit/path/rule/line 和精确次数聚合；不删原报告、不接受重复决定或多位置合并；保留（`security-release-triage.mjs:9–36`）。 |
| `30` | 确认默认生产历史表的真实 `routes.yaml:21` 记录只匹配其 commit/line；保留，和 `:16` 注入策略不同。表变化时明确这是登记项烟测，不泛称审阅算法重复。 |
| `50` | `RUSTSEC-2026-0543` 仅符合锁文件、版本/信息类特征、有效期和证明时计入；保留，给每个 mutation 命名，并分开覆盖真实图证明。 |

**`security-report.test.mjs`（7）**

| 行 | 目的和结论 |
|---|---|
| `29` | 干净/有发现/同组多 occurrence 的有效 OSV 输入；保留。测试的直接输出是计数，不决定开发 workflow 成败（`security-report.mjs:77–80`），可收窄标题。 |
| `39` | 报告不全、字段坏、被抑制、JSON/SARIF 分歧和非法退出均拒绝；保留，给 mutation 命名并校验主要预期诊断，方便定位。 |
| `62` | 同 advisory 的两包版本不能用一个版本重复充数，改成各版本各一条后成功；保留，这是比一般计数一致更强的契约（`security-report.mjs:65–77`）。 |
| `73` | runner 执行、产物、新目录和状态报告；保留并区分失败阶段。OSV 分支与 `runCommand` 分别在 `security-scan.mjs:15–26,48–61`。 |
| `98` | Gitleaks 发现状态 `2`、拒绝未脱敏 snippet、输出去掉元数据、干净状态；保留，可另断言保留 commit/rule/location 以支撑后续审阅（`security-report.mjs:83–100`）。 |
| `121` | npm 高危触发失败、低危仍计数、拒绝执行/API/报告错误；保留。末尾直接 `runCommand` 的 `ENOENT` 与 `:93–94` 同一路径，建议归入 runner 用例，保留一处。 |
| `133` | npm runner 显式 strict/advisory 的出码及证据持久化，两模式下执行失败都不能降级；保留并修默认标题/共享文件。对应 `npm-audit.mjs:8–24`。 |

未发现应直接删除的整个用例；重复主要是相同 SHA / exact guard 断言，以及一个不参与计算的真假表维度。

## 记录 13

基线 `c4a385c5`。按文件名字节序完成 `gemini-canvas-browser-pool-body.test.mjs` 至 `gemini-canvas-browser-pool.auth-checkpoint.test.mjs`：**本轮新增审阅 79 个顶层用例，10 个文件**；区间内 `-capacity.test.mjs` 的 5 个用例已在首轮逐例覆盖，没有重复计入。`capacity-lifecycle` 按要求排除，也是该路径范围内唯一报告有工作树修改的文件。**下一轮从 `gemini-canvas-browser-pool.bootstrap-polling.test.mjs` 开始**，其后直到最后一个 `gemini-canvas*.test.mjs` 的文件未审。未运行用例、未修改文件、未调用外部服务。

**用例计数**：没有 `t.test` 嵌套子用例；有三个循环注册顶层用例，分别展开在 action-contract `:60`（request/response）、app-auth `:13`（button/input）、app-navigation `:25`（query/config）。其余单个 `test` 内的循环是参数场景，不另计。以下行号针对基线；**未特别注明的用例建议保留**。

### 响应体与动作契约

**`scripts/tests/gemini-canvas-browser-pool-body.test.mjs`（10；实现 `scripts/gemini-canvas-browser-pool-body.mjs:51–151`）**

- `:16` 文本上限为正且低于二进制，超过文本上限为 `413`。`"é"` 当前只验证能返回原值；补微型字节阈值（允许 2 字节、拒绝 1 字节），标题中的“finite”应对应 `Number.isFinite`。
- `:26` Playwright 声明超限时拒绝，且两个 native reader 都不经过；与流式实际超限不同。
- `:50` Playwright GET 长度未知时拒绝 `502`，两种 whole-body reader 都不得调用。
- `:72` HEAD 可携带 representation length，但不读取 body，返回空字节。
- `:84` `Content-Length: 0` 不掩盖真实正文，文本/二进制恰好达限可过。当前真实正文超限仅断言文本；可补二进制 reader 的同类断言。
- `:104` 未知长度的流在上限内完整消费，释放锁、不取消、不走 whole-body。
- `:122` 流累计超限即取消、释放锁、停止读后续块，不 fallback。
- `:144` fetch legacy 无流且未知长度，在 `arrayBuffer()` 前拒绝。不同于 Playwright reader。
- `:153` fetch legacy 声明达限可读，声明超限不能调用 `arrayBuffer()`；可补声明合规但实际超限的独立断言。
- `:174` 无可测长度的字节输入报 `TypeError`。

**`scripts/tests/gemini-canvas-browser-pool.action-contract.test.mjs`（9；实现 `scripts/gemini-canvas-browser-pool-action.mjs:3–87`）**

- `:10` 缺省、空白、普通文本都不给 action 契约。
- `:16` 后续快照仅补空字段，不覆盖先前 usable 值，不改无关字段；空参与者不报错。
- `:25` 行分隔的对象 payload 保留且剥离尾逗号。
- `:31` 双重引用/转义 action input 仍能提取 prompt/aspect。
- `:38` 引号风格、别名优先级由调用者决定，保留 trim/空输入语义。
- `:45` 数值保留小数，先看首选别名，接受零、拒绝当前不支持的负数/非法输入。
- `:53` 播放器 `已播 / 总时长` 拿总时长并换算整分钟，普通文本及单时间不误判。
- `:60 [request]` request 捕获把 action、prompt、duration、aspect 等接入 invoke contract，停止后清空监听器。
- `:60 [response]` response 正文捕获接入同一 contract，覆盖不同生产入口及清理，非 request 重复。

### App 恢复、导航和 bridge

**`scripts/tests/gemini-canvas-browser-pool.app-auth.test.mjs`（8；实现 `scripts/gemini-canvas-browser-pool-app.mjs:102,313` 以下）**

- `:5` ready 页面不触发 consent 操作，不等待且保留正文。
- `:13 [button]` 真实按钮可拒绝 consent、进入 ready app，单次等待。
- `:13 [input]` input 形式也可进入 ready app；和 button 场景互补，但当前只测最终 DOM/等待，未证明分别经过标题所称 locator/DOM fallback；改标题按控制形态表述，或观测实际调用路径。
- `:25` 无法关闭 consent 时返回 `409`、固定 code、有界诊断（130 项截到 120）及 fixture 启动态来源。
- `:39` cookie 恢复只写一次，随后导航至 ready 文档，浏览器隔离存储确实有值。
- `:51` 已尝试恢复后禁止重写/重载，等待保持有界，报 auth-required `401`。
- `:62` grace 中异步出现 prompt-ready 界面则成功，无重载。
- `:71` grace 中跳登录站时及时返回 auth-redirect `401`；不同于首次导航产生的跳转。

**`scripts/tests/gemini-canvas-browser-pool.app-navigation.test.mjs`（7；`app.mjs:71–102` 及 `ensureAppPage`）**

- `:5` 已关闭页面在任何导航前拒绝且返回专属错误。
- `:12` 同源同 path 容忍尾斜杠/query 差异，保留草稿、不导航。
- `:25 [query]` share 页的显式 `authuser` 优先于配置账户，导航至正确 app 槽。
- `:25 [config]` 空白页无账户线索时选配置槽，对应另一条优先级分支。
- `:33` 仅显式请求复用时保留已打开会话的草稿，默认回 app。
- `:44` 初次 app document 导航实际跟随 fixture 重定向，记录两站的路径并报 `401`。
- `:53` attached CDP 可发现存活就绪页并排除 signed-out 页，非 attached 返回 `null`。已关闭页通常不再出现在真实 `context.pages()`；若标题要明确验证实现过滤 closed 候选，应用 mock 证明确实枚举到了 closed 对象，否则收窄标题。

**`scripts/tests/gemini-canvas-browser-pool.auth-bridge.test.mjs`（8；实现 `scripts/gemini-canvas-browser-pool-auth-bridge.mjs:1`）**

- `:33` 区分原始槽字符串和规范化 slot，保留已有 `chrome` 属性，init/evaluate 顺序以及监听器数量。
- `:45` DOM-ready 与重装只保留第一份桥和监听器，不用第二次 slot 覆盖。
- `:62` init 注册失败仍尝试当前页面，evaluate 也失败则返回规范化空安装状态。
- `:73` socket 转换只作用于预期的本地端点；保留 query、protocol、prototype/static 信息。
- `:88` 回复准确投递给 source 且保留 origin；失败走有限诊断。
- `:104` 文本预览和历史有界，不序列化循环对象；历史冻结也不抛。
- `:120` 无关文档不改 `chrome` 也不注册监听器。
- `:127` 真实本地 Chromium 离线 reload 执行已注册 init script，实际完成消息往返；与 VM 测试不同。三组 browser fixture 的跳过、拦截配置见 `scripts/tests/gemini-canvas-browser-pool.app-fixtures.mjs:12,26–32`，不等于真实 Gemini 联调。

### Checkpoint 分层

**`scripts/tests/gemini-canvas-browser-pool.auth-checkpoint-admission.test.mjs`（3；实现 `scripts/gemini-canvas-browser-pool-auth-checkpoint.mjs:39`，context 创建链 `gemini-canvas-browser-pool-context.mjs:235–276`）**

- `:16` 启用后缺密钥须在启动浏览器前拒绝，无遗留初始化登记。
- `:25` 本地目录配置非法也要在启动前失败；可补同样的初始化登记清理检查。
- `:33` 显式 disabled 不受无效 key 影响，仍走旧的 seed-only 启动。

**`scripts/tests/gemini-canvas-browser-pool.auth-checkpoint-codec.test.mjs`（5；实现 `scripts/gemini-canvas-browser-pool-auth-checkpoint-codec.mjs:13–55`）**

- `:9` 加密往返涵盖 cookies、localStorage、IndexedDB，revision 对应，字节中无哨兵明文；同输入两次密文不同。
- `:21` 密文篡改、错误 key、绑定不符、截断都报固定、无敏感值的错误。
- `:32` 无效存储结构与超限输入密文拒绝；与远端读取尺寸控制不同。
- `:38` 墓碑经加密解密，blocked 为真且状态为 `null`。
- `:45` 超时回拒并 abort owner，后续调用仍可完成。标题“clears the deadline”未直接验证成功或失败后清除定时器：成功后继续快进并确认其 signal 不被 abort，或观测 `clearTimeout`。

**`scripts/tests/gemini-canvas-browser-pool.auth-checkpoint-local.test.mjs`（7；实现 `scripts/gemini-canvas-browser-pool-auth-checkpoint-local.mjs:29,41`）**

- `:10` 两个独立进程同 revision 竞争，恰一赢家，另一个 CAS 冲突，优于同进程 mock。
- `:23` 原 writer 退出后，新进程实际读取已提交状态。
- `:36` 事务写后强杀、未提交内容回滚，后来者仍能写，seed 不改。
- `:57` DB 密文损坏在下一次业务前拒绝，错误不含哨兵原文；不同于 codec 只测解密。
- `:69` 轮换 key 改 namespace，用原始 seed。若保留标题“instead of rewriting old records”，应恢复原 key 再读原记录，证明旧内容未改。
- `:79` 失败旧 lease 无权 tombstone 期间由另一 writer 提交的新状态。
- `:91` 达容量后拒绝新记录、新 token 不存在、seed 原样。标题“without evicting active credentials”未核实原 1024 个记录仍在；补比较写前写后现有行键和内容的摘要。当前填的是占位行，也不宜称其为可用凭据。

**`scripts/tests/gemini-canvas-browser-pool.auth-checkpoint-s3.test.mjs`（9；实现 `scripts/gemini-canvas-browser-pool-auth-checkpoint-s3.mjs:28,42`）**

- `:9` 专用对象路径、创建/更新条件头、密文 bytes、二进制 `content-type` 和往返；路径断言只有前缀匹配，可改为核对 pathname 的完整对象名称。
- `:25` stale-create 和 stale-update 都不重试、不覆盖 winner，四次 PUT 可观测。
- `:37` 保存失败只尝试一次，关闭资源且脱敏；此处直接调用 settle，无业务回调可重试，建议把标题收窄为 writeback 行为，“业务成功不重试”由 dispatcher 集成测试负责。
- `:53` 缺 ETag、重定向及拒绝/服务错误不复用 stale checkpoint，也不追加请求。当前 `200` 无 ETag 同时返回无效密文；若走到 codec 也可能得到同一前缀错误。用先前已保存的有效密文模拟该响应，并断言分支精确错误；给各 status 带标签。
- `:71` 篡改密文和超限声明分别拒绝。超限 mock 同时声明了大长度却立即结束，若失败来自传输异常也可能误绿；建议用 SDK response stub 的 `ContentLength` 和 body 读取计数验证确实在读取前拒绝，将 `:127` 保留为实际流累计分支。
- `:84` tombstone 阻止原 seed，新的 seed fingerprint 和新 prefix 不继承此阻断。
- `:94` 本地先拒绝非法 prefix 或不允许的明文 endpoint。当前 `f.calls.length === 0` 只观测 fixture 服务器，不证明 SDK 未尝试其他地址；补 `S3Client.prototype.send` 零调用，更适合离线单测。
- `:106` deadline 把 abort signal 传至 SDK，且销毁 scoped client。
- `:127` 无尺寸预判的流实际超限，销毁 body。当前 17 块正好在最后一块触发，不能证明不继续迭代；若要验证早停，可增尾块与迭代计数。

**`scripts/tests/gemini-canvas-browser-pool.auth-checkpoint.test.mjs`（13；实现 `scripts/gemini-canvas-browser-pool-auth-checkpoint.mjs:39–`，外层 settle 接线 `scripts/gemini-canvas-browser-pool-dispatcher.mjs:237`）**

- `:8` 成功业务后输出已轮换 auth，重建 context 恢复它、seed 不改、仅一次导出，DB 文件不含哨兵。
- `:20` unchanged checkpoint 复用 idle context，外部 CAS 更新后重建并关闭旧 context/browser。
- `:35` 重新导入 JSON 和其他账户走各自 seed，无法继承旧 checkpoint。
- `:46` stale save 冲突时保存成功业务结果且只执行一次，关闭 stale entry 并恢复 winner。
- `:60` 401 对租用 revision 写墓碑，后续操作在 admission 前拒绝，新 seed 恢复；不同于 local `:79` 的失效写冲突。
- `:74` 捕获 checkpoint 完成前持续持有 busy lease，重叠调用 429，之后释放且仅执行业务一次。
- `:89` capture 异常不替换业务成功结果，释放上下文、日志不含密料。与 S3 `:37` 的远端 PUT 失败是不同阶段。
- `:98` 业务非 auth 异常和成功但无 auth cookie 均不导出；可在两个路径结束后分别断言次数，避免定位模糊。
- `:108` `null` 和 `profile_dir` 直接返回 `null`，key 甚至可无效。测试仅证明 loader 的两种入参短路，不验证 CDP dispatcher 是否实际传入 `null`；缩标题或补 owner 集成场景。
- `:116` 所列 `bootstrap_program/text/tts/debug/image` 加嵌套 fetch 各可导出，数量等于业务次数。“all successful operation branches”应限定为所列分支或按实际 dispatch 分支表补齐，当前不能据此声称所有媒体路径实测。
- `:127` proxied `401` 回复语义保持原样，仍写墓碑且关闭，重试不可复用。
- `:137` proxied `503` 不记录成功状态且 token 为空；可补对 `503` 内层回复的原样断言，与 `:127` 对称。
- `:145` capture 超时后已有业务仍成功、lease 释放，迟到完成不能写入 checkpoint。可改用可观测的保存调用计数/同步点，避免两次 `Promise.resolve()` 仅覆盖部分晚到调度。

**没有建议直接删除的整例。** 有意重叠多是不同边界：两种 reader、VM 对真实离线 Chromium、codec 对本地/远端存储、远端存储对 dispatcher，以及本地进程 CAS 对远端条件写。不应为去重抹掉这些证据。

## 记录 16

基线 `c4a385c5`。本批完成 **80 个注册用例、4 个完整文件**，从 `gemini-canvas-browser-pool.bootstrap-polling.test.mjs` 到 `gemini-canvas-browser-pool.composer-single-submit.test.mjs`。下一批从 **`gemini-canvas-browser-pool.composer.test.mjs`** 开始；该文件有 11 例，加进来会超过 85，未计入。已排除 `capacity-lifecycle` 和前批已审项。只做静态审阅，未运行测试、未修改文件、未调用外部服务。

以下文件均在 `scripts/tests/`；行号指顶层 `test` 注册处。循环展开逐项列出，没有 `t.test` 嵌套用例。未特别注明的用例建议保留。

### `gemini-canvas-browser-pool.bootstrap-polling.test.mjs`（25）

生产 owner：`scripts/gemini-canvas-browser-pool-bootstrap-polling.mjs:9–66`。它用 1800 ms 采样，在每轮开始检查 deadline；当前合同不是严格截断在 deadline 毫秒。

| 基线行 | 合同及建议 |
|---|---|
| `58` | 等待、采集、合并后才读 handle 和 invoke；参数与快照身份也核对。保留。 |
| `77 [0]` | 零预算返回初始快照，不触发依赖。 |
| `77 [-1]` | 已过期预算返回初始快照，不触发依赖。与 `:175` 行为重合，见下。 |
| `77 [NaN]` | 不可比较预算不进入循环。 |
| `85 [transportKind]` | 有具体 handle 加 transport kind，discovery 首轮退出。 |
| `85 [actionName]` | 有具体 handle 加 action，discovery 首轮退出。 |
| `85 [uiState]` | 有具体 handle 加 UI 状态，discovery 首轮退出。三例分别锁住独立条件。 |
| `93` | 没有具体 handle 时 transport hints 不足以退出，下一次出现 handle 才接受。 |
| `102` | handle 有、invoke/transport 证据缺失，discovery 返回最后的采样。标题可明确是轮询截止，不暗示严格 wall-clock 截止。 |
| `111 [text]` | 文本普通模式有 handle 即可，不依赖媒体进度/hints。 |
| `111 [image]` | 图像同样独立于媒体进度；与文本是不同允许项。 |
| `119` | 音乐 transport hints 可跳过稳定窗。 |
| `125` | 视频的具体 invoke 进度立即可接受。 |
| `131` | 音乐明确 player-ready 时可跳过稳定窗。 |
| `137` | 音乐生成进度从首次接受开始累计 12 秒；采样离散导致实际退出晚于最低门槛。 |
| `144` | 进度暂时消失并恢复，不重置首个进度时间。 |
| `151` | 无可信媒体进度时，用首次具体 handle 的独立 15 秒回退窗；handle 间断不重置。 |
| `159` | 总轮询预算短于音乐稳定窗时，由总预算停止后续轮询；标题宜写“不会等待完整稳定窗”，测试实际允许一个采样越过 deadline。 |
| `167 [wait]` | 等待失败原样传播，未继续采集。 |
| `167 [snapshot]` | 采集失败原样传播，未继续合并。 |
| `167 [merge]` | 合并失败原样传播，未继续构建 handle。 |
| `167 [handle]` | 构建 handle 失败原样传播，未继续判进度。 |
| `167 [progress]` | 判定进度失败原样传播，未继续判 hints。 |
| `167 [transport]` | hints 判定失败原样传播，不开启第二轮。 |
| `175` | 真实工厂闭包的过期预算回传。行为与 `:77 [-1]` 相同，但当前是唯一直接调用工厂结果而非 VM 重绑函数的用例；建议改成直接工厂的**单轮成功**路径，使用依赖注入和可控时钟，真正覆盖依赖接线。 |

### `gemini-canvas-browser-pool.bootstrap.test.mjs`（28）

生产 owner：`scripts/gemini-canvas-browser-pool-bootstrap-execution.mjs:73–158,162–347`；最终媒体探测与缺失 handle 响应属于 `scripts/gemini-canvas-browser-pool-bootstrap-result.mjs:80–119`。夹具用 VM 执行生产函数并注入依赖（`bootstrap-fixtures.mjs:103–107`），不是浏览器联调。

| 基线行 | 合同及建议 |
|---|---|
| `40` | 直达程序页依次合并快照、保留首份 action、聚合 response IDs，discovery 不发送也不切模式。 |
| `56` | share popup 接管同一累计状态，旧捕获停止、启动 popup 捕获后关旧页，最后释放新捕获。 |
| `70` | 后续快照分别补 action 与 input，首次 action 不被再覆盖，合并发生在 invoke 构建前。 |
| `89` | proxy materialization 重试保留 before 快照的既定引用和顺序，不新建会话、切模式或提交。 |
| `103 [1]` | preview bridge 事件不足时执行 stamp，使用其后快照，不切换到另一页面或声明直接启动。 |
| `103 [2]` | 已有足够 bridge 事件时不 stamp，以 preview 快照结束。两例说明**可观测编排**，标题“markup inert”比断言强；建议改标题，或明确观测没有将捕获的 HTML 当作页面内容执行。 |
| `120` | 音乐风格、播放、下载各采样都进入合并，下载出现目标后更新返回合同。 |
| `132` | 播放已经揭示目标时不尝试下载，独立于上一例的 fallback。 |
| `143 [resolve]` | popup 捕获仍存活直到最终探测成功，迟到采集事件纳入返回，之后只清一次。 |
| `143 [reject]` | popup 捕获等待探测拒绝且原样传播错误，之后只清一次。两个 deferred 用例都建议等“已进入探测”时也观察业务提前完成/失败，避免路径未进入时只靠全套超时发现。 |
| `179` | 缺少程序页 URL 和 share ID 时报 `400`，尚未取得 capture。 |
| `186` | 两次 share follow 未物化可编辑页，报专属 `502`，清理资源。 |
| `193` | handle 未发现，轮询预算内有界尝试，保留最终正文诊断并报 `504`。 |
| `202` | preview 分支未找到 handle，同样保留诊断并释放原页捕获。 |
| `216` | 外层 bootstrap 确实把音乐稳定窗口应用到集成路径，未提前播放。与 polling `:137` 的具体等待次数重叠；建议该例只保留编排层可观测结果，把精确时间和采样次数留给 polling。 |
| `226 [program]` | 程序页准备失败后捕获释放。 |
| `226 [snapshot]` | 首份采集失败后释放，区别于 polling 第二阶段的采集失败。 |
| `226 [hints]` | 首次合并 hints 失败后释放。 |
| `226 [extract]` | 从首份正文提取 action 失败后释放。 |
| `226 [action]` | 首次合并 action 失败后释放。 |
| `226 [build]` | 首次构建 invoke 失败后释放。 |
| `226 [invoke]` | 首次合并 invoke 失败后释放。 |
| `226 [new-chat]` | 新会话操作失败后释放。 |
| `226 [submit]` | 提交失败后释放。以上九项共享 `assertCleanup`；建议先明确断言已取得一个 capture，否则 `captures` 为空时逐个 stop 的检查是空循环。 |
| `233` | popup 接管后构建合同失败，两份 capture 均恰好停一次，仍保留 popup 所有权。 |
| `242 [snapshot,3]` | 轮询中的延迟采集失败触发外层清理，而不是首份采集。 |
| `242 [build,3]` | 轮询中 merge 的构建失败触发外层清理，而不是首次 merge。 |
| `242 [progress,1]` | 轮询的进度判定失败也触发外层清理。这三例与 polling 的错误传播测试分层，不是整例重复。 |

### `gemini-canvas-browser-pool.capture-metadata.test.mjs`（23）

生产 owner：`scripts/gemini-canvas-browser-pool-capture-metadata.mjs:56–155`。这里验证分类、截取、cookie 读取自身，不把函数级断言解释成网络层过滤或真实账户行为。

| 基线行 | 合同及建议 |
|---|---|
| `11 [StreamGenerate]` | 该路径 POST 不依赖 operation，GET 拒绝。 |
| `11 [batchexecute]` | 批 RPC 路径同上。 |
| `11 [BardFrontendService]` | 前端 RPC service 路径同上。 |
| `11 [clients6/punctual]` | 独立客户端事件路径同上。四项各保护一个独立匹配项。 |
| `19 [image]` | 图像模型的五种 mutation 形态接收，普通请求不接收。 |
| `19 [music]` | 音乐 operation 同一组模型形态接收，普通请求不接收。 |
| `19 [video]` | 视频 operation 同一组模型形态接收，普通请求不接收。 |
| `19 [bootstrap_program]` | bootstrap operation 同一组模型形态接收，普通请求不接收。四个 operation 是显式允许条件；为内层 suffix 断言带标签更易定位。 |
| `27` | 模型 mutation 拒绝其他 method、operation、大小写不符及缺省。不替代四种正例。 |
| `33` | 12 个 RPC ID 精确列入白名单，解码 source path、规范 method，未知和错误大小写不匹配。 |
| `42` | 取第一个 query 值并解码，坏 URL 或缺参数返回 null。 |
| `47` | StreamGenerate 无已知 ID 时走路径分类 fallback，有已知 ID 则以 RPC ID 为先。 |
| `56` | 普通 RPC 文本默认和显式边界、截断标记、非字符串原样语义。可将“字符数”明确为当前 JS 字符串长度，不将其视作 UTF-8 字节上限。 |
| `68 [Browser API Proxy Client]` | 该预览 marker 使普通截断函数保留完整内容。 |
| `68 [Routing Google API requests via WebSocket]` | 独立的 routing marker 同样保留。 |
| `68 [System Logs Output]` | 独立的系统日志 marker 同样保留。三项保护三个生产条件；标题宜说“跳过本层普通截断”，不声称整个 capture 无上限。 |
| `74` | 独立 endpoint marker 不获得该截断例外。 |
| `78` | 原数组身份保留，环形保留最后 80 项，时间默认/显式值稳定。 |
| `93` | cookie header 大小写优先级、trim 和缺 `=` 拒绝。 |
| `100` | 查询准确 origin+request URL（含端口），保持 cookie 顺序。 |
| `110` | 空 context cookies 返回 null。 |
| `115` | 坏 URL 在访问 page context 之前返回 null。 |
| `122` | context API 拒绝时返回 null，不把底层异常传播给 capture。 |

### `gemini-canvas-browser-pool.composer-single-submit.test.mjs`（4）

生产 owner：`scripts/gemini-canvas-browser-pool-composer.mjs:3–11,105–112` 和 `scripts/gemini-canvas-browser-pool-media-submit.mjs:2–18`。后者只重试 readiness 检查，不重试已经尝试的 click。

| 基线行 | 合同及建议 |
|---|---|
| `6 [visible=true]` | 第一次已尝试 click 的结果不明确时，保留异常，只点一次，不使用键盘或重新提交。 |
| `6 [visible=false]` | 当前证明无可见候选时返回固定 code、不按键；**没证明未知 icon 被排除**，因为具名与 icon 都返回同一个不可见对象。建议给最后一个 icon 独立的可见/可点击对象，保持两个有名候选不可见，明确断言 icon 从未被检查或点击；同时用 `:23` 的虚拟时钟，避免空 `waitForTimeout` 忙转真实 1 秒。 |
| `23` | 使用 locator 原生 fill，允许反应式发送控件延迟就绪，最终只点一次，不使用键盘 fallback。 |
| `39` | fill 失败保留原异常，不构建发送候选也不提交。 |

没有发现必须直接删除的整例。最明确的改进是修正 `composer-single-submit:6 [false]` 的夹具，使其真正辨认未知 icon；其他主要是减少精确时钟的跨层重复、收窄不受现有断言支持的标题。

## 记录 24

本批从 `gemini-canvas-browser-pool.composer.test.mjs` 到 `gemini-canvas-browser-pool.creation.test.mjs`，完成 **10 个完整文件、86 个注册用例**。下一批从 **`gemini-canvas-browser-pool.debug-cleanup.test.mjs`** 开始。循环生成的顶层用例分别计入，没有 `t.test` 嵌套子用例。仅静态审阅，未改文件、未运行测试、未访问外部服务。

### 优先反馈

- **WebSocket 测试没有验证生产 server 接线。** `connected-client.test.mjs:141–191` 自建 `WebSocketServer({ maxPayload: 1 })` 并自行接线 cleanup；因此生产 `scripts/gemini-canvas-browser-pool-server.mjs:73` 移除或改错 `maxPayload`，该例仍可能通过。保留协议集成价值，收窄标题或调整为从生产 server 工厂启动、仅注入测试阈值。另 `:191` 把 `{ timeout: 5_000 }` 放到了回调之后，应放到 `test(name, options, fn)` 的第二参，避免等待实际 socket 事件时只靠外层超时。
- **两例标题覆盖了夹具没走到的分支。** `connected-client.test.mjs:41–47` 把畸形 JSON 只交给未知 ID；实现 `connected-client.mjs:103–107` 在解析前返回。加一个已登记客户端的畸形 JSON 并断言无状态变更。`context.test.mjs:68–81` 旧 context 的 close 先把 `contextClosed` 置真；紧随其后的旧 browser disconnect 走幂等早退。若要让两类旧事件都能独立保护 replacement，用两个独立场景，分别让它们最先发生（实现 `context.mjs:205–228`）。
- **应用层超限和连接释放必须区分。** `connected-client.test.mjs:116–138` 真正观测到关闭请求和零次 JSON parse，但 pending 是测试手动调用 `cleanupConnectedClient` 才释放。保留，缩窄标题或通过生产事件接线驱动；不要将它解释成 handler 同步释放。`connected-client.mjs:116–118` 只调用 `entry.ws.close`。
- **真实浏览器/网络夹具不是端到端生产验证。** `creation-real.test.mjs:29–33` 证明 Playwright 已真实 launch 且失败时连接断开，不直接证明 OS 进程已退出；cookie 和 reset 的真实 Chromium 使用离线 fixture；connected browser bootstrap `:374–425` 是生产客户端代码在 VM 内配 mock socket/fetch；TLS 则是实际本地、开启校验的 HTTPS。

### 逐例记录

下表各文件在 `scripts/tests/`；行号是注册位置。除标明调整者，建议保留。

**`gemini-canvas-browser-pool.composer.test.mjs`（11）**
Owner：`scripts/gemini-canvas-browser-pool-composer.mjs:3–112`。

| 行 | 覆盖与处理建议 |
|---|---|
| `11 [input]` | 原生 input 写入包含换行的 prompt，`input` 先于 `change`；保留。 |
| `11 [textarea]` | textarea 的独立原生类型分支，同一事件顺序；保留。两例是合成 DOM，不证明实际单行输入元素会保留换行。 |
| `26` | contenteditable 清除 HTML、填 text、发 input，再走平台选择/退格及键盘输入。 |
| `36` | DOM evaluate 失败且选择清空快捷键失败，仍走键盘输入并发送。 |
| `44 [named]` | role 点击失败后退到具名 locator；不会再按键。 |
| `44 [icon]` | role 和具名 locator 均失败，旧式 composer 使用 icon，仍不按键；与上一批禁止 media 单提交使用未知 icon 的合同不冲突。 |
| `52` | 候选构造完整且顺序 role→named→last icon；保留作为候选身份契约，`:44` 验证调用时回退。 |
| `57` | 所有控制失败后先修饰键 Enter，失败也等待后再普通 Enter。 |
| `63` | 文本框可见性检验失败原样传播，不 focus、不 send。 |
| `69` | 独立 `tryClickSendButton` 回退使用较短 1500/5000 ms 上限。 |
| `75` | 独立发送 API 耗尽候选返回 false，不走键盘。 |

**`gemini-canvas-browser-pool.config.test.mjs`（7）**
Owner：`scripts/gemini-canvas-browser-pool-executable.mjs:22,36`、`scripts/gemini-canvas-browser-pool-tls.mjs:68` 以下。

| 行 | 覆盖与处理建议 |
|---|---|
| `36` | 布尔串大小写/空白/枚举规范，非法输入保留 fallback 对象身份。 |
| `43` | 存在的显式 executable 路径优先，缺失或空白退回系统候选；只验证路径解析，不验证 fixture 可执行。 |
| `53` | TLS 新生成、自签验证、RSA/有效期、key/cert 对应、SAN、字节持久化/复用；还含 legacy 双文件复用，可把 legacy 拆为具名子契约。 |
| `85` | legacy 不完整时生成新 pair、保留原残留文件，数字 host 和默认 SAN 正确。标题应说“不采用不完整 pair”，不是覆盖旧文件。 |
| `101` | 非安全文件名字符归一到已存在 legacy pair，目录是文件时错误传播。 |
| `114` | 同进程三个并发调用只产生一套磁盘 pair，只有一个生成者；不表述成跨进程持久化证据。 |
| `127` | 本地 HTTPS 使用单一信任 CA 和 hostname 校验完成请求，证书被授权且返回正文。建议把异步响应回调里的断言错误送入 Promise reject，保留清晰失败归因。 |

**`gemini-canvas-browser-pool.connected-client.test.mjs`（19）**
Owner：`scripts/gemini-canvas-browser-pool-connected-client.mjs:83–269`；server raw frame 上限另由 `scripts/gemini-canvas-browser-pool-server.mjs:73` 接线。

| 行 | 覆盖与处理建议 |
|---|---|
| `41` | 未登记连接的消息无影响，只有未验证客户端时不 dispatch、无计时器；补已知连接的解析失败分支。 |
| `49` | 无 key 模式可验证、label 截断和默认 label、列出可用客户端。 |
| `59` | 专用 key 优先，配置空白后使用 bearer，错误 key ack/close。第二阶段改用新 fixture 连接会更贴近真实 socket，当前使用已收到 close 的 mock 对象再次认证。 |
| `74` | 忽略未验证项、按注册顺序取首个已验证项，保留 request envelope，仅该连接收到请求。 |
| `87` | 聚合字符串、忽略未知消息/请求及非字符串、头与状态规范化，结束后清 deadline。 |
| `100` | 最坏 JSON 转义量的完整预算消息仍过应用层 frame 检查，得到原正文；不是 WebSocket wire 层实测。 |
| `116` | 应用层超大 raw frame 在 JSON parse 前发起关闭；手动清理验证后续拒绝，见优先反馈。 |
| `141` | 真实本地 `ws` 库 maxPayload 拒绝、close 后 pending 清理；不是生产 server 接线，且测试超时参数位置应修。 |
| `193` | UTF-8 累计边界、超限准确 metadata、清 deadline、同一连接仍能处理下一请求。 |
| `229` | 独立非空 chunk 个数预算，空块不计，超限清理。 |
| `256` | 缺响应头或无效形态输出默认 status/空头/空正文。 |
| `266` | 错误消息 trim 或默认、状态默认、bodyText 保真并清 deadline。 |
| `277` | 断开只拒绝自己的两项 pending，其他客户端可完成；重复清理幂等。 |
| `291` | 缺省、配置最小值和自定义超时均有准确值，晚回复无效。 |
| `305` | 同步 send 异常保持原对象，循环结构在 send 前失败，两者都无计时器遗留。 |
| `316` | 不属于拥有者或未验证的响应不改变 pending；最终授权拥有者的正文、状态才生效。 |
| `350` | loopback 启动默认/规范化 endpoint、fallback key 和注入内容一致；`scripts[0] === scripts[1]` 证明内容相同，不证明文件只读一次，宜把 “source reuse” 写成 “stable source contents”，除非监听实际加载。 |
| `364` | 注入失败、缺客户端对象、connect 失败的错误保持。 |
| `374` | VM 中执行真实注入客户端和服务端 handler，握手、单 socket 复用、fetch 映射、错误返回、断连清理；保留，明确 VM 证据范围。 |

**`gemini-canvas-browser-pool.context.test.mjs`（5）**
Owner：`scripts/gemini-canvas-browser-pool-context.mjs:205–303`。

| 行 | 覆盖与处理建议 |
|---|---|
| `6` | 两次并发同 key 共享一个初始化登记和连接，返回同对象，attached disposal 只关连接且幂等。 |
| `34` | 缓存上下文采用存活页面，刷新使用时间，不再连浏览器。 |
| `49` | stale 连接被关闭、旧登记移除后才建立 replacement。 |
| `68` | 旧对象关闭不得删除 replacement，新对象关闭才移除；建议独立覆盖旧 context/browser 首事件，见上。 |
| `84` | 释放 owned entry 先移出注册表，再尽力关 context 和 browser；两者均失败也不遗漏后一项。 |

**`gemini-canvas-browser-pool.conversation-reset.test.mjs`（24）**
Owner：`scripts/gemini-canvas-browser-pool-conversation-reset.mjs:5–106`。

| 行 | 覆盖与处理建议 |
|---|---|
| `47 [button]` | 角色 button 能开启新会话，能见度/点击预算和 settle。 |
| `47 [aria]` | aria 候选独立命中，预算同上。 |
| `47 [link]` | 链接候选独立命中，预算同上。 |
| `57 [visible]` | 首选不可见退到 link；补完整可见/点击序列证实没有点首选。 |
| `57 [click]` | 首选点击失败退到 link；补完整序列证实实际尝试过首选。 |
| `67` | 无候选即 false，不等待。 |
| `74 [/app/program]` | 指定程序页导航但不 new-chat，保留程序上下文语义。 |
| `74 [/canvas]` | canvas 根被识别为程序上下文。 |
| `74 [/canvas/program]` | canvas 子路径同为程序上下文。 |
| `84` | 普通 reset 使用规范化 URL，new-chat 前后都清 interstitial。 |
| `96` | new-chat 点击失败退到 Gemini 按钮，预算正确。 |
| `109` | 已就绪 attached program 复用，无导航、点击或等待。 |
| `117` | 已就绪普通 app 也可跳硬导航，但仍做会话重置。夹具实际点击 `link:gemini`，不是显式 new-chat 控件；标题收窄或补显式控件场景。 |
| `133 [signed-out]` | 即便含 app 标志，signed-out 文本仍须重新导航。 |
| `133 [non-app path]` | share 等非 app 路径不复用。 |
| `133 [different origin]` | 普通不同域名不复用；夹具只证此普通实例，不代表所有 origin 解析形式。 |
| `133 [unrecognized body]` | 未就绪正文不复用。 |
| `133 [evaluate rejection]` | 正文读取失败不复用，回正常导航。 |
| `133 [truthy non-boolean]` | `"true"` 字符串不等于启用，连正文都不读。 |
| `141` | 初始导航失败原样传播，未进入等待/清理。 |
| `149 [350]` | interstitial 顺序固定，短调用预算传入各候选，点击失败不阻断后续。 |
| `149 [15000]` | 相同顺序下施加可见/点击各自上限。 |
| `159` | 真实离线页面能定位并点击中文新会话按钮。 |
| `167` | 真实离线程序页复用保留 textarea 草稿；不同于 `:109` 的纯 fixture 调用次数。 |

**`gemini-canvas-browser-pool.cookie-restoration.test.mjs`（3）**
Owner：`scripts/gemini-canvas-browser-pool-cookies.mjs:42–148,159–212`。

| 行 | 覆盖与处理建议 |
|---|---|
| `8` | 真实 cookie jar 保留最后值及等号，过滤非法/无关项，保存域、路径、secure 属性且 auth 识别正确。 |
| `20` | non-auth cookies 本身不足，恢复已识别 secure auth 名称后才判有 auth；这里不是凭据可用性验证。 |
| `29` | embedded 空字符串 cookie 合法、默认 path 及属性规范，不能应用 origins，原文件不改。 |

**`gemini-canvas-browser-pool.cookie-url.test.mjs`（3）**
Owner：`scripts/gemini-canvas-browser-pool-cookies.mjs:159–193`。

| 行 | 覆盖与处理建议 |
|---|---|
| `9 [无 legacy]` | URL 形态不要求 domain/path，真实 jar 推导 host/path/secure，并保留 httpOnly。 |
| `9 [有 legacy]` | 同记录含冲突历史字段时 URL 优先；源文件不改。 |
| `27` | 无 URL 时明确的 domain/path 和属性形成独立正确分支；可补 name/value 断言，与 URL 用例对称。 |

**`gemini-canvas-browser-pool.cookies.test.mjs`（8）**
Owner：`scripts/gemini-canvas-browser-pool-cookies.mjs:84–148,196–255`。

| 行 | 覆盖与处理建议 |
|---|---|
| `31 [header]` | 批量失败后有一个正常化候选可独立导入，另一项日志脱敏。 |
| `31 [embedded]` | embed 的独立恢复代码同样容许部分成功，另外验证源文件原样。 |
| `49 [header]` | 全部单项尝试失败，外部拿到最初 bulk 错误。 |
| `49 [embedded]` | 同一契约在 embed 入口独立成立，且源文件未改。 |
| `62` | 浏览器读取错误按未认证处理。 |
| `66` | 空或完全无关 header 不应调用 `addCookies`；建议改用 spy 且断言零调用，避免将“不许被调用”的断言放进可能捕获异常的生产路径。 |
| `73` | 无路径、缺文件、目录代替文件、异常 cookie 形态均不导入，合法 JSON 源文字不被写回。 |
| `89` | 损坏 JSON 原样且抛 `SyntaxError`，不得进入浏览器。 |

**`gemini-canvas-browser-pool.creation-real.test.mjs`（1）**
`:13` 真实 headless Chromium 启动后才因 storageState 拒绝；断开连接且没有 pending/正式登记。保留，标题宜用“disconnects the launched browser”，不声称 OS 进程验证。对应 `context.mjs:167–188,270–276`；无本地 Chromium 时按设计跳过。

**`gemini-canvas-browser-pool.creation.test.mjs`（5）**
Owner：`scripts/gemini-canvas-browser-pool-context.mjs:104–188,270–276`。

| 行 | 覆盖与处理建议 |
|---|---|
| `21 [owned]` | owned `newContext` 失败仍尝试关 browser，原错误保留，注册表清空，可重新尝试。 |
| `21 [CDP]` | CDP 无现成 context 时的独立路径也保证同样的失败清理。 |
| `39` | owned `newPage` 失败已取得 context，先关 context 再关 browser，保留原错误。 |
| `56 [launch]` | 首次命中 profile 重试条件后取得 clone，二次 launch 失败，clone 恰删一次、根源文件不改。 |
| `56 [page]` | 二次 launch 成功取得 clone 的 context，但建页失败，另有 context 关闭，再删除 clone。 |

未发现需要直接删掉的整例。大部分重叠是不同层次、资源归属或输入分支；最值得修的是能被夹具自身替代的 WebSocket 配置断言，以及原本没有经过声称分支的畸形输入和关闭事件用例。

## 记录 28

本批完成 **6 个完整文件、97 个注册用例**，从 `gemini-canvas-browser-pool.debug-cleanup.test.mjs` 到 `gemini-canvas-browser-pool.fetch-page-music.test.mjs`。**下一批从 `gemini-canvas-browser-pool.fetch-preview.test.mjs` 开始**；已读其测试正文以确定边界，但未核对 owner，也未计入本批。无 `t.test` 嵌套用例；下列循环展开均按实际注册实例计数。只读，未运行测试、未改文件、未访问外部服务。

### 可复核的弱断言与整改候选

- **HEAD 与 304 同时命中，两个分支互相遮蔽。** `fetch-operation.test.mjs:60–72` 同时设置 `method: "HEAD"` 和 `status: 304`。移除任一个独立的 bodyless 判定，另一个仍能使测试过关。建议拆为 `HEAD + 200`、`GET + 304`，两者都保留超限表示长度并断言不调用 reader。对应 `scripts/gemini-canvas-browser-pool-fetch-page.mjs` 的浏览器回调。
- **cookie 同步错误用例可能没验证声称的故障。** `dispatcher-cookies.test.mjs:56–66` 的 `[embedded]` 分支只断言后续 `auth`、`cookies` 和业务次数，不检查 `embedded` 有被调用；完全跳过嵌入恢复仍可能满足此例。补 `embedded` 一次且失败日志/阶段命中。`:69–75` 把第二次查 auth 失败只断言成任意 `500`；已有阶段次数护栏，建议再核对错误消息和 lease 时间戳。
- **调试容错只验证“还能成功”，不验证 fallback 值。** `debug-cleanup.test.mjs:58–62` 的 `[buttons]` 应断言 `result.buttons === []`（按内容比较），`[content]` 应断言提取阶段收到空串并保留句柄输出；生产 fallback 分别见 `scripts/gemini-canvas-browser-pool-debug.mjs:38,132–144`。这不替代已存在的清理检查。
- **“保持重试输入”只检查首次执行。** `fetch-operation.test.mjs:95–104` 断言 evaluate 两次，却只检查第一个 input。应比较第二次实际 input 或两次请求字段，尤其 headers/referrer/body，以排除只在重试时丢失输入的回归。
- **可合并一小组专门的错误透传断言。** `fetch-execution.test.mjs:26–33` 的 `[connected=true]` 与 `:36–44` 同走 host 失败后保留异常对象的分支。可让 `[connected=true]` 直接使用带 `413`/code 的错误，同时保留检查不进入 connect/proxy/evaluate；`[connected=false]` 保持普通错误以覆盖另一有无连接状态。不建议删除其它跨层清理回归。

### 逐例账

文件均在 `scripts/tests/`。未特别标注的用例建议保留；“清理”指夹具 `fetch-operation-fixtures.mjs:132–143` 实际核验的原 page 恢复、stop 一次、继承监听器保留、晚事件无效和定时器清空，而非浏览器实机证据。

**`gemini-canvas-browser-pool.debug-cleanup.test.mjs`（15）**
Owner：`scripts/gemini-canvas-browser-pool-debug.mjs:10–38,132–164`。

- `:20` 成功返回完整诊断/句柄 schema，reset 早于 capture、有最短等待，最后释放。`:33` 禁用 capture/reset 后没有取得资源，不碰继承监听器。`:41` 捕获启用但无模式点击时监听 text 流量，不引入等待。
- `:50 [reset]` reset 失败时尚未取得 capture；`[capture]` 获取调用失败时没有已登记的资源。均保留原错；后者仅保护 fixture 在注册前抛错，不声称已测部分获取失败。
- `:58 [buttons]` 按钮诊断失败可恢复；`[content]` 正文 HTML 读取失败可恢复。补各自 fallback 值，见上。
- `:66 [click]` 已有捕获后的模式选择失败；`[log]` 模式日志失败；`[wait]` 等待失败；`[snapshot]` 页面快照失败；`[evaluate,3]` 必需页面诊断失败，区别于前两个可容忍的 evaluate；`[extract]` HTML 句柄提取失败；`[merge]` 合并句柄失败；`[handle]` 最终句柄构建失败。每项都要求原样抛出、止捕获一次、继承监听器不动且晚事件不写状态。

**`gemini-canvas-browser-pool.dispatcher-cookies.test.mjs`（17）**
Owner：`scripts/gemini-canvas-browser-pool-dispatcher.mjs:80–138,234–244`。

- `:9 [profile_dir]` 先用输入 seed 后保住 live 轮换值，第二次 force 也不覆盖；只有 profile 允许 embed。`[storage_state_file]` 相同 live 优先策略，但禁止走嵌入目录恢复。两例均检查不将 stale header 交给内层。标题中的“nested recovery”是**不给内层旧 header**，不是执行浏览器恢复。
- `:43 [authoritative profile auth]` profile 已有 auth 不镜像；`[storage state file]` 文件态有 auth 同样不镜像；`[missing storage state auth]` 文件态缺 auth 可用 header；`[cloned profile]` clone 有 auth 不改变优先级；`[embedded auth restoration]` embed 后 recheck 为真，阻止 header；`[embedded non-auth cookies]` recheck 仍假，允许 header；`[missing profile auth]` embed 空时按首次检测镜像；`[explicit false]` 参数显式禁止镜像但不跳过 profile embed；`[forced true]` force 仍不得污染已有 live auth；`[environment false]` 环境禁用；`[argument overrides environment]` 参数覆盖环境；`[invalid override]` 非法值走默认。每项有 auth/mirror/embed 次数与 lease 释放检查。
- `:56 [embedded]` 嵌入恢复失败可继续镜像和业务，补已调用断言；`[cookies]` header 镜像失败也不阻断业务、不关闭上下文。
- `:69` embed 后新的 auth 探测失败时停止镜像和业务、释放 lease；补精确错误断言。

**`gemini-canvas-browser-pool.dispatcher.test.mjs`（28）**
Owner：`scripts/gemini-canvas-browser-pool-dispatcher.mjs:23–79,139–254`。

- `:13` 缺 runtime key 在创建 context 前返回固定 `400`；注册表总数不变是旁证，不是 context 创建调用次数的直接证据。`:23` 已有外部 busy lease 则 `429`，不释放、不改时间戳。`:32` 真实 pending 操作期间持续独占 lease，重入拒绝，最终业务一次并清 lease；建议让“等待进入业务”和“业务提前结束”的 Promise 一起观察，避免回归时挂住。
- `:53 [missingPage]` 缺页时新建，focus 失败可容忍；`[closedPage]` 已关闭页则走另一条重建判定。
- `:67 [bootstrap+fetch]` bootstrap 优先，不解析现有句柄；`[text+fetch]` 嵌套 fetch 分支优先；`[text]` 文本 handler；`[tts]` TTS handler；`[debug]` debug handler；`[image]` image 走 media；`[music]` music 走 media；`[video]` video 走 media。各例检查只调用一个 handler、entry/args 身份和 lease。后三个目前都断言同一个默认 `media` 路由，但各是独立消费者 operation，保留；可再验证透传的 `.operation` 不被改写。
- `:82` account scope 在 context 获取前应用，验证 context/auth/resolve/text 的输入；标题“every consumer”宜改为所验证的四个。`:94` 强制 owner 缺 handle 返回 `400`，无业务、lease 释放；补 `program-page` 零调用可使“无导航”对称。`:103` 显式 handle 与数值 timeout 传给程序页准备，并先于业务。`:111` 外部 CDP 的 app 复用选项和默认值不携带 stale header。`:119` attached CDP 的 fetch 即使有 handle 也把页面准备交给内层，两种外层 ensure 都跳过。
- `:128 [context]` context 尚未取得时返回原错误 envelope，不改时间戳；`[new-page]` 已取 lease 后建页失败；`[auth]` 首次 auth 探测失败；`[resolve]` 解析 handle 失败；`[app-page]` 普通导航失败；`[program-page]` 程序导航失败；`[text]` 业务失败。后六项均有相同外部错误形状、有 lease 正常释放且不错误关闭；失败注入按阶段区分，不是重复整例。
- `:139 [401]` 数字 401 关闭 context 后才结束 finally；`["403"]` 字符串 403 数值化后走同 auth 失效合同。当前顺序对照 `finally release` 日志，若要直接证明**关闭期间仍持有 lease**，用 close hook 观测 `busy === true`。
- `:148` 非 `Error` 拒绝保留字符串消息、默认 code/500/null，并清 lease。

**`gemini-canvas-browser-pool.fetch-execution.test.mjs`（5）**
Owner：`scripts/gemini-canvas-browser-pool-fetch-execution.mjs:174–177,225–239,378–381`。

- `:8` Canvas 下载 GET 执行浏览器导航下载，不走 websocket，保留 capture 事件。`:19` 下载失败保留错误身份及清理。
- `:26 [connected=true]` authenticated host 执行失败不得转向已有 connected 客户端；`[connected=false]` 也不得另行启动连接或页内重试。两例都核验 proxy/connect/evaluate 零次。
- `:36` body-limit `413` 异常保留原对象、清理。可并入 `:26 [connected=true]`，避免同一批透传断言重复。

**`gemini-canvas-browser-pool.fetch-operation.test.mjs`（19）**
Owner：`scripts/gemini-canvas-browser-pool-fetch-execution.mjs:47–57,195–199,241–381`；浏览器回调由 `scripts/gemini-canvas-browser-pool-fetch-page.mjs:4` 起实现。

- `:9` 缺 URL 或空白在读取 null entry 前返回固定 `400`。
- `:17 [fixture text]` fixture 不用 browser evaluate，保留 UTF-8 文字/Base64/HTTP 失败语义；`[fixture binary]` 大二进制仅 Base64；`[browser text]` browser callback 的文本、请求字节、credentials 和 timer；`[browser binary]` browser callback 大二进制和相同资源语义。四项横跨两套 reader/两种正文，不是简单重复。
- `:39` 浏览器流超出文本预算后停止读取后续块、取消、释放，不走 whole-body，清 timer。`:60` HEAD/304 表示长度不应造成真实读取，当前组合掩盖单一分支，见优先反馈。
- `:75 [fixture]` 兼容 whole-body 在未知长度下不读，返回 `502`；`[browser]` 独立 browser callback 也在 `arrayBuffer()` 前拒绝。
- `:87 [fixture]` fixture reader 拒绝保留错误身份并清理；`[browser]` callback reader 拒绝同样清理，包含浏览器 timer。
- `:95 [Execution context was destroyed]`、`[frame was detached]`、`[navigation interrupted]`：三个各自允许重试一次的错误类别、一次等待和两个 evaluate；补第二次的输入保持断言。
- `:108` retry 的等待失败可容忍，第二次 evaluate 的失败身份保留。`:116` 普通 POST 被判 transport failure 时 connected fallback 的请求/响应映射保持；标题“full request”可再断言 `spec.headers` 及响应头，当前检查 method/url/body/referrer/policy。`:132` 非重试错误原样传播，不等待不发 proxy；建议同时断言未 bootstrap `connect`。`:141` 缺已授权 Canvas host 得到固定 `503`，已有 connected 客户端也不接手。`:148` 无 attached page 的 page-music 路径继续用原页；与下一文件针对 attached page 的合同互补。

**`gemini-canvas-browser-pool.fetch-page-music.test.mjs`（13）**
Owner：`scripts/gemini-canvas-browser-pool-fetch-page-music.mjs:13–53`；生命周期由 `fetch-execution.mjs:129–150,186–199,378–381` 管理。

- `:16 [explicit JSON]` 显式 JSON 优先于 body 文本；`[explicit null]` 显式 null 不触发 body fallback；`[body JSON]` 没有显式参数时解析 body；`[invalid body]` 解析失败映射 null；`[absent body]` 无输入映射 null。各例还检查 program 导航先于执行、使用 attached page、正确 timeout/handle、返回 capture 数据身份且释放。可将 “program-before-execute” 检查由 `findIndex` 改成明确两阶段均存在再比较，避免未来单独复用时引入 `-1` 假绿；现有两条独立调用断言已经保护该例。
- `:39 [0]` 传输错误无有效状态时用 `599`，原 provider body 保留；`[429]` 上游状态有效时保留，不同于上项的 fallback。
- `:49` 有明确音频体积错误 code/status 时保持 `413`。`:66` HTTP 非成功但无传输错误仍返回响应；可补断言 `ok: false` 和正文原样，不只看 status。
- `:73 [page-music]` 执行器拒绝后清理；`[handle]` 成功取响应但构建结果句柄失败后清理；`[program]` 尚未开始 websocket 的程序导航失败后也清理。各自要求原异常。
- `:80` websocket 未 settle 时保留 attached page 与捕获，完成后才恢复原页。可加入提前返回/拒绝的观察，防止在本应进入执行器的路径回归时无限等待 `started`。

## 记录 33

本批逐例静态审阅 **89 个注册用例、7 个完整文件**：`fetch-preview` 23、`google-auth` 8、`headers` 5、`host-fetch` 40、`host-frame` 4、`host-routing` 3、`input` 6。循环中的顶层 `test` 按实际展开计数，测试体内的数据表不拆计。**下一批起点：`scripts/tests/gemini-canvas-browser-pool.invoke-assembly.test.mjs`。** 未执行测试、未访问外部服务、未改文件。

下文测试文件均指 `scripts/tests/gemini-canvas-browser-pool.<短名>.test.mjs`。未标“补”的用例建议保留。

### `fetch-preview`（23）

- `:8` 规范化请求、透传 frame、返回 capture/probe 原对象并复原资源。**补** handle 入参中的实际 `args`，以及 preview/executor/handle 各恰好一次；现用 `[0]`，多调用可通过。
- `:29 ×2` 真实 program URL 分别选择子 frame、无子 frame 回退 page；两例都绕过 attached lookup 和普通 preview 准备。`:42` fixture program URL 则走普通 preview 准备，不导航 program。
- `:55 ×2` 空完整 body 优先于摘要；摘要文本修剪但 base64 保留原字节；两例都绕过 executor。**补** `ok: true`、`headers: {}`；当前未直接断言这两个归一字段。
- `:75 ×4` music 的显式 JSON、解析文本 JSON、非法正文、缺失正文；都跳过 probe 执行，传 websocket 请求。**补** music executor 恰好一次；另补显式 `jsonBody: null` 与有效文本并存，锁住 owner `:89–99` 的 `!== undefined`，区别于缺失值。
- `:86 ×2` 普通/music 两类错误码、`599` 回退和诊断尾部 40/20 条。`:102` music 自带的 `413`/`gemini_canvas_browser_body_too_large` 穿透。`:124` 非空 provider body 原样保留。
- `:130` 无 transport error 的 HTTP 失败正常返回。**补** `ok: false` 和原 `bodyText`；仅保留 `503` 的变异目前可绿。
- `:137 ×7` 分别在 preview 准备、普通 executor、music executor、program 准备、打开 preview、枚举 frames、构造 handle 拒绝，保留同一异常并复原资源。`:144` pending 未结束时临时 page、capture 和监听器仍在。**补** 等 `started` 时同时观察 `run` 提前成功或拒绝；当前绕过入口的回归会卡在 `await started`，而不是就地报错。

依据：`scripts/gemini-canvas-browser-pool-fetch-preview.mjs:27–107,108–143`；编排与清理在 `scripts/gemini-canvas-browser-pool-fetch-execution.mjs:178–183,378–381`；`assertFetchReleased` 在 `scripts/tests/gemini-canvas-browser-pool.fetch-operation-fixtures.mjs:132–143`。

### `google-auth`（8）、`headers`（5）

- `google-auth:14` 查询账号优先、路径账号和主槽位回退；`:22` 无关目标/来源在读凭据前短路。**补** `entry.page` 的失败 getter，目前只有 `context`，未直接锁住“不读 page”。
- `google-auth:30` 三组固定签名向量及 Cookie 优先级；`:46` Cookie 读取目标和来源 origin 优先/回退；`:56` 无有效 Cookie 不读页面；`:63` URL 和 Cookie-store 错误原样传播；`:71` 缺失 page accessor 及路径账号在认证输出中的表现；`:80` Cookie 修剪、重复值优先级和空高优先项回退。`:14` 与 `:71` 有输入交叠，但一处是解析契约，另一处是调用集成，不是整例重复。Owner：`scripts/gemini-canvas-browser-pool-google-auth.mjs:6–24,27–54`。
- `headers:8` 两个 sanitizer 对非 map 输入返回空 map；`:14` proxy 去运输头而保留应用/Cookie；`:19` browser 再去凭据、协商和保留前缀；`:24` 新 map、保留原键拼写、大小写并存和原值；`:35` 只读自有键，`__proto__` 为自有数据且不改变输出原型。`:19` 没覆盖 browser 拒绝表中的每项；若拒绝表是正式合同，可参数化覆盖未测的精确字段，而不是拿已有标题当全表覆盖。Owner：`scripts/gemini-canvas-browser-pool-headers.mjs:3–19,21–56`。

### `host-fetch`（40，VM，不是 Chromium 或真实账号）

- `:44` preview HTTPS origin 和 blob 归一；`:53` selector 保留 frame/document 身份、无请求、释放 handle；`:66 ×5` 分别拒绝原生 fetch、缺标记、detached、不可见和非许可域。**补** `:66` 对实际取得 handle 的拒绝分支断言释放，对未取得 handle 的分支保持零释放。
- `:73` 一次包裹 fetch 以及精确脱敏日志。**补** mock 已记录请求实参，但没有核对转发结果；增加方法、正文和允许头的断言，以免只调用一次却转错内容仍绿。
- `:90 ×4` 模型、操作、URL 身份和方法的四个独立拒绝分支，均零 fetch/日志。**补** 四个相同标题改用不同标签，便于定位。`:104 ×4` 四类宿主声明别名分别验证允许操作、一次派发和通用拒绝；若锁定“仅允许本类操作”，**补** 一项合法但属于别类的操作负例，目前只挡通用非法操作。
- `:118` 同一个用例内验证五类无效/无界/冲突列表；`:133` 同一个用例内验证声明别名不会放开 music、未声明模型、轮询及下载；`:146` 同义列表跨脚本顺序及重复稳定；`:156` 缺元数据不发请求；`:167 ×3` 脚本数、大小、冲突字段各自拒绝。`:90` 与 `:133` 各有 music 拒绝，但后者特意在别名元数据有效时检查，非整例重复。
- `:176 ×5` 分别保护 origin、URL、document、注入标记、包裹 fetch 的原子身份校验，均零请求/日志。`:188 ×2` 登录态与来宾缺宿主的不同分类，且无探测请求。**补** 精确状态 `503`/`401`；当前只断错误码。
- `:198` 来源 page 被替换后零派发；`:208` 两 owner 并行，各有一次请求。**弱断言** 两夹具输入/输出相同，若交叉交换且各一次仍可绿；用不同 owner 标记分别核对各自捕获的请求正文或响应归属。
- `:215` 上游执行错误脱敏、零日志、不重试；`:227` 空 `401` 归类 `502`/`gemini_canvas_host_operation_rejected` 并只执行一次。后者证明的是 owner 分类及错误消息，不证明账号状态持久化未变。`:241` 非空认证响应保留 HTTP `401`；**补** `ok: false`、原 body。`:249` handle 释放异常不遮盖有效选择；**补** 释放确实尝试一次（夹具已在抛错前记录）。
- `:261 ×4` 四类显式 API 身份均在导航和执行前拒绝；**补** owner 定义的 `400`。现有 `calls`/`requests` 双零是有效的副作用断言。

依据：`scripts/gemini-canvas-browser-pool-host-fetch.mjs:9–40,52–81,82–114,115–134`；浏览器上下文的原子与模型校验在 `scripts/gemini-canvas-browser-pool-no-key-fetch.mjs:109–168`。

### `host-frame`（4）、`host-routing`（3）、`input`（6）

- `host-frame:24` 真离线 Chromium blob frame 身份校验和一次 POST，带响应体断言；`:40` 同 URL、同 Frame 的新 document 不接受旧身份；`:54` 未声明模型拒绝且零请求；`:64` 声明图像别名成功、轮询拒绝且无额外请求。**补** `:64` 拒绝响应 `status: 503`。`:40` 与 VM 模拟 document 变化不是重复；它验证真实导航替换 document。离线及条件跳过依据 `scripts/tests/gemini-canvas-browser-pool.app-fixtures.mjs:11–16,26–42`；没装浏览器会跳过，不能算运行通过。
- `host-routing:38` 当前 entry 上的 host 接收归一参数且不访问全局路径；`:50` 同一 host 错误传播，无全局回退；`:58` 并发两 entry 响应归属正确且各清理。**共同补** host 调用计数；`:38` 只 `find` 首次、`:50` 只比异常和 cleanup、`:58` 只看响应和 cleanup，所以都不能独立排除内部重复 host 派发。该层与 `host-fetch:208` 不重复：一处测真实编排和 mocked host，一处测 host owner/frame。入口依据 `scripts/gemini-canvas-browser-pool-fetch-execution.mjs:174–183`。
- `input:12` 归一化保留合法对象身份并拒绝强转；`:24` 无效账号保留原参数对象；`:33` 四个 URL 字段按槽位改写且不改原对象；`:53` share 用 `authuser`、保留其他查询和 fragment，裸 `/share` 走路径槽位；`:62` 外部/无效 URL 不改写、空值返回 `null`；`:71` 数组兼容及显式空 URL 语义。Owner `scripts/gemini-canvas-browser-pool-input.mjs:1–7,9–30,33–46`。

本批未发现可删的整例重复；最明显的假绿风险是并发归属用例使用相同载荷，以及多处只取首个调用、未约束派发次数。

## 记录 39

本批静态审阅 **103 个实际注册用例、8 个完整文件**。未改文件、未运行测试、未访问外部服务。**下一批起点：`scripts/tests/gemini-canvas-browser-pool.media-policy.test.mjs`。**

下面 `短名:行` 均指 `scripts/tests/gemini-canvas-browser-pool.<短名>.test.mjs`；未标“补”的用例建议保留。

### Invoke（33 例）

**`invoke-assembly`（10）**，生产入口 `scripts/gemini-canvas-browser-pool-invoke.mjs:8–109`。

- `:12` 无证据的 music/video/unknown 不生成合同，image 保留默认 lane、空 target/候选；`:20` action 的 prompt、时长、比例覆盖 snapshot/caller，并原样保留 action；`:32` snapshot prompt 和播放器时长可用，缺 snapshot 时修剪 caller prompt；`:40` 零/负时长返回 `null`，但保留 action。
- `:48` music 选最后一个 WS，输入不变；`:56` video 先选最后一个 invoke path，无 path 时选最后一个 base URL。**补 `:56`**：目前只断 target，未锁定该分支的 lane；若承诺维持 lane 分类，应同步断 `transportKind`。
- `:63 ×2` music/video ready 分别以媒体替换 RPC target，同时保留 RPC URL、body、lane 和媒体来源/MIME；`:75` generating 保持 RPC target，捕获媒体只进候选；`:83` 选中请求 Cookie 优先，空白请求 Cookie 回退到修剪后的 capture Cookie。

**`invoke-merge`（11）**，生产入口 `scripts/gemini-canvas-browser-pool-invoke-merge.mjs:4–106`。

- `:10` 无更新时保留原对象、首次初始化只浅拷贝；`:19` 双向枚举 UI 进度，跨 music/video 同级保留先到值；`:31` music/video 各 lane 排序，双向验证强 lane 胜出。
- `:47` 强 lane 逐字段 nullish 回退且保留空字符串。**补**：每个字段现在只验证一种状态（`index % 3`，`:51–58`）；建议同一个用例内对每个字段验证 `null`、`""`、非空三种，避免某个字段单独用了错误的回退运算却仍绿。
- `:61` target 可独立升级，不替换强请求 lane；`:72` target 和 lane 同级均保留先到；`:78` 更优 target 打破 lane 平局，同时保留旧 action prompt。这三例区分的是独立升级、完全平局和目标打破平局。
- `:85` 去重在同分时保留后到元数据、低分不覆盖、忽略空候选且不修改输入。**补**：当前没有“后到严格高分覆盖旧值”，标题的 `greater` 尚未被命中。
- `:96` 候选按抵达顺序截到 12，不按分重排；`:102` action 字段保留空文本、零时长和对象身份，仅对 nullish 字段回退；`:113` 已组装 ready 合同并入后来 generating 更新，保住 ready 与媒体并接收更强 lane。`:113` 是组装→合并组合合同，不与 `:19` 或 `:61` 重复。

**`invoke-ui`（12）**，同一注册点 `:22`，按数据行区分，生产入口 `scripts/gemini-canvas-browser-pool-action.mjs:104`。

- `:7` 缺 snapshot；`:8` 空 video snapshot；`:9` music 只出现下载；`:10` music 只出现时钟；`:11` 时钟和本地化下载标签联合判 ready；`:12` music generating 优先于 ready 控件；`:13` video generating 优先于 ready 文字和下载控件；`:14` video 单独 ready 文案；`:15` video 单独本地化播放控件；`:16` 未识别操作也能报告 retry；`:17` music ready 优先于 retry；`:18` video ready 优先于 retry。
- **补 `:7`**：标题同时声称覆盖 unknown operation 和 missing snapshot，但这两个因素绑在同一输入；拆为独立输入，或将标题缩为缺 snapshot。`:16` 的 unknown 输入带有效 retry，不能替代 unknown + 无可用证据这一负例。

### 媒体资产、标签与导航（35 例）

**`media-assets`（22）**，生产入口 `scripts/gemini-canvas-browser-pool-media-assets.mjs:8,97,172,212,266`。

- `:14` 取最新兼容 audio capture，保留 bytes 和播放器时长；`:25` 最新有效下载标签或 blob 链接优于 DOM；`:35` 解码最新 StreamGenerate 响应下载链接并优于 DOM；`:49` DOM `currentSrc` 优先，时长只接受有限数字；`:56` 错 MIME/非 audio 节点/无效链接无结果。
- `:61` 显式有限 score 与音频过滤；`:68` 非有限 score 回退到共用评分。**补 `:68`**：仅给一个 `Infinity` 网络候选且其获胜，错误接受 `Infinity` 也会赢；增加明确更强的有限分候选，同时保留一个无显式分的共用评分场景。`:74` 同分不替换直达 target；`:81` 空/不兼容合同无音频。
- `:87` 最新生成图优先，URL 升 HTTPS、扩展 MIME 优先、保留 DOM 元数据与捕获字节；`:99` DOM 回退排除头像/跟踪/过小图并锁住 256 边界；`:112` 显式生成图可绕过普通尺寸/host 筛选。
- `:117` 下载标签的 video anchor 先于有效 DOM；`:128` DOM `currentSrc` 优先，非法数值变 `null`；`:137` 不相关类型和无效链接不出结果。
- `:143` music 捕获音频优于合同音频和视频，锁定不含内联 bytes 的结果形状；`:150` 无捕获音频时合同音频优于两个 video 来源；`:155` 无音频时 music 选网络 video；`:160` video 操作优先 DOM，并保留尺寸/时长；`:167` video 网络回退选最新非空 URL 及显式 MIME；`:174` 三类操作在空输入下都返回 `[]`；`:180` 冻结并比较共享 snapshot、capture、合同候选，保护非变异。

**`media-mode-labels`（9）**，生产入口 `scripts/gemini-canvas-browser-pool-operation-ui.mjs:5,310`、`scripts/gemini-canvas-browser-pool-media-mode-onboarding.mjs:2–24`。

- `:10` 三种 music 菜单文案；`:17 ×2` music/video 各自识别本地化选中 chip。**补 `:17`**：`evaluate` 抛错不等于函数一定没调用它；加计数并明确断零，防止异常被内部降级吞掉。
- `:30` 优先 `menuitemcheckbox`，恰点一次且不等待隐藏 fallback；`:60` 菜单文字本身不是选中证据；`:68 ×2` 已出现的信息弹窗可确认一次，商业弹窗拒绝且不点；`:90` 先确认 onboarding 才出现选中 chip；`:118` 容器不可见但确认按钮可见仍可确认一次。`:118` 是 locator 夹具模拟零边界，不是实际布局测量。

**`media-navigation`（4）**，生产入口 `scripts/gemini-canvas-browser-pool-operation-menu.mjs:2`、`scripts/gemini-canvas-browser-pool-media-mode-onboarding.mjs:6–23`。

- `:8 ×2` 中英文按钮逐层展开，精确核对三次点击顺序。**补**：标题说 bounded，但只测成功路径；若要求验证边界，另测无可选项时等待受期限约束。中文例仅覆盖菜单标签，选中 chip 仍是英文 stub，不算中文 chip 端到端。
- `:36` 等待延迟出现的信息弹窗，再确认一次；`:53` 延迟商业弹窗返回 `false`。**明确假绿 `:53`**：错误点击会让夹具抛错（`:55–56`），生产又会捕获并返回 `false`（`media-mode-onboarding.mjs:20–23`），于是误点仍可通过。应记录点击并直接断言零次，同时断言等待确实触发挂载。与 `media-mode-labels:68` 的即时商业拒绝不同，不是整例重复。

### 媒体执行与页面租约（35 例）

**`media-operation`（25）**，生产入口 `scripts/gemini-canvas-browser-pool-media-execution.mjs:62–223`。测试共用 `assertReleased`（`:9–17`）检查 stop/close 次数、继承监听器、晚到事件不污染和 stop 先于 close。

- `:20` 缺 operation/空白 prompt 返回结构化 `400`；`:26` 不支持的 operation 在取页前拒绝；`:37 ×3` image/music/video fixture 在无 page 的情况下返回完整静态响应，不代表真实生成。
- `:46 ×2` owned 与 attached 成功结果、reset 参数、reset 先于 capture、按所有权关闭；`:58` lease 失败不清理未取得资源；`:66 ×6` resolve/reset/capture 各自失败时，owned 关闭而 attached 保留，未取得 capture 不 stop；`:75 ×8` mode/submit/snapshot/action/invoke/select/extract/handle 各阶段拒绝保留同一错误并清理。
- `:82` `504`、错误码、capture 身份、三次等待与快照次数。**补**：三次读取使用同一 `"waiting"` 快照，无法区分错误拿首帧还是末帧；给快照不同正文并断言末帧。
- `:96` resume 不触发 mode/submit，但 reset 和资源生命周期仍生效。**补**结果正文或媒体断言；当前不直接验证 resume 返回了已存在的媒体。`:104` 等待阶段拒绝不被清理遮盖，独立于 `:75` 的阶段样本。

**`media-page`（10）**，生产入口 `scripts/gemini-canvas-browser-pool-media-page.mjs:5–27,29–51`。

- `:6 ×2` attached page 复用、禁止新建、非 owned，前置调用成功或失败都只调用一次且页仍开；`:20 ×2` 新建真实 page 并标 owned，前置调用成功或失败均保留原 `entry.page`，各调用一次。四例为可条件跳过的离线 Chromium，`bringToFront` 被 mock，不证明真实桌面焦点。
- `:41` 新建失败保留原错误；`:57` 无 page 不分配 timer/日志；`:65 ×2` 异步 close 成功或拒绝都清理默认 3000 ms timer、只尝试一次，过期回调不再产生日志；`:80` 42 ms 到期返回，底层 close 可随后完成，且超时诊断精确一次。**补 `:80`**：先观察超时前外层 promise 未完成；现在先触发 timer 再 await，提前返回但仍异步写超时日志的实现可能通过。`:99` 同步 close throw 维持原错误，不创建 timer、不写日志。

未发现可直接删掉的整例重复。最优先的修订是 `media-navigation:53` 的明确假绿，其次是 `media-assets:68` 的分数假绿和 `media-operation:82` 无法证明使用末帧。

## 记录 43

本批静态审阅 **163 个注册实例，13 个完整文件**。未修改文件、未运行测试、未访问上游。**下一批起点：`scripts/tests/gemini-canvas-browser-pool.no-key-music.test.mjs`**。下文 `短名:行` 均指 `scripts/tests/gemini-canvas-browser-pool.<短名>.test.mjs`；同一注册行的参数化实例逐项列出，测试体内的数据表不另计。

### 优先处理的假绿

1. **`network-registration:6` 的“撤销飞行中的响应”没有实际触发。** 夹具只在注册 `response` 时启动读取（`:15–19`），却在注册 `websocket` 时抛错（`:20`）。生产先注册 `request`、`websocket`，然后才创建 response capture（`scripts/gemini-canvas-browser-pool-network-capture.mjs:331,346–357`），所以 `response` 保持 `undefined`，`await response` 直接完成。当前只证明启动错误原样传播及 listener 回滚。保留该覆盖；另在响应确实已开始读取后制造启动失败，断言读取已进入、迟到结果不写入。
2. **`media:442` 没有证明 quota gate 真实存在。** `detectMediaProviderGate` 的返回值未断言，若混合文案不再识别 quota，后面的“不阻塞”仍可能通过。先断 `429` 和 `gemini_canvas_video_quota_reached`，再断 ready UI 免阻塞。
3. **`network-capture:181` 不足以证明“没有读取视频正文”。** `body`/`text` 只会抛错（`:183–184`），结果只看 URL 去重；误读后被捕获、仍保留 URL 的实现可能通过。两个读取入口都记次数并断零。`:61` 的无关 URL 用例同样应直接断访问次数，而不只看空状态。
4. **`navigation-body:44` 的 redirect 没有区分起始与终点 URL。** fixture 的 request/response URL 固定相同（`:23–27`），正文也只有一个值；错误依赖 URL 匹配的实现未被排除。使用不同 URL，保留同一 native request ID，明确断最终响应字节及一次读取。

### 逐例账

**`media-policy`（18）**
- `:16 ×7`，数据行 `:8–14`：空值否、无关文字否、不完整 action 否、完整 action 是、大小写不敏感的 track details 是、拥堵是、弯引号 snag 是。
- `:32 ×9`，数据行 `:22–30`：无合同时音乐文字不足；ready player 有进度；具体 target 有进度；仅 proxy target 不算；同 WS lane 的非 proxy envelope 算；music action 算；music snapshot 算；video busy 算；image 不接受 music/video 专属信号。各例也检查输入不变。
- `:39` 只看最后八条原始事件、过滤类型和值、保留有效文本空白和顺序；`:56` 缺失/非数组/空历史返回空串。

**`media-polling`（27）**
- `:25` 等后续快照、首轮 snapshot→action→build→invoke→select 顺序、共享 capture 与清理；可补核对第二轮 build 确拿到 `"ready"`。
- `:36` 初始/最终 invoke 合并、写回 state、最后选择前更新合同；`:58` stall 时有图立即完成、不重试、无等待；`:67` video 模板尝试索引 `0,1,2`；`:75` create 恰一次且等待序列固定，建议也断最终返回该 video。
- `:87 ×3` 可见 quota、snapshot、最近流量分别触发 gate，保留状态、错误码、消息、正文和 capture 身份；`:107` 模板成功后延迟 20 秒再报 gate；`:117` 已有 video 不被 gate 遮蔽；`:123` provisional audio 仍被 music gate 拦截且不提取音频。
- `:131 ×2` music/video 各 play/download 一次，等待 `1800,2200`。补阶段顺序断言，证明中间确实读取快照；`:145` play 拒绝后继续到 download，补一次 play、一次 download 和实际 media 断言，目前主要凭 `2200` 间接证明。
- `:155` music settlement 不跨 deadline，四次快照后仍返回原 audio；`:163` 下一次等待等于 deadline 时不再等待。
- `:176 ×4` pending body、audio kind、audio URL、audio MIME 各自取消 settlement 等待。标题还声称“without inline bytes”，建议断返回的是原 asset，且没有新增 inline bytes。
- `:193 ×4` image 非图片、image fetch 失败、music 非音频、music fetch 失败，各自延迟字节提取而保留完整原 asset；`:200` refresh 资产优先且传给 extractor；`:208` refresh 为空回退初始资产且类型不匹配时不提取；`:215` 无 page state 时使用 URL fallback，正文 `null`。

**`media-single-submit`（10）**
- `:13 ×3` image/music/video stall 各只 submit 一次、显式 `singleSubmit:true`、零 retry、一次 reset/stop。与 `media-polling:58` 的 image 路径高度重叠，但后者额外锁住零等待、单快照及完整清理；可合并断言，不宜直接删。
- `:27` video 警告且有结果时保留视频，不二次提交；`:34` image 无结果只提交一次并超时；`:44` video 无结果返回 `502`/`gemini_canvas_video_generation_failed`，不重提；`:52` resume 禁止 submit/retry/template/create/mode，建议一并断最终交回视频。
- `:61` 同屏有 video 时仍通过原生下载拿到正确音频 MIME 和字节；`:73` 只有下载控件也能完成，且不走 proxy player 探测，建议像 `:61` 一样校验字节；`:83` 无可下载音轨返回 `gemini_web_music_missing_audio` 且不重提。若“bounded”是验收条件，补 elapsed 或等待/尝试上限，现仅断错误码与 submit/retry/stop。

**`media-targets`（10）**
- `:9` 空输入、无 URL、空候选评分；`:15` HTTP capture > anchor > blob player 且分数严格递减；`:24` music 收 audio/video，video 排除 audio；`:30` 同 URL 选更高分 downloadable 元数据；`:42` 同分保持新到优先，输入未修改。
- `:50` `currentSrc` 优先、kind 过滤及无关链接排除。music 侧仅解构首项，补候选长度，防止错误多收低分候选；`:72 ×2` music/video 各解码 RPC URL、保留合法下载 metadata、过滤无关捕获；`:87` 同分 RPC 逆捕获顺序；`:96` ready 合同选择网络媒体且保留 video HTTP lane。

**`media-upgrade`（6）、`media-urls`（8）**
- `media-upgrade:6 ×3` 分别验证 `googleusercontent.com`、`googlevideo.com`、`gvt1.com` 的根域/子域、端口、大小写和签名 URL；`:14` HTTP/HTTPS 两种到达顺序都归一去重且保先到字节；`:26` 不将非许可 host 或嵌入文本当作升级目标；`:36` 非目标 URL、其他协议与已签名 HTTPS 原样保留。
- `media-urls:7` provider URL 采集分类与空值；`:15` 头像/噪声识别；`:31` 扩展名 MIME、现行优先级、调用者 fallback；`:40` blob/audio MIME 空白和大小写；`:49` 音视频专属或共享候选；`:65` 修剪并保留签名、opaque URL，拒绝非字符串/空白；`:72` 去重保留首项、元数据引用、原输入；`:84` 无效/头像/跟踪项不影响已保存资产。`:65` 与 `media-upgrade:36` 有交叠，但前者验证修剪及无效返回，后者验证升级边界。

**`media`（13）**
- `:4` UI 无选中证据不报成功；`:42` program DOM-ready 超时后走 `commit` 回退，补 `goto` 的 `waitUntil` 断言以锁定标题所说阶段；`:81` 非超时失败传播，建议同一异常对象且零回退；`:108` share 瞬时连接断开后恰两次导航，可补最终 URL 和两次目标一致。
- `:137` 缺 create 控件回退 Images 导航；`:211` proxy program 对 image 不兼容，正常会话不需退出；`:231` 无 Send 时点击 Submit，可把布尔换成次数并断零快捷键提交；`:306` contenteditable 走键盘 API，**是 mock，不是物理键盘或真浏览器输入验收**。
- `:366` image 区分模板停滞与已进入会话；`:395` video 区分闲置模板与已提交；`:414` 英文 quota 文案映射完整错误；`:430` 英文 ready 文案加下载控件识别 ready，与上一批 `invoke-ui:22` 的纯英文文案例弱重复：退化成忽略下载控件也能通过；若要保留独立价值，应验证控件独立分支或并入已有分类数据表；`:442` ready UI 覆盖 quota，补 gate 前置断言如上。

**`navigation-body`（11）、`navigation`（11）**
- `navigation-body:35` 同 URL 的子 frame 和子资源不读，主文档只读一次；`:44` native redirect 选最终响应，当前同 URL 缺陷见上；`:53 ×2` 无 redirect transition 的终态 `300`、`302` 都保正文；`:62` gzip 解码超过 4 MiB 且不调用 native read；`:70` native 读取失败不能成为空成功；`:77` 无 MIME 的二进制文档可超过文本预算并完整保字节；`:84` loading failed 脱钩；`:92` stop 后 pending 拒绝且无迟到 native read；`:102` 超时拒绝并撤 listener，建议也断 `504`；`:108` 16 MiB 精确边界与 `actual=limit+1`。后者可锁可观察的溢出计数，但不单独证明未读取更多字节；实测读取量需观测 stream，源码当前用 `end: limit`（`scripts/gemini-canvas-browser-pool-navigation-body.mjs:8–22`）。
- `navigation:5` URL 来源优先级与 share 不作 program fallback；`:13` 无目标返回 false，补失败 getter 可直接证明未访问 page；`:17` 真离线已关 page 的 program/share 均返回 `500`；`:24` 同路径保留 draft，无新导航；`:32` 不同路径只导航一次、仍是原 page；`:40` 登录页映射 program 专用 `401`；`:46` 缺 share ID 先于导航拒绝；`:53 ×2` 路径账号、查询账号各转成 share scope；`:64 ×2` 仅登录提示拒绝、ready 夹带登录文字接受。Chromium 例条件跳过；`:40` 从已登录页 URL 开始，只证分类，不证实际 auth redirect transition。

**`network-capture`（23）、`network-registration`（2）、`network-stop`（13）**
- `network-capture:11 ×3` request/response/websocket 各两 owner 状态独立，停一个后另一个继续；`:29` 重复 stop 保全前后外部 listener；`:39` 切页采用原有累计状态、旧页不能再写；`:53` 只留最近 160 条。
- `network-capture:61` 无关请求/响应不记录，补零访问；`:70` POST body 读取失败置 null；`:78` response text 失败给诊断；`:85` 超限文本预拒绝且零读取；`:97` 未知正文长度不 native-read，媒体仍保 URL；`:122 ×2` 请求/响应诊断保留允许字段并遮盖凭据，建议 response 使用不同请求头和响应头，防止串取也相等。
- `network-capture:133` active deferred text 完成后解析 pair；`:146 ×3` image/tts/music deferred bytes 成功；`:159 ×2` image/music body reject 时保 URL-only，可补 body 调用次数排除直接跳读；`:167` 超大 image 零读取且 URL-only；`:181` video URL 去重，补零读取；`:191 ×2` Cookie 异步成功更新/失败保持空，失败例补读取已启动的正向断言。
- `network-registration:6` 启动失败保留错误并回滚 listener，但异步响应断言是假绿；`:33` 拆卸出错仍尝试所有 listener，返回首个错误。
- `network-stop:6 ×2` stop 后迟到文本成功/失败均不能改状态；`:22 ×6` image/tts/music × 完成/拒绝都不能写入；`:36` 迟到 Cookie 不写；`:47` 已被新页接管的状态，不被旧页的 Cookie、文本、媒体覆盖；`:73 ×3` 已排队 request/response/websocket 回调不访问载荷。建议给 deferred 夹具加“读取已开始”的正向计数，尤其 `:22`/`:36`/`:47`：单看 stop 前后状态相同，不能区分“撤销在途”与“从未启动”。active 同类用例提供另一层正向证据，不是重复。

**`no-key-fetch`（11）**
- `:10` VM 内自包含回调的请求、精确头过滤、文本/base64 响应及计时器清理，补调用恰一次；`:24` 大字节跨分块、503 仍返回响应、GET 不发正文；`:36` 已有 key、非目标 URL、非法/空 URL 的现行处理。
- `:46 ×2` sync throw / promise reject 都映射完整 `599` envelope 并清理；`:54` fetch pending 时 deadline 实际 abort；`:69` body pending 保持 timer，正文拒绝映射后清理。若要防绕过正文读取造成挂死，同时观察外层执行早于 `started` 完成/拒绝。
- `:85` 未知长度拒绝且不读；`:100` 声明超限预拒绝，建议用读取计数而非只排除 reader 错误文本；`:118` bodyless 时忽略 representation length，但 `HEAD` 和 `304` 同时命中，若承诺两种独立分支，分别测 `HEAD 200` 与非 HEAD 的 `304`；`:139` 真离线 frame 截获一次 POST、正文、base64 和最终 URL，不是上游服务验收。

## 记录 48

本批静态审阅 **198 个注册实例、11 个完整文件**。未修改文件、未执行测试、未访问上游。**下一批起点：`scripts/tests/gemini-canvas-browser-pool.proxy-discovery.test.mjs`。**

### 优先修订的假绿

| 位置 | 可复核的问题 | 建议补证 |
|---|---|---|
| `payload:220–226` | 标题声称“capture cleanup 失败也关闭 page”，但 `stop()` 只抛错、不记录；即使生产完全不调用 `stop()`，成功和最后 `close` 两个断言仍会通过。 | 在抛错前记录 `capture-stop`，断恰调用一次、先于 page close，并保留原成功结果。 |
| `operation-ui:129–136` | 点击后夹具总会提供选中证据。因此实现若点击后无条件返回 `true`，仍能通过“requires subsequent selected evidence”。 | 配对加入同样的 DOM 点击、但点击后仍没有选中证据的负例，断返回 `false`。 |
| `no-key-music:68–79` | 两个变体均只断已返回结果、计时器和关闭次数；延迟文本在 timeout 后被解出并做额外音频解码，但未改已返回 envelope 时仍可能通过。 | 在延迟读取入口断已进入，在 `atob` 记录解码次数；timeout 后释放文本，断零迟到解码。与 `:110` 保护“已结算前还没进入解码”的阶段不同。 |
| `preview-page:140–165` | `probes` 只存 URL，`length >= 2` 混算预检与 POST，也放过重复生成请求；不能据此证明业务探针只发预期次数。 | 分别记录 OPTIONS/POST；根据约定区分打开与发现阶段，断各阶段实际 POST 次数，单独核对预检。 |

### 逐例账

路径简写 `短名:行` 均指 `scripts/tests/gemini-canvas-browser-pool.<短名>.test.mjs`。`×N` 为顶层循环真正注册的实例；测试体内循环不拆计。

**`no-key-music`（38）**。以下每行均为 preview/page **各一例**，共 19 对。两入口和错误名前缀不同，不视作整例重复。

- `:29` 精确音频上限可成功，锁定生产传入 16 MiB、一次 close、零 timer；`:41` 累计超限得 `413`，不重试、不再解码、不回 partial bytes。
- `:68` 延迟音频文本在 timeout 后不得继续处理，弱点见上；`:82` 延迟 setup 在 socket error 结算后不发帧；`:99` 迟到 open 不发 setup；`:110` 迟到 message 连 `text()` 都不调用。
- `:124` setup、content、config、playback 顺序及重复 setup ACK 幂等，晚 error 不二次 close；`:145` 合并 PCM 多块、保 MIME、事件数 20 且单条至多 1200；可补事件标识尾部顺序，防止错误保留前 20 条。
- `:166` 有音频后 close 成功并保留关闭元数据；`:179` 无音频 close 转 `599`/`WsClosed`；`:190` 两种 filtered 字段拼写各在同一实例内映射 `400`；`:203` close 自身抛错不能覆盖 socket error；`:213` 总 deadline 清理 idle timer，不返部分成功。
- `:226` 首次失败后单次候选 URL 回退，解析 `bodyText`，发送默认 PLAY，清理双方；`:249` 非法 JSON 在 open 后拒绝且不发帧，标题还写 missing setup，但合法 JSON 缺 setup 未独立验证；`:260` 空 URL 不创建 socket/timer；`:270` constructor 原异常传播且无 timer；`:277` 畸形音频保持现行 listener reject 后等超时的行为，**不代表生产已主动处理该 decode 异常**。
- `:288` 真离线 Chromium 执行自包含回调、核对 WS 指令和 bytes；`window.WebSocket` 是页内替身，不是真 WS 握手或上游验收。

**`operation-ui`（19）**
- `:9 ×4` music/download、music/play、video/download、video/play 各越过缺失 role 控件，核对等待、强制点击和 settle；`:23` image/download、未知 action、text mode 提前返回；`:30` 首候选失败后次候选使用 25 ms；`:39` 菜单有候选与完全缺失两路径。
- `:52` 命中 route 即选中；`:57` 无 button 时接受 link 证据；`:62` body 文案由自包含回调发现；`:67` 无证据配置不轮询；`:71` 已过期不访问 page；`:75` accessor 报错按 350 ms 周期重试并有约 8 秒上界。
- `:89` 无 style 候选仍 settle；`:96 ×2` 负和过大尝试索引分别钳到首尾，且只点中目标；`:109` 点击可见祖先、保留源和标签元数据；`:123` evaluate 原异常传播，可把“没 settle”变成显式调用计数；`:129` 合成 DOM 事件顺序已测，但等待选中证据有假绿，见上。

**`page-snapshot`（13）**
- `:24` 空 DOM button closure；`:28` 空 DOM 完整 page schema；`:36 ×2` button-only 300、共享 page 200，先过滤再限量且保留源索引。
- `:48` 各类媒体元数据及索引；`:61` 非有限时长转 null、零保留；`:67` 保留 audio 当前源、排除无源 image；`:77` media/anchor 不按按钮 cap 截断，保原始/解析链接 metadata。
- `:88 ×2` body 缺失为空、过长截 12000；`:94 ×2` button/page evaluate 各传播同一异常；`:100` debug 真实入口组合非空快照及诊断。这里“真实入口”不等于真浏览器：借用本地快照夹具，不应计作实体浏览器验收。

**`payload`（33）**
- 下列九个注册点均为 audio/image **各一例**：`:17` 捕获字节跳过 page、使用指定或默认 MIME；`:22` URL 归一、带 credentials、分块合并；`:29` 响应缺 MIME 则 asset/default 回退；`:36` fetch/body 异常保资源码、`503`、URL 和 cause；`:47` HTTP 失败及空成功体各拒绝；`:58` 错 MIME 有专用资源错误；`:66` 声明超限得 `413`，建议加零读取次数；`:80` 未知长度预拒绝、明确零读取；`:90` `304` 不受表示长度影响、零读取。
- `:105` 非 Error rejection 字符串化；`:113` 音频 URL 接受通用 MIME。
- `:118` download 优先于导航失败，并核对 page/event/goto/close 参数；`:129` 无指定文件名时从 URL 推 MIME、裸 attachment；`:140 ×2` 下载路径获取抛原异常、文件读取失败报 `ENOENT`，两例均 close；`:153` 导航成功保状态、header、最终 URL、文本；`:163` 二进制或缺 MIME 时正文 null、保 base64。
- `:174` 无 download 的导航原异常；`:180` 无 response 返回专用 `599`；`:189` response body 失败保原异常并 close；`:196` close 失败不替换成功或主失败；`:206` `newPage` 失败无后续操作；`:212` capture ready 拒绝后按顺序 stop/close；`:220` cleanup 错误路径补 stop 正向计数，见上。

**`preview-page`（10）**
- `:48` 选成功 probe frame、原样转发 custom request 且保 stamped 数据身份；`:64` 全部 probe 失败时采用首个 stamped frame；`:70` URL fallback 排除主 frame、保现行 URL 接纳。
- `:78` 换页关闭旧 page/中间 page，采用最终 page；`:95` 已关闭页及重复身份不再 close；`:104` 无法读取 body 时 share/follow 恰重试一次。
- `:113 ×2` 输入 `1`/`90000` 分别钳出 8/20 次轮询，保 `503` 错误、截断诊断和原 page；`:131` 导航失败后不进入 preview 工作；`:140` 真离线 share popup、旧页关闭、frame/账号及探针响应，POST 次数证据需补。

**`preview`（19）**
- `:47` 跳过主 frame/无关 frame、隔离单个 frame evaluate 失败、透传 stamp 参数；`:59` 默认探针请求和帧/响应诊断边界；`:81` custom 探针的 legacy header casing、空正文及 Chrome 字段；`:92` 目标 URL 补空 key，保已有 key/非法 URL。
- `:100` WebSocket wrapper 静态字段、实例、连接方法原参数和补丁幂等；`:120` 缺 runtime 及 post/init 异常仍给出结果；`:133` 异步探针拒绝清 timer；`:141` 同步 fetch 与 body 错误均留在 probe 结果；`:156` pending 探针在 15000 ms 被 abort 再清 timer。
- `:172` 未知长度零读；`:187` headers 后先清探针 deadline、延迟 body 最终仍返回；可防等待入口未触发导致挂死；`:207` 声明超限拒绝，建议直接计 reader 零调用；`:221` bodyless 保 `304`、空 body、零读；若要证明 method 与 status 两条免正文逻辑，应避免两条件同时作为唯一样本。
- `:263 ×4` 第 0/1/2/3 个候选各从前项失败后被点，锁定候选顺序、强点参数、bridge/正文诊断；`:281` 控件和 evaluate 不可用给稳定失败结果、零点击；`:288` 离线 Chromium 点开 preview 并截获恰一次默认 POST，与 `preview-page:140` 跨 popup、换页的组合合同不同。

**`profile`（5）**
- `:19` 复制嵌套真实文件、不修改源且不跟随 junction；`:36` 跳过模拟 locked 文件，保其他文件及一次诊断；不等同于验证 OS 实际锁语义。`:54` 等待移除前清 ownership、重复调用无副作用；`:68` root/外部/空路径不删、正常 clone 可删且 flag 转换保留；`:83` 源不存在保 `ENOENT`、不伪造 profile 内容。

**`program-handles`（28）**
- `:14` unique string 修剪、既有 coercion、先到保留；`:20` 路径顺序/大小写/prefix；`:28` 显式路径先于 ID 派生；`:36` 排除短 ID 和嵌入 token；`:42` 多次成功及空输入之间正则 cursor 不污染；`:55` merge 用新数组且不修改输入。
- `:80 ×4` 最新 concrete app、conversation fallback、share fallback、空 fallback；`:93 ×4` 路径 ID 匹配优先、不匹配取最新、无路径取最新、空 ID 得 null。
- `:98` pair metadata 字段与来源组合；`:109` 转义引号、去重、null 默认；`:114` 不完整或非法 pair 拒绝；`:118` 重复 pair 更新元数据但保首位置和其他引用。
- `:137 ×10` 普通完整相对路径、长 ID、修剪/大写、带 query/fragment 的绝对 URL、非 Gemini host 的绝对 URL（只验证 parser 现状，不代表允许导航）、相对 query、额外子路径、尾斜杠、短 ID、null。

**`program-snapshot`（9）**
- `:24` 空 DOM 自包含；`:32` buttons/anchors 先过滤再各限 200；`:44` 媒体元数据与非有限时长；`:57` 媒体按 kind 顺序共享 120 cap；`:66` textbox 80 上限及描述符；`:73` body/history 12000/4000 截断；`:80` 缺 body、不可序列化 history 降级；`:87` URL/history/body/anchor 派生 host-side hints；`:100` evaluate 原异常传播。与 `page-snapshot` 的重叠是不同快照消费者的公共字段，媒体 cap、索引语义及 history 不同，不宜整例删。

**`program-state`（14）**
- `:19 ×5` share proxy、普通 proxy、请求匹配 share、一般 share、最新完整 pair，均核对引用与输入顺序不变；`:26` 空/不完整 ordinary 候选；`:31` concrete path 接受足长 ID、拒绝短和非 app；`:37` 最新响应匹配当前页优先；`:41` 仅旧响应匹配时保 proxy 优先；`:46` 无 app path 时回退最新、空列表得 null。
- `:52` 空合同 null/空候选与 ISO 时间；`:60` 请求 program URL/路径、会话 ID 与当前 share 页面分离；`:69` 选最新有效 handle/transport hints，不变异 capture；`:86` 去重后 stable pair 和 latest response pair 身份及各自输出字段独立。

**`proxy-capture-binding`（10）**
- `:37 ×8` request/response 各四种：默认 endpoint、constructor endpoint 加转义 pair、只有 marker 没 endpoint、只有 marker 没 pair。逐类核对 pair 数、源类型、proxy 元数据、事件与 RPC 正文；无 pair 用例仍要求事件和 RPC 被记录。
- `:60 ×2` 普通 request/response 各保 pair 及 RPC 正文，proxy 字段为 null。共用夹具 `:9–26` 用本地 listener map；清理断言可在 `t.after` 中等待 `capture.stop()` 完成或拒绝，目前仅同步观察 map。

## 记录 52

本批静态审阅 **192 个注册实例、19 个完整文件**，覆盖从 `proxy-discovery` 到 `web-music-offline-download`。未改文件、未运行测试、未访问上游。**`scripts/tests/gemini-canvas-browser-pool.*.test.mjs` 这组按文件名排序已到末尾，无组内下一起点。**

### 优先修订

| 位置 | 现有断言为什么不够 | 补证 |
|---|---|---|
| `state-snapshot:31–35` | 标题承诺不创建缺失目录，但只断读取失败；先创建父目录、再返回同样错误也能绿。 | 断目标父目录和文件执行后均不存在。 |
| `state-snapshot:45–54` | 本例断 `413` 和 `destroyed`，但不能证明声明超限时没读，也不能排除流式分支先把超限正文读完再销毁。 | 声明超限断零读取；流式用有计数的长尾源，断达到阈值即退出、不消费余下数据。 |
| `state-snapshot:57–69` | 确实测试了 SDK abort 和 `504`；没有先建立旧状态，标题中的“不返回旧凭据”未被本例独立锁住。 | 改窄标题，或补有旧状态前置的超时用例。`source-remote:8` 已覆盖另一种远程失败下不回退，不必重复同一故障。 |
| `runtime:357–383` | 标题说“打开 preview”，实际全程只调用 `shouldStayOnCanvasProxyDiscoverySurface`；从未打开也可以绿。 | 将名称对齐谓词合同。真正打开控件的证据已有 `preview:288`，不必复制集成路径。 |
| `web-music-download:46–49` | 读取替身仅抛错，没有记录；若错误读取被捕获后仍返回 `null`，结果断言不能证明零读取。 | 显式计数并断零；`:52–57` 也宜补自产事件顺序或精确错误，而不是任意拒绝加“最多两次”。 |
| `web-music-offline-download:12–30` | 已证下载文件被删、外部 listener 保留；没有同目录的外部文件，不能证明“只删除自己的文件”。另外夹具选择本机 Chromium 兼容 executable，不保证就是 Edge。 | 加独立哨兵文件并确认内容不变，或收窄标题；不报告音频解码或真上游验收。 |

### 逐例账

`短名:行` 均指 `scripts/tests/gemini-canvas-browser-pool.<短名>.test.mjs`；`×N` 为实际注册数，测试体内数据表不另计。

**`proxy-discovery`（6）**
- `:9` legacy endpoint 各形式、规则优先级、缺 endpoint 不生成候选；`:23` snapshot 及 capture 按顺序收集有效文本，并用冻结输入保护原数据；`:32` 首条 eligible 文本获胜，不拼接后来的 endpoint/model。
- `:44` 仅目标域证据可保留 Google API style，WS 和 request path 为空；`:56` 显式 app path 优于 URL fallback，允许无 path；`:63` image assembly 保 endpoint、API style、model 和来源 path。这些是解析与合同组装，不是实际连接测试。

**`rpc-candidates`（15）**
- `:11` 缺 app path、非支持 operation 或无匹配 capture 返回 null；`:18` model hint 保 legacy 分隔符与首次命中；`:26` 三种 URL 字段回退及显式 app path 优先。三种 URL 字段目前是分别单独给入，若要证明它们之间的优先级，补冲突字段。
- `:37 ×2` music/video 各优先同 app 最新 StreamGenerate，保 request/response 元数据及 Cookie；`:55 ×2` 同 app 不可用时，请求与响应独立选最新跨 path fallback；`:66 ×2` response-only 保响应来源、请求 body/RPC ID/Cookie 为空。
- `:78 ×2` batch 识别请求 ID/label，model 回退请求；`:91 ×2` batch 不跨 app、不把仅响应的 ID 当请求；`:101 ×2` invoke assembly 中 RPC lane 优于 proxy WS，并保 proxy-only 正对照。不是上一批纯 merge 排序的重复。

**`runtime`（10）**
- `:7` contribution usercontent 下载分类；`:16` Chromium profile 标记优先选择 `profile_dir`；`:38` 非 profile 目录选择 `storage_state_file`；`:57` 将嵌入 JSON Cookie 注入 persistent context 的 mock，断数量、名称和域。可补值及上下文实际接收，不能称真 Chromium 登录。
- `:103` 第一次 click 没出现 app 后再尝试 Continue，核对点击顺序和 same-page URL；`:189` 延迟认证 Canvas 出现后 Continue→copy，保原 page。
- `:309` 识别并删除瞬态推理文字；`:322` 保中文有效答案和已干净英文；`:335` 提交锚点、陈旧欢迎语、问候例外及实际答案的纯谓词；`:357` proxy discovery surface 的三种保留/离开判定，不测点击，见上。

**`server-http`（28）**
- `:10` JSON 使用 UTF-8 字节长度及禁止缓存；`:23` 多字节拆到逐字节 chunk 仍可解析；`:31` 空 body 得 `{}`；`:37` 非法 JSON 报 `SyntaxError`；`:44` 请求错误保持同一对象；`:50` 累计超限报 `JsonBodyTooLarge`。
- `:58` HTTP/HTTPS 复用 handler，健康响应严格等于公开摘要且无 dispatch；`:76 ×7` 查询附加到 health、POST health、GET invoke、GET fetch、fetch 尾斜杠、invoke 查询、未知路由分别 `404`，零 decode、零 dispatch。
- `:87` invoke 保解析对象身份与结果；`:97 ×3` nested `true`/`false`/`null` 的 fetchRequest 选择及其余字段身份。两处成功用例主要用首条 dispatch 断言，补恰调用一次。
- `:114 ×4` invoke/fetch × 字符串 `429`/无状态，HTTP 分别映射 `429`/`500`，保持原错误响应 body；`:124 ×6` invoke/fetch × parse/request/invoke 异常，检查公开错误字段、`400`/`500`、脱敏消息和 dispatch 次数。

**`server`（19）**
- `:10` 默认双监听、存储初始化、WebSocket 配置、unref 驱逐计时器并触发一次；`:27` 配置 host/ports 和健康端点；`:36` 空环境值回退；`:42` mkdir 拒绝仍双监听；`:48` idle eviction 异常日志。
- `:57 ×2` 新生成/加载 TLS 两例只传 key/cert 且记录对应日志；`:69` 证书同步失败保原拒绝，只有 HTTP，无 HTTPS；`:77` 证书 pending 时不创建 HTTPS，兑现后创建；`:91` 延迟证书拒绝不创建 HTTPS。
- `:103 ×2` HTTP/HTTPS upgrade 各登记初始未认证连接，原样转发消息且 close 清理；`:127` websocket error 只清目标连接；`:138 ×4` 非 WS 路径、尾斜杠、缺 URL、非法 host 四类拒绝且零登记；`:148 ×2` upgrade/next-id 各自抛错时销毁 socket。后两例可补故障阶段是否真正触发，以单独锁住分支。这里是 server harness，不是实际监听进程验收。

**分享与状态（23）**
- `share-follow`（3）：`:5` 离线真 browser 返回 popup、旧页留给调用者；`:21` 本地文档导航仍为原 page；`:33` 无可用入口返回原 page，并限制正文到 1200、按钮到 80；此处尝试列表为空，不证明有候选时的重试上限。
- `source-remote`（1）：`:8` 本地 S3 兼容替身覆盖条件读取、旧镜像不被采用、仅 metadata 改动不替换、内容改变才替换、失败闭合、无 ETag 和命名空间变更；断 SDK 请求/launch/context 状态，本例不是线上 S3 验收。
- `state-refresh-browser`（1）：`:13` 真隔离 browser 复用已轮换 Cookie，不改 seed；新 JSON 版本换 context，浏览器及登记清空。依赖本机 executable，条件跳过。
- `state-refresh-compat`（3）：`:11` CDP 请求绕过存储且 endpoint 变化关闭旧连接；`:32` persistent profile 不因活跃数据库变化重复打开；`:51` 最大容量/idle 驱逐不能抢占等待 I/O 的刷新 entry，结束后替换并清初始化表。
- `state-refresh`（9）：`:7` 同长同 mtime 的内容变化仍触发替换；`:21` 启动消耗已解析对象，非会再变化的 path；`:33` busy 保留旧 context、释放后替换；`:46` 并发共享一次替换；`:58` 无效替代源拒绝且日志无正文哨兵；`:70` 同内容不同 key 仍独立；`:77` 删除 JSON 不重建 profile；`:88` 坏源不可进入业务 dispatch、不 fallback；`:106` 删除嵌入 JSON 不悄悄退化为空 profile。
- `state-snapshot`（5）：`:18` BOM JSON 可用，非法 UTF-8/shape/超限拒绝；`:31` 相对路径拒绝越界、缺失路径报读失败，零建目录补证见上；`:37` 远程非法 JSON 不写镜像、不在错误消息暴露哨兵；`:45` 声明及流式上限、销毁 body；`:57` 30 秒 deadline 实际 abort，报 `504`，无旧状态前置。

**`storage-remote`（1）、`storage`（4）**
- `storage-remote:12` 实际 S3 SDK 对本地 HTTP 替身签名及下载镜像、本地复用、切 bucket 复用 client、strict 错误与 fixture fallback；非线上验证，也不同于 `source-remote` 的版本刷新合同。
- `storage:10` storage root 环境优先级和相对解算；`:25` 本地缺 profile 路径创建、已有 JSON 文件按引用接受而不预解析；`:36` 已有非 JSON 文件拒绝且不改原字节；`:43` 远程配置失败封装，严格不生成，明确 fixture opt-in 才创建 profile。

**`text`（33）**
- `:10 ×4` `reply`/`return`/`output`/`respond` 四种 exact-answer marker，不区分大小写且清理引号；`:15` marker 优先级、空引号跳过、空输入；`:20` 两种“调用方已完成工具”的 marker 触发 augmentation；`:27` 普通、缺条件、已追加输入不再追加。
- `:33` 快照选择器、空节点过滤、body cap；`:44` 缺 body 和 send control 的默认；`:49` 空白/缺失/非字符串 prompt 在无 page 时返回 `400`。快照与执行入口用夹具，标题中的 real 不等于外部浏览器场景。
- `:58` resolve→capture→reset→baseline→submit→稳定→handle→stop 全顺序与响应；`:73` 提交增强 prompt、传 timeout/base，保持输出；`:83` primary 优先并过滤 transient；`:88` alternate 和自己的 baseline 比较。
- `:100 ×5` 无 prompt 锚点、同 baseline、陈旧欢迎语、仅 transient、空文本各超时，保留末正文、capture 身份、两次等待及一次 stop。
- `:112` 增长了节点数的相同欢迎答复在真实问候语境可接受；`:119` 候选更新重新计稳定命中；`:132 ×4` send 禁用、足够长正文、tool payload、生成完成四种各两次命中才返回；`:141` deadline 时只返最新短新候选。
- `:150 ×7` capture 未取得、reset、baseline snapshot、轮询 snapshot、submit、wait、handle 分别保原异常，只有已取得 capture 的情形 stop 一次。

**`transport-hints`（9）**
- `:12` video 拆 invoke base/request path；`:19` music WS 去 query/fragment；`:25` 非法无关值不产 hint；`:31` video 需 base prefix/准确结尾；`:40` merge 正规化、去重且保顺序；`:52` 每一 lane 都可单独形成存在性。
- `:62 ×3` request/response/websocket 各实际调用捕获 listener，断 hint 和事件类型，stop 后仅保外部 listener。不是实际网络传输。

**`tts`（20）**
- `:10` 无有效 prompt 先报 `400`，不访问 entry；`:19` fixture 直接产合成 Ogg schema/标记字节，不是音频解码；`:31` 诊断 cap、选中资产摘要和不泄露字节；`:47` 缺快照/畸形集合的默认。
- `:54` Listen selector 优先级；`:59` visibility/click cap 及 scroll 容错；`:66` 拦截后 DOM fallback 的事件序列；`:74` 控件不可见/无 handle 返回 false。
- `:81` prompt 归一、reset 参数、Listen 探测顺序、audio/handle/schema、stop；`:95` 默认无 diagnostics 且回退 page URL；`:104` DOM 只点最后匹配目标；`:113` 缺 Listen deadline 得界限内的诊断并 stop；`:127` 已点击后缺音频得 `504` 和精确等待。
- `:138` non-audio 错误等待后仅重试一次并成功；“其他提取错误致命”在 `:148` 的 `extract` 参数有独立异常证据，可补该例零 retry/wait；`:148 ×6` reset/capture 未取资源不 stop，submit/snapshot/extract/handle 已取资源 stop 一次并保原异常。

**`video-ui`（16）**
- `:39` 本地化 template cues 正负样本；`:48` create 可见短 cap；`:54` DOM fallback 过滤不可见/无关；`:62` 两种查找都失败为 false；`:68` create 等待/强点 cap；`:74` 可选 metadata 读取失败仍可点。
- `:80` 拒绝 deselect control；`:88` locator 失败后按 DOM 顺序点祖先；`:98` template 缺失也 settle，create 不在时允许 Send；`:109 ×2` image/text 两个候选，索引负值/过大分别钳首尾且只点匹配目标。
- `:127` 祖先事件顺序及截断 metadata；`:138` create 可见但失败时不借 Send 补点；`:147` create 成功也不再 Send；`:156` Send fallback 全失败为 false，断三次尝试；`:162` evaluate 原异常传播且无 settle 或后续动作。

**`web-music-download`（8）、`web-music-offline-download`（1）**
- `web-music-download:27` 点音频菜单、带 ID3 bytes/MIME，删受管下载并保外部 listener。
- `:38 ×2` 空文件和 HTML 分别拒绝并 cancel/delete；两实例标题相同，可加样本名。`:46` 缺下载控件无点击/监听，零读取补证见上；`:52` 菜单异常和超时均释放 listener；`:61` 超限及读取失败都 cancel/delete 并释放；`:72` 零、负、NaN 剩余预算均不开始；`:83` 慢菜单不重设完整预算，不点击音轨。
- `web-music-offline-download:12` 条件可运行的真实离线 Chromium 下载 synthetic ID3，精确比对 bytes、MIME、路径已删除及外部 listener；不证明可播放、上游可用或独占删除范围。

## 记录 57

本批只读审阅 `scripts/tests/locked-worker-dependencies.test.mjs` 至 `scripts/tests/probe-aistudio-ws-admission.test.mjs`（含），共 **28 个完整文件、177 个实际注册用例**：锁定依赖 16、Luma 48、AI Studio 113。顶层参数循环按实际注册数展开；测试体内的分支不重复计数。未修改文件、未执行测试、未访问上游。

按主代理划定的边界跳过全部 `gemini-*`，不把它们计入本批，也不据此认定其他 Gemini 子组均已逐例审阅。未核对其他并行审阅是否覆盖相同文件。下一批从 **`scripts/tests/producer-browser-context-transport.test.mjs`** 开始。

### 优先补强的断言

- `scripts/tests/probe-aistudio-ws-admission.test.mjs:222–227`：标题承诺拒绝发生在 socket 写入前。实际断言是 `sendMessages()` 拒绝，且 `framesSent` 仅有握手诊断；没有独立观察写调用或客户端收到的字节。写入与诊断记录若分离，错误实现仍可能通过。
- `scripts/tests/lumalabs-executor-service.test.mjs:27–32,43–49`：early-exit 用例有真实回环 HTTP、子进程和 `200` 检查，但业务断言只有 `result.ok === false`，无法区分 worker 提前退出与其他拒绝。输入预算用例断言了 `lumalabs_browser_executor_input_too_large`，却没有独立观测 worker 未派发。
- `scripts/tests/probe-aistudio-ui-actions.test.mjs:169,206–225`：标题承诺 “only for an explicit email”，实际仅测显式邮箱的精确定位、点击及记录。没有未配置邮箱时不查找、不点击的反例。
- `scripts/tests/probe-aistudio-runtime-state-file.test.mjs:39–53`：真实 CLI 子进程断言退出码、`aistudio_runtime_state_invalid_json` 和输出脱敏；未独立观察配置的浏览器没有启动。这里能证明拒绝结果，不能单独证明副作用顺序。
- `scripts/tests/probe-aistudio-object-storage.test.mjs:21–28`：已证溢出拒绝和 `destroyed`，未证声明超限时零读取，也未验证流式超限后停止消费后续数据。
- `scripts/tests/probe-aistudio-capture-writer.test.mjs:79–87`：失败后的 `request()` **确实调用了**，因此不能说缺少关闭后探针。不过回调复用同一个已拒绝 Promise，没有调用计数，未独立证明该请求没有再次调用 writer。

### 逐例索引

以下名称均省略 `scripts/tests/` 与 `.test.mjs`；同一行号上的 `×N` 表示顶层循环实际注册了 N 例。

| 文件（用例数） | 注册行及覆盖 |
|---|---|
| `locked-worker-dependencies`（16） | `45` 生产根及脱离源码树导入；`63` 嵌套闭包去重、排除开发/游离包；`86×6` 缺包、版本不符、仅开发依赖、锁缺项、非法名称、隔离运行时导入失败；`98` scope junction；`107` 可选包和已装 peer；`120` 缺失必需 peer；`126` 非精确版本；`135` manifest/lock 根不一致；`143` 目标路径链接；`152` 已安装包内部链接；`160` 精简夹具。 |
| `lumalabs-browser-operation`（20） | `31` 签名错误及计时器；`46` deadline/abort；`87` 分块 SSE 匹配输出并取消 reader；`107` 精确动作 ID 与输入不变；`144×4` 图片、两种视频配置、音频菜单；`158` 菜单失败保留动作及错误元数据；`167` 402 分类、不重发、脱敏；`184` 缺签名提前停止；`191` 缺 output ID；`198` POST 重定向不重发；`220×3` 三种媒体菜单无匹配时不 POST；`232` 显式动作跳过发现；`244×3` 空菜单保留配置、配置精确匹配优先、候选回退。 |
| `lumalabs-executor-service`（4） | `35` 服务保留完整 task；`43` worker 早退；`46` 输入预算；`51` 非零退出、stdout 超限、stderr 超限在一个用例内，断失败、空结果及脱敏。 |
| `lumalabs-session-receipt`（3） | `10` 业务拒绝保留 successor 不带无关 cookie；`18` 拒绝重复/不相关认证 cookie；`26` 登录过期/会话移除仍需重新认证。 |
| `lumalabs-task-contract`（10） | `5` 排除未完成/无关产物；`10` 原始输出及完整上下文；`19/25/40` 完整 SSE 事件、混合换行、拆开的 CRLF 不是空行；`45` 提交失败清流；`52` 歧义 ID 和 HTML event source；`61` 元数据/累计字节上限；`67` 清理失败或非法 UTF-8 不报成功；`76` 可选菜单不吞解码/清理错误。 |
| `lumalabs-task-fetch`（2） | `11×2` 真实本地 Fetch SSE 完成与超时，均检查连接收尾及原状态。 |
| `lumalabs-worker-lifecycle`（9） | `20` 先关浏览器再成功；`25` 导航异常清理与脱敏；`31` 启动/导航消耗 deadline；`38` CLI 输入预算；`43` 保留 Playwright 超时分类；`50` 登录跳转清理、不提交、不泄露 URL；`56` close 失败不报成功；`64` 清理后才报告业务错误；`70` 精确 board origin/pathname。 |
| `probe-aistudio-atomic-capture`（4） | `15` 完整 UTF-8 原子替换无临时文件残留；`26` 部分写失败保留快照并关句柄；`48` 替换失败保留目录；`58` 不清理未拥有的临时路径。 |
| `probe-aistudio-browser-capture`（10） | `29` 激活和请求匹配；`41` 请求身份、内容及时间；`69` 早期诊断/WS；`91` 回调拒绝和解绑；`108` stop 等待任务；`127` 并发限额；`140` 超时后的迟到回调不能修改状态；`167` 共享记录预算；`175` 超限 header 不保留；`186` 单条 WS 记录预算。 |
| `probe-aistudio-capture-budget`（5） | `7` 跨数组共享记录上限；`16` UTF-8 和转义计费；`26` 聚合字节上限；`36` 深/宽/循环结构；`46` 子项修改计入所属记录。 |
| `probe-aistudio-capture-writer`（5） | `12` 合并且不重叠；`38` 执行时取最新状态、排空后恢复；`50` 失败不污染后续请求；`61` stop 排空并阻止覆盖；`79` stop 传播在途失败及关闭后请求。 |
| `probe-aistudio-fetch-preview`（4） | `16` 原响应先返回、预览超时；`35` 预览限额不截断原响应；`47` 克隆上限及释放重开；`66` tee cancel 未结束时不提前返还槽位。 |
| `probe-aistudio-hook-polling`（4） | `8` 提取 hook 的转发、认证回复与事件留存；`67` 等待后捕获时间更新；`71` 等待未完成本地响应；`75` 已提交后停止重试。 |
| `probe-aistudio-input`（6） | `10` 错误 JSON 输出脱敏；`51` 分块 UTF-8、空白和 BOM；`61` 空输入及精确上限；`71` 累计溢出；`81` deadline 释放 pipe；`91` 错误/提前关闭只完成一次。 |
| `probe-aistudio-live-request`（8） | `14/64/99` 初始化后失败、验证失败、启动失败的产物；`154` UI 信号提取；`211` 最终诊断摘要；`272` 账户选择器归认证恢复而非成功；`341` 代理错误帧；`414` 合同不完整时仍有诊断路径。 |
| `probe-aistudio-message-preview`（4） | `17` 循环对象/BigInt 仍转发；`31` 不调用 getter/`toJSON` 且限制宽度；`45` 投影失败仍转发原对象；`53` 共享引用与循环区分、保留稀疏位置。 |
| `probe-aistudio-object-storage`（6） | `11` 分块、空、精确上限；`21` 声明/实际溢出及销毁；`31` 小对象不预分配全预算；`46` 卡住的 body 超时和清 timer；`74` 拒绝不受限的 adapter 及脱敏；`84` S3 镜像取消信号和缓存客户端释放。 |
| `probe-aistudio-pending-buffer`（5） | `5` 部分帧和已初始化字节；`21` 碎片输入几何扩容；`42` 单连接上限；`52` 共享容量和释放；`71` 扩容计入旧容量且分配失败回滚。 |
| `probe-aistudio-publication`（3） | `49×3` `traffic`、`required`、`replay` 的摘要、产物和镜像合同。 |
| `probe-aistudio-rpc-capture`（5） | `12` 两个 RPC 均完整才记 captured；`92` 完整对优先；`174` header 忽略大小写保留；`297` 同 URL 按请求次序归因；`347` 请求 ID 不依赖数组长度而单调递增。 |
| `probe-aistudio-rpc-identity`（5） | `12` generation ID 链不一致；`97/191` 两处 `appId` 来源不一致；`285/365` 提示文本/流响应中的 UUID 不作 `appId`；均断已捕获但不可 replay。 |
| `probe-aistudio-rpc-model`（2） | `12` `modelPath` 来自请求槽位；`98` 不从提示或响应流推断。 |
| `probe-aistudio-rpc-replay`（3） | `13` 成功完整对优先于早期拒绝；`125` 分离 `appId` 和 generation ID；`207` 并列验证字段缺失、可 replay、响应失败三种摘要。 |
| `probe-aistudio-runtime-state-file`（3） | `17` BOM/UTF-8、缺失及无效文件；`32` 先按实读字节限额再解析；`39` CLI 错误与脱敏。 |
| `probe-aistudio-storage-path`（3） | `11` 路径边界及 Windows 别名；`24` 已有链接后代；`37` 受限原子镜像及读写 key 拒绝。 |
| `probe-aistudio-transport`（6） | `14/49/88` 直连、显式代理和 bypass、Chromium launch options；`124` 回环代理预检诊断；`179` launch 失败诊断；`226` close 销毁 socket。 |
| `probe-aistudio-ui-actions`（5） | `12` remix modal 操作顺序和记录；`90` 关闭非破坏 overlay、拒绝预算按钮；`169` 显式账号正例；`244` 等待输入框及 click；`333` 提示、提交状态和时间间隔重试门控。 |
| `probe-aistudio-ws-admission`（17） | `33/67` close 排空时间戳、持久化及在途 send；`92/102` 握手超限与精确上限；`112` 声明超限无须等待 payload；`125` 回环 TCP 碎片与正常分发；`144` 持久化失败关 socket 并脱敏；`155/169/180/195` 生命周期连接、帧数、预览字节、跨连接共享预算；`222/230/240/250` 出站单帧、批量/key、跨次发送、回压；`259` 压实保留部分帧；`276` 握手 deadline 只到期一次并清理。 |

这些证据层次不同：Luma executor 测试使用真实 Node 服务、回环 HTTP 和合成 Playwright；Luma SSE 与 WS admission 使用真实本地传输；AI Studio RPC/UI 的子进程用例仍是合成协议数据或页面替身。均不等于真实 Chromium、供应商账号或线上端到端验收。

## 记录 63

非 Gemini 主清单尾段已登记：从 `scripts/tests/producer-browser-context-transport.test.mjs` 到 `scripts/tests/udio-transport-bounds.test.mjs`，共 **50 个文件，351 个顶层注册**。另有 **29 个仅在父测试未跳过时才注册的 CDP 子例**；全部启用时共 **380 个注册节点**（含父测试）。本轮只读，未修改文件、未运行测试、未访问上游。已核对注册、参数表和以下重点断言；不是测试通过回执，也不把所有辅助函数内部行为视为已证。

### 优先复核的薄弱断言

- **Producer 清理失败被测试固定为成功**：`scripts/tests/producer-worker-lifecycle.test.mjs:79–90` 将 `close-error` 明确列入 `result.ok === true`，事件序列仅证明调用过 `context-close`、随后清临时目录并输出。若目标合同要求清理失败阻止成功，现有测试不是漏测，而是锁定了相反行为；是否为有意的 best-effort 合同需核对生产所有者，不能只改断言。
- **四例共用泛化失败结果**：`scripts/tests/udio-generation-cli.test.mjs:19–23` 的 `bad-ids`、`bad-song`、`failed`、`foreign` 只断 `ok === false` 和一次提交。错误阶段、具体分类、该不该开始轮询均未区分；四例可能因同一个无关错误全绿。
- **“所有外部 Actions 锁 SHA”是文本匹配**：`scripts/tests/security-release-gates.test.mjs:65–72` 只检查正则命中的 YAML `uses:`，显式忽略 `docker://`，也未断言有非零且符合预期的匹配数量。不能把该测试作为全部外部引用均被解析、分类和验证的证据。
- **“不读外部状态/不整文件缓冲”未直接观察读取**：`scripts/tests/udio-browser-storage.test.mjs:30–34` 只断返回 `null`；`:96–107` 断超限错误和外层 `null`。两者都没有独立 I/O 或分配哨兵，读过再丢弃仍可满足断言。
- **跳过条件不是验收**：Suno 三个 CDP 父例依赖 `GATEWAY_SUNO_CDP_TEST_BROWSER` 与 `GATEWAY_SUNO_CDP_TEST_ROOT`（`suno-browser-generation-cdp.test.mjs:11–16`、`suno-native-model-cdp.test.mjs:10–14`、`suno-worker-cdp.test.mjs:11–15`）；Udio 父例依赖对应的 `GATEWAY_UDIO_CDP_TEST_BROWSER` 与 `GATEWAY_UDIO_CDP_TEST_ROOT`（`udio-generation-cdp.test.mjs:11–14`）。两项 Bash 发布合同在 Windows 未设置 `GATEWAY_TEST_BASH` 时跳过（`security-release-gates.test.mjs:241–244,287–289`）。本轮未核验 CI 是否给这些入口配置了变量。

### 逐例登记

路径均为 `scripts/tests/<文件>.test.mjs`。`×N` 为同一注册行实际展开的顶层实例；测试体内表驱动分支不另计。CDP 子例单列。

#### Producer：135 个顶层注册

| 文件 | 注册行及实例 |
|---|---|
| `producer-browser-context-transport`（15） | `14/24/41/61/72` 各 ×2：fetch、stream 分别测 deadline 取消、精确上限及 UTF-8、溢出清理、读错误脱敏、拒绝重定向；`83` terminal 取消并解锁；`101×3` 分段 final、相似事件名、覆盖事件名；`116` 碎片 CRLF 与长空白。 |
| `producer-conversation-material`（7） | `11` 字段别名与数值；`26` worker 导入及所有权源码合同；`40` EOF SSE 与会话 ID；`51` 工具分段、重试提示和建议；`65` 媒体顺序及扩展名；`69` 歌词/时间戳投影；`76` proposal 别名与 confirm 内容。 |
| `producer-input`（3） | `5` 默认、时间下限和布尔；`17` 缺字段错误区分；`24` 正常解析、无效 JSON 和字段错误。 |
| `producer-media-traversal`（7） | `14` 深度优先与共享引用；`26×4` 深、宽、URL 数、循环；`36` 精确边界；`42` 序列化 status 路径拒绝过深数据。 |
| `producer-node-transport`（6） | `7` 读失败及脱敏；`19` 字节超限取消；`33` 重定向禁止；`46` 精确上限和 UTF-8；`64` 实际本地 Fetch 取消 stall 并关 socket；`86` 本地重定向目标未收到请求。 |
| `producer-page-conversation-transport`（10） | `19/29/50/64` 各 ×2：POST、GET 分别测 stall、超限、读失败、精确上限；`75` POST 和 SSE 共享预算；`98` 拒绝重定向且保留正常流。 |
| `producer-page-flow-deadline`（5） | `24×4` bootstrap、creative、confirmation、status 的迟到结果；`41` 单调时钟下仅传剩余预算。 |
| `producer-page-polling`（15） | `50` 入口源码调用合同；`56` 无外层词法作用域的回调；`67×2` creation/confirmation 的流式 job；`80` 确认别名、请求正文及流材料；`105×10` 缺 clip、会话 HTTP/缺 job、流 HTTP/错误事件、缺会话 ID/视频 job、状态 HTTP、取消、完成缺资产。 |
| `producer-page-status-body`（3） | `16` 解码后溢出及取消；`34` 精确上限与 UTF-8；`53` 禁止重定向。 |
| `producer-page-status-deadline`（5） | `12` 轮询等待 deadline/清理；`29×2` network/body 脱敏；`45×2` headers/body stall abort。 |
| `producer-profile-safety`（7） | `19` profile 名边界；`27` 不克隆链接后代；`38` 克隆失败清临时根；`46` 直接调用者先校验；`55` 允许显式选择链接根；`68×2` profile 层链接和 Network 嵌套链接。 |
| `producer-profile`（3） | `14` 显式目录与名称 trim；`25` 显式既存可执行文件优先；`33` 仅复制选中状态，保留源和 cache。 |
| `producer-response-allocation`（6） | `15×3` browser context、page conversation、page status 小响应；`36` Node 小响应；`47×2` Node/browser 重复扩容保留字节。 |
| `producer-stdin`（5） | `32` 原始空白与拆字节；`43` 空与精确上限；`55` 溢出清监听；`64` 等 EOF 超时；`74` 异常和提前关闭一次结算。 |
| `producer-stream-budget`（9） | `21/25` 各 ×3：Node/序列化 page 分别拒绝过多帧、单帧过多行、过多忽略行；`34` 精确上限；`43` CR 单独换行；`51` CRLF 多行与 EOF。 |
| `producer-tool-summary-budget`（7） | `5/13/20/25` 深度、宽度、键名长度、全局预算；`33` 循环可序列化；`39` 原型名仅作为数据；`45` 诊断裁剪仍保留 job 身份。 |
| `producer-video-flow`（10） | `48` pending 与请求顺序；`63` 对应视频资产；`83×8` 会话 HTTP/坏 JSON/缺 job、流失败/缺会话 ID、缺视频 job、状态 HTTP、终态失败。 |
| `producer-worker-lifecycle`（12） | `59/68` 超长 stdin、坏 JSON 脱敏；`80×10` `page-success`、`page-error`、`empty-page`、`node-result`、`ephemeral`、`context-error`、`navigation-error`、`close-error`、`launch-error`、`missing-browser`。 |

#### Qwen、Security、Stitch：50 个顶层注册

| 文件 | 注册行及实例 |
|---|---|
| `qwen-web-session-worker`（6） | `40` 缺 token 不 fetch；`49` token 回退及 model/chat；`75` 认证失败保留先前状态、不建 chat；`84` 凭证写入；`111` seed/form 负例与已有账号顺序；`141` CLI 错误只输出一次。 |
| `security-ci-policy`（11） | `16` OSV 覆盖锁；`30` 扫描器来源及 SARIF 限制；`44` withdrawn `spin` 锁定；`57` 异步 TLS 依赖；`66` Tauri API/CLI/Rust 次版本；`84` action pins 与触发器；`98` CodeQL plan/query/report；`111` 按语言并发；`116` 报告权限和超时；`131` secret scan 只读脱敏；`144` Dependabot 根和批量限制。 |
| `security-release-gates`（20） | `37/49/61/65` ref→SHA、扫描读固定 SHA、并发组、Action pins；`76×3` Windows、tag、Docker caller；`109/117/133/157` Rust 全量、main PR 扫描、同次产物、dotfiles；`172/185` Windows guard 变异和输入矩阵；`211` tag 复核；`242/287` 产物校验与 source gate（条件 Bash）；`356/360/373` Docker 发布、变异、严格结果；`387` 可复用策略 job。 |
| `security-release-triage`（3） | `16` 历史决策位置及计数；`30` 旧路由决策不外推；`50` 仅未修改的信息性 advisory 可凭依赖图证据处理。 |
| `security-report`（7） | `29` OSV clean/findings/alias；`39` 不完整、畸形、抑制、不一致；`62` 不同包版本同 advisory；`73` 输出和 runner 异常；`106` Gitleaks 退出码及脱敏；`129` npm 审计结果分类；`140` Docker npm strict/advisory 与执行失败。 |
| `stitch-auth`（3） | `7` 产品范围 cookie；`16` 导航后读取且关闭；`25` 导入验证失败仍关闭。 |

#### Suno：56 个顶层注册，16 个条件子例

| 文件 | 注册行及实例 |
|---|---|
| `suno-browser-capture`（11） | `18` 页范围、预算、origin/path；`30` 排除旧 feed 和非 POST；`40` 第二次提交不读 body；`46/54` 队列与累计预算；`69` 错误优先及脱敏；`81/88` HTML/坏 JSON/HTTP；`100/108` timeout、迟到、stop；`114` 不把重定向当成功。 |
| `suno-browser-clip-state`（6） | `5` 完整 ID 集及上限；`12` 无效状态；`17` 保持顺序和隔离无关歌曲；`22` 原 clip 失败/取消；`28` 未知状态/资产缺失/部分；`34` feed 上限与重复 ID。 |
| `suno-browser-generation-cdp`（1＋7） | `14` 条件父例；`70×7` `partial`、`chunked`、`gzip`、`html`、`http-error`、`bad-json`、`duplicate`，核生成计数、租约及借用页面。 |
| `suno-browser-generation`（10） | `21/27/30/33/36/39/42/47/50/56` 部分快照顺序、坏 ID、重复 feed、提交失败、原 clip 失败、禁止拼接不相交快照、超时、外账号 feed、no-wait 完整 ID、失败 click 清 waiter。 |
| `suno-browser-worker`（10） | `14/20/27/34/48` 提示字段、cookie、终态及资产、状态/媒体/错误形状、可执行文件；`63/76` 借用及拥有页面；`88` challenge 不按 Escape；`99` EasyBrowser 租约路径；`133` CLI 验证。 |
| `suno-executor-service`（1） | `8` 版本化 executor 认证、provider 隔离和 binding receipt。 |
| `suno-native-model-cdp`（1＋9） | `12` 条件父例；`61×9` `description`、`prompt`、`wrong-prompt`、`custom`、`instrumental`、`continue`、`unknown`、`duplicate`、`service-worker`，检查网络计数、精确模型、输出脱敏与租约。 |
| `suno-native-model`（8） | `8/16/42` wire 字段、prompt 形状、route 范围；`50/56/62` arm 前拒绝、单次放行、continuation 失败；`68` 清理 handler 所有权；`77` 未绑定响应不读 body。 |
| `suno-worker-cdp`（1） | `13` 实际 CDP 的成功、错误分支共享一个注册：释放租约、不关借用页面。 |
| `suno-worker-lifecycle`（7） | `26/31/36/41/48/53/58` 借用成功、challenge、拥有成功、close 失败、release HTTP 失败、attach 失败、CLI 预算。 |

#### Udio：110 个顶层注册，13 个条件子例

| 文件 | 注册行及实例 |
|---|---|
| `udio-auth-scope`（4） | `9` 同名跨站 cookie；`17` 精确分片名和连续下标；`27` 混合 cookie jar 中正确提供商；`36` browser callback 校验 localStorage origin。 |
| `udio-browser-storage`（11） | `30/36/45/54` 读边界、写边界、key 形状、junction；`66/77/88` 原子 roundtrip、硬链接隔离、目录目标；`96/109` 读写限额、旧状态保留；`118/136` 过滤共享凭证、不以无关状态覆盖认证状态。 |
| `udio-browser-worker`（18） | `27/37/49/62/72/90/97/112/130` 输入、资产、HTTP 分类、分片 auth、CDP detach、状态持久化、借用页、challenge/重试、CLI 错误；`157×9` `owned-success`、`owned-request-error`、`persist-error`、`borrowed-success`、`borrowed-lookalike`、`borrowed-missing`、`launch-error`、`context-error`、`close-error`。 |
| `udio-capture-next-generate`（4） | `79` 入口 helper；`102` 目标请求/响应监控；`159` hook 由 browser owner 安装；`171` 缺 CDP 的安全错误。 |
| `udio-diagnostics`（3） | `8` 保留元数据而不含凭证；`27` 循环/抛错 detail；`39` entry 大小不随原 payload 或 track 数增长。 |
| `udio-generation-cdp`（1＋13） | `14` 条件父例；`69×13` `partial`、`chunked`、`gzip`、`html`、`http-error`、`bad-json`、`duplicate`、`challenge`、`failed`、`wrong-model`、`missing-model`、`conflicting-model`、`prior-inflight`。 |
| `udio-generation-cli`（11） | `15` 完整集合及顺序；`20×4` 四种畸形/不相关失败；`26×2` disjoint、timeout；`30/35/38/43` challenge 不重提、总时限、no-wait、清理失败。 |
| `udio-generation-state`（9） | `17/25/30` 提交 ID、song 形状、状态；`36/41` 未完成不报完成、原 ID 与顺序；`47/54` 总时限、累计预算；`61/70` 不重放或回显错误文档、HTML/坏 JSON。 |
| `udio-manual-browser`（9） | `23/36/52` 归一化、profile 克隆白名单、锁错误过滤；`57/64/76` auth/header、浏览器失败回退、认证与变更条件写入；`110/119/135` JSON 读取、对象持久化、复用 live helper。 |
| `udio-native-finalize`（2） | `26` 清理期间捕获失败不返回成功；`30` 迟到 Service Worker 预检不得修改借用页。 |
| `udio-native-model-lifecycle`（5） | `21/28/33/39/44` 迟到注册与所有权、非 POST、单槽消耗、读失败脱敏、未 arm 的提交拒绝。 |
| `udio-native-model`（10） | `28` 精确模型不重写；`34×5` `different`、`missing`、`wrong-type`、`bad-json`、`oversized`；`40/45/50/55` 第二次提交、缺绑定、受 Service Worker 控制、冲突别名。 |
| `udio-native-submit`（8） | `40` 先设有界页级 owner 再 click；`51×6` `html`、`native-error`、`duplicate`、`timeout`、`click-error`、`ready-error`；`60` 忽略非 POST 和外部 origin。 |
| `udio-runtime-state-body`（6） | `6/12/33/42/51/65` 精确字节、溢出不消耗后续 chunk、SDK stream 优先、buffer/typed array、小块、无效类型及 iterator 释放。 |
| `udio-state-scope`（3） | `5/16/28` cookie 域语义、精确 origin 与 top-level 字段、secure/partitioned 范围。 |
| `udio-transport-bounds`（6） | `28/36/46/54/63/70` 溢出 cleanup、UTF-8 跨界、stream 错误、空 body、小碎片、128 KiB 精确边界。 |

已到 `scripts/tests` 顶层 `.test.mjs` 的 ASCII 尾部。本批不重新登记 Gemini 文件、不把辅助夹具计入测试，也未盘点其他目录的测试入口。

## 记录 70

已登记剩余 `scripts/tests/gemini-*.test.mjs`：从 `gemini-canvas-browserless.auth.test.mjs` 到 `gemini-web-capture-session.test.mjs`，共 **41 个文件、590 个顶层测试实例**。逐项展开了注册层的参数循环；不把测试体内的输入表当成独立实例。本轮只读，未修改、未运行、未访问供应商。

仅排除已审的 `gemini-canvas-browser-pool*.test.mjs` 和非测试夹具。`export-gemini-*` 不匹配本轮 `gemini-*`，不据此声称已覆盖。本轮范围已到末尾，无下一 Gemini 文件；ASCII 后继 `locked-worker-dependencies.test.mjs` 已在前批交付。

### 优先复核

- `scripts/tests/gemini-canvas-diagnostic-boundaries.test.mjs:10–28`：测试用替身 `fetch` 检查固定 origin、`redirect: "error"` 与调用次数，没有实际触发重定向。能证明调用端交给 Fetch 的配置，不能证明目标端没有收到请求。
- `scripts/tests/gemini-canvas-browserless.video.test.mjs:98–111`：两个用例明确锁定**预算过期后仍有操作**：轮询在固定 sleep 之后仍调用；已有 URI 时会用 `timeout: 0` 发起下载并写资产，只维持 `ok: false`。这是实际断言，不是推测；如果产品合同要求总 deadline 后禁止新 I/O，需先核对 owner 对 `timeout: 0` 的解释及过期策略。
- `scripts/tests/gemini-canvas-browserless.image.test.mjs:32–44,97–103`：官方响应的 HTTP 失败分支明确期望写 Imagen 资产且 `error === null`，仍保留 `ok: false`；fallback 失败则断言不写资产。两条路径对失败响应的副作用不一致。若为诊断保留有意设计，可维持；不能将现有用例概括为“失败响应从不发布文件”。
- `scripts/tests/gemini-canvas-program-handle.execution.test.mjs:141` 明确覆盖“成功输出后压下 context close 拒绝”，Broad 也有 `scripts/tests/gemini-canvas-image-edit-broad.execution.test.mjs:106` 的同类合同。这和“清理失败不得报成功”是不同策略，登记时应保留区别。

### 逐例登记

表内文件名均相对于 `scripts/tests/`，省略 `.test.mjs`。`×N` 表示同一源码行注册 N 个实例。

#### Browserless：220 个

| 文件后缀（均以 `gemini-canvas-browserless.` 开头） | 注册行与证据范围 |
|---|---|
| `auth`（23） | `8` 固定签名向量；`13` cookie 路径/顺序；`29×4` 域匹配；`35` 缺 cookie 与无效 URL；`40` 更新顺序和不可变性；`51` browser hints；`60/68` 最小 key-only / signed headers；`81×4` signed × referer 选项；`93/102/111` 同源无签名、表单、query 保留；`126×5` 五类端点的尝试顺序。 |
| `generate-content`（12） | `12×2` 文本 HTTP 成败；`30` 无响应；`40×3` L16、PCM、Ogg 资产；`61` 无音频及失败响应有音频；`76×4` text 请求、TTS 请求、首写、第二写异常；`83` 原生 Node 文本组装与隔离归档。 |
| `image`（20） | `13×3` 400/403/429 门槛；`25` 官方 JSON 门槛；`36×2` inline 优先与失败 HTTP 的 Imagen；`49×7` 各回退位置有资产即停；`63/89/97` 签名及请求正文、缺 URL 回退、fallback 失败不写；`108×4` 官方、exact、custom、write 抛错。 |
| `material`（12） | `26/35/44/57/65/70/82/92/105` 缺根、最新状态、handle 优先级、BOM/坏 JSON、读目录失败、profile 优先级、BFS、时间与显式路径、同时间优先级；`114×2` object/runtime 深度；`121` 去重与派生 handle。 |
| `music-lifecycle`（12） | `9/23/36/50` 超时后的事件、在途 body、在途 raw write、并行音频；`65×6` 三次 send、一次 read、两次 write 各失败；`90/102` 成功解绑、同步 close 防重入。 |
| `music`（22） | `10` 材料 URL；`21×4` 显式、browser 材料、contract、默认端点归档顺序；`34×2` 两种 setup 字段只发送一次；`51×3` string/text reader/coercion；`62×3` 三类 MIME 资产；`77/86` 分块及无效消息；`100×2` 两个 timeout；`112×2` error/close；`121×3` 两处写 JSON、构造异常。 |
| `options`（17） | `36×5` 五类操作别名；`41/51/65/76/85/92/102` 未知操作、URL 优先、归档/上下文、提示、脱敏、默认值、材料回退；`114×3` duration 输入；`120/125` `NaN` 旧语义与缺存储前归档。 |
| `payload`（22） | `10/18/26/36/44/52/60` MIME、文本、TTS、图像、视频、候选文本、无有效文本；`67×2` camel/snake 音频；`75/82/88/98` 音频默认、空值优先、图像扫描/默认；`104×4` 四种 Imagen 字段；`109/119/123/136/145` Imagen 优先及无效集合、视频 URI、摘要完成态与非对象。 |
| `pcm`（6） | `7/14/39/49/56/61` 默认参数、首个有效值、WAV、L16 字节交换、typed bytes/空数据、边界错误。 |
| `requests`（35） | `9/25/36` 端点准入、用户内容下载不读写账户会话、exact 不轮换；`54/80` 各 ×3，JSON/GET bytes/GET JSON 的成功停止与耗尽；`94/110/126/137` custom 顺序、空候选和早停、显式禁 key、表单轮换；`149×3` disabled/already present/no token；`158` 表单成功；`168×18` 六个发送入口分别注入 fetch、body、archive 错误，检查不额外重试。 |
| `response`（7） | `7/15/20` 文本、旧 cookie 形状、二进制；`29×2` text/bytes 读失败；`35/43` 日志脱敏与 JSON/预览边界。 |
| `video`（22） | `10/18` URL 和 quota；`29×4` contract、相对、绝对、默认 URL；`39/49/55/66` preflight 重试、非目标错误、quota、缺 operation；`75×2` 两类轮询 URL；`89/98/106/114` poll 失败、过期轮询、过期下载、完成错误与下载失败；`123×6` exact、json、sleep、poll、bytes、write 失败。 |

#### 诊断与 Broad Image Edit：79 个

| 文件 | 注册行与证据范围 |
|---|---|
| `gemini-canvas-diagnostic-boundaries`（3） | `10` 固定 origin/redirect 配置；`31` host 分类；`41` 实际 UTF-8 字节限额、取消及解锁。 |
| `gemini-canvas-diagnostic-output`（1） | `8` 新运行不覆盖旧证据。 |
| `gemini-canvas-image-edit-broad.capture-lifetime`（16） | `16×12` request headers、response headers、request body、CDP finalize、CDP response、response text，各自完成/拒绝两种迟到；`57/77/90/103` 保留外部监听、排队回调不读 payload、单解绑失败不影响其他、stop 后不能再挂监听。 |
| `gemini-canvas-image-edit-broad.capture`（20） | `18/37` 首 marker、顺序及窗口；`49/66` 各 ×2 request/response 的过滤与 headers fallback；`74/86/95` 二进制 finalize、失败文本元数据、Latin1；`110/125/134/150/160/176` CDP 过滤、读取失败、大小未知/累计、返回结果字节、并发、已知空 body；`185/195/207` body 选择、native 已准入、误报长度；`218/232` WS 阶段及 secondary polling。 |
| `gemini-canvas-image-edit-broad.execution-lifetime`（15） | `15` 成功只移除自有监听；`29×9` pages/new page/CDP session/Network.enable/goto/screenshot/storage state/最终 JSON/stdout 各失败；`39` launch 失败无所有权；`49/59` 各 ×2，成功及截图失败路径的解绑失败和阻断迟到上传。 |
| `gemini-canvas-image-edit-broad.execution`（13） | `9/31/40/52/62/71` 输出顺序、空 context、新图预览、等待二次 poll、无 marker、style/键盘；`81×2` 缺 browser/profile；`90` 缺 source override；`98×3` goto、截图、最终 JSON 失败；`106` context close 拒绝。 |
| `gemini-canvas-image-edit-broad.native-response`（4） | `35/50/59/70` 同 URL 独立身份与未知长度、压缩超限不整读、stop 不发布、声明长度不能单独授权 native read。 |
| `gemini-canvas-image-edit-broad.page`（7） | `10/18/41/48/65/74/84` 原生 import 不启动、DOM 形状和边界、空及 evaluate 错误、隔离多块 blob、空/失败 blob、命名与 MIME、写失败。 |

#### Program Handle：284 个

| 文件后缀（均以 `gemini-canvas-program-handle.` 开头） | 注册行与证据范围 |
|---|---|
| `adoption`（2） | `7` readiness 先于导航；`19` adoption 保留在途证据和监听 owner。 |
| `capture-budget`（14） | `10/18/25/33/39/49/60/71/79/87/102/115/126/134`：UTF-8 输入与累计、转义保留、深/宽、选项不放宽、release 一次、记录耗尽、adoption 共享预算、过大请求/响应、native 并发、cookie/body 共享、过期失败、脱敏、拒成功及关闭。 |
| `capture-metadata`（21） | `7` 截断；`17×3` 三个代理 marker；`23/34/43/52` 80 条、cookie header 优先、端口顺序、cookie 读取失败；`59×10` 十个 RPC ID；`66/72/80` 不扩展到 pool RPC 集、StreamGenerate 来源、代理端点。 |
| `cdp-sessions`（7） | `6/23/33/54/66/81/93` readiness 后恢复、外 context、嵌套 owner、迟到 disposer、迟到 session、突发 session 预算、命令饱和。 |
| `contract-reuse`（18） | `11/18` 前置条件和 app path；`29/47/58/70/83/93` 各 ×2 music/video：同 app 优先、分别跨路径 fallback、response-only、batch 匹配及模型、排除外 app、RPC 优先；`114/122/129/142` 视频假 ready、本地化优先级、action 组合、零与缺 duration。 |
| `evidence`（30） | `10` 去重/强制转换；`21×4` app/conversation/response/share 正则复用；`28` app path 汇集；`35×5` transport sanitization；`38/49` 端点推导、合并；`59×7` ID 归一化；`62/69/77/85/94/101/114/123/131/137` pair 元数据、重复扫描、hint、去重、路径、分级选 pair、fallback、终页优先、代理候选、尾斜杠。 |
| `execution-cleanup`（13） | `16×4` 成功/截图失败 × 是否 adoption；`37/54/75` 各 ×2，detach 抛错、迟到响应、迟到 cookie；`96×3` launch/pages/capture 未取得资源。 |
| `execution`（26） | `8/37/44/60/72/81` 产物先于 stdout、空 context、popup、代理早退、回退、样式；`89×2` music/video；`99/110` 刷新后不下载、超时最后快照；`119×13` pages/capture/readiness/goto/share snapshot/follow/before snapshot/new chat/mode/after snapshot/invoke/object key/stdout；`126/133/141` launch、摘要写、close 拒绝。 |
| `interaction`（31） | `11×4` music/video × play/download；`25/32/41` 无效动作、回退 timeout、无样式；`48×2` 低/高 attempt；`61/75/82/95/100/106/115` 样式和求值、share 轮询及异常、prompt 可见/失败、候选、new chat；`123×3` image/music/video 控件；`136×3` popup/same_page/none；`161` click 失败；`186×2` input/textarea；`201/210/217` contenteditable、不支持回调、键盘退路；`227×2` 两种发送按钮失败；`235` textbox 失败不聚焦。 |
| `invoke-reuse`（21） | `11/18` 路径和图像组装；`45×16` 缺 contract、ready、显式 target、代理组合、音乐 action/快照/标记、视频 busy/placeholder/rate limit、操作隔离等 progress 表；`54×3` music/video/image 完整组装。 |
| `media`（22） | `9×11` MIME 优先表；`12/23/30/37/43/52/69/76/81/91/99` URL 判定、精确去重、评分、摘要、同分规则、RPC、网络时间顺序、反向重复、anchor、currentSrc、跨来源排序。 |
| `merge`（17） | `9` 空输入；`25×5` 相邻 lane rank 的双到达顺序；`33/46/54/63/72` 空值、target 独立提升、同分、候选排序上限、动作 metadata；`82×4` UI 状态优先；`85/91` 二阶段 schema 与新快照。 |
| `network-capture`（13） | `7×3` request/response/WS 独立 owner；`25/34/46/57` 外部监听、换页、RPC 形状、无关 URL 不读；`68/79` 各 ×2 text/cookie 迟到成功或失败；`89×2` music/video 只记 URL。 |
| `network-stop`（11） | `6×2` text；`19×4` music/video × 迟到成功/拒绝；`32/42` 迟到 cookie、旧 capture 不改 live state；`63×3` 排队 request/response/WS 不读 payload。 |
| `response-admission`（7） | `5/16/37/61/70/78/87` 按需且一次、并发上限保留占用、跨 session 同 ID、UTF-8、缺 ID、嵌套编码、共享协议预算。 |
| `response-binary`（7） | `6/18/30/38/48/57/67` 二进制保真/一次、压缩与低报、观察长度、预算拒读、stop settle、仅元数据视频、stop 后惰性 reader。 |
| `response-capture`（16） | `5` 完成后保身份；`20×2` 声明长/压缩超限；`33×2` null/0 不证明空；`44×4` HEAD/204/304/显式零长度；`53/61/73/82/98/107/115` 边界字节、重定向复用、网络失败、stop 在途、启动回滚、缺身份、消费者拒绝。 |
| `response-migration`（2） | `5/27` OOPIF 迁移保留 method/预算、迁移不重置计费。 |
| `snapshot`（6） | `30/53/71/83/89/97` catalog 与 hint、媒体及 textbox、循环 history、截图失败后已写 JSON、evaluate 不产出、JSON 失败不截图。 |

#### Gemini Web：7 个

| 文件 | 注册行与证据范围 |
|---|---|
| `gemini-web-capture-compat`（3） | `16` 有界 WebChannel 的精确匹配；`27` 固定兼容请求不转发无关字段；`53` 只接受解析出的助手候选。 |
| `gemini-web-capture-session`（4） | `47` 新 transport 只触发一次、校验导入 cookie；`67` 恢复会话须走 replay；`74` 缺 bootstrap/transport 错误且脱敏；`87` 超时与关窗口在一个注册内循环，检查解绑和拒绝迟到生成。 |

## 记录 76

`git ls-files --cached --others --exclude-standard` 对账得到 **296 个** `scripts/tests/*.test.mjs`。本轮从 `development-quality.test.mjs` 到 `flowmusic-auth.test.mjs` 补审了此前交付记录无法逐文件确认的 **9 个文件、75 个顶层注册实例**，其中 `export-gemini-*` 是 **3 个文件、29 例**。未执行测试、未修改文件。

### 主清单对账

| ASCII 区段 | 文件数 | 证据状态 |
|---|---:|---|
| `aistudio-*` 至 `cursor-unsupported-protocol-evidence.test.mjs` | 77 | 清单已核：AI Studio 11、Antigravity 1、ChatAIBot 2、ChatGPT 29、credential 1、Cursor 33。当前可见交接没有这 77 个文件的旧逐例回执，**不能仅凭当前记录判定已审或遗漏**；本轮未重审这一段。 |
| `development-quality.test.mjs` 至 `flowmusic-auth.test.mjs` | 9 | 本轮逐例补审，见下表。若主台账已有相同路径，按路径去重。 |
| `gemini-canvas-browser-pool*.test.mjs` | 91 | 先前交接明确已收完整组，本轮不重计。 |
| 其他 `gemini-*` | 41 | 上轮已登记 590 个实例。 |
| `locked-worker-dependencies.test.mjs` 至 `probe-aistudio-ws-admission.test.mjs` | 28 | 前批已登记 177 个实例。 |
| `producer-browser-context-transport.test.mjs` 至 `udio-transport-bounds.test.mjs` | 50 | 前批已登记 351 个顶层实例及 29 个条件子例。 |

上述区段以外没有其他主清单文件。仍需主台账确认的是前 **77 个**文件的逐例收录情况：若旧回执齐全，则主清单已无续点；若没有，续点是 `scripts/tests/aistudio-auth-worker.test.mjs`，终点是 `scripts/tests/cursor-unsupported-protocol-evidence.test.mjs`。

### 本轮逐例登记

下表路径均为 `scripts/tests/<文件>.test.mjs`。同一行上的 `×N` 是注册层实例数；测试函数内的表不另计。

| 文件（例数） | 注册行及覆盖 |
|---|---|
| `development-quality`（5） | `8` 产品验证与 advisory 独立且保留功能失败；`41` 发布严格审计及格式；`56` 格式差异仅在 formatter 成功且有效 diff 时分类；`66` 完整行数报告须与独立扫描一致；`87` 扫描证据先上传再评估严格发现。 |
| `effective-code-lines-runtime-artifacts`（12） | `9` 仅批准字节获分类且仍计量；`19` 无批准 registry 保持 strict；`27` 内容/换行漂移；`40` 同字节其他文件、新版本、第一方文件无豁免；`50` 可选本地 payload 缺席；`56/65` registry/receipt 缺省或被修改；`74/89` 非法路径/未知字段、重复/无效记录；`102` receipt 严格绑定；`121` 证据路径和 junction；`134` 证据文档超限/畸形。 |
| `effective-code-lines`（19） | `46/60/72/77/82/89/96` Rust、JS、PowerShell、Python、shell/SQL、CSS/HTML、CMD lexer；`101/109/113` BOM/换行、非法 UTF-8、路径界限；`123/131/156/165` baseline 摘要、ratchet、精确例外、过期/失效；`205/224/234/244/258` 生成文件排除、换行哈希、checker 完整性、分级及 CI/文档。 |
| `export-aistudio-storage-state`（4） | `22` CLI help、环境变量说明、无 stderr；`48` object key 时间戳及 slug；`62` 拒绝路径逃逸；`90` 产品页面与认证 cookie 组合判据。 |
| `export-gemini-canvas-storage-state.runtime`（16） | `7/21/35` 页面去重及 identity、浏览器回调中的头像/账号/登录状态、verification 拒绝；`43×3` 三类暂态页面失效；`52×2` URL 与 evaluate 非暂态错误原样抛出；`59/70` preferred 页面优先及未命中顺序；`78×2` content/runtime 一路暂态失效时保留另一路；`90×2` 两阶段非暂态失败；`98/105` 空页和两路暂态、Error 与字符串分类。 |
| `export-gemini-canvas-storage-state`（9） | `22` CLI help；`48` 已登录但无 prompt box；`73` 非 Google cookie 域；`108` 二次验证信号；`141/163/179` 手动完成的已登录正例、challenge 与登出负例；`205` 按认证信号选页；`232` 页面 blob 中的 API key 去重。 |
| `export-gemini-web-runtime`（4） | `13` 默认第二账号；`18` StreamGenerate 精确匹配；`31` 精确验证提示；`38` 账户绑定 runtime 字段且排除 Business 字段。 |
| `flow-auth`（3） | `9` 产品 cookie、最小 bundle、缺失与上限；`21` 导入失败仍 close、拒绝相对临时根；`34` HTTPS 普通非 Secure cookie 与前缀规则。 |
| `flowmusic-auth`（3） | `5` 分片 Supabase 会话及外域负例；`17` 结构与大小校验；`24` 合成登录浏览器成功/失败均关闭、一次 cookie 读取。 |

**断言强度值得补记**：`scripts/tests/export-aistudio-storage-state.test.mjs:22–42` 与 `scripts/tests/export-gemini-canvas-storage-state.test.mjs:22–42` 用实际 CLI 子进程配置空的 `fake-browser.exe`，能证明 help 成功且诊断干净，不能独立证明“没有做过路径解析”，也无直接 launch 哨兵。`scripts/tests/flowmusic-auth.test.mjs:24–37` 明确断言关闭和读取次数，但标题的 “without generation” 没有独立的请求观测；失败分支也只验证返回 `Error`，未区分失败分类。

### 独立入口

主 CI 明确用 `node --test scripts/tests/*.test.mjs`，见 `.github/workflows/ci.yml:233,351`；Windows candidate 和 tag 发布也沿用这一 glob（`.github/workflows/build-windows.yml:122`、`.github/workflows/release-tag.yml:168`）。在 `scripts/` 其他位置没发现独立 `.test.*`。`scripts/tests/gemini-canvas-browser-pool.app-fixtures.mjs:2,15–24` 只导入并注册 `before/after`，不是额外测试文件。

仓库里另有 **2 个不在主 glob 的 `.test.mjs`**，本轮也完成静态登记：

- `apps/desktop/scripts/render-brand-icons.test.mjs`：**3 例**。`:73` ICO 首帧及完整尺寸顺序；`:80` 每帧像素、透明度和品牌笔画；`:84` 512px PNG 透明且与 Chromium 重渲染 SVG 的 SHA-256 相同。`:15–19` 要求实际本地 Playwright Chromium，不能算 Vitest 或 Playwright E2E 的一例。本轮未运行。
- `tools/cursor_sdk_operator/metadata.test.mjs`：**9 例**，`:38–48` 同一注册行展开。依次是 catalog 不作计费证明、拒绝 alias 替代、无效 catalog、未知错误不编造 status、保留 403、拒绝服务号、拒绝其他主体、拒绝另一 key、拒绝超长期凭证。`:11–35,49–51` 使用合成 SDK，检查不调用推理、阶段调用数、事件脱敏和最终分类，不是实际 SDK 认证或计费验收。

另盘到的**独立测试族，未在本轮逐例审阅**：

- Desktop Vitest：`apps/desktop/vitest.config.ts:3–17,22–45`。文件清单中 `apps/desktop/src` 有 481 个 `.test/.spec` 命名文件；实际收集以 `src/**/*.test.{ts,tsx}` 和两个 project 的 include/exclude 为准，不把 481 当注册数。
- Desktop Playwright：`apps/desktop/playwright.config.ts:9–24,31–35`，`e2e/` 有 6 个对应命名文件；与 Vitest 和独立 icon 脚本分开。
- Python：`tests/python` 有 82 个 `test_*.py`；另有 **8 个**独立 `tools/packaged-provider-fixture/test_*.py`，分别为 `test_commandcode_hosted.py`、`test_sap_catalog.py`、`test_sap_peer.py`、`test_sap_stored.py`、`test_sap_stored_stream.py`、`test_sensenova.py`、`test_sensenova_media.py`、`test_systemone_fixture.py`。`tools/packaged-provider-fixture/README.md:26–33` 明确区分单测入口与双 EXE runner，不能合并计为同一验证。
- Rust：根 `tests/` 另有 10 个顶层 `.rs` 测试入口（`smoke.rs`、两个 `*_contract.rs`、七个 `suite_*.rs`）。没有将它们或各 crate 的内联测试算入 Node 主清单。

## 记录 78

已补齐 Node 主清单首段的静态登记：`scripts/tests/aistudio-auth-worker.test.mjs` → `scripts/tests/cursor-unsupported-protocol-evidence.test.mjs`，**77 个文件、434 个源码注册点，展开后 477 个顶层实例**。其中 AI Studio 54、Antigravity 1、ChatAIBot 10、ChatGPT 186、credential 1、Cursor 225。逐文件提取了注册点与测试体中的断言，复查了参数循环和重点用例原文；未执行测试、未修改文件。**本段没有未登记的后缀**。下一 ASCII 文件是 `development-quality.test.mjs`，已在上一批登记。

### 容易高估的断言

- `scripts/tests/aistudio-worker-boundaries.test.mjs:109–124` 是实际 CLI 子进程，但断言只覆盖退出码 `1`、`ok: false`、`runtimeStateObjectKey is required.`；没有独立的 browser-launch 哨兵，不能单独证明浏览器从未启动。相比之下，`aistudio-auth-worker.test.mjs:29–32` 明确注入 `capture` 哨兵并断 `captured === false`。
- `scripts/tests/aistudio-http-execution.test.mjs:47–52` 用 `waa_failed` 分类和 generation 调用数为零，证实 proof 失败后没有发送 generation；标题里的 “or falls back to a browser” 未单独观察。
- `scripts/tests/chatgpt-profile.test.mjs:54–57` 没有缺失断言：`await access(...)` 是文件存在的有效检查。但只证明目录存在，不单独证明未 launch。
- `scripts/tests/chatgpt-browser-requirements.test.mjs:60–74` 的 11 个负例断言请求次数为 1，且拒绝消息不含一个特定 marker；它们未区分各输入所对应的错误分类。这里的 `]) test(...)` 在 `:71`，不能用只匹配行首 `test(` 的扫描计数。
- `scripts/tests/chatgpt-worker-lifecycle.test.mjs:65–75` 明确将 `close-error` 与 `success` 一起断言为成功；事件序列证明调用过关闭和后续清理，不证明关闭成功。是否应改变合同需另核 owner。
- 两个原生 Chromium 用例需 Windows 且显式设置 `GATEWAY_TEST_NATIVE_CHROME=1`（`chatgpt-cookie-persistence.native.test.mjs:22–26`、`chatgpt-verification-recovery.native.test.mjs:20–22`）；POSIX closed-input 在 Windows 跳过（`credential-automation-closed-input.test.mjs:9–10`）。均只计注册，不计通过。

### 逐例索引

文件均在 `scripts/tests/`，省略 `.test.mjs`。`×N` 表示同一行实际注册 N 例；测试体内的参数表不另计。

#### AI Studio、Antigravity、ChatAIBot：65 例

| 文件 | 注册行与覆盖 |
|---|---|
| `aistudio-auth-worker` | `11` 只交付 scoped bundle，调用阶段仅 bootstrap/models；`29` 相对根先拒且不 capture；`35` 认证与无效 catalog 错误不回退。 |
| `aistudio-http-audio` | `8` RIFF、采样率、PCM 字节；`17` 原始 PCM 与 mp3 缺 encoder；`24` 采样几何；`29` 未完成 speech 拒绝。 |
| `aistudio-http-cookie-import` | `8` 目标页面及账号索引；`15` cookie scope/expiry、无浏览器 storage；`26` 拒绝无效材料及无关站点。 |
| `aistudio-http-execution` | `24` 新 proof、一次 generation、完成文本；`38` 坏配置零请求；`47` proof 失败零 generation；`55` generation 失败只发一次；`61` 缺 native helper 零请求；`74` 未校验 interpreter 不调用 proof engine；`91` 媒体字节计入 proof。 |
| `aistudio-http-media` | `9` image/audio/video/PDF wire；`19` 输入限制；`31` 图像/语音配置槽；`45` inline media 不要求正文；`52` PCM 合并与 thought 隔离；`61` 别名及 OpenAI parts；`77` 专用转录；`86` 拒绝多候选。 |
| `aistudio-http-package` | `28` hash、源和许可包；`38` 漂移、notice、路径及 build kind，失败不落目标；`54` 链接和超大 manifest。 |
| `aistudio-http-runtime` | `8` 运行时发现不靠 cwd；`16` ffmpeg 仅受信任绝对 PATH。 |
| `aistudio-http-transport` | `5` 目的地准入；`12` 实读超限取消；`31` 状态、脱敏、一请求；`48` 登录重定向；`63` Drive consent 与登录失效区分。 |
| `aistudio-http-wire` | `10` 受限 scope/签名；`19` 请求槽、文本绑定顺序；`31` terminal 和 thought 过滤；`41` 重复等值 delta 保留。 |
| `aistudio-manual-login-browser` | `10` 手工登录参数；`16` 捕获期 loopback debugger 参数；`25` FlowMusic 背景模式选项；`35` 清理限自有临时 profile。 |
| `aistudio-worker-boundaries` | `31/40/49/65` 文本路由、解析顺序、合成 tool call、设置；`74×5` 0/125/126/65535/65536 字节帧及部分帧；`89` 状态来源；`109` CLI 结构化拒绝。 |
| `antigravity-oauth-external-config` | `8` 固定公开安装客户端默认值、显式运行时覆盖；属于源码合同检查。 |
| `chataibot-session-lifecycle` | `15×5` `none/probe/launch/close/copy`，断子进程结果、事件和清除克隆，不改源 profile。 |
| `chataibot-session-probe` | `58` 缺认证无 quota 且关闭 IndexedDB；`67` cookie 优先、账号/有效期/模型/quota；`86` preferred localStorage 优先；`97` IndexedDB 材料与非 JSON quota 失败；`107` 每 store 扫描边界。 |

#### ChatGPT、credential：187 例

| 文件 | 注册行与覆盖 |
|---|---|
| `chatgpt-browser-import-wire` | `11` 实际回环 CDP，显式页、session/catalog、借用 browser 不关闭；`102` 实际 socket stall 归读超时。 |
| `chatgpt-browser-import` | `5/10/19/31` 本地端口与选页、精确 origin/debugger 范围、Web 材料和真实 expiry、三类 token 失败。 |
| `chatgpt-browser-interaction` | `14/28/37` 固定阶段与空 consent marker、deadline/cancel、拒绝命令文本和非文件。 |
| `chatgpt-browser-locale` | `5/12/18` 显式优先、HTTP language list 与拒绝项、默认回退。 |
| `chatgpt-browser-login` | `28/35/40/46/52/60` 登录后调试、capture 关闭、未认证、人工超时、歧义、总预算；`68/83/98/110/119` readiness/重试、终态验证失败、CDP 读超时、清理失败分别保留成功或原错误。 |
| `chatgpt-browser-probe` | `9/39/49/57/75` 序列化探针与新 token、bootstrap、既有 proof 迭代边界、HTTP 不转 UI、cookie shape。 |
| `chatgpt-browser-requirements` | `24` prepare→finalize→conversation，仅终 token；`42×8` prepare/finalize × 302/401/403/503；`54` 未知 mode 零请求；`71×11` 缺/空/过大/多字节过大/控制字符 token、array、非 JSON、坏 JSON、超大 body、Arkose、缺 Turnstile；`77` 缺 final token、可选 SO 为空。 |
| `chatgpt-browser-verification` | `35/56/70/78/87` challenge 等 consent、重复/403 不再开窗、总预算、关闭失败不冲突、三阶段迟到不恢复。 |
| `chatgpt-capture-metadata` | `6/22/34/44/56` header 脱敏、数量和名称上限、URL 投影、继承与原型字段、超长 URL 替换。 |
| `chatgpt-cookie-persistence.native` | `22` 条件原生 Chromium：跨手工→capture profile cookie、实际 CDP 重试、优雅退出与回收。 |
| `chatgpt-credential-publication` | `15/28/38/45/58/69/102` 硬链接不覆盖、rename 失败、POSIX `0600`、并发原子、序列化失败不改旧文件、原错误与 cleanup、Windows 重试边界。 |
| `chatgpt-im215-transport` | `8/18/26/33` 超限、abort 与 redirect 配置、流失败、精确大小/UTF-8；`57/78` 本地 Fetch stall 关连接与真实重定向负例。 |
| `chatgpt-login` | `8/23/31/43/49/60/65/73/82` 有界页面状态、分类、auth 链接、缺 seed、OTP、非验证页、email surface、cookie/上下文 readiness、精确按钮匹配。 |
| `chatgpt-mailbox-cancellation` | `7/17/35/42/56/78/99/111/120` 预取消、reader 与监听、成功清监听、总体 deadline、detail 取消、调用者取消、迟到 code、聚合预取消、日志脱敏。 |
| `chatgpt-mailbox-service` | `13/24/31/36` 三端点 redirect/abort、流失败、统一大小、HTTP 分类。 |
| `chatgpt-mailbox` | `18/29/36/44/60/71/90/99` 引用优先、正文/HTML/marker、session 选取、最近邮件、IM215 配置与 detail、恢复上下文、即时/轮询。 |
| `chatgpt-native-cleanup` | `16/24/37/50/60/69/78` 优雅关闭、OS 退出与迟到 callback、终止 helper、未知状态、仅杀自有进程、仍存活不删、新错误脱敏。 |
| `chatgpt-native-login-process` | `34/56/78/92/102/110` 启动顺序、verification 复用、等待关闭、时间边界、无 PID 不终止、Windows 路径；`141×5` 保留端口、超大 endpoint、page socket、外来 browser、外部 host。 |
| `chatgpt-page-catalog` | `11/22` 固定目录请求和 slugs、失败仅有界元数据。 |
| `chatgpt-page-session` | `19/27` 导航不访问与网络失败分类；`39×5` 401/403/429/503/200 HTML；`50/61/74` challenge 区分、固定同源 session、坏 JSON/超限。 |
| `chatgpt-profile-safety` | `9/18/49` profile 名、链接后代及失败清理、直接选中链接。 |
| `chatgpt-profile` | `20/32/43/54/60/76` 归一化、seed/错误、路径优先、新目录、克隆 allowlist、缺源。 |
| `chatgpt-session-material` | `20/29/40/47/66/71` cookie 解析/去重、JWT expiry 解析非验证、最新材料、文件目标、失败不输出。 |
| `chatgpt-stdin` | `27/37/47/57/67` UTF-8、超限、未 EOF、空/精确限额、error/close。 |
| `chatgpt-ui-relay` | `9/17/23/30/40/66/73/88/116/143/162/180` prompt、缺 prompt、助手文本、导航、关联解绑、头部脱敏、提交失败、迟到、默认不读请求/响应 body、记录上限、每请求最多一次读。 |
| `chatgpt-verification-recovery.native` | `20` 条件原生 Chromium：consent、单 profile复用及窗口回收。 |
| `chatgpt-web-extension` | `13/19/26/32` 扩展权限/无主动抓取、材料 allowlist 和 expiry、坏材料、活动 cookie store。 |
| `chatgpt-web-session-worker-helpers` | `9/16/23/30/50` 陈旧/新/重复助手文本，认证错误与正常页。 |
| `chatgpt-worker-lifecycle` | `66×6` `success/close-error/navigate-error/persist-error/launch-error/missing-browser`；`79/87/93/100` 超大输入、语言兼容、新 token、legacy handshake。 |
| `credential-automation-closed-input` | `9` POSIX 子进程关闭 OS stdin 后仍活着，独立于 Windows fixture。 |

#### Cursor：225 例

| 文件 | 注册行与覆盖 |
|---|---|
| `cursor-coding-evidence` | `16/30/37/45/56` read/edit/test 顺序、安全投影、same-process runner/错误分类、工具隔离、final 必须晚于工具。 |
| `cursor-fixture-evidence` | `8` 目录内有界普通文件。 |
| `cursor-gateway-acceptance` | `21/28/48/65/84/109/119` 共享路由、unknown 管理结果/失败恢复、歧义拒绝、归因回执、一次请求、输出预算、数字码保真。 |
| `cursor-metered-protocol-evidence` | `9/22/34/60` usage、DashScope 形状、计量审计匹配、AWS EventStream CRC/顺序/用量。 |
| `cursor-native-protocol-evidence` | `26/40/59` JSON/SSE 等价、拒绝虚假用量或坏终态、工具对象及 discriminator。 |
| `cursor-protocol-client` | `18/31/44/56/62` 单请求、不重试和脱敏、缺证 cached tokens、SSE DONE、WS 失败分类。 |
| `cursor-protocol-evidence` | `22/28/39/54/63/79/89` SSE 边界、Responses 重建、Chat 重建、安全回执、审计归因、Unicode、负例范围。 |
| `cursor-remote-account` | `42/58/72/80/89/100/133/147/160/173/183/207` 大 catalog、余额 presence、身份先行、同身份才读、Free 百分比、替代来源关闭、selector 非计费证明、单 Run、输出不外泄、不刷新/重放、终态与未知交付区分、尾部损坏。 |
| `cursor-remote-allowance` | `7/22/36/49` 百分比独立、缺/零非 entitlement、坏响应、两次固定读取及清理。 |
| `cursor-remote-diagnostics` | `11/30/37/54/72/92` 已知 schema、固定字段、personal scope、403 不被默认值掩盖、并行收尾、catalog 不遮住 dashboard。 |
| `cursor-remote-errors` | `21/33/45/59/66/77/89/101/121/137` 固定 enum、未知类型、可选 details、独立诊断预算、畸形 envelope、禁止误成功、retry presence、明确 action、坏 hints 保留主错误、未知 schema。 |
| `cursor-remote-image-ipc` | `41/50` 初始 IPC 限额含 LF，不能扩大 grant/continuation。 |
| `cursor-remote-images` | `43/53/68` 同序 inline 树、MIME/URL/编码/大小、防止校验前读取账户。 |
| `cursor-remote-lifecycle` | `74/94/109/123/139/146/161/173/180/195` 单 login/Run、限流、提示不引发重放、阶段分类、只读模式、过期、journal 投影、启动/准入/终态 journal 故障。 |
| `cursor-remote-message-signals` | `7/21/37/59/75/88` 固定词汇、缺 typed detail、升级状态、否定上下文、无效输入、独立 hints。 |
| `cursor-remote-model-selection` | `8/21/35/47` alias 证据不改写、元数据不默默归零、variant 参数/Max、CLI 端点合同。 |
| `cursor-remote-parameter-proto` | `12/24/37/50` tag/presence、alias/参数/retention/Max、重复与畸形、仅成功完整 unary。 |
| `cursor-remote-receipt` | `18/30/42/56/69/78/85/98/117/139` 写失败取消、身份归因、短写 fsync、close 分离、容量上限、fsync 失败关闭、独立 journal、真实子进程退出、hints 保持 advisory、过滤非法 hints。 |
| `cursor-remote-runtime` | `51/56/69/94/101/107` 单 verified Run、inline 字节、拒绝条件与不重放、嵌入 IPC、失败脱敏、thinking 分离。 |
| `cursor-remote-saved-once` | `111/130/152/170/179/187/194/206/221` bind 后 ASK、各前置 gate、终态不重试、回执准入、取消、并行收尾、compatibility 证据不造假、不放宽、未知 label 零 I/O。 |
| `cursor-remote-saved` | `48/61/81/92/106/117` archive 只读、选择/模式/expiry、摘要、共享路由绑定、文件准入、根及 revision；`196/215/225/234/245/253/261` 只读诊断、身份拒绝、并行收尾、billing 分类、revision 变化、参数封闭、回执失败零请求。 |
| `cursor-remote-server-config` | `7/28/45/69/84/102/112` enum/alias、路由缺省、升级 metadata、歧义拒绝、版本有界、选定配置拒绝、固定读取。 |
| `cursor-remote-session` | `21/29/48/64/77/94/111/126` 显式会话与期限、Run 消耗一次、busy/quit、EOF/expiry、收尾、登录 pipe、非法命令输入、实际子进程 stdin。 |
| `cursor-remote-text-session` | `12/26/39/51/66/80/90/102` 本地上下文、KV 与清零、拒绝不支持动作、限额、显式 decoder、terminal 后禁止发送、metadata 兼容、notice 非正文。 |
| `cursor-remote-thinking` | `16/27/43/61/70` UTF-8 碎片、安全分离、schema 与预算、终态限制、BOM 保真。 |
| `cursor-remote-tool-lifecycle` | `37/42/49` 单一工具续接顺序、错误/关 pipe、回压和取消。 |
| `cursor-remote-tool-worker` | `20/66/85/102` 回压下事件顺序、EOF 及时失败、阻塞写抑制后续、writer close 唤醒。 |
| `cursor-remote-tools` | `16/23/38/51/59/67/80/93` MCP schema/回传、单调身份、拒绝未知/并发/重复、native shell 排除及预算、本地数字与远端准入分离、服务器状态、工具 alias、不可复用 correlation。 |
| `cursor-remote-transport` | `86/107/118/129/142/154` 本地 TLS/H2 目标、HTML 拒绝、证书、授权前不发 header、发送回执、media type；`167×2` duplex/open 或 half-closed；`209×2` cancel/timeout；`228` 一条真实流；`262×4` valid/truncated/oversize/unsupported gzip；`281` 异步结果仍在同一已验证流。 |
| `cursor-remote-wire` | `12/25/37/53/69/89/115/132` 准入后才默认、重复/整数、错误标签、ProtoJSON、HardLimit presence、personal 请求范围、selector、未知结构。 |
| `cursor-remote` | `22/32/52/63/78/91/117` 认证与账号/目标边界、单 ASK、opaque selector；`129/135/144/153/168/198/208` Connect 分片、EOF、拒绝动作/错误、terminal、诊断、尾部、预算；`215/223/247/254` 显式参数、真实 CONNECT 拒绝、调用者不能覆盖目标、真实代理 stall。 |
| `cursor-scenario-evidence` | `16/25/38/49/55/66/74` 独立矩阵、退出/空输出、六次操作顺序、仅安全证据、真实本地合成样例、失败→通过、PowerShell 退出码。 |
| `cursor-unsupported-protocol-evidence` | `6/32` native JSON/stream 与 relay scope；拒绝把成功、范围错误或泛化错误当成预期负例。 |

实际本地进程、浏览器、CDP 或 HTTP/2 的夹具证据，与源码合同、VM 或合成传输的证据分开；本轮均不构成运行通过或上游验收。

## 记录 107

296 个 Git 跟踪的 `scripts/tests/*.test.mjs` 中，恢复回执有逐文件证据的为 295 个。唯一余集是 `scripts/tests/gemini-canvas-browser-pool.test.mjs`：回执 `[51]` 的对应区间有 20 个跟踪文件，但逐例正文只列了其余 19 个。全清单没有文件名含 `upload` 或 `verify` 的匹配项。

已静态补审该文件。它是普通 Node 测试入口，恰有 **5 个无条件顶层 `test()` 注册**，无循环展开、条件注册或子测试：

- `:4,16`：分别断言含登录文案的可输入界面不拦截，以及无输入框的登出落地页拦截。两个样本同时改变文案和输入框状态，不能单独证明输入框对结果的影响。实现见 `scripts/gemini-canvas-browser-pool-app.mjs:57–68`。
- `:28`：断言账号 `1` 作用于根 URL、Canvas URL、既有 `/u/0/` 页面，以及 share URL 的 `?authuser=1`。未单独覆盖 `programUrl`、非 Gemini 域或已有查询参数。实现见 `scripts/gemini-canvas-browser-pool-input.mjs:9–45`。
- `:56,75`：分别断言显式关闭的 context 和所属 browser 断开时返回 `{ recreate: true, adoptedPage: false }`。只验证复用判定，不验证真实重建，也未断言 `newPage` 或 `pages` 未调用。实现见 `scripts/gemini-canvas-browser-pool-context.mjs:10–47`。

逐文件静态审阅至此为 **296/296**。未执行测试或构建，未修改文件。未独立核算全局顶层注册总数；回执 `[62]` 的 29 条 CDP 条件子例仍应单列，不并入顶层计数。
