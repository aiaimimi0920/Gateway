# 快速手测包与正式发布包

日常默认使用快速手测包，验证功能修复；仅用户明确要求正式发布时走完整 Release。
普通“生成 release 包”请求也按手测处理，除非明确提到正式发布/最终交付。

## 一条命令构建并交付

```powershell
rtk proxy powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/package-gateway-devtest.ps1 -Jobs 6
```

默认生成桌面版，输出到 `C:/Users/Public/nas_home/AI/GameEditor/Neuro/release/Gateway/gateway-devtest-<时间>`。
临时打包位于 `C:/Users/Public/nas_home/AI/GameEditor/linshi/gateway-devtest-packages`。
已存在的版本目录会报错，不覆盖、不自动停止运行实例、不携带 `.ng`。

仅构建或预览执行计划：

```powershell
rtk proxy powershell.exe -NoProfile -File tools/build-gateway-devtest.ps1 -Edition desktop -Jobs 6
rtk proxy powershell.exe -NoProfile -File tools/package-gateway-devtest.ps1 -Edition web -Jobs 6 -DryRun
```

日常服务商编码内循环（不提前出包、不污染主 `target/` 指纹）：

```powershell
npm run check:rust:fast --prefix scripts
npm run test:rust:crate --prefix scripts -- gateway-core
npm run test:rust:suite --prefix scripts -- smoke
npm run test:rust:tier --prefix scripts
npm run test:rust:fast --prefix scripts -- "test(<filter>)"
npm run test:rust:retest --prefix scripts -- "<test_name_substring>"
npm run check:effective-lines:fast --prefix scripts
```

`api` 无管理网页，`web` 包含管理网页，`desktop` 另含桌面启动器。
默认并发 `min(6, 逻辑处理器数)`，当未显式指定 `-Jobs` 且检测到本机其他仓库 `rustc` 并发或可用物理内存低于 6GB 时自动降至 3；可用 `-Jobs 1..32` 显式覆盖。
Cargo 的 jobs 控制 crate 任务并发，不等于同一 crate 的代码生成并发。

## 手测端口与数据隔离

快速手测入口在编译时为后端、桌面壳和前端统一设置
`GATEWAY_DEVTEST_ISOLATED=1`。这不是依靠启动脚本临时改环境的端口补丁：

- 手测后端默认端口为 **4200**；桌面本机连接、测试连接和地址显示使用同一默认值。
  桌面启动时若 4200 已占用，明确报错，不自动换端口、不接管或停止已有进程。
- 无显式数据目录覆盖时，两个 EXE 使用用户主目录下的 `.ng-devtest-4300`，
  不读取正式 `.ng`，也不自动复制在线服务的账号、凭据、路由或桌面设置。
  手测构建会忽略 EXE 旁已有的便携 `.ng`，防止复用当前在线实例的数据。
  `.ng-devtest-4300` 是沿用的历史手测目录名；调整端口不迁移或重建已有手测数据。
- 原有绝对路径 `GATEWAY_DATA_DIR` / `GATEWAY_UI_DATA_DIR` 覆盖仍有效；显式指定
  在线数据或远端地址意味着用户主动选择共享，并不再具备默认的本地隔离保证。
  直接运行后端时，显式 `PORT` 仍优先于默认端口。
- 正常构建和正式 Release 保持原有 **4200** 与 `.ng` 规则。正式构建入口拒绝
  继承 `GATEWAY_DEVTEST_ISOLATED=1`，避免把手测隔离参数带入正式包。
- 构建回执记录 `defaultApiPort=4200` 和 `isolatedDataDirectory=.ng-devtest-4300`。
  编译本身不会启动 Gateway、绑定端口或修改当前运行的 4200 实例。

## 编译与缓存

### 管理登录

手测前端在构建时设置 `__GATEWAY_MANAGEMENT_LOGIN_REQUIRED__=false`，本机
HTTP(S) 管理界面自动使用约定的测试管理密钥完成服务端会话校验，无需输入登录密码。
它优先于浏览器残留的旧手测密钥，不保存为正式包的登录会话；校验失败不会伪装成功。
远端地址不自动发送测试密钥，管理 API 的鉴权和 AI 调用密钥策略保持不变。

正式构建及未明确标记的普通构建默认值为 `true`，仍要求管理登录；正式构建入口
拒绝继承手测标记。部署启动器不得再为本机手测实例生成不同的随机管理密钥。
现有实例的凭据和数据不会由构建过程自动修改。

后端及桌面独立工作区均声明 `devtest` profile：`opt-level=1`、`lto=false`、
`incremental=true`、`codegen-units=256`、`build-override.opt-level=3`、无调试符号、保留溢出检查。
与正式 `release` profile 相互独立，不改写正式优化设置。

复用已安装的锁定依赖，不做 npm ci，不默认联网审计或升级；缺少依赖直接报错。
Cargo 使用 `--locked`。管理前端嵌入资源已解耦至 `crates/gateway-embedded-ui`，且构建脚本会对
`apps/desktop` 输入目录计算摘要：当前端源码未变化且产物就绪时自动复用现有 `dist/web` 与 `dist/tauri`，
避免纯后端改动反复触发前端打包与 Rust 重编；Rust 后端/桌面仍由 Cargo 的依赖指纹和增量缓存决定重编。
当前 Tauri CLI 没有自定义 profile 开关，因此手测脚本明确执行已配置的 `build:tauri`，
再通过 Cargo devtest 和 `tauri/custom-protocol` 构建嵌入静态资源的桌面程序，沿用
`tauri_build::build()`、配置及图标处理；不启动前端开发服务器，不复制历史 EXE。
若 Tauri 的资源目录或 beforeBuildCommand 改变，脚本会拒绝继续，要求同步维护该流程。

首次 `devtest` 冷构建需要生成独立缓存，可能仍耗时较长；后续同配置构建才体现增量收益。
不承诺未经实测的分钟数。手测包用于功能验证，不用于最终性能基准。

## 来源与验证

构建前后校验源码指纹；变化则拒绝生成凭据。凭据记录类型、profile、并发参数、
时间、源码指纹和 EXE 哈希。打包复用正式清单/哈希校验；类型不符、源码变化或文件
哈希不符均拒绝。手测包无法通过正式打包的类型检查，不能用改名代替正式重编。

日常只跑本次改动关联的检查；包完整性必查。启动相关改动及首次流程验证使用临时
数据目录进行隔离启动。未经授权不跑付费服务商测试，不反复全量回归。

## AI Studio 手测依赖

需要包含 AI Studio HTTP proof helper 时，构建宿主可显式设置绝对目录
`GATEWAY_AISTUDIO_RUNTIME_DIR` 后执行上述手测打包入口。该目录必须包含
`runtime-manifest.json`，固定上游版本、当前 `tools/aistudio-proof` 源码摘要、helper
与许可证文件的大小／SHA256；缺失、漂移、符号链接或越界路径均阻止出包。
最终载荷位于 `scripts/aistudio-http/runtime` 并纳入包校验，不导入 Cookie 或浏览器状态。
不设置此变量时维持原打包行为，不声称包内含 helper。Node >=22.22.0 和 MP3 可选的
ffmpeg 仍使用宿主安装；不自动安装、升级或分发编码器。

## 正式发布

```powershell
rtk proxy powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/build-gateway-release.ps1 -Edition desktop -UseInstalledDependencies
```

然后使用 `package-gateway-release.ps1`（默认 `BuildKind=release`），按现有正式发布文档
执行安全审查、包/运行验证并报告证据，交给用户做人工回归。严格流程允许有效缓存，
但不得拿 `devtest` 产物冒充正式包。旧凭据缺少 buildKind 时只兼容识别为 release。
