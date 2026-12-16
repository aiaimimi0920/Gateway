<div align="center">

<img src="apps/desktop/public/favicon.svg" width="72" alt="">

# Neuro Gateway

**自托管 AI 网关，让聊天客户端、编程工具和应用服务共用一个入口。**

[下载 Windows 版](https://github.com/aiaimimi0920/Gateway/releases/latest) · [Docker 部署](deploy/README.md#quick-start) · [公网 VPS 部署](deploy/vps-nginx.md) · [快速开始](#快速开始) · [文档导航](docs/README.md) · [English](README.md)

[![CI](https://github.com/aiaimimi0920/Gateway/actions/workflows/ci.yml/badge.svg)](https://github.com/aiaimimi0920/Gateway/actions/workflows/ci.yml)
[![Docker](https://github.com/aiaimimi0920/Gateway/actions/workflows/docker.yml/badge.svg)](https://github.com/aiaimimi0920/Gateway/actions/workflows/docker.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

</div>

把服务商账号接入 Gateway，再给每个应用单独发一把密钥。以后换上游密钥、调整模型线路，或限制测试应用的用量，都不用逐个修改客户端配置。

![Gateway 模型池：同一个 Gemini 模型以 Vertex AI 为主路由，Gemini API 为备选](docs/assets/model-pool.zh-CN.png)

*模型池（演示数据）。把 Gemini API 拖到 Vertex AI 上方，就能将它设为主路由，应用里的模型 ID 不用改。*

## 你可以用它做什么

- **继续用熟悉的客户端。** 同一个网关可以接收 OpenAI Chat Completions、Responses、Anthropic Messages 和 Gemini 请求。能否流式输出、调用工具，取决于模型和接入渠道。
- **给不同应用分配账号和额度。** 将账号分组，按应用设置密钥有效期、请求次数或 Token 额度。停用某个应用的密钥，不需要更换上游凭据。
- **为同一个模型设置备选线路。** 除了调整渠道顺序，还可以指定兜底模型。同一会话优先复用仍符合条件的账号；流式响应开始后，网关不会自动重放请求。
- **查清一次请求为什么慢、为什么失败。** 在 **运维 → 请求排查** 按请求 ID 搜索，查看请求模型、实际模型、尝试过的服务商、耗时和错误信息。

除了对话，Gateway 还提供向量嵌入、[网页搜索与抓取](docs/search-fetch-tools.md)、图像、音频、音乐和视频接口。接入前可以先查[各服务商与渠道的支持情况](docs/providers/roadmap.md)。

## 快速开始

先准备一个有聊天模型使用权限的服务商账号。Gateway 将请求转发给你配置的服务商，不附带模型额度。

### 1. 启动网关

**Windows x64：** 在[发布页](https://github.com/aiaimimi0920/Gateway/releases/latest)下载 `Gateway-<版本号>-windows-x64.zip`，完整解压后运行 `gateway-ui.exe`。桌面端会启动本机服务，使用内置 SQLite，无需另装数据库或 Redis。

首次在本机安装且未配置管理员时，用测试管理密钥 `11011101` 登录。对外开放前请更换它。**不要把管理密钥填进聊天或编程客户端。**

**服务器：** 使用 [Docker Compose](deploy/README.md#quick-start) 部署 Gateway、PostgreSQL 和 Redis。启动前请检查监听地址并更换示例密钥和密码。升级已有实例时，先看[数据库迁移说明](deploy/README.md#postgresql-and-the-gateway-schema)。公网 VPS 发布、重载和回滚都需通过 [Nginx 大请求验收](deploy/vps-nginx.md#large-requests-fail-at-nginx-while-small-requests-work)。

### 2. 接入账号，给应用发一把密钥

打开本机控制台，默认地址为 `http://127.0.0.1:4200/ui/`：

1. **凭据池** → **添加服务商** → **添加账号**。按服务商要求完成认证，选择该账号能用的聊天模型。
2. 打开 **模型池**，确认目标模型至少有一个已启用的渠道，再复制模型 ID。若列表中没有这个模型，点击 **添加模型** 并关联渠道。
3. **密钥** → **新建密钥**。填入应用名称，选择包含该账号的权益组。未单独分组的账号归入 `default`。创建后复制 **Gateway API Key**。

### 3. 发出第一条消息

在兼容 OpenAI 的客户端中，把 **Base URL** 设为 `http://127.0.0.1:4200/v1`，填入刚创建的 **Gateway API Key**，选择上一步的 **模型 ID**。发一条简短消息，再到 **运维 → 请求排查** 查看这次请求用了哪个账号。

控制台的「复制 API 地址」复制的是服务根地址。如果客户端不会自动补上 `/v1`，请手动加一次。`/ui/` 是控制台地址，不是 API 地址。

<details>
<summary>用 PowerShell 7.1+ 发送请求，无需安装 SDK</summary>

先列出这把密钥能看到的模型。这一步只检查模型目录和访问权限，不能代替实际对话。

```powershell
$base = 'http://127.0.0.1:4200/v1'
$key = Read-Host 'Gateway API Key' -MaskInput
$headers = @{ Authorization = "Bearer $key" }
(Invoke-RestMethod "$base/models" -Headers $headers).data.id
```

在同一个窗口运行下段命令，从列表中选一个支持 Chat Completions 的模型并输入其 ID。这会发起真实请求，服务商可能收费。

```powershell
$body = @{
    model = Read-Host '聊天模型 ID'
    messages = @(@{ role = 'user'; content = 'Reply with OK.' })
} | ConvertTo-Json -Depth 4
$reply = Invoke-RestMethod "$base/chat/completions" -Method Post `
    -Headers $headers -ContentType 'application/json' -Body $body
$reply.choices[0].message.content
```

</details>

## 下一步

| 我想做什么 | 相关文档 |
| --- | --- |
| 找到缺失的模型，或限制应用权限 | [模型发现与账号分组](docs/account-discovery.md) · [本地密钥与额度](docs/local-access-keys.md) |
| 调整线路，排查请求重试 | [智能路由与会话黏性](docs/smart-routing.md) · [重试策略](docs/retry-wait-policy.md) · [运维手册](docs/operations-manual.md) |
| 迁移或升级已有实例 | [本地数据目录](docs/local-data-storage.md) · [备份与恢复](docs/sync-backup.md) · [版本选择](docs/release-editions.md) |
| 集成或参与开发 | [接口一览](ARCHITECTURE.md#public--internal-http-surface) · [系统架构](ARCHITECTURE.md) · [集成约定](INTEGRATION_CONTRACT.md) · [文档导航](docs/README.md) |

<details>
<summary>开发者入口：从源码构建、测试与打包</summary>

准备 Rust `1.98.0`、Node.js `>=22.22.0`、npm、Python 3.11+ 和 Windows PowerShell。在独立仓库中执行：

```powershell
git clone https://github.com/aiaimimi0920/Gateway.git
Set-Location Gateway
python -m pip install --disable-pip-version-check -r tests/python/requirements.txt
npm ci --prefix scripts
npm ci --prefix apps/desktop
npm run check:effective-lines --prefix scripts
python tools/validate-gateway-line-manifests.py
cargo test --locked -- --test-threads=1
```

日常 Windows 手测使用 [devtest](docs/devtest-build.md)。正式发布前先完成[模型目录审查](docs/model-display-catalog-release.md)和[安全检查](docs/security-release-gates.md)，再执行：

```powershell
$id = "gateway-desktop-" + (Get-Date -Format "yyyyMMdd-HHmmss")
.\tools\build-gateway-release.ps1 -Edition desktop
.\tools\package-gateway-release.ps1 -Edition desktop -VersionId $id -SkipBuild -UseExampleRoutes
```

如果渠道依赖 Node.js 浏览器 Worker，在源码仓库根目录为刚生成的包安装并审计依赖：

```powershell
npm ci --prefix "..\Release\Gateway\$id\scripts"
npm run audit:prod --prefix "..\Release\Gateway\$id\scripts"
```

[完整服务商验证矩阵](docs/provider-evidence.md)只在源码仓库运行。便携包提供 `scripts/invoke-gateway-live-provider-canary.ps1`，默认只做离线演练。

Docker 可用 `deploy/docker-deploy.sh` 准备部署环境。使用 `tools/deploy-gateway-docker.ps1` 全新部署到本机回环地址时，若未设置管理密钥，脚本会填入 `GATEWAY_MANAGEMENT_TOKEN=11011101`。命中 Docker 构建缓存不能证明本次重新执行了依赖审计。可运行 `.\tools\verify-gateway-docker-stack.ps1 -BuildImage`，或为每次构建传入新值 `--build-arg "GATEWAY_AUDIT_NONCE=$auditNonce"`。

</details>

本项目采用 [MIT 许可证](LICENSE)。
