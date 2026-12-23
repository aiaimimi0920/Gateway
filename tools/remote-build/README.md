# Windows 笔记本受控编译

此入口针对已确认的 Herdr `lan-laptop`（`code` / `mjc`），项目和全部热资源位于
`C:/Users/Public/Project/Gateway`。不修改笔记本全局工具链，不控制其他项目终端。

## 来源与传输

1. 先冻结发送端工作树，核实 `git status`，只显式列入本任务新增文件。
2. `snapshot.py source --root <绝对项目根> --output <新目录> --include <新增路径或glob>`。
   所有 tracked 源文件及批准的 untracked 文件均按实际工作树字节打包。
   `.ng`、环境文件、部署数据、日志、数据库、输出截图及一般 `docs/evidence/` 不传；
   两个被 Rust `include_str!` 使用的 Luma 模型合同夹具明确保留。`output/` 目录只放行
   `src/upstream/dots/output/` 下的 `search.rs` 和 `tool.rs` 两个源码模块。
3. 保留真实 HEAD、tree 和允许的 source blobs，但不传省略路径的 HEAD blob。
   **这是不完整 Git 对象子集，不是完整 clone，不支持 checkout/reset/历史遍历。**
   `status` 会将省略的 tracked 输出如实呈现为删除；构建使用远端实际源码摘要，
   不能把发送端 HEAD 或发送端原始 fingerprint 当成完整还原凭据。
4. `transfer.py --terminal lan-laptop/<传输辅助终端> --root <远端项目根> --bundle <目录> --python <远端Python>`。
   7 MiB 分块经过 plan、chunk、archive、file 四层 SHA-256 校验；没有 SSH host-key 绕过。
5. receiver 与 runner 共用 `.build-tools/build.lock`，接收器不会与构建并发替换源码或工具。
   第一次源安装只接受仅有 `.build-tools` 的专用目录；更新要求上次源摘要保持不变。
   若更新删除了旧源码，先停止并明确处理项目内目标，不静默遗留或清理文件。

Git、Node/npm、PowerShell、nextest、rtk 和必要 native 工具从现有本机安装复制，
不携带全局 npm CLI、账号目录、Cargo 凭据或网络盘内容。Rust 使用项目私有安装的真实
`toolchains/1.98.0-x86_64-pc-windows-msvc/bin`，不依赖用户目录的 rustup shim。

## 远端执行

必须用私有 PowerShell 7，不能用 Windows PowerShell 5.1 运行此入口：

```powershell
& .build-tools/pwsh/pwsh.exe -NoProfile -File tools/remote-build/run.ps1 -Action preflight
& .build-tools/pwsh/pwsh.exe -NoProfile -File tools/remote-build/run.ps1 -Action fetch -Edition desktop
& .build-tools/pwsh/pwsh.exe -NoProfile -File tools/remote-build/run.ps1 -Action test -Filter 'test(dots)'
& .build-tools/pwsh/pwsh.exe -NoProfile -File tools/remote-build/run.ps1 -Action package -Edition desktop -VersionId gateway-devtest-<唯一名称>
```

长任务通过 `hc run --bg --on lan-laptop --cwd <项目根> ...` 启动，记录返回地址，
使用 `hc wait` / `hc read` 收取退出状态和日志。只预检不能算编译成功；
`fetch` 仅预取锁定依赖，测试和打包由负责构建的主代理明确启动。

默认 `Jobs=3`，复用主 `target` 和桌面自己的 `target`，不使用一次性空缓存。
`fetch/test/package` 前后核实所有 source 文件、HEAD 与 Git 可见输入集合。
每次操作记录命令、版本、source receipt 摘要、退出结果；成功包另列全文件哈希，
回执在 `.build-tools/receipts/`，手测包在 `.build-tools/packages/`。
这不替代生产账号真实请求、桌面交互或正式 Release 验收。

本地轻量契约测试：`python tools/remote-build/test_transfer.py`。

## 取回手测包

先在远端运行 `python tools/remote-build/artifact.py pack --root <项目根> --version <版本目录名>`，
它只接受成功 `package` 回执所列的完整文件集合，并重新逐文件验证 SHA-256。
随后本机运行 `python tools/remote-build/artifact.py pull --machine lan-laptop --root <远端项目根> --version <版本> --python <远端Python> --output <本机C盘新ZIP路径>`。
数据经 Herdr 分块读取，不开放额外 HTTP 服务，不绕过 SSH 验证；本地完整 ZIP 哈希一致才改为最终文件名，
并保存来源/构建/文件摘要回执。失败时保留 `.partial`，不覆盖既有交付。
