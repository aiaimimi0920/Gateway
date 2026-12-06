# Node 逐例审阅

路径相对 `scripts/tests/`，编号是基线定义行。循环组逐个注明参数。

| 文件与位置 | 决定与独有回归 |
| --- | --- |
| `development-quality.test.mjs:8` | 保留：产品失败汇入覆盖门禁且与 advisory 独立；Windows、Linux 与前端的步骤仍分别接入。 |
| `development-quality.test.mjs:41` | 保留：发布路径显式 npm 审计、正式 Release 格式校验，以及 Docker 的双审计默认。 |
| `development-quality.test.mjs:56` | 保留：非空格式 diff 与进程/解析失败不能混为正常；后续可分别校验第二 formatter 和 git 的错误出口。 |
| `development-quality.test.mjs:66` | 保留：行数 JSON 必须与独立扫描一致，拒绝缺字段及伪造 totals；不视为 lexer 自身的验证。 |
| `development-quality.test.mjs:87` | 已更新：同一 job 内先上传，再严格拒绝；缺步骤不能用 `-1` 通过。 |
| `gemini-canvas-browser-pool-capacity.test.mjs:12` | 保留：容量默认值、下限、小数取整；不声称测试最大上限。 |
| `gemini-canvas-browser-pool-capacity.test.mjs:20` | 保留：选择算法计入 pending、区分留空和 all-busy。 |
| `gemini-canvas-browser-pool-capacity.test.mjs:33` | 保留：乱序输入选择最旧 idle，不能取更旧的 busy。 |
| `gemini-canvas-browser-pool-capacity.test.mjs:43` | 保留：下降到目标容量须一次排除多个且顺序正确。 |
| `gemini-canvas-browser-pool-capacity.test.mjs:54` | 保留：普通内层 clone 可清理、根和普通外部路径拒绝；没有声称测试链接解析。 |
| `gemini-canvas-browser-pool.capacity-lifecycle.test.mjs:6` | 已更新：加入另一较新的 idle，断言真实 registry 和底层 `close()` 只淘汰最旧 idle，而非只测选择函数。 |
| `gemini-canvas-browser-pool.capacity-lifecycle.test.mjs:24` | 保留：已就绪 busy 容量拒绝时不连接、不遗留 pending、不关闭旧项。 |
| `gemini-canvas-browser-pool.capacity-lifecycle.test.mjs:38` | 已更新：未完成连接先占用槽位，并应返回同一明确 `429` 错误码；完成后 pending 清零。 |
| `gemini-canvas-browser-pool.capacity-lifecycle.test.mjs:60` | 保留：TTL 只淘汰过期的 idle；容量未满时也是独立回收触发器。 |
| `locked-worker-dependencies.test.mjs:38` | 保留：打入四个生产根，排除杂项，移除源树后仍可以从包导入。 |
| `locked-worker-dependencies.test.mjs:56` | 已更新：真的安装 dev-only，断言包中不存在；仍覆盖嵌套 closure 和回边。 |
| `locked-worker-dependencies.test.mjs:69/missing` | 已更新：从锁选中但未安装的包必须按明确 `ENOENT` 退出。 |
| `locked-worker-dependencies.test.mjs:69/version` | 已更新：已安装包版本与锁不一致，验实际错误而非任意非零。 |
| `locked-worker-dependencies.test.mjs:69/dev` | 已更新：生产边指向 dev lock entry 的独立拒绝。 |
| `locked-worker-dependencies.test.mjs:69/unlocked` | 已更新：必需传递依赖不在锁中，且诊断点名。 |
| `locked-worker-dependencies.test.mjs:69/traversal` | 已更新：非法依赖名由名称校验器拒绝。 |
| `locked-worker-dependencies.test.mjs:69/unresolved-worker-import` | 已更新：打包后导入不能解析运行模块，区别于锁校验失败。 |
| `locked-worker-dependencies.test.mjs:83` | 已更新：源 scoped 祖先是 junction 时验证链接诊断，不能因目的地包缺失而误过。 |
| `locked-worker-dependencies.test.mjs:93` | 保留：缺可选包/peer 可继续，已安装必需 peer 被打入。 |
| `locked-worker-dependencies.test.mjs:106` | 已更新：必需 peer 缺锁时精确报错；标题不再声称存在开发祖先。 |
| `locked-worker-dependencies.test.mjs:112` | 已更新：同为非精确版本时也失败，区别于下一项 manifest 漂移。 |
| `locked-worker-dependencies.test.mjs:121` | 已更新：manifest 与锁根不一致，精确诊断。 |
| `locked-worker-dependencies.test.mjs:129` | 已更新：目的地 junction 不能收到运行文件；最终实物依旧检查。 |
| `locked-worker-dependencies.test.mjs:138` | 已更新：链接目录项被拒绝；标题不再声称只测链接文件。 |
| `locked-worker-dependencies.test.mjs:146` | 已更新：无依赖精简夹具走早退，目的地不产生 worker 包。 |
| `security-ci-policy.test.mjs:16` | 保留：锁覆盖集合、Go 模块与扫描失败语义；Go 的独立断言防止两套枚举同时漏扫。 |
| `security-ci-policy.test.mjs:30` | 保留：扫描器源码和待扫提交分离，standalone 发完整 SARIF、复用调用不重复上传。 |
| `security-ci-policy.test.mjs:44` | 保留：拒进入已撤回的 `spin` 版本；可按已知锁集合取子集。 |
| `security-ci-policy.test.mjs:57` | 保留：selfsigned 主版本、精确锁、不引入 node-forge；不等同真实 async TLS 跑过。 |
| `security-ci-policy.test.mjs:66` | 保留：跨 Cargo/npm 的 Tauri major/minor 兼容，允许独立 patch；不同于 binary 名称。 |
| `security-ci-policy.test.mjs:84` | 保留：Security/CodeQL action 固定 SHA 与真正触发事件。 |
| `security-ci-policy.test.mjs:98` | 保留：CodeQL 只读 plan 输出实际被语言矩阵消费及正确查询集。 |
| `security-ci-policy.test.mjs:111` | 保留：不同语言独立队列，只对 PR 取消，不能用全局并发组替代。 |
| `security-ci-policy.test.mjs:116` | 保留：被检查 job 的最小权限与超时，不扩大为所有 job 的验证。 |
| `security-ci-policy.test.mjs:131` | 保留：secret scanner 下载哈希、完整历史、只读、脱敏和严格门禁。 |
| `security-ci-policy.test.mjs:144` | 保留：Dependabot 生态、扫描目录、频率和 PR 限额；宜改成按生态归属断言。 |

修改后的 `development-quality`、`locked-worker-dependencies` 和 `capacity-lifecycle` 三套：`node --test` **25/25 通过**。`security-ci-policy` 基线定向通过；纯容量选择文件目前为静态审阅。

`gemini-canvas-browser-pool.test.mjs` 五例：`:4` 同文案下切换输入框状态，明确可输入与被拦截的边界；`:16` 保留纯登录落地页；`:28` 把账号范围验证扩展到 `programUrl`、原查询参数及非 Gemini 地址；`:56` / `:75` 分别确认已关闭 context 与断开的 browser 均不读取 pages。不声称进行了真实 context 重建。改后定向 5/5。

## 浏览器 worker：已更新的独立回归

路径缩写为 `gemini-canvas-browser-pool.<后缀>.test.mjs`。

| 基线位置 | 处置 |
| --- | --- |
| `media-assets:68` | 已更新：无分值、无限分值分别走共同评分；都必须胜过弱直达目标、又输给更强的有限分，避免直接接受 `Infinity` 假绿。 |
| `media-navigation:8`（英／中） | 已更正标题：分别核对嵌套菜单点击顺序，不把成功路径当作等待上限验证。 |
| `media-navigation:53` | 已更新：确实等到订阅弹窗挂载，确认动作零次；错误点击不再依赖可能被生产 catch 吞掉的异常充当断言。 |
| `media-operation:82` | 已更新：三帧文字不同，超时回执须含末帧，保留有限等待和资源释放。 |
| `media-operation:96` | 已更新：跳过切换和提交后还须返回现成媒体字节，仍检查租约及监听清理。 |
| `media:442` | 已更新：先证明混合文案确有 `429` gate，再验证已完成 UI 不被遮蔽。 |
| `network-capture:61` | 已更新：不相关请求和响应不能访问载荷，不只检查空事件表。 |
| `network-capture:181` | 已更新：有可读长度的视频响应不触碰 `body`/`text`，同时保留 URL 去重。 |
| `network-registration:6` | 已收窄：验证部分监听注册失败后恢复初始状态；删除实际未启动的在途读取。`network-stop` 保留完成和失败的独立在途撤销。 |
| `no-key-music:68`（preview／page） | 已更新：文本读取确已开始，超时后完成但不能再解码，两条入口独立。 |
| `operation-ui:129` | 已更新：同一 DOM 点击分别配对有、无选中证据；两条用例观察一致的事件次序，只在有证据时成功。 |
| `payload:220` | 已更新：清理失败用例必须先执行一次 capture stop，再关闭独占临时页，清理错误不盖掉主请求结果。 |

定向运行：`media-assets`、`media-navigation`、`media-operation` 合计 51/51；`network-capture`、`network-registration`、`media` 合计 38/38；`payload`、`operation-ui`、`no-key-music` 合计 91/91，无跳过，含两个离线 Chromium 回调实例（Socket 使用页内夹具）。
