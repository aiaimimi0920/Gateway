# 服务商三适配器调用框架、目录创建与调试扩展

本文统一定义网关的三适配器调用模型（`call_flow`）、控制台空服务商创建合同、公共响应来源扩展（`gateway_sources`）以及仅限开发构建的强制目标协议头（`dev-protocol-override`）。各具体服务商的真实验收状态统一以 [服务商接入路线图](providers/roadmap.md) 为准。

---

## 1. 三适配器串行调用模型（`call_flow`）

每个服务商候选通过 `protocol::call_flow::prepare` 解析为三层串行协作策略（缺省 `call_flow` 时完全保持旧 `preset/adapter/request_client_profile` 行为，不迁移存储版本）：

```yaml
providers:
  - id: example
    adapter: openai_compatible
    base_url: https://example.invalid
    explicit_credentials_only: true
    credentials: []
    call_flow:
      call_adapter: anthropic
      fingerprint_adapter: claude_cli
      special_adapter: none
```

1. **调用适配器（`call_adapter`）**：`auto | openai | anthropic | gemini | cohere`。决定请求编码格式与同协议直通选择；`auto` 仅依据预设与账号已保存的 `discovery` 证据选择，不在推理热路径联网试探。
2. **指纹适配器（`fingerprint_adapter`）**：`auto | codex_cli | claude_cli | workbuddy | cpa | cpa_claude_code | antigravity | session`。在最终出站发送动作上应用客户端默认头、默认 body 字段与 TLS/HTTP 传输配置（见 [请求客户端配置](request-client-profiles.md)）。
3. **专用适配器（`special_adapter`）**：`auto | none` 或具名产品执行器（如 `basispoints`、`gemini_web`、`gemini_canvas`、`chatgpt_web`、`aistudio_web`、`flowmusic_web`、`flow_web`、`stitch_web`、`antigravity_oauth`、`accio`、`kiro`、`freebuff`、`grok_web`、`qwen_web`、`chataibot_web`、`lumalabs_web`、`suno_web`、`udio_web`、`perplexity_web`）。管理多步会话、签名或浏览器 worker 生命周期；指定专用执行器时界面自动锁定客户端指纹为站点会话或专属指纹，拒绝非法组合。

---

## 2. 控制台空池创建与模板状态登记

- **仅创建空凭据池**：控制台「添加服务商」通过 `addCatalogProvider` 写入 `explicit_credentials_only: true` 与 `credentials: []`，不在创建服务商时录入首个密钥、不触发后台协议探测、不隐式生成默认账号或伪造可用路由。添加首个凭据后正常参与调度，删空凭据后仍保持空池。
- **特殊地域/工作区绑定（如 `qwen-api`）**：普通百炼 Workspace API Key 池要求显式选择地域与 workspace，派生只读地址并与密钥 `SecretPatch` 绑定；修改父级默认目标前须确认固定既有继承账号的原目标，防止已有密钥跨区误投。
- **蓝色完成标记**：前端唯一登记表为 `apps/desktop/src/features/console/providerTemplateAdaptation.ts` 的 `TEMPLATE_ADAPTATION_RECEIPTS`（绑定对应的 `docs/progress/*.md` 验收回执）；未完成真实调用验收的模板不点亮完成态。

---

## 3. 公共响应来源列表扩展（`gateway_sources`）

针对携带网页搜索结果的上游（如 Perplexity），网关提供显式命名的 `gateway_sources` 扩展字段，区别于标准正文的字符级 inline citation 偏移：

```json
{
  "gateway_sources": [
    {"name": "来源标题", "url": "https://example.org/article", "snippet": "来源摘要"}
  ]
}
```

- **挂载位置**：Chat / Responses 非流式 JSON 位于响应根对象；Chat SSE 位于携带 `finish_reason` 的终帧顶层（仅发一次）；Responses SSE 位于 `response.completed` / `response.incomplete` 的 `response` 对象顶层。无来源时省略字段。
- **有界校验与安全**：最多 64 项，每项无 userinfo 的 HTTP(S) `url <= 2048B`、`name <= 1024B`、`snippet <= 8192B`；网关不抓取来源 URL，消费端须将字符串视为不可信外部文本转义展示。

---

## 4. 开发构建强制目标协议（`dev-protocol-override`）

仅用于本地验证客户端入站协议与上游目标协议之间的桥接保真，要求**同时满足**显式 `--features dev-protocol-override` 与 `debug_assertions`（正式 Release 构建即使误带 feature 也会硬拒绝并返回 `debug_protocol_override_disabled`）：

```http
x-gateway-debug-upstream-protocol: anthropic_messages
```

可选值包括 `openai_chat`、`openai_responses`、`openai_legacy_completions`、`anthropic_messages`、`gemini_generate_content`、`cohere_chat`、`bedrock_converse`、`dashscope_text`、`dashscope_multimodal`。目标协议必须已被所选账号支持，不可用时直接返回 `debug_upstream_protocol_unavailable`，调试头在出站前剥离并在审计记录 `debugForcedUpstreamProtocolFamily`。
