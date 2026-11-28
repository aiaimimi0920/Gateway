# 设置面板、局域网共享与桌面更新

桌面端（`gateway-ui`）与浏览器管理控制台共用五类设置：**常规、网络与共享、可观测性、同步与备份、关于**。主题、语言与模型名显示偏好保存在当前浏览器/WebView 本地存储（按 origin 隔离）；网络、管理安全、日志与备份作用于当前连接的 Gateway 后端实例。

| 关联专题 | 详细合同 |
| --- | --- |
| 出站代理策略 | [HTTP 客户端代理策略](http-client-proxy-policy.md) |
| 管理密钥双槽 | [管理密钥双槽](management-key-slots.md) |
| 加密备份与远端同步 | [同步与备份](sync-backup.md) |

---

## 1. 后端连接与桌面原生权限隔离

- **连接切换**：仅桌面端提供「本机受管后端 / 远端 Gateway」切换（仅接受无凭据/参数的 HTTP(S) 根地址或 `/ui/`）。桌面端先验证目标公开控制台可达，再保存配置并停止原受管本机 sidecar；目标不可达时保留原连接与进程。
- **WebView 最小权限**：后端提供的管理控制台页面**无任何 Tauri 原生 IPC 权限**。仅「后端连接」「桌面行为」与「关于/更新」挂载打包资产内的可信本地子视图（`main` / `gateway-local-settings`），经严格白名单与 revision 屏障通信，绝不向远端页面暴露文件系统、进程或注册表命令。

---

## 2. 桌面行为与显示偏好

- **模型名带供应商**：支持「关闭」「自定义别名不带供应商」「开启（附带去重供应商名）」三档，仅影响界面展示，不改写请求模型 ID。
- **防止休眠（Windows 桌面端）**：持久化于数据根 `desktop-settings.json` 的 `sleepMode`（关闭 / 保持系统唤醒 / 屏幕常亮），由独立线程持有 `SetThreadExecutionState`，退出自动释放，不修改系统电源计划。
- **关闭窗口与开机启动（Windows 桌面端）**：支持最小化到托盘（`tray`，`Ctrl+Q` 仍彻底退出并回收 sidecar）或直接退出（`exit`，默认）；开机启动使用当前用户 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\NeuroGatewayDesktop` 写入带数据根与 `--gateway-autostart` 的命令，无需管理员权限。

---

## 3. 局域网共享（LAN Sharing）

`GET/PUT /v1/internal/gateway/console/lan-sharing`（管理鉴权，`no-store`，持久化于 `console/lan-sharing.json`）：

- 缺省开启，保存后立即作用于后续入站请求（无需重启，不中断已在途流连接，也不修改进程监听网卡或系统防火墙）。
- 关闭时仅放行真实 TCP `ConnectInfo` 判定为本机 loopback 或当前主机网卡地址的请求（**绝不信任** `X-Forwarded-For` 等转发头），非本机设备统一返回 `403 / gateway_lan_sharing_disabled`；配置文件损坏时按关闭保护非本机请求并保留本机修复入口。

---

## 4. 诊断与脱敏日志导出

`GET/PUT /v1/internal/gateway/console/diagnostics/settings` 与 `POST .../diagnostics/export` 操作当前连接的网关后端：

- **保留策略**：默认不自动清理、不限容量；可选 3/7/30 天与 100/200/500 MB 历史上限，保存至 `console/log-policy.json` 并在该后端下次启动时清理已完成的历史日志（持有平台文件锁，不截断活动日志，拒绝符号链接/重解析点）。
- **白名单导出**：诊断 JSON 仅含版本、平台、PID、存储模式与日志策略（不含环境变量、路由凭据或密钥）；日志导出最多扫描最近 16 个文件（单文件 ≤256 KiB，超限标 `truncated=true`），逐条脱敏授权头、token/key/password 与 URL userinfo。

---

## 5. 桌面端关于与版本更新

- **发布源与校验**：读取官方仓库 `https://github.com/aiaimimi0920/Gateway` Releases 中匹配 `Vx.y.z` 的正式 Windows x64 桌面 ZIP 与官方 `.sha256`（自定义 HTTPS 镜像仅加速 ZIP 下载，哈希清单始终取自官方仓；`devtest` 手测包不自动覆盖安装正式版）。自动检查/下载/重启默认全部关闭。
- **安全切换与回退**：仅可信本地视图可执行更新，解压至数据根 `updates/` 子目录（校验整包 SHA-256、路径穿越、正式 `manifest.json` 与逐文件哈希，绝不覆盖旧版本目录或改动数据库）。有受管本机后端时先优雅排空，确认新进程启动成功后才更新活跃版本指针；启动失败自动尝试恢复旧桌面并记录 `updates/last-update-result.json`。
