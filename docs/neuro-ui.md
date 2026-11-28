# Neuro UI 组件库接入规范

管理控制台前端（`apps/desktop`）统一复用独立设计系统仓库 `NeuroDesign` 的 `@neuro/ui` React 组件包，不在 Gateway 仓库内维护第二套通用模态框、表格、选择器或按钮皮肤。

---

## 1. 本地开发与同步流程

默认目录关系：设计系统位于 `C:\Users\Public\nas_home\NeuroDesign`，从 `apps/desktop` 指向 `../../../../../../NeuroDesign/packages/react/neuro-ui`（`.npmrc` 保持 `install-links=true`）。

首次检出或本地目录路径变化时，在 `apps/desktop` 执行绑定：

```powershell
npx --yes npm@11 install --install-links --ignore-scripts --prefer-offline --no-audit --no-fund @neuro/ui@file:../../../../../../NeuroDesign/packages/react/neuro-ui
```

日常修改 `@neuro/ui` 后同步产物并检查类型（请勿与同目录 `npm install` / 构建并发执行）：

```powershell
npx --yes npm@11 run ui:sync
npm run typecheck
```

`ui:sync` 仅增量构建 `@neuro/ui`、比对产物并在变化时刷新本地链接与单一 React 实例校验。打包分发后的 Gateway / 桌面应用已内联构建产物，运行时不依赖设计系统源码目录。

---

## 2. 组件库与网关控制器的职责边界

- **主题与字号**：`UiThemeProvider` 持有系统明暗模式、`localStorage` 与根标签属性，向 `NeuroProvider` 传入解析后的模式并映射 100%–150% 字号缩放 token。
- **交互原语归 `@neuro/ui`**：`Dialog`、`ConfirmDialog`、`Tabs`、`Disclosure`、`DataTable`、`PopupSelect`、`MultiSelect`、`SearchCombobox`、`Field/Input/Select`、`Switch`、`Button/IconButton/CopyButton`、`ActionTooltip` 与 `ToastViewport` 统一接管焦点陷阱、Escape 层级、Portal 弹层定位、表头吸顶与复制 Promise 状态。
- **业务状态与安全边界归 Gateway**：
  - 路由草稿自动保存、修订 CAS、`x-secret-grant` 敏感授权续期、`SecretPatch`（`keep/replace/clear`）与连接身份变更清理仍由 `apps/desktop/src/features/` 下的业务 hook 独立控制；
  - 执行破坏性操作或后台异步任务期间的关闭保护、跨弹窗返回焦点计算（如 `providerCardDialogFocus.ts`）、迟到响应代际丢弃及 128 项批量上限均由网关业务控制器强约束，标准 UI 组件不自行宣布保存成功或越权发起请求；
  - Tauri 窗口拖拽、快捷键、本地设置子视图挂载与原生权限隔离保持在 `apps/desktop/src-tauri` 与宿主壳层内。
