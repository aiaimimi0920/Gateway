# AWS Bedrock 显式认证材料、EventStream 与多轮续接合同

更新时间：2026-11-28

本文规定 `bedrock-api`（及兼容 `bedrock-converse`）的三类显式认证材料、公共 Runtime 受众白名单、原生 Converse JSON / AWS EventStream 双向编解码、签名推理历史续接（`continuation`）与管理端配置边界。

---

## 1. 三类显式认证模式与受众边界

认证模式保存于服务商或账号的 `auth_mode`（账号优先，缺省继承，不升级数据库版本；不同认证形式不等于多份独立配额）：

| `auth_mode` | 必填材料 | 明确拒绝（Fail-Closed） |
| --- | --- | --- |
| `bedrock_bearer` | `api_key`（原始短期/长期 Bedrock API Key，不含 `Bearer ` 前缀）+ `extra_body.awsRegion` | 混入 IAM AK/SK/STS、独立 `auth_token` 或 `session_auth` |
| `aws_sigv4` | 空 `api_key` + `extra_body` 内 `awsAccessKeyId`、`awsSecretAccessKey`、`awsRegion` | 混入 Bearer Key、残缺 IAM 字段或大小写/连字符矛盾别名 |
| `aws_sigv4_temporary` | 空 `api_key` + `awsAccessKeyId`、`awsSecretAccessKey`、`awsSessionToken`、`awsRegion` | 缺失 `awsSessionToken` 或其他认证字段冲突 |

- **秘密隔离与签名时机**：`extra_body` 内的 AWS 认证字段及所有大小写/下划线/连字符别名均由秘密存储与 `SecretPatch`（`keep/replace/clear`）保护，发送前从业务 JSON 中彻底剥离，在 `send_profiled_plan` 最终序列化字节与请求头确定后执行一次 AWS SigV4 签名（禁止重定向）。`Keep` 严格绑定目标地址、模式与有效 `awsRegion`，改区或改模式必须重新录入完整材料。
- **公共 Runtime 白名单与长 ARN 支持**：显式模式仅允许官方公共 HTTPS `https://bedrock-runtime.{region}.amazonaws.com`（及已核实的 6 个 FIPS 地域）下的 `POST /model/{encoded-label}/converse[-stream]`。`modelId`（支持基础模型 ID、inference profile 与完整 ARN）长度上限扩展至 **2,048 UTF-8 字节**（按 AWS Smithy non-greedy label 规则对 `:`、`/` 单次编码，拒绝路径逃逸与预编码 `%xx`）。

---

## 2. 原生 Converse / EventStream 协议与推理续接

- **双向 EventStream 与 CRC 校验**：独立 Bedrock 入站与出站 owner 完整校验/生成 header-tagged AWS EventStream（双 CRC32、事件身份、独立 `text` / `toolUse` / `reasoning` / `redacted` 块索引、post-stop `metadata` 用量与干净 EOF）；超大原生分片按服务限制自动拆分，流式五类业务异常帧均在确认失败与本地预扣退款后编码，绝不把截断或异常伪装为成功终态。
- **有序推理签名与公共多轮续接**：
  - 支持原生 messages/system 顺序保真、`reasoning` / `signature` / 解码合并后的 `redacted` 块投影；
  - 公共 Chat / Messages / Responses 的 JSON 与 SSE 响应提供可选 `continuation` 扩展，客户端下一轮通过顶层 `history`（上限 64 轮 / 8 MiB，单轮 ≤4 MiB / 4,096 blocks）回传，网关校验来源、实际解析模型与历史摘要一致后无损恢复原生块顺序。
- **单点探测与取消保护**：控制台精确账号探测固定 32-token 上限并走完整 CRC/usage 校验；头前、正文前、残帧、文本/推理/工具流中及 EOF 前断开均经真实回环 TCP 验证单次发送、释放并发许可并退还本地次数预扣。

## 3. 官方依据与验证入口

- 官方参考：[Bedrock API Keys](https://docs.aws.amazon.com/bedrock/latest/userguide/api-keys-use.html)、[Converse](https://docs.aws.amazon.com/bedrock/latest/APIReference/API_runtime_Converse.html)、[ConverseStream](https://docs.aws.amazon.com/bedrock/latest/APIReference/API_runtime_ConverseStream.html)、[AWS EventStream 规范](https://smithy.io/2.0/aws/amazon-eventstream.html)。
- 本地验证：`cargo nextest run --locked --no-default-features --features runtime-defaults --test suite_bedrock_and_cloud_contracts -E 'test(bedrock)' --no-tests=fail`。真实 AWS 账号权限与模型开通按 [服务商接入路线图](providers/roadmap.md) 独立核验。
