# 云知声 U Plan：Codex 原生 Responses 接入验收

已验链路：`codex-cli → Gateway /v1/responses → 云知声 /v1/responses → Codex 本地 MCP 工具`。本回执仅覆盖 `u2-flash` 和原生 Responses 账户路径，不代表全协议通过。

## 配置要点

- 账户使用套餐专属 Key，API base 为 `https://maas-api.unisound.com/v1`，模型为 `u2-flash`。不要用按量付费账户作为备用。
- 控制台模板 **云知声 U Plan**（`unisound-u-plan-api`）复用通用 API 适配器；在创建模板时一起填写首个账号，将通过受保护的凭据流程保存 Key 并排队进行账号协议识别。模板不预填 Key、不假造发现结果。旧桌面 EXE 在更换前不会显示新增的内置模板。
- 选择该账户、该模型已验证的 `responses` 原生协议，而不只是填写一个 OpenAI 兼容地址。验收器先用实际账户请求官方 Responses 接口并校验随机回显，再用该结果生成绑定地址与密钥的隔离路由发现记录；不是通过编辑生产数据库启用能力，也没有测试控制台自动发现流程。
- 通用 OpenAI 模板在没有原生协议证据时可能将工具转成文本，并重建调用历史。上游虽能完成单轮推理，后续却可能返回 `InputItemWire` 400。原生路径保留 `namespace`、`function_call`、`call_id` 和 `function_call_output`，不需要另建工具名映射表。

## 复跑

在 Windows 上，通过进程环境安全提供 `U_PLAN_PROBE_KEY`，不要把密钥写进命令、脚本或仓库。使用实际 Gateway 手测包的服务端 EXE、已安装的原生 Codex CLI EXE：

```powershell
python tools/unisound_acceptance/verify.py --allow-remote --gateway $gatewayExe --codex $codexExe
```

此命令消耗套餐额度。在 `linshi` 创建用后清理的数据目录及只读夹具，使用随机回环端口启动独立网关。CLI 只获得隔离网关的访问令牌，不获得上游 Key。它必须先读取 `first.txt`，再按第一份结果读取随机命名的第二份文件。只有 CLI 工具事件、夹具端的实际读取顺序、最终随机值及三次同服务商 HTTP 200 审计全部符合才返回成功；未读取或推测文件内容不能通过。

2026-11-28，使用 `gateway-devtest-cursor-closure-20261128-0045` 手测包完成上述验证：实际读取 2 次，网关推理请求 3 次，最终随机值一致。未切换 4200，也未测 `u2-med`、积分实扣或其他入站协议。
