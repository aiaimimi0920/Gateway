# Neuro UI 组件库接入规范

管理控制台前端（`apps/desktop`）统一复用独立设计系统仓库 `NeuroDesign` 的 `@neuro/ui` React 组件包，不在 Gateway 仓库内维护第二套通用模态框、表格、选择器或按钮皮肤。

---

## 1. 本地开发与同步流程

Gateway 在 `apps/desktop/vendor/` 使用 NeuroDesign 构建的 npm 包，`package-lock.json` 锁定其完整性。新检出、CI 和 Docker 均不需要相邻的设计系统仓库，也不需要额外凭据。

```powershell
npm ci --prefix apps/desktop
npm run typecheck --prefix apps/desktop
```

组件仍在独立的 NeuroDesign 仓库维护。更新时从明确的设计仓提交执行 `npm run pack:ui`，将新版本 tarball 放入 `apps/desktop/vendor/`，更新该目录的来源和摘要记录及 `package.json`，再用 npm 更新 lockfile 并从干净安装验证。不要把本机 `file:` 目录链接提交到 Gateway。

---

## 2. 组件库与网关控制器的职责边界

- **主题与字号**：`UiThemeProvider` 持有系统明暗模式、`localStorage` 与根标签属性，向 `NeuroProvider` 传入解析后的模式并映射 100%–150% 字号缩放 token。
- **交互原语归 `@neuro/ui`**：`Dialog`、`ConfirmDialog`、`Tabs`、`Disclosure`、`DataTable`、`PopupSelect`、`MultiSelect`、`SearchCombobox`、`Field/Input/Select`、`Switch`、`Button/IconButton/CopyButton`、`ActionTooltip` 与 `ToastViewport` 统一接管焦点陷阱、Escape 层级、Portal 弹层定位、表头吸顶与复制 Promise 状态。
- **业务状态与安全边界归 Gateway**：
  - 路由草稿自动保存、修订 CAS、`x-secret-grant` 敏感授权续期、`SecretPatch`（`keep/replace/clear`）与连接身份变更清理仍由 `apps/desktop/src/features/` 下的业务 hook 独立控制；
  - 执行破坏性操作或后台异步任务期间的关闭保护、跨弹窗返回焦点计算（如 `providerCardDialogFocus.ts`）、迟到响应代际丢弃及 128 项批量上限均由网关业务控制器强约束，标准 UI 组件不自行宣布保存成功或越权发起请求；
  - Tauri 窗口拖拽、快捷键、本地设置子视图挂载与原生权限隔离保持在 `apps/desktop/src-tauri` 与宿主壳层内。
