# Playwright 逐例审阅

基线 `apps/desktop/e2e/`。8 条全部逐例核对；实际执行分 desktop/mobile 两个项目。

| 基线用例 | 决定与证据 |
| --- | --- |
| `console.spec.ts:5` `bootstraps the administrator flow in a real browser` | 保留。真实 Chromium 驱动 `BootstrapPage` 的确认密钥 → session verify → 导航；API 为 mock，不等同后端登录验收。 |
| `console.spec.ts:22` `opens the current settings workspace after management login` | 保留。主 shell 登录后的可访问设置导航和主题入口；不是单组件渲染的重复证据。 |
| `console.credentials.spec.ts:12` `opens provider pool settings from the credential table and restores focus` | 已更新。保留父行键盘、WebDAV 明文告警、WebDAV/S3 取消、焦点返回和 Escape；推进超过 autosave 防抖后检查零 PUT，修掉初始 `null` 立即满足的断言。 |
| `console.credentials.spec.ts:80` `bounds provider rows, preserves expansion across pages and finds providers outside the current page` | 已更新。保留真实表格 `24/24/1` 分页、跨页搜索、清空后恢复展开；推进防抖后验零 PUT。 |
| `console.model-pool.spec.ts:4` `reorders model channels with the keyboard and persists the new routing order` | 保留。DOM 顺序、焦点及 PUT 的 `provider_ids` 顺序；组件回调测试不覆盖持久化请求。 |
| `console.provider-settings.spec.ts:8` `validates pool bounds, keeps secrets out of cancelled drafts and copies complete endpoints` | 已更新。保留窄屏溢出及完整复制、非法值拒绝、重复打开取消后的空稿和确认保存；记录完整 PUT 序列，取消后没有额外写入，后续保存不能掩盖先前发送的秘密。剪贴板为 stub。 |
| `console.live.spec.ts:68` `persists browser provider and model changes, routes a fixture request and reapplies the archived configuration` | 保留隔离运行。真实独立 Gateway/Redis、浏览器配置、loopback Chat、修订重新应用和模型目录闭环；默认测试禁跑不是退役。 |
| `console.refresh.live.spec.ts:4` `refresh discards an entitlement pool edit without committing to the live runtime` | 保留隔离运行。观测并阻断 PUT，检查真实 GET/ETag，刷新恢复原状态，推进 `1500 ms` 后仍零 PUT。 |

已执行 `npm run build:web`，然后对四个 mock spec 运行 Chromium 两项目，`--workers=1 --retries=0`，**12/12 通过**。两个 live spec 的 4 个项目实例尚未运行。
