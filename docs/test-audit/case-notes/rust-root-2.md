# rust-root-2：用例断言索引

未标记改动的契约默认保留。这里记录静态审阅的实际断言和改进候选；最终采用的改动与运行状态见上一级台账。局部旧行号按审阅基线定位，不能据此认定候选已落盘或用例已在运行环境执行。

## 记录 68

只读审阅 **#1455–1549，共 95 例，无跳号**，覆盖 `preset`、Accio 协议与 Accio OAuth 三个完整边界。基线中本段没有 `ignored=true`。下一起点 **#1550** `protocol::agnes::tests::agnes_configuration_rejects_target_identity_refresh_and_header_overrides`。未修改、未运行测试；以下是源码断言，不是上游联调证据。

`@` 后是测试定义行。建议默认保留，薄弱项另标。

### Preset：#1455–1505

**`src/preset/tests/api_presets.rs`**
- #1455 @52：Bedrock 用 `bedrock_converse_compatible` / `authorization`，Cohere 用 `cohere_compatible`；两者无默认模型。
- #1456 @19：Gemini 与 `aistudio-official-api` 用 `gemini_api_compatible` / `x-goog-api-key`；两个 Google Agent Platform ID 用同 adapter、`authorization`。Gemini 与非 official 的 Agent Platform 无默认模型。
- #1457 @88：Groq、Together 都是 `openai_compatible`、`/chat/completions`，无 Responses 路径；Together 用 bearer。
- #1458 @118：`nvidia-openai` 为 `openai_compatible`、`/v1/chat/completions`，无 Responses 路径或默认模型。
- #1459 @4：所枚举 OpenAI profile preset 均用 `openai_compatible`，无默认模型。
- #1460 @108：`perplexity-api` 为 `openai_compatible`、默认 `sonar`、路径 `/v1/sonar`，无 Responses。
- #1461 @131：`qwen` 与 `qwen-dashscope-openai` 查无 preset。
- #1462 @137：Qwen Coding Plan OpenAI 用 bearer，Anthropic 用 `x-api-key` / `2023-06-01`，adapter 各归其协议。
- #1463 @64：XFYun HTTP 用 `openai_compatible`、`/v2/chat/completions`，无 Responses 或默认模型。
- #1464 @76：XFYun WS 用 `xfyun_websocket_compatible`、`/v1.1/chat`、`uid=gateway`，无 Responses。

**`src/preset/tests/compile.rs`**
- #1465 @143：账户 `default_model` 覆盖 preset，结果 `gpt-5.1-codex`。
- #1466 @102：账户覆盖 `User-Agent` 为 `my-custom-agent/1.0`，未覆盖的 `Originator` 仍为 `codex_cli_rs`。
- #1467 @4：Codex 编译结果保留 adapter、Codex URL、合成 key、UA、`Originator`、`Chatgpt-Account-Id` 与 `store=false`。
- #1468 @53：两 Codex 站点 adapter、特定 headers、extra body 相同，**`base_url` 和 `api_key` 均不同**。建议修正 `only_differs_in_base_url` 命名，并明确是否还应校验完整 header/路径继承。
- #1469 @210：空 extra body 编译为 `None`。
- #1470 @176：账户未设模型时回落到非空的 preset 默认模型。
- #1471 @243：序列化往返实际只比较 `id`、`adapter`、`headers`。建议补 auth、路径、execution mode 等关键字段，或改名为部分字段往返。

**`src/preset/tests/media_presets.rs`**
- #1472 @31：ChatAiBot adapter/默认模型、cookie transport、主 cookie `token`、无次 cookie、`x-distribution-channel=web`。
- #1473 @4：Gemini Business adapter/默认媒体模型、`widgetAddContextFile` 与 `widgetStreamAssist` 路径、bearer、Business Gemini Origin。
- #1474 @150：旧 ID `gemini-canvas-browser-relay` 仍用 reverse adapter，但 `DirectHttp`，且保留默认文本模型与 share 元数据。
- #1475 @134：`gemini-canvas-chat` 为 Canvas adapter、默认文本模型、`DirectHttp`，不写 `pureHttpMode`。
- #1476 @106：`gemini-canvas` 为 Canvas adapter、默认模型、无 session auth、`DirectHttp`、JSON Accept 与默认 share 元数据。
- #1477 @173：program relay 为 `gemini_canvas_program_web_reverse_compatible` / `DirectHttp`，`pureHttpMode=preferred`、`canvasExecutionOwner=program_owned_relay`、`canvasQuotaMode=canvas_program`。
- #1478 @70：LumaLabs adapter、默认模型、`wos-session` cookie、Origin 和 `retry,upgrade_plan` capabilities。
- #1479 @208：Producer adapter/默认模型、session bearer / `authorization`、FlowMusic Origin。
- #1480 @237：Udio adapter/默认模型、cookie `sb-ssr-production-auth-token`、Udio Origin 与 `/create` Referer。

**`src/preset/tests/registry.rs`**
- #1481 @21：逐项校验一份指定 ID 清单存在，并排除 `qwen`、`qwen-dashscope-openai`、`perplexity`；不是全集比较。建议改名为必备/退役 ID 检查，或另定义权威全集后再比较。
- #1482 @5：四种历史 Qwen Web alias 都解析到 `qwen-web-chat`。

**`src/preset/tests/search_presets.rs`**
- #1483 @43：Exa 为 search adapter，`x-api-key`，`/search`+`query`、`/contents`+`urls`，无研究/余额端点。
- #1484 @73：Jina Reader 只有 fetch `/`+`url`，默认 `jina-fetch`、JSON Accept。
- #1485 @58：Jina Search 只有搜索 `/search`+`q`，默认 `jina-search`、JSON Accept。
- #1486 @16：Linkup 四路径 `/v1/search`、`/v1/fetch`、`/v1/research`、`/v1/credits/balance`，fetch 字段 `url`。
- #1487 @4：Perplexity Search 用 `/search`+`query`，无 fetch/research/balance，默认 `perplexity-search`。
- #1488 @29：Tavily 用 `/search`+`query`、`/extract`+`urls`，无研究/余额路径。
- #1489 @103：WebSearchAPI 用 `/ai-search`+`query`、`/scrape`+`url`，无研究/余额路径。
- #1490 @88：You 用 `/v1/search`+`query`、`/v1/contents`+`urls`、`X-API-Key`，无研究/余额路径。

**`src/preset/tests/session_compile.rs`**
- #1491 @4：Accio 编译为 `accio_compatible`、预期基址，保留 `utdid`/`version=0.5.6`，无 `appKey`，token 进入 extra body。
- #1492 @148：Canvas 保留 `runtime_state_object_key`、`canvas-main`、合成到期时间及 adapter。
- #1493 @98：Grok SSO 留在 `api_key`，session cookie 名 `sso`，路径 `/rest/app-chat/conversations/new`，Accept 为 SSE。
- #1494 @53：Qwen Web 编译保留 access token、`source=web`、`authorization` 和 `qwen_web_compatible`。

**`src/preset/tests/session_presets.rs`**
- #1495 @16：Accio ID/adapter、`/api/adk/llm/generateContent`、默认 `claude-sonnet-4-6`。
- #1496 @28：Accio `version=0.5.6`、`user-agent=node`，无 `appKey`。
- #1497 @114：AI Studio Web reverse 专用 adapter、`DirectHttp`、默认 `appUrl`。
- #1498 @95：ChatGPT Web reverse 专用 adapter、默认 `auto`、`DirectHttp`、正确 Origin、bearer / `authorization`。
- #1499 @4：FreeBuff 专用 adapter、`DirectHttp`、不设默认模型。
- #1500 @84：Gemini Web modular 专用 `gemini_web_reverse_modular_compatible`、`DirectHttp`。
- #1501 @62：Gemini Web adapter 和默认流路径常量，Origin，cookie 主 `__Secure-1PSID`、次 `__Secure-1PSIDTS`。
- #1502 @129：Grok adapter、对话路径、默认 `grok-3`、`sso` cookie、Origin/Referer。
- #1503 @156：Kiro 专用 adapter、默认模型、默认 generate 路径、bearer。
- #1504 @36：Qwen Web 专用 adapter、默认 chat 路径、JSON Accept、默认 UA、`source=web`、bearer / `authorization`。

**`src/preset/vertex_express_tests.rs`**
- #1505 @4：Vertex Express 为 `gemini_api_compatible`、`vertex_express_api_key` / `x-goog-api-key`；无默认模型、session auth 或静态 headers。

### Accio wire：#1506–1524

**`src/protocol/accio/line/event_parse/tests.rs`**
- #1506 @5：竞争 payload 中仅产 provider error `5015` / `User not activated`。
- #1507 @37：只产一次 `Text("selected")`，随后是 index 4、partial `"{}"` 的 `ToolDelta`。
- #1508 @56：未知字符串 type 产空事件；对照样本产 start `selected-model`、text `selected-text`、finish。
- #1509 @20：wrapped 事件优先，只产无 model/usage 的 start。

**`src/protocol/accio/line/tests.rs`**
- #1510 @341：HTML challenge 被映射为 `ServiceUnavailable`/503、`accio_upstream_html_challenge`、`accio_compatible`、provider fallback，消息有 `anti-bot challenge`。
- #1511 @325：wrapped SSE error 映射为 `ServiceUnavailable`/503、`5015`、`accio_compatible` 与 provider fallback。
- #1512 @94：缺 cache 政策的 Claude 请求自动加入 `{"type":"ephemeral"}`。
- #1513 @49：pack 保留 system、两种 conversation/session key 拼法、empid/tenant/iaiTag、`incremental=true`、thinking、工具与 `openai_user`。
- #1514 @101：raw 的 `cache_control` 保留 `ttl:"1h"`。
- #1515 @121：opt-out 后无 cache control，两项 cache telemetry flag 均为 false。
- #1516 @87：非流 `incremental=false`。
- #1517 @207：只匹配 `outputs[0]` 为 `ParsedEvent::ToolStart`；**未校验 tool ID/name/index、输出总数或 OpenAI chunk**，建议补断言或缩窄命名。
- #1518 @214：AWS EventStream 输出只验包含 `"tool_calls"` 与 `"weather"`；@258 的 OR 因 @256 已断言第一分支而不能证明 finish。**建议解析 SSE 逐帧断言 tool ID、参数组装、finish 与 terminal。**
- #1519 @265：聚合流包含 `Hello`、`finish_reason:"stop"`、`data: [DONE]`。建议补帧序与唯一 `[DONE]`，当前无法识别重复或提前终止。
- #1520 @293：OpenAI chunk 的首 choice `delta.content` 为 `Hello`。
- #1521 @156：Bedrock tool block 保留 `Need a tool`、`tool_calls`、一条 `toolu_1`/`weather`，usage total=18。
- #1522 @180：Cohere 保留 `Let me call a tool`、`tool_calls`、一条 `weather` 及 `{"city":"Hangzhou"}` 参数。
- #1523 @134：functionCall 输出 `Need tool`、`tool_calls`、首工具 `weather`，不造 cache 读 token；建议再验工具数量与参数。
- #1524 @305：buffered provider error 报 `ServiceUnavailable`/503、`5015`、`accio_compatible`、provider fallback，消息有 `Accio account unavailable`。

### Accio OAuth：#1525–1549

**`src/protocol/accio_oauth/authorization_tests.rs`**
- #1525 @56：两次签发的对比字段（state、PKCE challenge、tracking ID）不相同。
- #1526 @138：callback 错误分类、错误文本不泄露 `private`，过期 attempt 报 `Expired`。
- #1527 @72：不符 origin/path/port、含 fragment 或 URL credentials 的 callback 报 `InvalidCallback`。
- #1528 @107：state 不符报 `StateMismatch`；歧义或空 code 报 `InvalidCallback`。
- #1529 @189：Debug 有 redaction，不泄露合成 state/code/verifier、客户端标识或 refresh grant 私密材料。
- #1530 @159：空/控制类 client 与 refresh 材料、零端口、超 16,384 字节的各 refresh 材料拒绝；**三项超长只验 `is_err()`，可统一锁定 `InvalidInput` 并加恰好上限的正例。**
- #1531 @21：固定站点与 `/login`、恰七个参数、显式 client/loopback redirect、S256、state/ttid 与 verifier 长度，且 challenge 精确等于 verifier 的 SHA-256 base64url，无 padding。

**`src/protocol/accio_oauth/material_tests.rs`**
- #1532 @156：未回新 cookie 时沿用原值或维持 `None`，回值时旋转；Debug 无 secret、有 `unverified`，非法值报 `InvalidResponse`。
- #1533 @30：绝对 expiry 纳秒值 `1790000000123456789` 不丢精；过去的 `946684800` 不获新 TTL。
- #1534 @55：缺失、零、负、歧义、无界或不支持的 expiry 报 `InvalidResponse`。
- #1535 @91：HTTP 200 false envelope 是 `Rejected` 且不透出 `private`；另验畸形回复 `InvalidResponse`。
- #1536 @12：秒、毫秒、显式时区输入归于 `1790000000` / UTC，保留两枚 opaque token。
- #1537 @113：缺失、空、无效或超长的任一 access/refresh token 导致 `InvalidResponse`。
- #1538 @135：重复敏感字段与尾随 JSON 报 `InvalidResponse`。

**`src/protocol/accio_oauth/transport_safety_tests.rs`**
- #1539 @120：abort 后 join 为 cancelled，本地 peer 的 `wait_body_dropped()` 完成，调用数仍是 1（@130–137）。**建议用明确的 body-started 通知替代 @132 固定 50ms，证明取消时确在收 body。**
- #1540 @48：gzip 压缩体小于 128 字节，但解压越界返回 `ResponseTooLarge`。
- #1541 @60：声明超长报 `ResponseTooLarge`，截断报 `Transport`。
- #1542 @30：chunked 解码超限报 `ResponseTooLarge`，只发一次。
- #1543 @6：跨 origin redirect 报 `RedirectRejected`，源 1 次、目标 0 次。
- #1544 @97：本地慢发送/读取变体在 3 秒内返回 `Timeout | Transport`，只调用一次。**不能单独证明是 deadline 触发；建议用可控 peer 挂起及更明确的超时断言，保留传输错误为单独用例。**

**`src/protocol/accio_oauth/transport_tests.rs`**
- #1545 @6：一次 JSON exchange，body 精确包含 code、绑定 verifier、显式 client 和 redirect，验证合成旋转 token/cookie/expiry 及排除指定 headers。
- #1546 @119：过期 capability 返回 `Expired`，peer 命中 0。
- #1547 @76：HTTP 错误与 false/incomplete envelope 返回指定错误、不泄露 `private`，每种只发一次，不重放。
- #1548 @57：refresh 没回新 cookie 时保留 `original-cookie`，只调用一次。
- #1549 @36：一次 JSON refresh，body 只含当前 `accessToken` 与 `refreshToken`，排除指定 headers，接收 `rotated-cookie`。

## 记录 71

静态审阅 **#1550–1663，共 114 例，无跳号**，覆盖 Agnes、AI Studio Web、AMD Radeon、Anthropic、Anthropic Messages、Antigravity OAuth、Azure OpenAI 与 Bedrock Converse。基线本段无 `ignored=true`。下一起点 **#1664** `protocol::call_flow::product_tests::call_flow_products_bind_existing_presets_without_rewriting_materials`。未修改、未运行；wire 用例为本地夹具，不是实际服务商联调。

路径均相对 `src/protocol/`，`@` 后为定义行。建议默认保留，例外另注。

### Agnes：#1550–1572

- `agnes/tests.rs`：#1550 @68 provider/credential 的目标、身份、刷新、自定义 header 覆盖均编译失败；只验 `is_err()`，建议锁定各关键拒绝原因。#1551 @100 合法 plan 仅四个 headers、用绑定 bearer、SSE Accept，无 cookie/key header；晚改 plan 或 payload 后校验失败。#1552 @48 JSON/SSE Responses 用产品 `/responses`、`EndpointKind::Responses`，不走原生 Codex。#1553 @28 明确 key 绑定 Agnes 专线、Messages 不被改作 Responses；空模板仍可编译。若“不可执行”是契约，建议增加真正的发送前拒绝断言，不以 `compile(...).is_ok()` 代替。
- `agnes/wire_tests.rs`：#1554 @96 三入口 JSON/SSE 200、输出合成答案、各自终止标记、正确账号审计和用量 2/3/5，余量 1、wire 一次。#1555 @141 两轮工具请求得到两个非空且不同的 ID，工具 `lookup` 与参数吻合；第二轮完成，累计用量符合账本，余量 0，wire 恰两次并核各协议工具格式。
- `agnes/wire_tests/boundaries.rs`：#1556 @4 SSE 取消后审计 `cancelled`、无总 token、余额退款、一次 wire、不罚健康。#1557 @74 未实现入口非成功、零 wire、审计不完成且余额不扣；建议锁定具体错误。#1558 @49 未知上游拒绝不泄漏 key、不完成、不扣额度、只发一次。
- `agnes/wire_tests/management.rs`：#1559 @47（断言 @75–128）catalog 返回 `no-store`、版本匹配、无 key；CAS 保留稳定账户/key，清掉 discovery，拒旧版本。#1560 @193（@227–248）无 grant 为 403；创建/换 key 成功且不回显，既有账户密钥不变，目标 ID/账户名稳定且无 refresh token。#1561 @170 keep 不可把 key 绑到另一产品，返回非成功且原草稿不变。#1562 @132 缺 grant 为 403，缺失或错配目标账户为 400，草稿不变。
- `agnes/wire_tests/probe.rs`：#1563 @120 取消后审计 `cancelled`、不增加健康失败、退回额度。#1564 @103 错误 probe `Failed`、不泄漏上游私有错误、审计 `failed`、只发一次。#1565 @24 正常 probe `Passed`、结果遮盖 key、审计实际用量 5 并绑定 `realCredentialRef`，不记 access key ID；源端确认 `only OK`、`max_tokens=256`、非流。#1566 @59 不完整/过大回复失败、无 answer/用量、一次发送且额度不变。#1567 @87 未报告 usage 时探测可通过，但账本 total token `None`。
- `agnes/wire_tests/probe_management.rs`：#1568 @115 disabled 或错模型的 probe 命中非发送判定，零 peer hits。#1569 @25 grant/选择门先挡住无权请求；合法 plan 来源共四次，发出指定端点/模型与 bearer，结果/审计不泄露 key、单账户模式标 `policySource=account`。
- `agnes/wire_tests/response_contract.rs`：#1570 @66 Responses body error → 502 `agnes_response_failed`，不泄露 key，非完成、额度退回、不重放。#1571 @41 200 的 Responses JSON 等于预期，保留 incomplete details，审计 total=5。#1572 @5 JSON/SSE 两种 usage alias 均到审计 2/3/5、有合成答案，额度正确，wire 一次。

### AI Studio Web、AMD Radeon：#1573–1589

- `aistudio_web.rs`：#1573 @219 单 embedding bridge 输出 `list`、行对象 `embedding`、prompt tokens=7；建议逐值比较向量。#1574 @193 多输入选择 `batchEmbedContents`，两项 requests，首项维度 32、`RETRIEVAL_DOCUMENT`；建议补两项内容及顺序。#1575 @161 image 请求的 `responseModalities=["TEXT","IMAGE"]`。#1576 @127 fixture transport 可启用且 runtime state key 为空。#1577 @118 解析时不强制 runtime state，cloud key 保留 `"unused"`。#1578 @140 解析 extra body 的合成 cloud key。#1579 @171 PNG/L16 fixture 有预期 MIME 且二进制非空。#1580 @181 WAV 响应只验 `audio/wav`、长度 ≥44，建议验 `RIFF`/`WAVE` 与声明长度。#1581 @258 fixture 返回单一 `weather` 调用、精确 JSON 参数、finish=`tool_calls`。#1582 @295 有往返 history 的请求不产合成响应。#1583 @245 embedding 声称支持 base64，但只验 `list` 与 embedding 是字符串；建议解码并检验字节布局。
- `amd_radeon/tests.rs`：#1584 @74 三个已知聊天模型通过，专项模型及 audio-only item 排除，合法文本接受，外源 catalog URL 与无效 catalog 拒绝。#1585 @121 不支持/可能丢失的 Messages 参数在发送前报预期 400/code，不 retry/fallback；合法 plan 用 `/messages`、Messages kind、正确 bearer/key/version。#1586 @43 官方 profile/feature、无默认模型，坏 key 与 provider 覆盖被拒；负例只验 `is_err()`。#1587 @200 quota 精确读取 `pts`、10.0/1.8412/8.1588、RPM 30，未知用量格式失败。
- `amd_radeon/wire_tests.rs`：#1588 @270 chat 保留 reasoning 与公开别名，工具结果有 `lookup`；JSON/SSE Responses bridge 与 Messages 成功，拒绝 400 的请求零发送；六个合法调用及完成审计、认证 headers 正确、余量 14。工具和两种流的部分断言是子串，适合加强为结构化 event 检查。#1589 @401 usage 读 `pts` 与 7.5，模型拒绝保留 429 与 `Model API rate limit exceeded`。

### Anthropic：#1590–1652

- `anthropic/native_stream.rs`：#1590 @254 超 terminal buffer 后 `message_stop` 不被接受且 held 清空；建议再锁定限额错误，避免任意错误都算通过。
- `anthropic/normalize_tests.rs`：#1591 @46 Assistant 文本 `between`，两工具 ID 顺序及参数对象保留。#1592 @136 普通 URL 与 PNG base64 data URL 转两类内容时都不加 detail。#1593 @161 无效消息保留确切 400 文本。#1594 @6 system、user、tool、user 顺序与文本保留，tool ID 为 `toolu_1`。#1595 @82 工具名称/描述/schema/raw cache marker 及具体 tool choice 归一化，参数化 choice 各有预期。
- `anthropic/request_tests.rs`：#1596 @474 cached pack 首次 `stream=true`、重试 `false`，自动 cache marker 保持；该断言证明输出一致，**不能证明只打包一次**。#1597 @123 nested metadata 原样保留，嵌套 cache marker 阻止自动 marker，telemetry 正确。#1598 @316 normalize/repack 保留 message block marker。#1599 @337 OpenAI system block marker 保留到 Anthropic system block。#1600 @220 Claude 缺 marker 时自动 `ephemeral`。#1601 @170 默认 `max_tokens=4096`。#1602 @272 非 Claude 不自动加 marker、system 仍为字符串。#1603 @155 `"You are a bot."` 提到顶层，history 不含 system。#1604 @459 extra 的 `temperature=0.5` 与 `context_management.enabled=true` 回到 wire。#1605 @417 OpenAI required → `{"type":"any"}`。#1606 @436 Responses 指名工具 → `{"type":"tool","name":"weather"}`。
- `anthropic/request_tests.rs`（续）：#1607 @181 Anthropic raw system marker 保留。#1608 @200 raw tool marker 保留。#1609 @290 OpenAI passthrough extra 的顶层 marker 保留。#1610 @254 自动 cache telemetry 为 `(client=false, auto=true)`。#1611 @237 用户标记为 `(true,false)`。#1612 @302 opt-out 没 marker、两项均 false。#1613 @366 工具结果是 `tool_result`，JSON 内容以准确文本 block 保留。#1614 @44 extra 冲突不覆盖内建 `model/messages/stream/max_tokens`。#1615 @140 两公共入口 body 与 telemetry 一致，`stream=true`。#1616 @84 false-like opt-out 都禁止 marker，控制字段不透传、两项 telemetry false。#1617 @109 truthy flag 触发自动 marker 后移除 `neuro_auto_cache`。#1618 @67 多 system 只选 `first` 到顶层，history 只保留用户问题。
- `anthropic/response_tests.rs`：#1619 @58 tool-only 响应恰一条 `tool_use`，ID/名称/对象参数精确，停因为 `tool_use`，无 usage。#1620 @78 非法参数实际**回退为空对象**而非保留原值，另验 `tool_use`/`max_tokens` 停因；建议修正命名 `preserves_invalid_arguments`。#1621 @102 message delta 停因为 `end_turn`，用量 11/7、cache creation/read 5/3，text delta 完整 JSON 相等。#1622 @49 缺 content → `ServerError`/500、code `None`、精确消息 `Anthropic response missing \`content\` array`。#1623 @32 聚合文本 `firstsecond`，各停因映射及 206 状态保留。#1624 @130 Vertex Express tool filter → `refusal`。
- `anthropic.rs`：#1625 @163 text delta 类型与 `"Hello"`；#1626 @171 stop builder 实际为 `message_delta`/`end_turn`；这两条与 #1621 重叠，建议确认入口一致再合并。#1627 @138 success `message`/`Hi!`，usage 输入/输出 10/20、cache creation/read 120/80。#1628 @239 一条 Assistant `Checking`，单工具 ID `toolu_1`。#1629 @59 请求模型保留，system→user。#1630 @89 `extra.max_tokens=2048`。#1631 @295 未知 `context_management/metadata/custom_vendor_field` 与 `max_tokens` 进入 extra。#1632 @77 缺 system 时只有一条 User。#1633 @279 Any 映射 `"required"`。#1634 @259 User 后是 Tool、`toolu_1`，内容 `{"ok":true}`。#1635 @320 聚合流包含 message start、content delta/stop、message delta/stop 与 `Hi`；建议精确事件序列。#1636 @381 流包含 `weather` tool_use、输入 JSON 碎片、停因 `tool_use`、output tokens 5 与终止事件；建议验碎片归属、拼接、终止唯一性。#1637 @130 缺 content 只验 `is_err()`；#1622 已锁定完整错误，建议有条件合并。#1638 @212 两 tool_use 按 `toolu_1`、`toolu_2` 顺序解出。#1639 @180 保留文本、一条 `toolu_abc123`/`get_weather` function、参数 NYC、停因 `tool_calls`。#1640 @102 标准响应保留文本、模型、停因、tokens 12/8/20 与 cache 100/40。
- `anthropic/to_anthropic_error_tests.rs`：#1641 @10 超 8 字节是 typed `Error::Protocol` 和确切消息，流随后结束，消费与 drop 各一次。#1642 @67 首轮待定后取消释放上游一次。#1643 @35 既有 `partial` 先出，随后保留 typed `BrokenPipe`、不造 `message_stop`，两 poll 一 drop。
- `anthropic/to_anthropic_tests.rs`：#1644 @147 EOF 恰好输出六帧指定顺序，从 `message_start` 到 `message_stop`。#1645 @108 分块 UTF-8、CRLF/多行 data 保留 `你好`，正常终止。#1646 @130 `Hi` 先出、保留断连错误，不造两种末事件。#1647 @82 未结束且超 8 字节无输出、正确限额错误。#1648 @194 超 4096 content blocks 报限额、不合成完成。#1649 @177 复用 tool index、中间插文本时恰三 starts、两 tool_use 与两 partial JSON；建议断言新 block index 与原 tool ID。#1650 @69 Vertex Express tool filter SSE 映射 `refusal` 并终止。#1651 @92 同一 chunk 先产合法帧及 `Hi`、后报限额，未产 `message_stop`。
- `anthropic_messages.rs`：#1652 @95 接受 `anthropic`/`anthropic_messages`、官方及 loopback 正例与兼容 payload；拒绝 `file://`、URL 内嵌凭据与错 profile。

### Antigravity OAuth、Azure OpenAI、Bedrock：#1653–1663

- `antigravity/oauth_client_tests.rs`：#1653 @94 文件缺/非法时分别 `MISSING`/`INVALID`，目录拒绝；旧登录 snapshot 保持 `id/secret`，改文件后下一登录读 `next-id`。#1654 @14 完整 env credentials 优先，得到 `env-id/env-secret`。#1655 @52 相对路径/空路径 `INVALID`，无显式配置保留内建来源，绝对文件被选中。#1656 @30 部分、空或非法 env 均 `INVALID`，不 fallback。#1657 @130 仅固定 endpoint 与绑定 client 可使用 refresh secret；错 endpoint/client 拒绝，非法长度/内容拒绝。
- `azure_openai.rs`：#1658 @96 旧 `azure-openai` 不注册，`azure-api` 的 preset/catalog/profile 对齐，`api-key`、`/chat/completions`、`/responses`、无默认模型；名称的“only”实际主要是新旧两 ID 的对照，不是枚举证明。#1659 @115 认可 `azure_openai`/`azure`、两类 Azure 官方域名 URL 与预期 payload；建议加入错误后缀、错 profile 等负对照。
- `bedrock_converse/eventstream/frame.rs`：#1660 @191 含 JSON 两个引号时恰好服务预算通过，再加一字节失败，转义膨胀同样超限；建议在支持的情况下锁定具体编码错误。
- `bedrock_converse/tests.rs`：#1661 @86 `content_filter` → `guardrail_intervened`。#1662 @54 只验第三条消息中 `toolResult.toolUseId="call_1"`；**未直接验标题承诺的 user role，也没验实际 result**。#1663 @35 `toolSpec.name="weather"`，`toolChoice.any` 为对象；建议补 schema 保真断言。

## 记录 74

静态审阅 **#1664–1704，共 41 例，无跳号**，覆盖 `call_flow`、`canonical`、`canonical_wire_tests` 和 Chataibot 完整模块。基线本段无 `ignored=true`。下一起点 **#1705** `protocol::chatgpt::codex_client::catalog::tests::catalog_preserves_visibility_and_uses_current_version_without_following_redirects`。未修改、未运行。

以下路径相对 `src/protocol/`，`@` 后为测试定义行。建议默认保留；薄弱项另注。

### Call flow：#1664–1672

| ID / 出处 | 实际断言与建议 |
|---|---|
| #1664 `call_flow/product_tests.rs` @29 | plan executor 与 preset adapter 相同，由 executor 管 fingerprint；plan 与源 payload 的序列化均未改变，`special_adapter` 反查及序列化一致。 |
| #1665 同文件 @89 | legacy/auto 仍选原 preset adapter、保持 fingerprint 归属与 payload 原值。与 #1664 的共同断言可复用，但应保留配置形态覆盖。 |
| #1666 同文件 @69 | API 格式、fingerprint 及关闭专用 executor 的不支持组合使 `prepare` 返回错误；只验 `is_err()`，建议锁定分支错误。 |
| #1667 同文件 @56 | 产品绑定到标准 `openai_compatible` 或另一产品 adapter 均失败；建议区分错误原因。 |
| #1668 `call_flow/tests.rs` @20 | 输出切到 `anthropic_compatible` 与 `CodexCli` profile，仍用合成 key `fixture` 和 `direct_http`，源 adapter 仍为 `openai_compatible`。 |
| #1669 同文件 @10 | legacy plan 保持 `Cow::Borrowed`，序列化值不变，原配置不出现 `call_flow`。 |
| #1670 同文件 @37 | 四组专用 adapter 均选自己的 executor 且由 executor 管 fingerprint；**未直接比较 canonical input 或 fingerprint 具体值**，建议缩窄命名或补断言。 |
| #1671 同文件 @82 | 未知 flow option 无法反序列化为 `ProviderCallFlow`。 |
| #1672 同文件 @55 | 无效 adapter/flow 组合使 `prepare` 失败；建议补针对性错误，避免仅有泛失败。 |

### Canonical：#1673–1694

`canonical_tests.rs`：

| ID / 行 | 实际断言与建议 |
|---|---|
| #1673 @308 | image、JSON、raw 三类内容的 `as_text()` 均为 `None`。 |
| #1674 @300 | text 的 `as_text()` 为 `Some("hello")`。 |
| #1675 @246 | 缺失 `extra` 时解码为初始空 map。 |
| #1676 @222 | `temperature=0.7`、`top_p=0.9` 与嵌套 `vendor_flag` 往返保真。 |
| #1677 @183 | 无消息时文本为空且 byte len 为 0；纯空白分支仅验 byte len 为 0，**未验 `messages_text()`**。 |
| #1678 @144 | system、user、assistant 文本按原顺序以换行连接，计量等于连接后字节长。 |
| #1679 @156 | 非文本内容不进入拼接，结果 `before\nafter`，计量匹配。 |
| #1680 @321 | 注册期间可取音频；原请求保留原 multipart content-type 与字节；改模型后重建 multipart，含新模型及原音频，两分支均不写 `__gateway_raw_body_base64`；释放后请求与 prepared body 查找均不可得。断言验证内容与生命周期，**未直接证明路径无内存复制**。 |
| #1681 @94 | ImageUrl JSON 具有 `"type":"image_url"`，解码结果 `as_text()==None`；建议直接断言解码 variant、URL 与 `detail="high"`。 |
| #1682 @83 | Text JSON 带 `"type":"text"`，解码原样读出 `"hello world"`。 |
| #1683 @35 | 各 `EndpointKind` 具精确 JSON 标签并解回原枚举。 |
| #1684 @106 | “full request”只验消息数 2、模型 `gpt-4o`、`stream=false`；建议补消息角色/内容等关键字段，或缩窄名称。 |
| #1685 @67 | 各 `MessageRole` 具精确 JSON 标签并解回原枚举。 |
| #1686 @129 | stream chunk 往返保留 `"delta"` 与模型 `gpt-4o`；其余字段未覆盖。 |
| #1687 @119 | 默认 usage 的 prompt/completion/total 经往返仍为 0。 |
| #1688 @192 | 单一 system 的 `"Be concise."` 被取出；**没有第二个 system，尚不能验证“取第一个”**。 |
| #1689 @201 | 无 system 时返回 `None`。 |
| #1690 @207 | 仅有非文本 JSON system 内容时返回 `None`。 |
| #1691 @288 | 无 content 时 `text_content()` 为空串。 |
| #1692 @266 | 仅文本内容以换行拼接得到 `part one\npart two`。 |

`canonical_wire_tests.rs`：

- #1693 @32：legacy 序列化 alias 解为 `ProtocolFamily::SearchApi`。
- #1694 @5：所枚举 `ProtocolFamily` 的 wire 标签与预期值精确相等，反序列化回原枚举。

### Chataibot：#1695–1704

`chataibot/mod.rs`：

| ID / 行 | 实际断言与建议 |
|---|---|
| #1695 @161 | 示例尺寸映射为 `16:9`；只覆盖一档比例，建议补边界或默认尺寸。 |
| #1696 @173 | 生成 body 的 `generationType="GOOGLE"`、`version="nano-banana"`。 |
| #1697 @190 | OpenAI images 响应的 `data` 恰一项；建议核对保留的 URL 与截断顺序。 |
| #1698 @123 | 默认模型常量恰为 `google-nano-banana-2`；是静态预设约束，不证明上游仍可见。 |
| #1699 @183 | `qwen-lora`、`google-nano-banana-2`、`gpt-image-1.5` 的估算额度分别为 2、30、12。 |
| #1700 @136 | 字符串 data URI 解出一项 `image/png`、base64 字符串 `aGVsbG8=`。 |
| #1701 @147 | 对象输入解出一项 `image/jpeg`、相同 base64 字符串；两种入参形态可参数化。 |
| #1702 @128 | 本地 free-tier ID 清单精确等于 `["qwen-lora","google-nano-banana-2","gpt-image-1.5"]`，包括顺序。 |
| #1703 @167 | 默认 `prefers_url_response` 为真；未覆盖显式非 URL 格式。 |
| #1704 @114 | Google 虚拟模型规范映射至 `GOOGLE`、`nano-banana-pro`、生成额度 60、无 edit mode。 |

## 记录 80

静态审阅 **#1705–1980（276 例，无跳号）**。路径相对 `src/protocol/`，`ID@行` 按基线顺序，`@` 为测试定义行。未修改、未运行；只有 **#1871–1877** 在基线标为 `ignored`，设备、服务商及 PostgreSQL/Redis 均未实测。下一起点 **#1981**。下面是实际断言或可观察测试行为；改进建议另列。

### #1705–1787 ChatGPT / Claude wire

- `chatgpt/codex_client/catalog.rs`：1705@64 账户/bearer 与当前版本 UA 发向本地 peer；保留两模型及隐藏标记；重定向路径返回错误。
- `chatgpt/codex_client.rs`：1706@116 目录保留两个模型，优选正常生成的 `gpt-5.6-luna`，空目录失败。
- `chatgpt/official_api.rs`：1707@175 Codex URL 与 Codex originator 同时匹配才认专线；1708@191 JSON payload 有 originator 才命中；1709@210 官方 API 与 Codex 后端分属两个 profile；1710@161 接受列举的官方 profile/preset/catalog/base URL，拒绝通用兼容 profile。
- `chatgpt/web_reverse/bootstrap.rs`：1711@146 cache 读回一个 script 与 `build-1`；1712@159 旧 conversation URL 有无 query 都归到站点基址；1713@138 HTML fixture 抽出一个 script 与 `c/foo/_`。
- `chatgpt/web_reverse/proof/pow/input_tests.rs`：1714@125 默认合法目标通过 proof helper；1715@113 大小写及最短合法宽度均验首候选；1716@130 独立检查旧 requirements wire fixture；1717@120 最大摘要宽度边界通过；1718@70 空串拒绝；1719@108 过长输入拒绝且不反射原文；1720@96 非 ASCII 拒绝；1721@82 ASCII 非十六进制拒绝；1722@75 奇数长度拒绝；1723@103 超摘要宽度拒绝；1724@89 带空白不修剪为合法形式。
- `chatgpt/web_reverse/proof.rs`：1725@32 requirements 结果有预期前缀及非空尾部；1726@138 不可满足 fixture 返回 `chatgpt_web_proof_token_failed`；1727@130 可满足 fixture 返回预期前缀及非空尾部；1728@39 旧浏览器 JSON 有 18 项、固定槽及 fixture UA 正确；1729@72 编码 fixture 求值返回指定结果；1730@109 二阶段 fixture 返回指定结果；1731@86 浏览器 VM 原语 fixture 的结果与预期编码相等。以上均不是线上挑战通过。
- `chatgpt/web_reverse/proof/turnstile/resource_tests.rs`：1732@201 数组、字符串拼接分别得到预期值；1733@264 base64 padding/空白/Unicode fixture 保真；1734@192 条件分派与空值保护各得到预期结果；1735@254 四阶段成功、追加第五阶段无结果；1736@169 输入与 key 的边界正例通过；1737@183 指令恰到边界仍成功；1738@276 畸形 wire 无结果；1739@220 map 值替换保序且动态调用输出吻合；1740@247 重复寄存器替换后仍可产出结果；1741@123 数组指数增长拒绝；1742@139 累计保留字节超限拒绝；1743@155 编码输出增长超限拒绝；1744@162 先有结果后耗尽预算也不返旧结果；1745@67 被忽略的指令也耗预算；1746@60 总指令超限拒绝；1747@74 跨阶段共享指令预算；1748@54 过长 key 无结果；1749@102 解析值过深拒绝；1750@111 解析值节点超限拒绝；1751@48 原始输入先限长，不能靠去空白通过；1752@81 递归分派过深拒绝，fixture 线程成功回收；1753@130 寄存器增长超限拒绝；1754@147 重复复制工作量超限拒绝；1755@92 运行时值嵌套超限拒绝；1756@116 字符串倍增超限拒绝。
- `chatgpt/web_reverse/request.rs`：1757@322 `/f/conversation` fixture 中 root、准备态、并行/概要及 app 字段正确，未加入另一路专用字段；1758@291 基础文本包验 `model=gpt-5`、`action=next`；1759@303 text-compat 保留显式模型及其流控字段，parent 是 v4 UUID、异于 message ID 且每请求唯一。
- `chatgpt/web_reverse/response/stream_tests.rs`：1760@105 BOM/CRLF/分片 UTF-8 保留 `巴黎`，stop/`[DONE]` 各一次；1761@92 空流或未终止流只报错，不造 stop/`[DONE]`；1762@130 零预 poll，完成前释放、结束后不排空，取消也 drop；1763@69 显式成功及部分完成保留预期停因/模型，各一末帧；1764@119 正文后返回 typed transport error；1765@32 每种终止失败只报一次对应错误、不反射私有消息、不发成功末帧。
- `chatgpt/web_reverse/response/tests.rs`：1766@37 缺 SSE → `chatgpt_web_invalid_sse`；1767@43 blocked → `chatgpt_web_blocked`；1768@53 无文本 → `chatgpt_web_missing_text`；1769@60 assistant delta 合成 `Hello world`、stop；1770@84 JSON 字符串状态不污染 `Paris`；1771@73 纯文本状态不污染 `Paris`；1772@138 annotation 控制帧不污染 `Paris`；1773@95 部分/成功映射 length/stop，未终止为 `chatgpt_web_incomplete_stream`、失败不反射私有标记；1774@150 嵌套 assistant message 覆盖为 `final`；1775@9 HTML challenge 为约定错误码和 403；1776@23 无效会话保留认证错误码与 401；1777@334 已列 HTTP/MIME/正文组合分别分类，普通 HTML 不误判；1778@300 逗号列表不算 HTML challenge；1779@289 畸形 MIME 参数不算；1780@307 合法 MIME 参数保留 challenge code、`ServiceUnavailable`、HTTP 状态与 provider；1781@362 无效会话仍为 `Authentication` 且保留状态/provider；1782@275 subtype 后缀不误判；1783@282 type 前缀不误判；1784@175 两个文本增量及 stop，最后一帧是 `[DONE]`；1785@210 SSE 行分片后依旧保留两个增量、stop/`[DONE]` 各一；1786@161 聚合文本序列化为正文和 `[DONE]` 两块。
- `claude_wire.rs`：1787@107 两种 CLI UA 正例；错误 UA/app、超长材料与非允许 headers 拒绝。

### #1788–1804 Cloudflare / Codex wire / Cohere

- `cloudflare_workers_ai_tests.rs`：1788@16 账户端点 grammar 接受合法端点、拒外源/路径；1789@30 legacy token pool 归正确 profile/auth/implementation line、无 refresh，非法覆盖拒绝；1790@65 空池不选 probe target，各账户保留独立 URL/key，空 key 不被补造；1791@105 改元信息可 keep，改账户/消费者报 `secret_keep_destination_changed`，显式 replace/clear 正确。
- `codex_wire.rs`：1792@79 仅未改 canonical body 能还原，不可信客户端身份、换行及超长 header 拒绝；lite header 只允许约定值；1793@111 可选 metadata 在 allowlist 且接受合法值，空/超长/换行拒绝，任意 header 不转发。
- `cohere/native/tests.rs`：1794@125 billed units 不当 token，保留 `OK`，空内容失败；1795@26 碎片 UTF-8 还原 `你好 OK`，真实用量 7/2/9、cache read 2；1796@91 截断/空输出是 protocol error，传输错误仍为 transport、无私有文本；1797@47 合成流保留文本、stop、total 9，末尾 `[DONE]` 一次；1798@137 不同 HTTP chunk 切分均只产一次末帧，长输出固定计数；1799@65 工具参数还原 `{"city":"上海"}`、停因为 tool_calls，流 decoder 不启用收集状态、输出五项。
- `cohere_tests.rs`：1800@108 null usage 不覆盖 3/2/5，错误 `"boom"` 后连续两次 EOF；1801@62 tool-call-start 恰一帧且是对象，`call_1`/`weather`/空首参数，另有 delta/end/message-end；1802@160 尾 usage 到唯一 message-end，tool end 一次，源只 poll 两次；1803@39 assistant 首个 tool name `weather`；1804@31 required pack 为 `"REQUIRED"`。

### #1805–1898 CommandCode

以下路径相对 `src/protocol/commandcode/`。

- `messages_stream_extended_tests.rs`：1805@70 任意碎片下扩展事件完整相等且不失败；1806@81 终止/内存坏例失败，无 `message_stop`、无 secret。
- `messages_stream_tests.rs`：1807@18 仅完整、唯一对象形态参数允许成功和 `message_stop`，保留公开模型。
- `native_request_tests.rs`：1808@81 canonical 编辑不会复活旧值或 private 控制，保留新 policy/值与 token 限额 77；1809@171 控制字段不透传，工具改名与删除 schema/description 生效，用户扩展及各原生 strict/cache marker 保留，Messages 默认 4096；1810@144 仅改 policy 时 rich history 保留，无法保真的改动拒绝；1811@61 原生请求 JSON 精确匹配，chat bridge 仍拒不支持输入；1812@226 未实现 lifecycle 字段/输入失败。
- `responses.rs`：1813@136 合法结果 `ok`，failed/畸形 success 不重试且不泄密。
- `responses_stream_tests.rs`：1814@43 分片后精确 `[extension,end]`；1815@57 无效帧失败、不发 `response.completed`、不泄密。
- `systemone_tests.rs`：1816@129 固定 POST `/systemone`、kind、结构字段保留，无 stream/messages 且不可重放，policy 变更明确冲突；1817@84 坏 answer/usage → 502、不可 retry、Abort、不回显；1818@45 多类坏/未签约输入失败，合法结构对照通过；1819@23 结构文本仍参与投影，命名答案用量 84/3/87。
- `tests.rs`：1820@33 目录只承认选定路由，probe endpoint 精确；1821@201 专用 profile/feature、无默认模型，空配置编译通过；1822@212 专用 key 不进入通用 headers，discovery 报 Command Code 错误；1823@161 未改的已识别工具参数原样保留，字段编辑拒绝；1824@266 公开文本用 `/chat/completions`，排除 Codex/Claude 原生，绑定四个 headers 和 key，晚改 URL 拒绝；1825@62 消息/工具原样、保留 `max_tokens=17`/`temperature=0.3`，无 `max_completion_tokens`，后续两轮文本次序不变；1826@94 有损/未实现请求 plan 失败；1827@235 provider/credential 目标身份与 transport 覆盖失败；1828@17 合法 ZDR 编译并发送 `x-cmd-zdr=1`。
- `wire_tests/boundaries.rs`：1829@4 SSE 取消后释放 peer、审计 cancelled、无用量、退款、一次发送且不罚健康；1830@80 未实现入口零发送、不完成、不扣费；1831@49 未知拒绝保留 HTTP 状态、固定 code、不泄密、退款且一次发送。
- `wire_tests/catalog_restart.rs`：1832@7 catalog 查询无认证泄漏，保存/重开保留 revision、账户 key、原生路由；probe 与公开调用都完成、用量 5，恰两次 wire、ZDR 各一次。
- `wire_tests/chat_images.rs`：1833@5 image URL 请求逐字对应上游消息，JSON/SSE 均保留公开模型、不泄实际模型，成功审计/5 tokens；1834@48 坏图或非图 part → 400、零发送、不扣费。
- `wire_tests.rs`：1835@111 三入口 JSON/SSE 合成文本、各终止标记，审计 2/3/5、扣一且只发一次；1836@156 两轮工具 ID 非空不同，校验名称、参数、第二轮与各协议实际 wire，恰两次且正确结算。
- `wire_tests/management.rs`：1837@47 catalog `no-store`、无 key、revision 稳定；CAS 保留 ID/key、清 discovery、拒旧 revision；1838@198 无权限 403，创建/换 key 不回显、不改其他账户，保留自身 ID/名称、无 refresh；1839@175 keep 不得跨产品重新绑定，draft 不变；1840@137 缺权 403、缺匹配账户 400、draft 不变。
- `wire_tests/native_json.rs`：1841@73 rich replies 不因此放宽 canonical probe parser；1842@79 非法 envelope/usage → 502，隐藏 key，不完成、退款、只发一次；1843@27 JSON 精确保留扩展及别名，审计总 5、停因依协议、路径与认证正确。
- `wire_tests/native_messages.rs`：1844@107 data-only 帧输出 message_stop、别名及 usage 5；1845@68 JSON/SSE 错误无 key 或 `message_stop`，不完成且退款；1846@21 多轮工具/账本完成，system 片段顺序与 tool choice `auto` 保留，核对工具 wire。
- `wire_tests/native_messages_extended.rs`：1847@6 rich SSE 事件完整相等、审计/用量/别名、一次原生路径；1848@45 坏尾不发 stop、不泄 key、退款、不重放。
- `wire_tests/native_probe.rs`：1849@63 probe 成功仅回 `OK [redacted]`，未知 usage 仍未知；1850@96 坏 reply probe 失败、无 answer/usage、额度未动；1851@32 声明模型/入口 probe 成功、准确审计 5 与 credential ref、不扣调用者 key。
- `wire_tests/native_request.rs`：1852@5 公共 JSON/SSE 送出的 rich body 与预期原始值精确相等，绑定 `/provider/v1/{endpoint}` 与 key，成功审计并扣一次。
- `wire_tests/native_responses.rs`：1853@67 failed body → 502、无 key、退款且不标完成；1854@90 failed SSE 不出 `response.completed` 或 key、退款；1855@18 原生 JSON/SSE 两轮工具与账本，保留三段 instructions 的次序与位置。
- `wire_tests/native_responses_extended.rs`：1856@108 无效终止不出完成/密钥、退款、一次发送；1857@67 扩展事件精确相等，停因与终止用量入正确审计；1858@38 chat bridge 返回 `response.incomplete`，原生 observer 不写 canonical completion 字段，仍使用 chat 路径。
- `wire_tests/native_turns.rs`：1859@13 TCP fixture 的工具参数与下轮历史不对字面实体反解；1860@140 Messages/Responses HTTP 拒绝状态保留，固定错误、不泄密、退款、一次原生发送；1861@55 JSON 首轮与 SSE 次轮成功，后者只携带调用方给的历史、各自 stream flags 与终止正确。
- `wire_tests/probe.rs`：1862@120 在 body pending 时取消并等 peer 关闭，审计 cancelled、不恢复健康/不扣费；1863@103 错误 probe 单发、失败、不泄密；1864@24 redact、审计总 5、准确 credential、无 access key，实际 request `only OK`/256/非流；1865@59 不完整/过限 probe failed、无 answer/usage、只发一次；1866@87 成功 probe 仍可无 usage。
- `wire_tests/probe_management.rs`：1867@115 disabled/错模型不发送，包含 `unsupported` 分支；1868@25 grant 门拒绝时零发，四个有效 plan 请求均绑定规定路径、账号和模型，结果/审计不泄 secret，账户 policy source 可见。
- `wire_tests/response_contract.rs`：1869@53 非法 success → 502 `commandcode_response_failed`、退款、只发一次；1870@5 原生工具参数保真，但类似 XML 的普通文本留在正文、不变成调用；三协议都完成并正确结算。
- **忽略型服务器夹具**：`wire_tests/server.rs` 1871@91 双状态原生 Messages、一次发送、不泄 catalog、共享 Redis 槽只有一个赢家；`wire_tests/server_probe_audit.rs` 1872@96 failure/cancel 各保留终态、无公共账本；1873@171 明确 unmigrated DB 有公共表无内部表，零发送；1874@197 终态写失败仍为原 running 行，不报成功或重放；1875@152 私有存储不可用时零发送且 `StorageFailed`；1876@246 公共审计需调用者，未生成公共记录；`wire_tests/server_scheduler.rs` 1877@34 双工作者真实 60 秒 tick 和重启后恰两次 probe、复读持久结果、内部审计 2/3/5，不写公共审计。
- `wire_tests/stream_failures.rs`：1878@70 畸形 JSON → 502 固定错误、退款、一发；1879@4 SSE 错误/截断不出任一成功末帧、不泄密、退款、一发并释放 peer。
- `wire_tests/systemone.rs`：1880@5 answers/extension 保留，返回公开模型无 choices，审计 87、一次正确路径/key、无 cookie/originator/messages。
- `wire_tests/systemone_access.rs`：1881@63 请求 body 超限 → 413、零发/零扣；1882@78 取消后释放 body、审计 cancelled、无用量、退款、一次；1883@9 无授权 → 401、不回显 key、零发/零扣；1884@31 结构内容被 filter 拒绝、退款、零发。
- `wire_tests/systemone_boundaries.rs`：1885@35 坏 answer → 502、无 key、failed、退款、一发；1886@80 chat catalog 不能推定 SystemOne，零发/零扣；1887@9 无效公开请求 → 400 `invalid_commandcode_systemone`、零发/零扣；1888@58 ZDR 随唯一请求保留，422/failed/退款且不泄内部错误。
- `wire_tests/systemone_probe.rs`：1889@86 取消后 peer 释放、审计 cancelled、健康不恢复；1890@57 非法 answer failed、无 answer/key、一次发送；1891@11 保存重开后两次正确探测，preview 遮盖、审计 11/准确 credential、不计 access key，固定结构请求、无 messages/stream。
- `wire_tests/zdr.rs`：1892@73 422 abort、退款、不泄密、只发一次且 `x-cmd-zdr=1`；1893@49 非法 public controls → 400 `invalid_commandcode_zdr`、零发/零扣；1894@5 三协议 JSON/SSE 均成功且保留 ZDR/key，不发 cookie。
- `zdr_tests.rs`：1895@115 最终 Responses 工具类型依许可拒绝/允许，Messages 对照保持许可；1896@52 固定 upstream code → `cmd_zdr_no_providers`/422/Abort/非 retry，不泄密；1897@90 latch 在 skip/refresh 后仍保留 `1`，跨产品拒绝且不污染 foreign headers；1898@31 非法覆盖/冲突/opt-out 拒绝，大小写及同值重复按正确规则承认。

### #1899–1980 Cursor

- `cursor_auth/tests.rs`：1899@149 正确 origin、恰四个公开参数、不暴露 verifier；1900@239 identity 响应限额报 `cursor_response_too_large`；1901@216 poll 兼容 alias、歧义 token 与重定向用明确错误、仅一次 identity 检查；1902@128 坏 token/重复声明/控制字符拒绝，准确过期码与合法 subject；1903@191 可发现邮箱，畸形与 subject 不匹配仍拒绝；1904@163 邮箱规则与 subject 必须吻合，过期在远端前拦截。

以下路径相对 `src/protocol/cursor_remote/`。

- `chat_request_tests.rs`：1905@34 前言、custom 输入、正确 output 类型与空字符串保真；1906@101 合法活历史通过、重放/更改 choice 拒绝；1907@52 `none` 不装工具但仍验证 schema；1908@120 scope 保持 `chat.completions`、解析为 Text，原 endpoint/body 不改；1909@13 参数和文本不解实体、不造空 assistant；1910@64 有损字段和无法映射控制拒绝。
- `http_chat_tests.rs`：1911@61 请求选项和工具错误均 400，但错误码按字段区分；1912@269 成功拿到流后不消费即 drop，等待 fixture idle；1913@160 两轮 function/custom 参数逐字保留，错 history/key/protocol 拒绝，正确后结束且不能重放；1914@131 JSON/SSE 同答复，Chat/Responses key 不跨 scope；1915@221 两 HTTP 入口 `none` 只执行无工具路径。
- `http_tests.rs`：1916@251 导入但 disabled 的账号拒绝，固定 `cursor_remote_account_not_authorized`；1917@162 Responses JSON/SSE 实际走正确账户、revision、200、未知用量不伪造，无 fallback；不合法请求零 attempt，两个真正发送；导入禁用条目无 token。
- `http_custom_tool_tests.rs`：1918@66 JSON/SSE 仅 custom 字段、原样 input、精确事件/ID/索引，拒错类型与重放，正确续接完成。
- `http_image_tests.rs`：1919@108 篡改图历史不消费 pause，过大 tool result 400，正确续接成功且不能重复；1920@68 两协议 inline image 文本/none 成功，负例 400。
- `http_metered_tests.rs`：1921@213 不支持控制/工具/远端图零发送，固定 unsupported 错；1922@109 错 scope 403，各合法 JSON/native 流保留文本及 15 tokens、审计准确、恰六次发送，不泄 `modelVersion`；1923@189 metered 缺 usage 非成功，`cursor_remote_token_usage_unavailable`；1924@275 PNG/JPEG 作为单独图像而非 base64 prompt，实际 decoder fixture 返回 200。
- `http_native_tests.rs`：1925@140 两轮原生 JSON/SSE 的正确 scope/history 完成，错 key/改历史/重放拒绝；1926@193 跨协议不可接管 pause，原协议可以，另一协议独立请求仍可。
- `http_native_lifecycle_tests.rs`：1927@85 Gemini 同轮续接绑定原图，改图拒绝、正确继续，另起请求可成功；1928@35 文本/none 不装工具，不透露无法映射字段，正文正常；1929@4 已返回 200 的未消费 body 取消其 run；1930@130 不支持控制 400、审计无 provider 与零 attempt。
- `http_startup_tests.rs`：1931@128 强制协议进发送前拒绝 `debug_upstream_protocol_unavailable`，清候选、无状态/attempt；1932@95 已路由 drain 仍保持冻结 lane，`cursor_remote_draining`、不发送；1933@71 runtime ready 但无账户保留 reserved 503；1934@6 启动/排空不回退，正确 503、无 provider/attempt/status；1935@215 保留模型无账号不进通配上游，普通模型对照只发一次；1936@175 无 cash snapshot 时即使普通候选非空也 Abort，零 attempt。
- `http_thinking_tests.rs`：1937@145 JSON/SSE 公共 thinking echo 绑定续接，但不回传 worker/不进入结果，篡改或缺失被拒；1938@253 worker 失败不产 `response.completed` 或 reasoning，正常对照 200。
- `http_tool_tests.rs`：1939@43 流已收到首帧后 drop，等 fixture idle；1940@94 两协议 tool cycle 保留 `call_exec` 和原参数，错 key 不能认领，正确完成且不能重放。
- `http_usage_tests.rs`：1941@6 OpenAI 两种公开名称保留 10/5/15；未知为 null，不凭空填 cache details，实际 cache 值仅在其来源提供时入账，credential 与 attempt 正确。
- `websocket_tests.rs`：1942@212 在已发布 tool pause 后断线，下一次可拿到 `response.completed`，runtime 可用；1943@160 function/custom 类型与输入保真，别的 socket/HTTP 不能接管，原 socket 成功、重复续接拒绝；1944@116 不支持 compact/storage 时拒绝但 socket 仍可跑正常文本。
- `websocket_image_tests.rs`：1945@9 同一连接图像工具 pause；不符续接报错仍可用正确历史完成。
- `websocket_incremental_tests.rs`：1946@105 增量、full history 与图像同一 run；过期 ID、错类型/调用、HTTP 跨边界与篡改均拒；有效回答保留公开最终文本、没有旧 tool call；终止后不能再续接，但可正常新开文本轮。
- `inline_images/tests.rs`：1947@163 完整 decoder 拒截断/动画/尺寸；1948@50 PNG/JPEG 数据进 images 而非 prompt，工具由 choice 决定、不泄内部 hash，仅图像请求可解析；1949@84 拒角色/字段/远端 URL/体积或数量超限、换行破坏 data URI；1950@183 文本同为 `AB`，图两侧的位置不同会改变 typed signature。
- `native_output_tests.rs`：1951@69 不编造 usage/model/thinking 等输出；1952@26 截断、重复、畸形和缺事件的原生工具流均不能发布完整 tool terminal。
- `native_request_tests.rs`：1953@141 Cohere 保留 JSON 字符串的词法与文字空白，坏请求拒；1954@92 Gemini 对象参数有稳定顺序，结果 JSON 精确，字段改动/缺 ID 失败；1955@24 只投影 schema 节点，系统指令及文本、enum/required/array items 保留，无工具正例通过；1956@48 Gemini schema 无法映射或额外字段时 fail closed；1957@172 scope 可识别但不自动开启 live/account 路径。
- `request.rs`：1958@196 无 tools 的 Codex 文本包成功含 `hello`；1959@206 合法基线通过，各无法映射字段拒绝；1960@178 拼接结果含指定 instructions 与 history 样本。
- `runtime/settings_tests.rs`：1961@17 关代理、只有 HTTP matcher 或命中 bypass → `proxy_required`；1962@48 不兼容 tunnel → `proxy_unsupported`；1963@70 配置源与 matcher 不符 → `proxy_unsupported`；1964@4 同策略复用动态端口、合法显式端口通过、非法 `proxy_invalid`。
- `runtime/tests.rs`：1965@102 deadline 返回错误并走容量释放路径；1966@65 drop/settlement/drain 走 worker 与容量生命周期夹具；1967@121 缺发送回执 → `cursor_remote_delivery_unknown` 且标记 uncertain；1968@51 成功一次有固定 answer/selector，拒绝不增加发送，随后 runtime 不可用。
- `runtime/thinking_tests.rs`：1969@11 仅有部分 worker 成功不能绕过 EOF/body，失败且只发一次；1970@103 首次工具 handoff 有 call `c`/公开 thinking、尚未发布；后续不请自来的 grant 报 worker protocol、不发送额外输出；1971@45 thinking 可省略、完整文本可读、超 phase/累计预算拒、空 answer 不能靠 thinking 当成成功，工具暂停是独立合法形态。
- `runtime/tool_custom_tests.rs`：1972@70 custom type/input 逐字转换、错 output/replay 拒绝不增发送，合法续接第二发结束；1973@113 非法 custom envelope 固定错误、仅一次发送；1974@136 单 run 混合工具均保留 ID/name/type/参数，最终无 pending call，计四发。
- `runtime/tool_incremental_tests.rs`：1975@48 已发布工具在续接授权失败时明确 `cursor_remote_denied`，仅原发送、无 uncertain/续接记录，不能重放。
- `runtime/tool_owner_tests.rs`：1976@165 pause 关闭后既不可发布，也无法提交 publication；1977@96 已发布 pause 随连接 drop 回收，runtime 重新可用；1978@178 超期限续接报 `cursor_remote_deadline`，已发布 pause 不丢，随后合法续接成功；1979@111 旧 epoch 不可发布/取消新 pause，新 owner 可发布并完成；1980@64 worker 在 pause 时退出后容量可用。

### 优先改进项

- **分类而不只失败**：#1705 的重定向目前仅 `is_err()`，可加目标 peer 零命中；#1741–1756 多个资源负例只验外部无结果，保留统一外部行为，若有可观测内部诊断，再核各预算真正击中；#1812/#1826/#1827/#1947/#1949 等泛错误可补具体类别及零发送。
- **加强流断言**：#1784/#1785、#1801、#1835 的若干断言用字符串存在性；建议按事件结构、唯一性与序列检查，尤其 tool end 与终止帧。#1803 只锁工具名，可补 ID 与 arguments。
- **避免名称覆盖过宽**：#1758 没断正文；#1920 负例仅 400，建议核错误码与 worker 零调度；#1912/#1929/#1939 的关键证据是释放/恢复，不宜只摘首个 200；报表应保留 idle/回收观测。#1965 的 `is_err()` 可锁定 deadline code 并保留容量恢复检查。
- **忽略项单列**：#1871–1877 保留为隔离 PostgreSQL/Redis 合同，不可并入常规绿色计数；#1877 是故意使用真实 tick 的调度演练，未做等价验证前不以缩等待替代。

## 记录 82

静态核对了根库 `gateway` 基线原序第 **1981–2250** 项，共 270 个测试入口。当前 `HEAD=c4a385c5`；`src/protocol` 的工作树改动仅见 `accio/line/tests.rs`，不在本批。以下 `文件:行号` 指测试定义；薄包装另注明断言所在 helper。没有运行测试、构建，也没有修改文件。此报告不代表本轮实跑结果。

### Cursor Remote：1981–2013

路径均相对于 `src/protocol/cursor_remote/`。

- **1981** `runtime/tool_owner_tests.rs:41`：未发布的响应不能续接；丢弃后释放占位。
- **1982** `runtime/tool_tests.rs:180`：畸形自定义工具、`strict` 及新运行重放请求在解析门被拒。**1983** `:164`：drain 取消停驻 worker，最终释放槽。**1984** `:99`：首阶段返回 `call_one`；错误续接不送结果，正确续接得到 `final answer`，累计两次交互且不可再次消费。**1985** `:150`：续接撤权后回收，计数停在 1，不发送结果。
- **1986** `runtime/tools/continuation/tests.rs:62`：发布前无 capability；发布对象不拥有暂停，丢弃 owner 才发取消并清等待记录。**1987** `:201`：命令通道已关闭时不发 capability、不能领取；清理后等待记录消失。**1988** `:129`：绑定不符、超限及过期都不能领取，失效后不再发布 continuation。**1989** `:81`：续接保留 `" \r\n中文&lt;\n"`；篡改字段或走普通入口不被默默接受。
- **1990** `text_output_tests.rs:38`：字符串与文本分片数组产生相同历史、签名及结果字节。**1991** `:5`：保留文本分片原字节；空数组/空串等价，65,536 字节可过，非法分片被拒。**1992** `:60`：普通 65,536 字节可过 IPC；22,000 个 NUL 通过文本限额但被转义后 IPC 限额拦下。
- **1993** `thinking/tests.rs:50`：Codex 回显保留绑定，不接受密文式字段或错误 chat 形状。**1994** `:5`：公开 thinking 仅接受规定回显形状，不能从线上提交内部摘要，调试输出不泄漏内容。**1995** `:129`：通用 chat 扩展不转换 thinking；输出有 `answer` 无 `reasoning`。**1996** `:93`：新运行不接受装饰重放；合法续接保留原 thinking 历史且不产生新 prompt。
- **1997** `tool_schema_tests.rs:87`：自定义输入保留 `input` 不变成 `arguments`，输出保留 `call_edit`、类型及空白。**1998** `:14`：映射保留 `edit`、描述、`CustomText`，定义差异反映于签名。**1999** `:65`：原生 envelope 必须精确，内层文本原样取回。**2000** `:42`：拒绝 grammar、strict、未知字段及重名。**2001** `:122`：仅省略消息类型时使用默认，显式畸形类型拒绝。
- **2002** `upstream/tests.rs:59`：Struct 往返不把安全整数 `3` 序列化成 `3.0`。**2003** `:19`：拒绝普通或转义同名键、非规范整数和标量 `null`。**2004** `:90`：上下文、KV blob、通知等帧与真实文本、thinking 和终止帧可共存，回复不重复提取。**2005** `:168`：工具帧恢复 `call_1`、原生参数 `{"n":7}`；continuation 帧可解析并得到 `after tool`。**2008** `:82`：WorkOS cookie 与 `encodeURIComponent` 规则一致。
- **2006** `upstream/transport_tests.rs:342`：本地 H2/gzip 双工分别走文本与工具路径，比对正文、thinking、模型、发送次数及工具调用。**2007** `:419`：本地 H2 reset 映射为 `cursor_remote_http2_reset`。两条只是在测正式 transport 实现，不是远端资格验收。
- **2009** `upstream/tool_stream_tests.rs:86`：授权等待期间仍接收上游 thinking，最终 `done`，只续接一次。
- **2010** `upstream/usage_tests.rs:55`：缺失或不完整用量为 `None`，显式零为 `0`，完整调用回退示例为 `41`。**2011** `:32`：终止用量优先于去重调用和，缓存读写分别保留 `7`、`8`。**2012** `:77`：拒负数、溢出、冲突及空/超长调用 ID。**2013** `:99`：请求 wire tag 37 打开用量报告，未收到合法终止帧不能成功。

### DashScope 和 DIM OAuth：2014–2058

- **2014** `src/protocol/dashscope/tests.rs:154`：累计流保留 `AB`、工具项及最终总用量 `10`。**2015** `:82`：分片 SSE 双向转换保留 `你好`、用量和 `event: result`。**2016** `:6`：原生打包完整保留 vendor body，通用转换拒绝同一请求。**2017** `:135`：原生 SSE envelope 与错误字节不重写。**2018** `:68`：拒非法请求、vendor 错误和有损转换；原生路径仍可直通。**2019** `:58`：非原生入口拒服务商拥有的状态。**2020** `:34`：`hello`、原生输出及用量双向保留，缺失用量不伪造。**2021** `:121`：流错误走类型化错误路径。**2022** `:14`：文本和图像桥接保留结构，`max_tokens=321`，原生流开启 `incremental_output`。**2023** `:178`：截断流最后产生错误。**2024** `:126`：未知消息字段或文本工具不能经桥接静默丢弃，原生可保留。
- 以下 DIM 路径相对于 `src/protocol/dim_oauth/`。
- **2025** `authorization_tests.rs:66`：发行方和 `/oauth/authorize` 固定，scope、S256、state、nonce、verifier 分工，调试脱敏。**2026** `:88`：拒重复参数、混淆和错误 origin；合法回调取到合成 code，拒绝响应保持 `AccessDenied`。**2027** `:30`：拒跨站 userinfo/JWKS 和混淆的公共客户端声明。**2028** `:124`：仅显式注册 IPv4 loopback 回调通过，协议、主机、端口格式、路径和查询均受限，本地过期不被延长。
- **2029** `context_tests.rs:30`：往返保留站点、客户端、主体、端点及 scope 上限，改变绑定不能轮换。**2030** `:110`：scope 扩大或错误轮换响应失败。**2031** `:82`：只发公共客户端三项 refresh form，无授权/cookie header；遗漏新 refresh token 则保留旧值，允许 scope 收窄。
- **2032** `dim_model_routing_contract.rs:20`：四类协议走各自固定地址，只有匹配的 Bearer，没有 API key query/header，也不编造已验证状态。
- **2033** `grant_tests.rs:62`：五项授权码 form 包括 43 字符 verifier 与精确 redirect，无共享授权头/cookie；userinfo 绑定站内主体。**2034** `:100`：无效 ID token 返回 `InvalidIdentity`，userinfo 调用为 0。**2035** `:134`：被拒授权码只发一次，不产 receipt，错误不泄露响应私文。**2036** `:175`：Bearer、refresh 和有效寿命必须真实提供；正例到期为 `1800000120`，调试不泄 token。
- **2037** `identity_tests.rs:66`：拒空或重复匹配 JWKS、私有、弱或用途错误钥匙。**2038** `:13`：RS256 正例确认 issuer、subject、client 和 expiry；签名、nonce、时间、访问哈希等负例拒绝。
- **2039** `pipeline_tests/cancellation.rs:51`：取消 Gemini 聚合等待后仅一条 `cancelled` 审计、无总 token、额度恢复为 2。**2040** `:4`：丢弃流不伪造 `[DONE]`，仅一次 upstream 调用/取消记录，账号健康失败计数保持 0。
- **2041** `pipeline_tests.rs:105 → :109`：4 家族 × 3 入口 × JSON/SSE；验证正文不泄 Bearer，SSE 有各自终止事件，审计用量为 `2/3/5`，每格一条原生调用。**2042** `:164 → :168`：同矩阵两轮工具交互；首轮两条不同 ID、同原生 `lookup` 参数，回传工具结果后继续。
- **2043** `pipeline_tests/failures.rs:4`：无效/未完成 Gemini 返回 502 `dim_oauth_invalid_response`，审计失败、额度退回，无伪造用量。**2044** `:43`：未知工具结果返回 400 `dim_oauth_invalid_tool_history`，peer 零调用并退款。
- **2045** `pipeline_tests/signed.rs:126`：缓冲 XML 字符只当正文，三个公共入口不生成原生工具。**2046** `:49 → :53`：有序 signed parts 保留来源/签名/空文本；两种 Vertex 来源被本地拒绝且不增加 peer 调用，合法续接原样发 parts、不转发内部 history 字段。
- **2047** `runtime_tests.rs:27`：缓存与 DB 投影保留精确协议和健康分类，拒缺失或外来的 projection。**2048** `:70`：最终发送计划拒重定向地址、key query、media 及配置 header 覆盖。
- **2049** `signed_exchange_tests.rs:150`：refresh ID token 可无 nonce，但有则须等于原认证 nonce。**2050** `:19`：签名 code receipt 依赖 JWKS 和 userinfo 主体匹配，错主体 `IdentityMismatch`。**2051** `:54`：refresh 正例、错主体和总 deadline 分别成功、`IdentityMismatch`、`Timeout`。
- **2052** `tests.rs:60`：拒歧义/畸形/超大目录；显式空 `data` 才是合法空目录。**2053** `:24`：按声明的协议顺序生成 5 项，保留 128,000/8,192 等能力，不从名称或价格猜测。**2054** `:6`：`.cn` / `.com` 发行方及客户端隔离，拒错误 scope 或空客户端 ID。
- **2055** `transport_tests.rs:150`：解码后 metadata 大小和读取时间分别触发 `ResponseTooLarge`、`Timeout`。**2056** `:54`：discovery 无账户认证，目录仅发绑定账户 Bearer 和 `type=dim`，不泄共享 header。**2057** `:99`：重定向目的地零命中；账户拒绝映射 `ReauthorizationRequired` 而非空目录。**2058** `:186`：即使 401 body 不结束，也按响应头退休访问凭据。

### Freebuff：2059–2250

以下路径相对于 `src/protocol/freebuff/`；`C/` 表示 `catalog/`，`O/` 表示 `catalog/claim_owner_tests/`。

- **2059** `call_flow_tests.rs:5`：几类直连分支在 loopback 请求或 runtime 变动之前失败。
- **2060** `C/business_safety_tests.rs:194`：取消 admission body 后仍有原 claim，peer 停在 3，无脱离任务、重试或隐式 end。**2061** `:257`：返回的 completion response 自持 body timeout；丢弃不追加操作。**2062** `:82`：缺目录、不可选模型、异设备/claim 得到相应拒绝，先于 I/O。**2063** `:38`：签名 session/completion 重定向被拒，trap 零命中。**2064** `:6`：失败或结果未知的 POST 不重试、刷新或回退，peer 为 3，日志不含私文。**2065** `:155`：session 超时涵盖 headers 和解码 body；原 claim 可用显式 heartbeat 对账。**2066** `:220`：解码后过大或畸形 body 失败并脱敏，不追加请求。
- **2067** `C/business_tests.rs:39`：桌面检查是签名请求，无 CLI instance 或 multi-session；不为桌面伪造购买。**2068** `:66`：准备不购买，检查 GET 与 admission POST 的授权/支付头区分，completion 签最终字节，不走旧路径。
- **2069** `O/closeout.rs:151`：原模型锁定不阻止旧 claim 对账，但归档不能跨 authority 读取。**2070** `:14`：显式最终 DELETE 原子转活动 0/归档 1，归档取回原 seal、模型与退款，明文不写退款字段。**2071** `:109`：pending/grace/缺退款均保留原行，第四次显式最终 end 才归档。
- **2072** `O/closeout_history.rs:95`：损坏密文/attempt 不能被当作退款或活跃能力，归档数量不假变。**2073** `:27`：仅有数据库、缺 seal 时不能恢复；没有自动生成 seal 或第二份密封 owner。
- **2074** `O/closeout_races.rs:114`：SQL 失败时归档和删除一起回滚，原行和零归档不变。**2075** `:7`：本地 preimage 改变即拒，peer 为 0，保留改后行。**2076** `:35`：发送前、回复后、提交前的 fence 撤销都不会清原行或写归档。**2077** `:78`：网络等待期间另一 owner 得 `freebuff_session_claim_busy`，并发新行不被过时 closeout 清掉。
- **2078** `O/closeout_safety.rs:51`：异 authority 或零预算不发网络，原行不变。**2079** `:96`：重定向、过大、坏 JSON、超时或 drop 均保原行、无归档，跳转目标零命中。**2080** `:6`：未确认状态或 body 不清原 claim。
- **2081** `O/completion.rs:42`：JSON/SSE 均完成单报告步骤，显式 FINISH 204、账值相同、原 claim 保留。**2082** `:156`：语义失败仍保已报告 26 credits，FINISH `failed` 且 direct/total 均为 26。**2083** `:124`：生成成功但未知成本不得构造零 FINISH；peer 为 3，原行不变。
- **2084** `O/completion_safety.rs:6`：FINISH 重定向/超时/HTTP 故障不重放，trap 零命中。**2085** `:104`：错误状态、类型、超时、取消都不清 claim 或自动 FINISH。**2086** `:66`：即使已有 terminal 和 DONE，body 不 EOF 仍超时，无隐式 FINISH。
- **2087** `O/execution.rs:353`：START 等待 headers 时取消，已购原行保留，仅两请求。**2088** `:281`：completion body 延续原 transport 超时。**2089** `:6`：锁定原 claim、刷新模型 handle、使用真实 run ID，签最终 completion bytes，调试不泄 run ID。**2090** `:315`：错误 handle、metadata 或编码溢出不发送，peer 只有前序请求。**2091** `:242`：START 后及冻结包发送前重新查过期。**2092** `:141`：异 authority/模型或陈旧 observation 在 START 前拒绝，peer 0。**2093** `:402`：START 预算覆盖 headers/body，超时只打一次。**2094** `:195`：无法确认 START 不重试，不从 200 猜 run，错误不含私文。
- **2095** `C/claim_owner_tests.rs:115`：发送前本地密封，准备零请求；重建只恢复原 attempt/model，密文不含 attempt 或账户明文。**2096** `:194`：已有准备只能恢复，admission POST 恰一次，校验实际路径与 wallet/model 头。
- **2097** `O/multistep.rs:15`：两步共享 `original-run`、metadata 和签名语义，保 `lookup-1` 配对，累计 39 credits。**2098** `O/multistep_cancellation.rs:98`：首步前/两步间取消，显式 `cancelled` FINISH 保精确步骤和费用。**2099** `:7`：body 中取消保已报告累计 2 步/39 credits，需显式 FINISH。
- **2100** `O/multistep_safety.rs:52`：第二步失败不能继续，显式 `failed` 保已知费用且不泄露私文。**2101** `:106`：单步 API 不截断多步，drop 不自动 FINISH。**2102** `:6`：任一步成本未知，最终 FINISH 以 `AccountingUnknown` 拒绝。
- **2103** `O/observed_controls.rs:22`：observer 背压期间取消/超时会打断下一帧，已落盘 `0.125` 保留。**2104** `:68`：成本写尚未提交不能提前 callback，取消后 FINISH 也报 `RunJournalUnavailable`。**2105** `:186`：drop 后重新打开仍是同一 `model_observed` 快照，无后台 FINISH/end/replay。**2106** `:146`：observer 在首帧触发取消，同 chunk 不继续回调，回调数为 1。
- **2107** `O/observed_failures.rs:136`：完成正文但缺成本报告不能 FINISH 为零；不新要求 DONE。**2108** `:7`：后帧非法，前帧成本仍可用于 `failed` FINISH。**2109** `:179`：缓冲 JSON 完整读取，不造 SSE callback。**2110** `:83`：observer 失败保同一账本，已落盘 `0.125` 可用于 `failed` FINISH。**2111** `O/observed_stream.rs:30`：真实 EOF 前可收到增量并查询持久成本；第一观察 `0.125` 对应 13 credits，finish 帧仍不等于 EOF。
- **2112** `O/process.rs:28`：运行当前 EXE 的指定子测试；child 存活时 claim busy，杀死后系统 fence 释放，但恢复的 ID 和数据库行仍是原值。**2113** `:5`：普通 `#[tokio::test]`，**没有 `#[ignore]`**；缺 `GATEWAY_TEST_FREEBUFF_CLAIM_CHILD_ROOT` 直接返回。由 2112 指定时才校验临时目录、落准备记录、写 `child-ready.txt` 并保持挂起。
- **2114** `O/purchase.rs:211`：先持久化再发送，恢复原 claim 不要求新的批准，记录四请求中仅一个 POST。**2115** `:173`：metadata 后和提交后重新检查 fence；提交前撤销零记录。**2116** `:113`：quote 不能在账户、revision、模型或 authority 间搬用，拒绝不增加请求/本地记录。**2117** `:56`：报价冻结数值和标志重新核对，示例显示价 10、钱包 2，不能直接创建 claim。**2118** `:34`：布尔确认代替不了当前 quote，缺 quote 零请求零记录。
- **2119** `O/purchase_races.rs:54`：提交前撤销回滚，提交后取消按已提交状态留下原 claim。**2120** `:19`：竞争出现时用返回的 recovery guard；三条请求全 GET，原记录不变。
- **2121** `C/root_builder/wire_tests.rs:134 → :85`：合法内容经最终 serializer 超限返回 `RequestTooLarge`，保 owner、零模型尝试。**2122** `:126 → :85`：缺工具 `InvalidInput`，只允许 heartbeat/START/显式 FINISH。**2123** `:130 → :85`：同时有缺工具时预取消优先返回 `Cancelled`，无模型发送；断言证明错误优先级及零发送，不直接计量渲染执行次数。**2124** `:8`：两个 root 步保原 claim、原签名 run、旋转模型，明确 `data_collection=deny`，两步共 39 credits。
- **2125** `C/root_context/wire_tests.rs:8`：目录预算为 1 时停在模型请求之前，原 run 可显式零步/零费用结算。**2126** `:77`：JSON/SSE 用量校准后估计至少 20,010，拦下一步，保首步 13 credits。**2127** `:142`：改写历史不复用 receipt，generic harness 无 forecast；四步仍计 52 credits。
- **2128** `C/root_builder/history_wire_tests.rs:121 → :74`：即使巨大未回答调用稍后会移除，先因 32,768 字节限额报 `RequestTooLarge`，无模型发送。**2129** `:117 → :74`：畸形历史报 `InvalidInput`，原 owner 可显式零步结算。**2130** `:11`：修复后六条消息连同孤立晚结果签在 `history-run` 上，单步计 26。
- **2131** `C/root_summary/wire_tests.rs:26`：自动压缩保当前用户、模型、工具集与原 run；三步 52 credits。**2132** `C/root_summary/cancellation_wire_tests.rs:7`：报告后取消/超时保历史和账本，两步 39。**2133** `:84`：预取消不发 summary，已发但等 headers 时取消不能冒充已知费用。
- **2134** `C/root_summary/failure_wire_tests.rs:8`：无效/截断替换不更改原历史，已报告成本保为两步 39。**2135** `:64`：过大替换保持旧历史，不发后续 work 请求。**2136** `:112`：已验证的替换在后续 work 失败时保留；未知成本不能零结算。
- **2137** `O/run_journal.rs:57`：台账第一步 13、两步 39，保存最后原始 `0.25`；篡改读取被拒且不发送。**2138** `:12`：重开、heartbeat 保 `started` journal，不重发 START。**2139** `:103`：真实 SQLite writer 等待跨过 observation 有效期，不能延长可发窗口。**2140** `:157`：未知第二步留下 `totals=null` 及一步/13 credits 的 prior totals，drop/reopen 不改写。
- **2141** `O/run_process/child.rs:6`：带 `#[ignore = "parent-owned crash fixture; run only with the isolated child environment"]`；限制临时 root 与 HTTP IPv4 loopback，分相位等待。**2142** `O/run_process.rs:105`：父例对六个阶段分别带 `--ignored --exact` 拉起 child，核对 attempt、`cli:{attempt}`、崩溃前后事实和禁止重放。
- **2143** `O/safety.rs:225`：active TTL 受两种限制，过期不能刷新原记录。**2144** `:302`：活跃凭证验证时间、身份及类型；调试不吐实例 ID。**2145** `:4`：取消读取 body 或服务端 `none`，重启后都仍未知，原行保留。**2146** `:71`：异 authority 或损坏 receipt 不能当成缺失并开新槽。**2147** `:265`：仅 DB 无 seal 不恢复；恢复既有 seal 后取回原 ID。**2148** `:170`：提交前后取消均无 Send；只有提交后留下 recoverable record。**2149** `:350`：receipt 严格验证、4,097 字节超界被拒、合法恢复绑定原 attempt；测试覆盖恢复边界，不能仅据运行期断言证明不存在所有公开构造入口。
- **2150** `O/step_cancellation.rs:95`：成本后取消需要显式 FINISH，最终一步 13 credits。**2151** `:7`：准备前取消零模型尝试，显式取消结算是零步零费用。**2152** `:41`：等待 headers 时取消保未知，禁止续跑或填零 FINISH。**2153** `:131`：发送后等待真实 EOF 时 drop，不脱离执行 FINISH 或重放，原行不变。
- **2154** `O/step_failures.rs:7`：准备失败无新模型尝试，保此前 13 credits 和原 run。**2155** `:69`：模型重定向后状态保未知，不重放、不作已知结算。**2156** `O/step_owner.rs:64`：headers、body、未 EOF 共用 deadline；已报告成本可作 `failed`，未知不能 FINISH。**2157** `:10`：两步合计 39，保原 claim、run metadata 与第二步历史 `continue`。
- **2158** `C/completion_decode/observed_tests.rs:8`：一次只取一帧，成本依次 `0.125`、`0.25`，不预读第二帧。**2159** `:83`：截断帧或未闭合工具不能被 finish 冲刷为成功。**2160** `:28`：分片 UTF-8 和工具参数保持原生，合并 `思考`。**2161** `:57`：后续坏帧拒绝，保前面 13 credits。
- **2162** `C/completion_decode_tests.rs:96`：逐向量比对 SDK 固定非负舍入。**2163** `:63`：替换成本快照而非累加；保未知/零区分，示例 `0.25` 与最终 40 credits。**2164** `:16`：原生 choices、思考、工具原 body 无损，明确成本零、不编造 upstream estimate。**2165** `:33`：有错误、缺终止、原生内容畸形的 JSON 均拒。
- **2166** `C/completion_decode_tests/stream.rs:57`：SSE 分片后保 `你好`、`thought`、工具和总 token 7，最后成本 40。**2167** `:92`：截断、错误帧、坏 UTF-8 或终止后数据至少在 push/finish 一处失败。**2168** `:113`：身份、choice 不一致及不闭合 tool JSON 拒绝。**2169** `:5`：同名并行调用无索引时仍按不同 ID 保两条。**2170** `:31`：单次超总预算和累计超预算均失败。
- **2171** `C/completion_tests.rs:11`：冻结 body 字节不变，刷新后可选 fetch 取当时快照；JSON/SSE Accept 各自匹配。**2172** `:85`：完整 heartbeat 和显式 end 共享宿主 UUID attempt、`cli:` 实例及连续性头。**2173** `:57`：错模型、编码扩容在网络前被拒，精确大小仍可通过。
- **2174** `C/device_tests.rs:101`：authority 来源显式，拒可污染 header 的 token 输入。**2175** `:44`：签名绑定原字节，空白和 Unicode 改写破坏验证。**2176** `:7`：兼容 WebCrypto PKCS#8 v1、ring v2，拒公私钥不匹配及错误编码。**2177** `:73`：registration 不只绑定 key ID，还绑定 token、origin、client；调试脱敏。
- **2178** `C/execution/journal_tests.rs:24`：store 等待取消后记未知，并以 `RunJournalUnavailable` 阻断后续/FINISH。**2179** `C/execution/sequence_tests.rs:10`：先逐步舍入再累计为 39，最后值快照不与总额混用。**2180** `:46`：安全整数溢出变未知，不饱和为假值。**2181** `:33`：后续已知步骤不修复之前未知。**2182** `:60`：零尝试是已知零；尝试后没报告是未知。
- **2183** `C/inspection_tests.rs:134`：active 必备字段严格校验，导出 `active`/`other` 而非 instance 或 owner。**2184** `:167`：ended/grace 不授予新请求权限，也不等同退款 receipt。**2185** `:101`：错误 meter 与价格策略不降级为零。**2186** `:18`：区分缺失、null、未定价、显式零及可选旗标。**2187** `:40`：按时间投影 21→30、余额仍 7，不重复应用或擅自折扣。**2188** `:70`：覆盖 UTC 跨夜时间与北京时间周末的 recurring 边界。
- **2189** `C/model_policy_tests.rs:64 → :5`：`legacyDigests` 拒 null/标量/对象/非字符串元素及换行。**2190** `:79 → :5`：拒 65 条摘要及 1,025 字节单条。**2191** `:19 → :5`：`compaction` 及其必填或可选字段出现错误类型/null 时返回 `InvalidResponse`。**2192** `:49 → :5`：拒零 expiry/context、及安全整数上限以上的值。
- **2193** `C/model_tests.rs:69`：拒旧 ID、header 控制字符、超过 1,048,576 字节 body。**2194** `:113`：所选 handle/fetch 必来自同快照，调试隐藏 `new-fetch` 和 handle。**2195** `:20`：core 必填字段缺失或类型不符不补默认。**2196** `:100`：服务端时间决定列出 `open`/`locked`；锁定项可见不可选。**2197** `:8`：接受未知 metadata 但不容同身份重复。
- **2198** `C/purchase_quote/tests.rs:91`：重验不续期、不换 registration 身份；过期与不匹配分别报错。**2199** `:71`：dated 和 recurring 边界前后的当前价格可变，冻结展示价仍 10。**2200** `:17`：未知/未定价/余额不足/异会话不得当免费；正例展示 10、钱包预计 2。
- **2201** `C/relay_step/tests.rs:53`：按实际上下文与字节量本地拒超预算。**2202** `:23`：原样转存 messages/tools，不顺手修历史。**2203** `:9`：保原生 system、温度 0.25，选定模型和防数据收集，未提供的 CLI tools/metadata 不补。**2204** `:105`：合法参数与 tool choice 键逐项保持原值。**2205** `:35`：拒 authority、modality、未实现字段。**2206** `:61`：拒形状错误的原生参数/choice。**2207** `:87`：即使嵌套在合法容器，非法 modality 与未支持形状仍拒绝。
- **2208** `C/root_builder/tests.rs:117`：批提示有包裹且只出现于当前快照，重建同输入得到同值。**2209** `:141`：完整 prompt 多向量锁字节长度与 SHA-256，不只是子串。**2210** `:75`：首消息为完整 system、宿主输入是字面量，保模型及隐私策略。**2211** `:217`：无效上下文、历史或工具身份均本地拒绝。**2212** `:184`：lean 无上下文不生成预算/批工作提示，有显式上下文才生成指导。**2213** `:200`：比对 user/assistant/tool 原生结构、工具定义和 `stream=true`。**2214** `:132`：缺宿主能力不能声称具有 prompt toolset。**2215** `:246`：宿主数据中的静态模板 token 不递归展开。**2216** `:96`：逐用户追加 turn note，不加给 tool 历史。
- **2217** `C/root_builder/merge_tests.rs:10`：连续 assistant 合并文本、reasoning 和 calls，后者 metadata 保持。**2218** `:45`：空原生内容不覆盖 `keep`/`think`。**2219** `:58`：tool/user 仍切开 assistant 合并段。**2220** `:106`：4096 个同值 `x` 合成一条 4096 字符消息；**没测前缀复制，也不能识别同值片段重排**。**2221** `:84`：混合非空内容形状时拒绝，不臆造 parts。**2222** `:31`：原生数组直接拼接两个元素、不压成文本。**2223** `:75`：未知 opaque handle 不继承编译内 Claude prefill 限制，保留 `unfinished`。
- **2224** `C/root_builder/pairing_tests.rs:121`：assistant 消息不中断工具请求/结果配对。**2225** `:46`：孤立及重复结果不被静默清洗。**2226** `:84`：生成的 user note 不切断配对，原 user 和工具结果仍在。**2227** `:137`：畸形配对字段本地拒绝。**2228** `:73`：历史里的 `provider_executed` 不是已授权执行的可信证明。**2229** `:20`：并行只保有合法答案的调用，并保原生 metadata。**2230** `:158`：原始快照先计限额再清理巨大悬空调用。**2231** `:55`：重用 ID 时每次调用都须有其后的结果。**2232** `:102`：移除悬空调用不损失非文本原生 payload。**2233** `:34`：真正用户边界使晚答案不能回配，仍保留独立结果。
- **2234** `C/root_context/estimate_tests.rs:21`：JSON 结构与键加权；示例 `{"a":"b"}` 为 4、四项数组为 8、Unicode 对象为 8。**2235** `:29`：超宽/深是 `RequestTooLarge`，99,999 项正例通过。**2236** `:41`：媒体按平坦成本计，示例 1,608，不按 Base64 字符数。**2237** `:56`：工具、reasoning、未知部分进入估算，非法形状 `InvalidInput`。**2238** `:73`：估算含 system 与 wire tools，增加定义后超 111。**2239** `:6`：逐向量锁 UTF-16/UTF-8 估算，三百万空格估为一百万，不宣称 BPE。
- **2240** `C/root_context/tests.rs:168`：opaque 模型使用目录预算覆盖默认，不推导编译内身份。**2241** `:44`：delta 仅以输入拟合 clamp 比率，误差阈值 `0.000001`。**2242** `:116`：改写历史前缀/固定 prompt 清校准，回退估计。**2243** `:66`：缺或坏 usage 不污染 120 的既有 baseline。**2244** `:88`：多 choice、缺 role 或解码失败不锚定，清 pending 保 baseline。**2245** `:153`：下一次 usage 按 call 不累计，示例锚为 230；重置只影响本 root。**2246** `:140`：120 超 119 本地拒绝，不留 pending receipt。**2247** `:34`：锚含输出、缓存不重复计，校准值 120 与估算不同。**2248** `:209`：preview 只读；匹配 receipt 可报告 120，固定项估 3，改写后无报告且旧 baseline 保留。
- **2249** `C/root_history/tests.rs:41`：畸形或过大编辑原子失败，不变消息和 live turn 分类。**2250** `:71`：新轮只带当前 `"new request"`，不再纳入前一 live user；无操作和空 choices 都拒绝。

### 门禁分型与优化候选

- **子进程不是外部 opt-in。** 2113 是默认枚举却无环境就空返回的 fixture；2112 用 `--exact` 设置环境并真实验证崩溃恢复（`O/process.rs:3–8,27–32,53–72`）。2141 则已明确 `#[ignore]`，2142 用 `--ignored --exact` 及隔离参数启动（`O/run_process/child.rs:4–6`、`O/run_process.rs:105–124`）。可考虑统一 2113 的显式 `#[ignore]` 与父参数，避免把普通空返回计为合同通过；仍应保留真实子进程崩溃证据。
- **feature / 平台 cfg 不等于人工开关。** Freebuff 一部分 fixture 与业务/wire 模块为 `all(test, feature = "line-freebuff-web-reverse-api")`（`src/protocol/freebuff/catalog.rs:5–22,206–234`）；纯 decoder、设备及 model-policy 单测不是全部受该 feature 同样约束。2104 还有函数体内 Windows 分支（`O/observed_controls.rs:112`），不能把整条误记为 Windows-only。
- **loopback 不等于供应商实网。** Cursor 2006/2007 绑定 `127.0.0.1:0`（`upstream/transport_tests.rs:136`）；DIM grant、pipeline 和 transport 夹具分别见 `grant_tests.rs:29`、`pipeline_tests/peer.rs:45`、`transport_tests.rs:29`；Freebuff `C/fixture.rs:118` 同样绑定临时本地端口。未找到本批需要真实账号、外部目标或费用批准的人工 opt-in。
- **可改善失败定位或等待成本，未证明提速。** DIM 2041/2042 已共享 runner；各有 24 个内层格子，可考虑按家族拆测试报告或为失败补足格子上下文，不应为了节省时间去掉矩阵。Freebuff 2121–2123、2128–2129 已共享断言 helper，分别覆盖不同错误优先级，不宜按相似名称删成一条。2139 的两段 1,200 ms 等待可测量是否能用可控时间和确定的 SQLite 阻塞握手缩短，但不能拿 mock 替代真实 writer 条件后仍声称等价。2220 如需证明顺序，应使用不同片段；如需证明无前缀复制，应补分配/操作计数或基准，而不是强化现有名称。

## 记录 79

静态核对 **#2251–2520，共 270 条**，编号按 `target/test-audit/rust-workspace-baseline.json` 的 `rust-suites.gateway.testcases` 键原序。未运行测试、构建或改文件。下列路径均相对于 `src/protocol/`；组内每个 `编号@行` 指对应测试入口。合成 HTTP、SSE、文件和 TLS 状态不等于真实服务商验收。降重候选另列在末尾。

### #2251–2281：Freebuff catalog、压缩与结算

| 文件 | 逐例证据 |
|---|---|
| `freebuff/catalog/root_history/tests.rs` | **2251@11** 压缩后的候选保留当前 multimodal 用户轮、host 扩展和后续 steering，原历史不改，Debug 不吐旧内容。 |
| `freebuff/catalog/root_model_tests.rs` | **2252@60** 缺失/部分/未来元数据不推断 compiled ID、batching、note 或 context；**2253@120** 遍历 compiled flags 与 lean 组合，保该行 `110000` context；**2254@85** 只用首个认识的 digest，不 union 后续 flags；**2255@195** 固定 registry 与 UTF-16 digest 向量；**2256@157** 不识别的 digest/handle/label 不变成身份，Debug 不暴露，locked/future 不可选；**2257@20** 新旧快照各自的 handle、label、policy、fetch 同行绑定；**2258@179** safe integer `9007199254740991` 与 digest 尺寸边界。 |
| `freebuff/catalog/root_model_wire_tests.rs` | **2259@24** loopback 刷新将 handle/label/fetch/digest/lean 一次钉在同一选中行，畸形 policy 清快照；**2260@90** transient 错误保留旧 handle/label/fetch 和原 compaction/flags，不重建默认值。 |
| `freebuff/catalog/root_summary/tests.rs` | **2261@76** 去 preamble/think，保英文或翻译摘要，最少段落与 memory role；**2262@107** 空、截断、过滤、tool、多个候选或歧义文本失败；**2263@53** 摘要请求保前缀和 tools/provider/opaque model，`stream=true`、上限 `16384`；**2264@31** 以匹配报告的用量决定触发，区分便捷阈值/硬预算，只有现轮也不能压历史。 |
| `freebuff/catalog/safety_tests.rs` | **2265@112** 取消 drop 在途 body，零部分发布；**2266@48** decoded/declared 超限报 `ResponseTooLarge`；**2267@11** catalog 与注册重定向均拒，目标 trap 零请求；**2268@68** 注册 gzip 线上体积小但解码 65,537 字节仍拒；**2269@93** send/read 共用 deadline，超时仍只保旧 catalog；**2270@132** POST outcome unknown 不重送，恰一 bootstrap GET、一 POST；**2271@152** 零预算本地 `InvalidInput`，旧快照及请求计数不变。 |
| `freebuff/catalog/session_end_tests.rs` | **2272@44** 错终态、scope 或金额结构拒；**2273@21** 终态需明确退款金额，保零值与来源，未最终结算的响应不算 final。 |
| `freebuff/catalog/tests.rs` | **2274@22** 选择 stable `open`，实际取该行 opaque handle 与 fetch，拒 locked/future；**2275@43** 本地 refresh 时间不等于远端 handle 可用期，允许无 fetch ID；**2276@71** Ed25519 校验覆盖精确 UTF-8 body、method/path/timestamp/fetch，改任一字段破坏签名。 |
| `freebuff/catalog/wire_tests.rs` | **2277@35** CLI/desktop 先 bootstrap 再注册再签名 GET，精确三次、包头/路径不掺 Cookie/多余 query；**2278@102** foreign registration 在 I/O 前 `ScopeMismatch`，重建 owner 可用原注册签第一次 GET；**2279@197** 注册错误按状态保类别、不泄露 token，不重试或降无签名；**2280@179** 刷新原子换 handle+fetch、无隐式默认 agent；**2281@150** 仅 Retryable 保快照，永久/畸形错误清掉。 |

### #2282–2302：Freebuff 配置、归属和请求

| 文件 | 逐例证据 |
|---|---|
| `freebuff/config_tests.rs` | **2282@108** Debug 屏蔽 token、密码、query，含 `[REDACTED_SECRET]`；**2283@22** 基址、旧别名、路径、自定义与下界/default agent；**2284@6** 错误顺序 auth→base→agent，精确 code；**2285@88** bucket 绑 subject、无原 token，后备 hash 长 64 且 token 变化会变；**2286@121** business target 不能走 legacy agent/无签名 plan，`freebuff_business_admission_required`；**2287@142** business controls 是 reserved，不从调用方发到 wire 或改变 legacy 模式；**2288@54** model key 直接、trim、lowercase、fallback 优先级。 |
| `freebuff/deadline_tests.rs` | **2289@6** 极端剩余时间仍保 `instance`；**2290@33** 无法表示的 poll deadline 在 I/O 前报 400 / `freebuff_invalid_session_poll_timeout`；**2291@17** `checked_add` 溢出的合成 refresh 立即 stale。 |
| `freebuff/ownership_tests.rs` | **2292@36** 保自定义 metadata，覆写 run/cost/client，剥调用方 session/multi/surface；**2293@59** 非 object metadata 不挡 owned run/instance 注入；**2294@7** 重授权/换配置身份拆 bucket，canonical 等价不拆、不含凭据；**2295@86** runtime 字段不进 body，普通 `temperature` 保留；**2296@168** 真实 loopback 下 disabled session 不传调用方 instance/multi；**2297@114** 同账户重授权分开 session/START/chat/FINISH，各四次，run/instance 与该认证绑定。 |
| `freebuff/request_tests.rs` | **2298@7** 只归一化确切 Codebuff authority，不改相似 host；**2299@88** CLI 保原 instance、multi-session `1`、surface `cli`，legacy 不加后两者；**2300@37** 支持 parts 压成精确文本，空数组为空串，多模态保持原体；**2301@62** 保 custom，覆写 owned run/cost/instance/client，校验 client ID 形状；**2302@124** public plan 保映射并尊重 `/custom`，POST、空 query、ChatCompletions、非流。 |

### #2303–2360：Freebuff run、registry、租约和停机

| 文件 | 逐例证据 |
|---|---|
| `freebuff/run_admission_tests.rs` | **2303@60** 有容量不逐出可复用 active；**2304@46** 满容量回收 idle 并可入场；**2305@69** 跳过有 lease 或锁着的 state，只回收 idle，不等待锁；**2306@117** FINISH 响应前 permit 仍为 0，响应后恢复；**2307@101** rotate 旧 live lease 持容量到最终 owner drop；**2308@91** rotate 持锁时先 retire 旧 owner 后 reserve。 |
| `freebuff/run_bucket_tests.rs` | **2309@19** acquire 借用中的 bucket 不删且指针不变；**2310@39** state lock 忙不等，解锁后重新核 active；**2311@11** 无外部 owner 的 idle 可删；**2312@29** 旧 Arc cleanup 不删同 key 新 Arc；**2313@51** stale lease cleanup 不删被借用的空 replacement。 |
| `freebuff/run_registry_tests.rs` | **2314@21** 满时逐出无借用空 bucket；**2315@59** 并发异 key 成功数/registry ≤4；**2316@92** 同 key 全得同 Arc、只消耗 1/32 permits，删除后返满；**2317@118** admission 返回 `closed`，无插入/卡 permit；**2318@5** 新 key 满时报 `freebuff_run_registry_capacity_exhausted`，原借用同指针；**2319@30** live lease 不逐出，释放后回收；**2320@82** map 删除后外部 owner 仍占 permit；**2321@47** 容量被预留只挡新 key、不挡 existing lookup。 |
| `freebuff/run_retirement_tests.rs` | **2322@21** 两条 START 后无提前 FINISH；最后 raw lease drop 自行发送原 `run-0` 的 FINISH（`totalSteps=1`），无需再请求。 |
| `freebuff/run_runtime_tests.rs` | **2323@156** 只保缓存 lifetime 不形成 runtime Arc cycle，owner 回收仍收 FINISH；**2324@103** 一个 runtime shutdown 不影响另一同 key 的 run；**2325@93/65** caller cancel 后 detached START 仍归 shutdown，迟到 ID 被 FINISH；**2326@98/65** 不 cancel caller 的在途 START 也不能重填 shutdown 后缓存；**2327@33** live lease 自己存活到 drop，随后等 FINISH 响应；**2328@14** 退休缓存 run，FINISH 回来前 shutdown pending，新 admission 关闭；**2329@48** `freebuff_run_shutdown_timeout` 后可重等，不 reopen/abort；**2330@142** 初次检查过的 stale admission 不能在清 registry 后插入；**2331@129** client clone 同 owner，新 client 独立。 |
| `freebuff/run_start_tests.rs` | **2332@152/124** acquisition caller cancel，迟到 START 仍 FINISH；**2333@147/124** probe caller cancel 同一 supervisor 收尾；**2334@102** caller cancel 后 slot 要等迟到 ID 的 FINISH 响应才返；**2335@213** 无 runtime `freebuff_start_runtime_unavailable`，返 slot、不 spawn；**2336@177** 缺 run ID `freebuff_missing_run_id`，返 slot；**2337@191** 真实 supervisor 超时 `freebuff_start_timeout`，返 slot；**2338@157** 成功返回 `delayed-run` 的 lifetime 接管 slot，明确 finish 才释。 |
| `freebuff/run_lease_tests.rs` | **2339@65** 等锁的 release/invalidate task 被取消，最终 inflight=0；**2340@57** public handle drop 同步释放；**2341@45** 两 raw lease 计数 `2→1→0`；**2342@88** 显式 release 不双减另外一条。 |
| `freebuff/run_invalidation_tests.rs` | **2343@75** accepted count 饱和到 `u64::MAX`；**2344@4** invalidation 拒新 `freebuff_run_invalidated`，已有 lease 仍在；**2345@30** 竞争结束后 accepted count 等于成功数且 inflight=0；**2346@17** 旧 valid 读不能越过跨线程 invalidate；**2347@62** inflight overflow 报 `freebuff_run_inflight_overflow`、不 wrap 或加 accepted。 |
| `freebuff/run_lifetime_tests.rs` | **2348@111/58** cancel probe 不 cancel FINISH/提早返 slot；**2349@23** 满 `MAX_TRACKED_RUNS` 即拒、drop 恢复；**2350@153** 挂起 FINISH 触发 `freebuff_finish_timeout`、关连接、返 slot；**2351@116** FINISH HTTP 失败返回 `freebuff_compatible` 错误且返 slot；**2352@38** invalidated lifetime 不 spawn，最后 owner drop 才返；**2353@106/58** 最后 owner drop 后由 FINISH task 持有 permit 等响应；**2354@140** 无 runtime 报 `freebuff_finish_runtime_unavailable`，返已预留 slot。 |
| `freebuff/run_slots_tests.rs` | **2355@49** drop shutdown waiter 不重开、不丢许可；**2356@79** 满容量与 shutdown 的错误不同，满后恢复；**2357@5** 关闭拒新但保留既有 reservations；**2358@62** 并发 waiters 都等最终 permit；**2359@22** 一个 owner 关闭不影响独立 owner；**2360@34** wait 超时 `freebuff_run_shutdown_timeout` 仍拥有 work、仍关闭 admission。 |

### #2361–2415：Freebuff session、旧适配层和设备登录

| 文件 | 逐例证据 |
|---|---|
| `freebuff/body_tests.rs` | **2361@97** chat 成功/失败响应体超限都返 lease，inflight=0；**2362@121** 正常 chat 成功，错误 JSON 保 Unknown、无臆造 code/status；**2363@81** START/FINISH declared 大体拒绝，含错误 HTTP；**2364@75** session declared 大体拒绝。 |
| `freebuff/session_observation_tests.rs` | **2365@186** 清空过的 snapshot 不复用空 revision；**2366@24** 等锁拒绝在拿到锁后复核，新活动 `B` 保留；**2367@81** 首次拒绝推进 revision，同 snapshot 的后到请求不能覆盖 Queued；**2368@57** 同 instance 新 observation 也挡旧拒绝；**2369@146** 旧 bucket observation 不修改 replacement；**2370@167** 仍同一空 observation 时允许记拒绝；**2371@112** 未识别/未观察的拒绝不清除已识别 claim。 |
| `freebuff/session_registry_tests.rs` | **2372@77** 满时原借用保持指针，existing 可查，新 key 拒；**2373@149** 并发创建不超 capacity，同 key 消耗唯一 permit；**2374@117** 满时可更新已有 claim 至 Expired，随后可逐出；**2375@25** 空 bucket 可回收；**2376@34** 只回收 terminal/disabled 不回收活跃；**2377@98** 拒绝缓存面对压力不插新、不损既有 claim；**2378@88** 删除后最后外部 owner drop 才返容量；**2379@50** stale refresh 不赋予丢 live claim 的权利，保原状态、报容量耗尽。 |
| `freebuff/session_poll_tests.rs` | **2380@49** cached queue sleep 受剩余预算限制，`waiting_room_queued`；**2381@115** cached observation 保真实 ID、旧拒绝不改 Active；**2382@67** 等 lock 包含在预算，`freebuff_session_unavailable`；**2383@97** 新 queue 的 sleep 同样受剩余预算；**2384@141** non-free 和 unobserved rejection 不等 session 锁；**2385@105** 上游挂起到 poll deadline 被取消，随后可 `try_lock`。 |
| `freebuff/session_response_tests.rs` | **2386@43** 缺/错 snapshot 的 500/code 与 active 身份明确；**2387@5** wrapper/alias 基线与缺 status 行为，含 numeric ID、队列位置 0；**2388@66** 合成拒绝保 instance、nested message 及现有 HTTP/code 映射。 |
| `freebuff/tests.rs` | **2389@322** auth 错误 401/`token_invalidated`；**2390@270** 426/428/429 waiting-room 分类；**2391@309** 400 `runId not found/not running` 才合该条件，429 不因同文字误判；**2392@132** 归一化 HTTPS www、POST chat、目标模型及 stream；**2393@116** `codebuff.com` 根和 `/api` 加 www，已有 www 不动；**2394@230** active ID `inst-active` 与 fresh；**2395@249** queued ID、位置 3、深度 10、等待 4200ms；**2396@155** public compatibility plan 走 chat helper 精确核 URL/body；**2397@145** embeddings 400 / `unsupported_freebuff_endpoint`；**2398@200** 工具 JSON parts 精确压成字符串；**2399@176** 注入 model/stream/run/cost/instance；**2400@101** 精确若干 runtime extra keys 标记 reserved；**2401@168** model map 找到 `base2-free`，rotation 900 秒。 |
| `freebuff_login/safety_tests.rs` | **2402@100** cancel 在途 poll 不重开 POST，下一次仍 paced，expiry 后拒；**2403@48** chunked/gzip/声明大体按解码预算拒，mock 一次；**2404@24** 登录重定向拒，另一产品 trap 零；**2405@73** send/read 同 deadline，超时/取消 drop 响应，不能重发。 |
| `freebuff_login/tests.rs` | **2406@132** Debug 不含私料，cancel/expiry 不再打开 challenge；**2407@104** token 绑定两种 fingerprint 和 user ID，不捏造 expiry/verified identity；**2408@66** 缺/冲突/过期 code 不产 capability；**2409@23** 原样保 opaque expiry 文本，官方相对寿命约 3600 秒、poll 5 秒；**2410@43** 浏览器 URL 不允许换 origin 或去 credential surface。 |
| `freebuff_login/wire_tests.rs` | **2411@56** code/status 发精确产品 wire，不带继承认证，领一次后 `Consumed`；**2412@154** 错设备在网络前 `InvalidInput`、mock 零，各 HTTP 错误不重试；**2413@130** 畸形/跨 attempt user 不给材料，不能再 claim，mock 两次；**2414@100** pending 401/空 user 均非 token invalidated，poll 间隔至少约 4.9 秒；**2415@6** 合法非 200 2xx 成功，空/错结构 2xx 不产材料。 |

### #2416–2478：Gemini 原生 API、Canvas 与 Web reverse

| 文件 | 逐例证据 |
|---|---|
| `gemini/api/media.rs` | **2416@428** 音乐 `accepted=true/completed=false`，保 conversation/response、30 秒；**2417@407** 视频同 pending 语义、保两个 ID 与 `/app/abc`；**2418@395** 无 size 默认 `16:9`；**2419@401** 显式比率 `9:16`。 |
| `gemini/api/normalize.rs` | **2420@310** null thinkingConfig 同时不进入 reasoning/extra；**2421@353** inlineData 留 Raw；**2422@327** 非图片 fileData 留 Raw。 |
| `gemini/api/request.rs` | **2423@337** temperature 0、topP 0.5、maxOutputTokens 128、stop sequences 精确进 `generationConfig`；**2424@305** tool result 进命名 `functionResponse`；**2425@286** `weather` tool 到 declarations，tool choice 到 mode `ANY`。 |
| `gemini/api/stream_error_tests.rs` | **2426@116** 单 accounting 无 finish reason 不完成候选；**2427@207** 未 poll/pending/已有缓冲三阶段 drop 均释放源一次；**2428@131** `[DONE]` 或干净 EOF 只发完整 tool 一次，保 `{"k":1}`；**2429@187** 原 `StreamError::Protocol` 保持，不改 transport，source drop 后终止；**2430@12** 分片中文、tool ID/name/args、usage/finish 的原 wire；**2431@154** partial 文本后非零错误终止，保同一错误对象身份，不加 `finishReason`；**2432@70** trailing usage 附唯一 terminal candidate，DONE/EOF 两种。 |
| `gemini/api/stream.rs` | **2433@467** 合并 `hello world`、`stop`、无 tool；**2434@447** 解析 usage 与唯一 `weather` tool，finish `tool_calls`；**2435@484** CRLF 分片后 `hel`/`lo` 与 `STOP` 都还在。 |
| `gemini/canvas_program_web_reverse/tests.rs` | **2436@220** bootstrap probe 优先原 `app/program-123`，保 share URL、program flag/hint；**2437@111** config 读 runtime object、WS relay、program hint/url。 |
| `gemini/canvas_web_reverse/tests.rs` | **2438@79** Browser executor JSON 保 provider 与 `requestSpec` ID/header；**2439@109** 缺 ID 从 share URL 推导 `derived-share-456`；**2440@123** 两个 share 字段都无取默认常量；**2441@64** 读 runtime object、share ID、WS relay 与 `client_label`。 |
| `gemini/document_input/tests.rs` | **2442@5** 只接内联文件 envelope，拒 filename/URL/ID 作为解析来源，普通 text 不改；**2443@33** PDF 最小头尾检查、拒空/HTML/截断；文本需 UTF-8、无 NUL；不是完整 PDF 验证器。 |
| `gemini/shared/mod.rs` | **2444@32** 模块化 Canvas Program 声明 `browser_owned` 和 `BrowserBacked`；**2445@23** 模块化 Canvas 同契约，不推断为直接 HTTP。 |
| `gemini/web_reverse/attachments_tests.rs` | **2446@83** 16 项边界、17 项拒、非 user media/encoded 预算拒；**2447@105** 内联 PDF/文本保字节/MIME，生成 `input-1` 文件名不信调用方；**2448@137** 远程 ID、坏 PDF、非 UTF-8 文本前置拒；**2449@13** 内联图/音精确保 `[0,1,2]`，不引用路径、不重编码，原输入未改；**2450@43** native inline video/audio 保 MIME 和字节；**2451@59** remote、空、非法或无法表示的输入都拒。 |
| `gemini/web_reverse/bootstrap.rs` | **2452@244** live 值优先，缺 token/push/pctx 等从 cache 补，保持 live language；**2453@233** HTML 无 token 则 `None`，其他 bootstrap 字段正常；**2454@217** 从 HTML 解析 token/build/session/language/push/pctx。 |
| `gemini/web_reverse/request.rs` | **2455@257** legacy 入口经 modular 打包，检查实际 query/form；**2456@223** text 包进 `f.req`，核 query 与内层精确片段。 |
| `gemini/web_reverse/response/completion.rs` | **2457@98** partial 或 thought-only 都不能作为 transcript；**2458@109** native marker 只有 2 通过，direct `STOP` 成功且排除 thought。 |
| `gemini/web_reverse/response/tests.rs` | **2459@84** direct text frame；**2460@95** 同内容 CRLF frame；**2461@253** direct 无文字 tool frame，唯一 `weather` 与精确 args；**2462@136** incremental Canvas 取最新文本；**2463@118** 无 frame NDJSON；**2464@106** 无 frame plain JSON object；**2465@55** 正常 shell 中偶然 challenge 字样不算验证码；**2466@70** plain captcha HTML 仍命中；**2467@245** 内嵌 payload 提取正文 `gemini nested ok`；**2468@280** inner payload 无文字工具调用仍得唯一 `weather`、`tool_calls`；**2469@25** shell 登录推广不是过期；**2470@41** plain auth gate 是过期；**2471@308** 非流转 OpenAI 两块，首块正文、第二块精确 `data: [DONE]\n\n`。 |
| `gemini/web_reverse_media_prompt/tests.rs` | **2472@15** 明确请求 `16:9` 指导；**2473@48** 没指定的视频默认横屏 `16:9`；**2474@202** 音乐 intent 前缀与原提示词；**2475@116** 图像质量、透明背景、PNG、压缩 85、moderation、input fidelity 指导；**2476@78** 拼 style guidance、保中文原 prompt 和 `1:1`；**2477@159** 视频 negative prompt、时长 8、1080p、成人/audio 与 `16:9` 指导。 |
| `gemini_api.rs` | **2478@77** 旧 facade 仍委派，核 model/text、`:streamGenerateContent` 路径和 `alt=sse`。 |

### #2479–2520：Gemini Business 与 Canvas 恢复

| 文件 | 逐例证据 |
|---|---|
| `gemini_business_error_tests.rs` | **2479@34** no-images 构造器 500 / `gemini_business_no_images`；**2480@68** rate-limit 构造器 429 / `gemini_business_rate_limited`、原消息；**2481@95** unsupported-plan 构造器 400 / `unsupported_gemini_business_endpoint`；**2482@80** generic upstream 构造器 500 / `gemini_business_upstream_error`、原消息；**2483@136** 非字符串 format 400 / `invalid_image_response_format`；**2484@49** upload 非 object 400 / `invalid_image_upload`；**2485@125** 缺 prompt 400 / `missing_prompt`；**2486@6** 缺 runtime 400 / `missing_gemini_business_runtime`；**2487@20** 缺 `configId` 400 / `missing_gemini_business_runtime_field`；**2488@161** 无输入图 400 / `missing_input_image`；**2489@60** 缺 `prompt` 字段 400 / `missing_required_field`；**2490@109** 实际 request planner 本地拒 chat，400 / `unsupported_gemini_business_endpoint`；**2491@147** 不支持格式 400 / `unsupported_image_response_format`，只允许 `b64_json`/`url`。 |
| `gemini_business_normalization_tests.rs` | **2492@107** `widgetAddContextFile` 精确 URL/config/session/MIME/base64；**2493@143** `widgetStreamAssist` 精确 URL/config/session/prompt/file IDs；**2494@18** edits 归 ImagesEdits，一轮含 prompt 和图两部分；**2495@39** 实际 edits normalize 缺图走 `missing_input_image`；**2496@6** generations 默认虚拟 `NANO_BANANA_PRO_MODEL`，保 prompt；**2497@54** runtime 读 `configId`/session/default language；**2498@235** 经过 parser 缺 config ID 400；**2499@182** 经过 parser 缺 extra-body runtime 400。 |
| `gemini_business_response_tests.rs` | **2500@200** OpenAI image 默认 `b64_json`、`image/png`；**2501@177** 重复生成 `file_id` 去重，保 session；**2502@42** 实际解析非 429 上游错误走 generic 500/provider/code/message；**2503@21** 实际解析 429 保专门 `gemini_business_rate_limited`；**2504@5** 实际解析没有生成文件走 no-images 500；**2505@66** uploads 解析非 object 走 `invalid_image_upload`；**2506@80** generation normalize 缺 `prompt` 字段走 `missing_required_field`；**2507@89** 从 canonical request 取 prompt 缺失走 `missing_prompt`；**2508@215** 虚拟 Nano Banana Pro → `GEMINI_3_PRO_IMAGE_PREVIEW_MODEL`，真实 alias 保持；**2509@116** 实际响应 format parser 拒非字符串；**2510@145** parser 拒不支持的字符串。 |
| `gemini_canvas/image_recovery/tests.rs` | **2511@61** 严格结构绑定 `c_fixture/r_fixture/rc_fixture`，散落字符串或歧义不能代替；**2512@160** 重复/冲突/错误结果 fail closed，不能靠某个成功行掩盖；**2513@196** 有界 UTF-16 length framing，偏差/截断均拒；**2514@136** 只有完成的 candidate 且有 generated-image 字段才能恢复；**2515@234** 读取 RPC 只带绑定 conversation ID 和固定参数，abort 不回显私有 prompt/Cookie、不可自动 retry；**2516@214** 恢复资产 URL 不能任意选择下载目的；**2517@105** 不猜最新轮/其他 candidate，只接受已绑定结果。 |
| `gemini_canvas/tests/api_keys.rs` | **2518@4** payload extra-body key 领先，候选顺序精确；**2519@79** 分别读取 storage state 顶层/Firebase metadata；**2520@140** 多来源 API key 按精确列表去重。 |

### 降重候选与边界

1. **优先候选是 Gemini Business 的纯错误构造器。** 下列 pair 的状态、code/message 已经由对侧真实解析、计划或规范化路径锁定：`2479→2504`、`2480→2503`、`2481→2490`、`2482→2502`、`2483→2509`、`2484→2505`、`2485→2507`、`2486→2499`、`2487→2498`、`2488→2495`、`2489→2506`、`2491→2510`。如合并，先逐字段迁移构造器独有断言，尤其 `provider_name`，再保调用入口测试；不是说两组测试现在跑的是同一层。
2. **Freebuff 的旧 smoke 可评估参数化，不宜直接删。** `#2393` 与 `#2298` 重叠根域规范化，前者还钉 `/api` 和已 `www`；`#2398/#2300` 重叠 flatten，前者护实际 chat body；`#2399/#2301` 重叠 metadata，后者更强但面向不同形态。`#2392/#2396/#2302` 同为 plan 合同，仍需保默认归一化、compat 入口和显式路径三种输入。
3. **Freebuff 生命周期相似不代表同 owner。** `#2325/#2326`、`#2332/#2333`、`#2348/#2353` 已共用各自 helper，单独注册锁住 caller cancel、probe/acquire、最后 owner drop 三类分支；不建议只留下任一绿结果。`#2350` 与 `#2337` 是真实等待、可能占用最长墙钟的候选；若进一步提速，不能把实际 supervisor deadline 证据换成仅检查错误构造器。
4. **Gemini 文本帧 #2459/#2460/#2463/#2464 可做表驱动**，但必须保 direct、CRLF、无 frame NDJSON、plain object 四种输入以及每例标签；不要合并掉 #2461/#2468 的 direct 与 nested tool-only 契约。`#2418` 和 `#2473` 同为 16:9，但一处是官方结构化请求，一处只是 Web prompt 指导，证据不等价。

## 记录 81

已按 `target/test-audit/rust-workspace-baseline.json` 的 `rust-suites.gateway.testcases` 原始键顺序审查 **#2521–2790，共 270 项**。源码定位为当前 checkout `c4a385c5`。以下行号指测试函数入口；含间接断言的条目注明 helper。未改文件、未运行测试或构建；抓包形状、合成响应、loopback 都不记为上游实测。

### #2521–2645：Gemini

下列短文件名位于 `src/protocol/gemini_canvas/tests/`，另注路径者除外。

- `api_keys.rs` — **2521:216** 从页面 fixture 提取两个不同的匹配项，重复项不再出现且保留顺序。
- `batchexecute.rs` — **2522:266** 图像状态 RPC 用状态预检 ID，内层首键为 `adaptive_device_responses_enabled`。**2523:143** 图像模式常量映射成三个值为 `11` 的媒体选择项。**2524:101** 直接传 `11` 验证同载荷，同时验证 RPC query、RPC envelope、`source-path`。**2525:54** 媒体选中项填入 100 槽状态的末槽，query 仍是模式选择 RPC。**2526:177** bootstrap 内层为 `"[]"`、`"generic"`，保留 share path 和 `at`。**2527:4** 文本末槽采用最后选中模式 ID，并传 `last_selected_mode_id_on_web`。**2528:225** `/app` 状态预检传 `[[null,null,null,null,true]]` 和 `generic`。
- `conversations.rs` — **2529:37** 全量列表 `MaZiqc`、`/app`，内层 `[13,null,[0,null,1]]`。**2530:4** probe 同 RPC 但模式位为 `1`。**2531:231** `MUAZcd` 查询及 envelope，精确嵌入 `unread_metadata` 和 conversation/response 对。**2532:70** 两条记录、标题、秒/纳秒、可选 response ID 与 app 路径。**2533:103** 单流提取 response、conversation、app path。**2534:207** pending body 提取确切 job UUID 并判定 pending。**2535:220** async-ready 帧也判定视频 pending。**2536:159** progress 帧触发 image-edit followup。**2537:147** response-ID 帧也触发。**2538:171** 仅短 ACK 不触发。**2539:197** 单 ACK 不满足 image-edit short-ACK 判定。**2540:183** 对应异步 ACK 帧集合满足。**2541:131** 短 ACK 仍有至少一个可解析帧。
- `errors.rs` — **2542:22** 通用 request-plan helper 固定 400、provider、`unsupported_gemini_canvas_endpoint`。**2543:36** Chat 入口真实 planner 本地报同状态码/错误码。**2544:72** image generation 数量分支固定 `unsupported_gemini_canvas_image_count` 与 `n=1` 提示。**2545:108** edit 数量分支独立 code/message。**2546:4** media adapter endpoint 错误含四个公开路径。**2547:54** modular relay endpoint 错误使用独立 code 与路径列表。**2548:90** modular generation 数量独立 code/message。**2549:126** modular edit 不支持，提示 legacy mixed lane，code 独立。以上 helper 还断言 400 和 `gemini_canvas_compatible`。
- `image_frames.rs` — **2550:4** 单 PNG URL、类型及 download token。**2551:42** root candidate 形态也解析一个 PNG。**2552:65** 长度字段坏时仍恢复 PNG。**2553:84** UTF-16 切分截断时仍恢复 PNG。**2554:115** 分帧 blocked body 映射 `gemini_canvas_image_generation_unavailable`。**2555:103** 文本 blocked body 同 code。**2556:146** 中文区域阻止文本在 HTTP 200 下仍识别。**2557:136** 英文阻止文本同样识别。**2558:156** 有真实 artifact 的 body 不误报阻止。
- `image_uploads.rs` — **2559:4** PNG 经 edit 上传归一成 `image/jpeg`、`edit-source.jpg`、JPEG magic。**2560:41** 1400×1400 fixture 归一后有 JPEG magic，大小 `124000..=127600`；上限与不夸张降质的近预算下限都被断言。
- `media_candidates.rs` — **2561:287** music candidate fallback URL 扫描接受 Google 容器为 `video/mp4`。**2562:162** 新的 87 形态解析单 MP3。**2563:234** wrapped 87 形态也解析单 MP3 和精确下载 URL。**2564:81** root candidate 形态分别解析单 MP4、单 MP3。**2565:4** 常规帧形态分别解析单 MP4、单 MP3。**2566:250** 视频 completion tuple fallback 的 URL、kind、MIME。
- `media_responses.rs` — **2567:234** Opus 数据按原 `OggS` 字节和 `audio/ogg` 发送。**2568:268** 只有 Ogg 时明确拒绝 WAV 请求，code `gemini_canvas_tts_wav_unavailable`。**2569:200** 默认 PCM 包为 `audio/wav`、含 `RIFF`/`WAVE`。**2570:48** music JSON 的 `object`、provider、MP4 MIME。**2571:4** OpenAI Images 可直接返回 URL。**2572:86** TTS body 为 `AUDIO`、指定 `Kore`、不填 `model`。**2573:180** inline PCM MIME/rate 与解码字节。**2574:148** Imagen `generatedImages` 解 PNG。**2575:165** Imagen `predictions` 解 JPEG。**2576:128** GenerateContent inline image 解 PNG。**2577:73** 视频响应出现音乐标记判 modality mismatch。**2578:79** 正常视频标记不误判。
- `model_requests.rs` — **2579:66** direct HTTP 图像 body 为 `TEXT`+`IMAGE`、`1:1`、无 `model`。**2580:109** data URL 转为 `inlineData`，MIME/数据精确保留，无 `fileData` 且保留 prompt。**2581:162** Imagen `instances`/`parameters` 的 prompt、`sampleCount: 2`、`3:2`。**2582:200** 默认图像 base 走专用常量，显式本地 base 保留。**2583:4** 视频归一保留端点、默认 preview 模型和文字。**2584:50** 3 个 direct image 模型 ID 不改写。**2585:22** music preview ID 接受且不改写。**2586:30** official 路径分别映射两个 image alias、music、video。
- `page_media.rs` — **2587:63** 音视频同时存在时保留两项，music 首选 MP3。**2588:4** encoded music 下载链接恢复为实际 MP4 容器。**2589:25** encoded video 下载链接恢复为 MP4。**2590:106** `lh3` 的 `rd-ogw` PNG。**2591:85** `lh3` 的 `gg-dl` MP4。**2592:44** `work.fife` music 下载容器保留为 MP4。
- `prompts.rs` — **2593:47** required tool 请求有 XML 调用格式、指定工具和原用户约束。**2594:231** 保留 system、user transcript 和 exact-answer 块，样本 `plain text ok`。**2595:4** 同三断言、样本 `ok`。**2596:101** tool history 包含调用方 `weather` 结果提示和最终答复指令。**2597:167** roundtrip 的 exact final answer 块及不得添加其他文字提示。
- `runtime_options.rs` — **2598:176** `extra_body` CDP 地址生效。**2599:190** 显式 `extra_body` Cookie 优先。**2600:163** 无浏览器覆盖时回退主 state。**2601:147** text 操作保留 storage-state。**2602:131** image 操作优先 profile override。**2603:100** 主值为 profile dir 时显式 override 优先。**2604:116** 主 state 缺失时采用 browser override。**2605:84** 主值是 storage-state 时优先于通用 override。**2606:55** 三模式字符串分别读成 `Preferred`、`Required`、`Disabled`。**2607:71** `pure_http_required` 仅对 `required` 为真。**2608:4** state key 保留，share ID 与 API base 使用各自默认值。
- `session_cookies.rs` — **2609:131** 固定时刻下完整哈希头与三种标签匹配。**2610:46** Gemini host 收到适用 Cookie，但不会混入 Accounts-only Cookie。**2611:4** 从 storage-state 读取 SAPISID 派生材料和 `auth_user`，不同域排除。**2612:95** 合成 fixture host 的 fallback 保留实际 Cookie 字段。
- `signaler.rs` — **2613:13** choose/open/refresh 三消息分别断言频道名、账号位、请求项和 refresh tuple。**2614:4** 从页面字段提取账号 ID。**2615:70** 恢复两个 `/app` 目标；**2616:82** 十进制 conversation ID 同样恢复。**2617:32** 握手 token、SID、普通/偏移后 refresh token 和最大 AID。
- `stream_requests.rs` — **2618:104** heavy video 的 opaque state、模式位 `49` 与 media flags。**2619:218** image edit 精确保留上传路径、类型、文件名、索引和 flags。**2620:262** seed 覆盖 opaque state、hex、UUID，edit flags 保留。**2621:172** 普通 image 模式位及 flags。**2622:307** 普通 text 的 opaque state、`41`、模式位、尾部 flags。**2623:4** heavy text 比较 query `bl`/`f.sid`、无 `at`、80 槽、prompt/locale/UUID、32 位 ASCII hex 和精确 mode flags。
- `stream_templates.rs` — **2624:130** 新 UUID 空时仍用模板请求头 ID，刷新 prompt。**2625:67** image 模板复用 URL/opaque state，刷新头和内层 UUID，raw/form 一并保留 `at`。**2626:4** text 模板复用 URL、query、UUID、opaque state，换 prompt 且 mode 槽仍 null。**2627:176** edit seed 从模板取 opaque state、hex、UUID。
- `template_headers.rs` — **2628:53** 切 media/text 时选中 ID 和类型位变化、后缀不变。**2629:92** edit 模板优先，缺失回退 image。**2630:155** TTS batchexecute model header 的序列化槽精确匹配。**2631:20** text/image 分别从各自模板取后缀。**2632:126** locale 优先 query `hl`，否则 `Accept-Language`。**2633:4** text 后缀取出。
- `template_refresh.rs` — **2634:73** 单刷 `at` 改 form/raw，URL/query/headers 不变。**2635:104** 只在头后缀预期槽替换 UUID。**2636:132** 内层 hex 槽和 raw POST 均改写。**2637:4** bootstrap 成批改 `bl`/`f.sid`/`hl`/`at`，固定 URL 不变。
- `tts_requests.rs` — **2638:43** music trigger 用 trigger RPC 和 response-ID tuple，`/app`/`generic`。**2639:90** audio export 用独立 RPC，包含请求文字、`en-CN`、空首槽和模式 `2`。**2640:4** TTS trigger 也断言独立输入上的 response-ID tuple/`/app`/`generic`。**2641:139** 正常帧解出 Ogg MIME/字节。**2642:157** 长度坏时 raw body fallback 解出相同字节。**2643:82** 文本检测英文覆盖原 `zh-CN` 的语言部分，产出 `en-CN`。
- `src/protocol/gemini_web.rs` — **2644:186** unsupported-plan helper 固定 400/`unsupported_gemini_web_request_plan`。**2645:196** Chat planner 本地拒绝并交付同错误，不是只直调 helper。

### #2646–2719：Grok、通用 hook、Kilo

文件相对 `src/protocol/`。

- `grok/line.rs` — **2646:475** Messages planner 保留 response kind，用 POST、固定 chat surface、`grok-3`/Expert。**2647:432** 多消息含明确 `System`、`User` 角色前缀。**2648:407** 单用户原文、Fast model、temporary。**2649:498** Chat surface helper（`:399–404`）断言 URL、模型、temporary、ChatCompletions kind。**2650:459** thinking/heavy/base 三别名对应 Expert/Heavy/Fast。**2651:525** 空 NDJSON 行无输出。**2652:531** modelResponse 定格 `stop`。**2653:518** thinking token 不外发。**2654:507** 普通 token 投影 SSE、含模型和文字。**2655:541** 跨 transport 分割维持 `Hel`、`lo`、一次 `[DONE]`。
- `grok_oauth/tests/adversarial.rs` — **2656:46** device principal 或 scope 重新绑定，返回 `InvalidInput`、零请求、未误标 terminal。**2657:19** code/device context 重绑的本地拒绝及零请求。**2658:6** PKCE 固定 RFC 测试向量。**2659:71** 短到期及取消等待无 POST，取消不标 terminal。**2660:94** 成功/拒绝两种 terminal receipt 均不能二次 poll，只观测一个请求。
- `grok_oauth/tests.rs` — **2661:28** 固定 issuer/授权路径、S256、principal/referrer；nonce 与 state 不同，challenge 对 verifier，Debug 不回显。**2662:61** callback 的错误 origin、重复字段、控制字符、state 不符均拒绝，拒绝错误不回显细节。**2663:147** device 链接归属、用户码、TTL 上限和 Debug 脱敏。**2664:101** 非法 client/scope/loopback/principal 拒绝，IPv6 loopback 接受。
- `grok_oauth/tests/grants.rs` — **2665:218** 4 种歧义 principal 分别走 Code/Device 均 `InvalidResponse`，只访问 token endpoint。**2666:35** consent 默认选择不是 pin，显式约束错配 `PrincipalMismatch`，不读 JWKS。**2667:143** device ID-only 与 type 约束区分，缺必要 hint 不通过。**2668:108** opaque Team/Organization device 只给 `TokenEndpointOnly`，不造身份。**2669:90** 带点 opaque access 也可接受，不需要额外取钥。**2670:198** opaque 不视为 principal hint，超长及空/重复 `alg` 拒绝。**2671:256** 普通 Code 真正验证合成签名/JWKS，保留 client、`SignedEndUser`、subject、过期时间，不造 principal hint。**2672:62** Organization、不完整 Team、大小写变体不跳过 Code identity。**2673:178** principal 别名歧义拒绝，可选 ID 不回显 Debug、不表示签名验证。**2674:276** 验签成功后若收据已过期，最后仍返回 `Expired`。**2675:19** Team Code 只有端点保证，保留 hint、不造用户，也不回显。
- `grok_oauth/tests/identity.rs` — **2676:6** ES256 成功展示 issuer/client/expiry/subject，错签名拒绝、Debug 不泄。**2677:151** 算法、关键字段歧义及外部密钥头拒绝。**2678:208** 缺失、歧义、不适配 JWKS 拒绝，有效钥存在时接受。**2679:113** 可选 `at_hash` 存在时必须匹配。**2680:39** 错签名声明的 issuer/audience/nonce/time/type 用 `InvalidIdentity` 拒绝，正例可验、错误不露 subject。
- `grok_oauth/tests/identity_wire.rs` — **2681:231** abort verifier 后连接关闭，服务器剩余读取零字节。**2682:164** 不跟随 JWKS redirect，第二监听 socket 无请求。**2683:252** stalled body 也在本操作时限结束：`Timeout | Transport`、9–15 秒观测窗口、连接释放。**2684:192** malformed 与 chunked 超长分别 `InvalidIdentity`/`ResponseTooLarge`。**2685:95** 两次只 GET 固定 JWKS 路径，不继承授权字段，能见轮换。**2686:126** 缺 ID、上下文重绑/错配拒绝，监听器无连接。
- `grok_oauth/tests/lookups.rs` — **2687:6** 无 preset 的相关配置也不能引入 refresh/discovery。
- `grok_oauth/tests/product.rs` — **2688:124** 最终 plan 重验方法、目标、kind 变动即拒绝。**2689:28** 独立产品使用专用 auth 与 `/responses`，不借 Chat 路径/空池不供候选。**2690:134** Keep 凭据拒绝变产品/目标，元数据允许。**2691:85** 迟到 retarget 和外国 fingerprint 均拒绝。**2692:44** preset 锚定目标/profile/path，禁用账户的覆盖也校验。**2693:97** 公共 Chat 与 Responses 同走固定 `/responses` codec，`input` 数组而非 `messages`，不是 native Codex。
- `grok_oauth/tests/product_mutations.rs` — **2694:81** 最终 plan 非 Responses 变体及 auth/body defaults 拒绝。**2695:138** 禁用 credential retarget 也拒绝，稳定 ID 重排接受。**2696:17** 无 flow block 仍拒绝迟到 payload 字段变化。**2697:113** 空材料可编译存储、不能产生可发送计划，profile/family 固定且改 profile 拒绝。**2698:51** 非文本端点拒绝，不回落 native Codex；受支持文本在 stream/non-stream 均建计划。
- `grok_oauth/tests/raw_transport.rs` — **2699:126** abort grant exchange 释放本连接。**2700:135** stalled body 包含在自有 deadline 内，`Timeout | Transport`、14–20 秒窗口、连接释放。**2701:44** redirect 不跟随且第二 socket 无请求。**2702:63** 重复字段、坏 UTF-8、截断为 `InvalidResponse`，chunked 超限为 `ResponseTooLarge`。
- `grok_oauth/tests.rs` — **2703:123** token 收据只承认有界材料，opaque 可解析，坏形状拒绝且 Debug 脱敏。
- `grok_oauth/tests/wire.rs` — **2704:63** Code/Refresh 两种精确 form，分隔字符原样往返，刷新值轮换，无 inherited Authorization/Cookie/自定义认证头。**2705:157** device issue/poll 精确表单、pending/slowdown/终态与间隔变化。**2706:105** 上游错误映射为固定类型，不回显秘密也不 retry。**2707:130** malformed/oversize 成功响应不变 token；坏本地材料直接拒绝且零请求。
- `hooks.rs` — **2708:232** header injection 不覆盖现有 Authorization。**2709:218** 缺失项补进 header。**2710:175** Mistral 空字符串 ID 补非空。**2711:159** null ID 同样补。**2712:209** 缺 `messages` 调用不会 panic；**未断言 body 不变**。**2713:191** 原 ID 原样保留。**2714:257** 未知 provider 无 hook。**2715:250** Mistral 精确选到一个 `mistral_tool_id`。
- `kilo_free/tests.rs` — **2716:17** 匿名免费路由可编译，付费或 override 字段不通过。**2717:77** 最终 plan 清 ambient headers，只剩两个指定项，拒绝不合法模型/目标变体。**2718:44** legacy 未探测目录行可添加，伪造/不合法 evidence 不行。**2719:112** 共享 IP 429 固定停止重试、保留 120000 ms、fallback `Abort`。

### #2720–2790：Kiro

除末四项，文件相对 `src/protocol/kiro/`。

- `accumulator_content.rs` — **2720:175** 累计整数溢出拒绝且 retained/text 不改。**2721:187** Unicode trim 获得规范 JSON，不扩大原分配，空 arguments 为 `{}`。
- `accumulator_limits_tests.rs` — **2722:103** 恰好合计上限仍保留 text、首 tool name、归一 arguments 和 `tool_calls` 终态。**2723:83** 空 argument 归一与 UTF-8 metadata 都收费。**2724:43** 同 tool 多段 arguments 与 metadata 合计限额。**2725:31** 两个小文本帧合计超出同一总额。**2726:55** text 和 tool 不各自获得额度。**2727:71** 空参数不绕过 tool 数量限制。后五项由 `:18–28` 共同验证报预算错误且不回显拒绝样本。
- `accumulator_tests.rs` — **2728:96** 聚合保持 text、工具顺序、名称恢复、空参 `{}`、用量合计、响应元数据。**2729:154** 空结果为 `stop`、上下文耗尽为 `length`。**2730:169** provider error 和 EOF 截断都拒绝部分成功。
- `event_stream.rs` — **2731:463** 逐字节供给仅解析一帧，容量不超过输入、增长最多六次，finish 清空并释放。**2732:450** header 加法溢出专用错误，恰好边界通过、越界拒绝。
- `event_stream_lifecycle_tests.rs` — **2733:24** 两 codec、parser/provider 终止矩阵，收到错误时 upstream 已 drop，没有额外输出。**2734:62** upstream error 同样释放连接且不合成结束帧。
- `event_stream_tests.rs` — **2735:429** Anthropic prelude CRC 错误不 emit `message_stop`/`stop_reason`。**2736:448** provider error 也不 emit `message_stop`/`message_delta`。**2737:394** 两块输入即时有输出，EOF 后一次 `message_stop`，顺序正确。**2738:457** content-length exception 保持两个 codec 的 `length`/`max_tokens` 成功结束语义。**2739:312** 恰好 1 帧上限可解析。**2740:221** buffer 超限和截断 EOF 返回各自 code，两边均清空缓冲。**2741:325** 同 chunk 先交付有效帧，再报超限且清空缓冲。**2742:342** 限额按帧而非 transport chunk。**2743:273** 10 个 header 可读，bytes/string/字段长度/缺 type/未知 type 分别报边界错误。**2744:184** prelude CRC、message CRC、header length 的报错优先级。**2745:152** 拆帧无过早输出，多帧 `one→two`、无额外事件。**2746:240** CRC 错后清空、下一帧可恢复。**2747:204** 声明长度超限在读完整帧前拒绝。**2748:260** 截断 header 值报 `kiro_invalid_header_overflow` 而不 panic。**2749:438** OpenAI provider error 无 `[DONE]`/`stop`。**2750:419** OpenAI EOF 截断无 `[DONE]`/`stop`。**2751:369** OpenAI 两块都在 EOF 前送，EOF 后一次 `[DONE]`。**2752:356** 同 chunk 有效事件先发，随后错误且无成功终态。
- `key_contract_tests.rs` — **2753:82** Anthropic base64 image 精确保留 `aGk=`，坏 source 在归一阶段拒绝。**2754:62** 凭据型请求拒绝会丢弃的 image scheme、未完成或重复工具历史，用 400/`kiro_api_key_unsupported_input`。**2755:19** 严格 parser 接受同 ID 的 compact continuation 和 stop-only frame；只断言成功消费，不断言输出结构。**2756:29** 数字 content、字符串百分数、空 tool、未结束、同 ID 改名、结束后重用、非对象 arguments 各在 Key 路径拒绝，原 legacy permissive 结果不变。**2757:106** Responses data image 入类型化图片且字节保留，rich/file 等仍为 Raw 或显式拒绝，不静默丢弃。
- `key_response.rs` — **2758:132** 独立 key response state 验证 metadata 数量与 retained 加法溢出拒绝。
- `material_metadata.rs` — **2759:95** refresh 字符串的精确摘要及显式 machine 优先，空/缺均无 ID。**2760:110** `kiroMachineId` alias/标量读取合同。**2761:78** UUID/64 hex 归一，legacy 值保留、无效值拒绝。
- `request_messages_tests.rs` — **2762:225** 孤儿 tool result 丢弃但 `first\nlast` 顺序不变。**2763:94** session 显式优先、metadata fallback；保留 text/raw/image 与允许 extension，不把 model/raw-only 注入子状态。**2764:144** 字面 `+` 和 `%2B` 都保留为同一 `+w==`。**2765:49** 缺有效消息、SVG、不合法 base64 的 400、code 和错误文案。**2766:168** 长工具名缩短到 63 字符内，声明与历史引用同名，call/result 配对及顺序正确。
- `request_metadata_tests.rs` — **2767:51** UUID 归一和 refresh 派生均断言 64 长度；精确摘要在 #2759。**2768:36** 四个 Claude 公开 ID 归一到预期 Kiro model。**2769:60** 系统内容投影 history，用户内容投影 current。**2770:44** refresh/region 是保留键，`profileArn` 不是。
- `runtime_integrity_tests.rs` — **2771:181** arguments 空归一等待 stop，途中不发提前 `{}`，真实对象保留。**2772:61** 已知 event 需要对象，legacy 保持宽松。**2773:149** optional `null`、非字符串 message type 在 Key 路径拒绝。**2774:82** 歧义 event headers 拒绝，legacy 不改。**2775:20** 关键 JSON 字段重复拒绝，legacy 不改。**2776:115** 非 UTF-8 header 拒绝，未知 event 仍兼容。
- `stream_contract_tests.rs` — **2777:94** Anthropic text/tool/text block 索引和 JSON delta 精确有序，`tool_use` 终止。**2778:140** 两 codec 的 context token 用量单调，tool finish 优先于 length/max_tokens。**2779:51** OpenAI 恢复工具名，续片保留首次 index，第二 tool 用下一 index，仅一次 `[DONE]`。
- `stream_limits_tests.rs` — **2780:112** Anthropic text/tool/text 共用 block 限额；有效先输出，超限无终帧。**2781:45** 已输出 arguments 能读取，但不留在 pending state。**2782:91** metadata 仅按首次保留 ID/恢复名计费，超限后不终止为成功。**2783:71** 新 tool 超数量时保留既有输出、不发成功终帧。**2784:134** 同 tool 在恰好限额时仍可续片并正常结束。**2785:153** 恢复名按 UTF-8 字节计费，拒绝时 counters、输出、索引都没改；恰好可容纳才登记。**2786:191** 限额错误交付前释放 upstream，精确两次 poll 后停止。三条 wire 失败断言复用 `assert_failure`（`:37–42`），同时排除两种成功结束标记与私料。
- `src/protocol/kiro_api_key/tests.rs` — **2787:50** 空模板不造 credential，静态账号固定 native auth/profile、无 refresh/default model，账户级与父级错误目标/认证或 refresh 元数据均拒绝。**2788:10** 接受已有与未来 opaque 格式，拒绝不合法材料及 32769 字节上界外输入。**2789:20** IDE aliases 和跨产品 transport 在 send 前拒绝。
- `src/protocol/kiro_oauth/context_tests.rs` — **2790:61** 不合法目录、scope、secret/device identity 不能构造 context；重复反序列化字段也拒绝。

### 候选，和已验证合同分开

- **合并 #2594 / #2595**：`prompts.rs:4–44,231–271` 的输入结构和三条断言完全同型，区别仅 `ok` 与 `plain text ok`。可共享/参数化；若只留一个，保留多词样本覆盖空格。`#2593`、`#2596`、`#2597` 不是重复。
- **加断言 #2712**：`hooks.rs:209–213` 只有执行 `after_pack` 和 `// should not panic`，没有比较返回文档。若目标是标题中的 *noop*，增加整对象不变检查；当前只计无 panic。
- **窄化描述或补断言 #2755**：`key_contract_tests.rs:19–26` 只 `consume(...).unwrap()`，不能证明生成了正确的内容/stop 事件；保留这一严格 parser 正例，若要宣称输出语义，需断言事件。
- **不把 #2523 当 #2524 的重复**：`batchexecute.rs:113` 直接传 `11`，`:154–159` 传 image mode 常量，后者额外保护常量映射。也不把 #2767 的长度检查当 #2759 的精确值保证。

## 记录 86

静态核对 Rust 根库 `gateway` #2791–3075，编号按 `target/test-audit/rust-workspace-baseline.json` 的键原序。下列路径均相对于 `src/protocol/`，`编号@行` 是测试入口，除非另列 helper。未运行测试、构建或浏览器，不能将这些条目记为通过。

### #2791–2814：Kiro OAuth

| 文件 | 逐例证据 |
|---|---|
| `kiro_oauth/context_tests.rs` | 2791@30 恢复已过期注册后，`registration()` 返回错误；2792@96 恢复后核对 token endpoint 和注册目录 region；2793@46 取走 client secret 后 `validate`/`registration` 均失败，序列化不再含该字段且可往返；2794@16 对照绝对到期 `1893456000`、Builder ID、Conversations scope、下一版本 JSON，Debug 不露合成凭证。 |
| `kiro_oauth/device_tests.rs` | 2795@123 轮询异常后返回预期错误，mock 总计 3 次；2796@148 另一异常矩阵也返回预期错误且总计 3 次；2797@167 取消与过期分别失败，mock 总计 3 次；2798@228 检查基于 `TEST_ORIGIN` 的设备授权结果及总计 2 次；2799@83 检查设备挑战异常及后续 poll 错误，计 3 次；2800@7 验证发送前 pacing、`slow_down` 后间隔 6 秒、deadline 不延长、终态以及 5 次调用的请求体；2801@184 按分支核对初始授权结果与 mock 次数。2795、2796、2798、2799、2801 此处未展开表驱动输入及完整枚举值，不据此判重。 |
| `kiro_oauth/material_tests.rs` | 2802@48 Builder ID/Identity Center region、start URL、OIDC origin、验证 URL 及拒绝跨 region/无效输入；2803@93 拒绝类型符合矩阵、重复字段不产生 error code、错误不露私有材料；2804@15 缺失 refresh/expiry 保持 `None`，带值则保留轮换 token 和绝对到期，Debug 不泄密；2805@32 无效 token 载荷均为 `InvalidResponse`。 |
| `kiro_oauth/transport_safety_tests.rs` | 2806@42 受限响应返回预期错误、仅 1 次请求；2807@88 错误显示不含敏感内容，总计 2 次；2808@21 仅 1 次原目标请求、重定向陷阱零访问；2809@135 授权结果按 `TEST_ORIGIN` 核对、mock 1 次；2810@62 约束 70ms 请求期限并核对各分支只请求一次。 |
| `kiro_oauth/transport_tests.rs` | 2811@131 失败前零请求、另一路 refresh grant 拒绝后总计 1 次；2812@59 目录、`Analysis`/`Conversations` scope、≤30 秒挑战与组织 start URL；2813@6 校验设备码、5 秒间隔、轮换 refresh、绝对到期、请求顺序/JSON/无继承敏感头与无泄漏；2814@92 首次失败仅一次请求，另一次明确发 `/token`。 |

### #2815–2885：LobsterAI

| 文件 | 逐例证据 |
|---|---|
| `lobsterai/inference_tests/boundaries.rs`；`cancellation.rs` | 2815@4 正常 plan 以解析后的 model 发出，未知 model/非法字段及 endpoint 拒绝，peer 零调用；2816@4 取到首 frame 后取消，不记 completed、余额恢复为 2、仅一次 wire。 |
| `lobsterai/inference_tests/declared_cash.rs` | 2817@28 已知 usage 结算 18 micros、保留缓存 token 明细；未知 usage 留 `unresolved`、无金额或 usage、零实扣/有预留/一个 pending；仅一次 wire 并把 token cap 统一到 `max_tokens=32`。2818@133 失败非 200、不露 key、不记 completed，仅一次 wire，账本保留未知金额/用量及预留。 |
| `lobsterai/inference_tests/declared_lifecycle.rs` | 2819@8 先失败、不扣，显式后续请求才用新 Bearer；三次次序为旧 messages→refresh→新 messages。2820@138 失败后单条 `unresolved`、零实扣/有预留/一个 pending、额度 2、一次 wire。2821@74 失败不出成功终帧、不露秘密、不记 completed、额度 2、一次 wire。 |
| `lobsterai/inference_tests/declared_messages.rs` | 2822@52 JSON/SSE 矩阵返回合成答案及公开别名，审计区分 requested/declared、5 tokens、记录协议和解析，单次 wire；2823@154 另一路声明模型执行，stream/非 stream 答案及后者 5 tokens，单次 wire；2824@93 双轮 tool call `lookup` 与原 args、第二轮回合成答案，额度耗完、两次 wire。 |
| `lobsterai/inference_tests/failures.rs`；`fragmented_tools.rs`；`inference_tests.rs` | 2825@85 HTTP 200 且审计 token 三元组符合预期；2826@5 接受成功分支并核对答案、completed、额度 1、仅一次；2827@57 错误不泄 key/成功终帧、不记 completed、不扣额、仅一次；2828@22 分片合并成 `call-0/1`，原 `lookup` args、5 tokens，第二轮成功、两次 wire；2829@107 各 endpoint/stream 的答案、对应终帧、completed token 账和单次 wire；2830@153 两个非空不同工具 ID 和原 args、第二轮答案与 5 tokens、两次 wire。 |
| `lobsterai/inference_tests/policy_save.rs` | 2831@56 保存改 revision 不改凭证且不生成，校验持久化及计划/自动评估，后续 sweep 不重复调度；两次实际调用检查 path、准确 Bearer、model 和消息，额度仍 2。 |
| `lobsterai/inference_tests/probe.rs` | 2832@125 首次 failed 且不露 key，内部只到旧请求+refresh，显式再探测才用新 Bearer，只有一条 completed；2833@9 虚拟模型额外调用 resolve、传 UUID 和 `requiresImage=false`，校验实际 path、模型、非流、256 cap、头部隔离、准确 credential trace；2834@206 一次固定 chat path 的请求返回 `OK`，无 cookie、completed 5 tokens、不扣额度。 |
| `lobsterai/inference_tests/probe_boundaries.rs` | 2835@147 取消后审计 cancelled、无 token、model state 为空、额度 2；2836@22 缺策略/禁用/错误模型及 not sent 场景，peer 零调用；2837@126 failed、不露 key、usage 未知、仅一次调用；2838@79 不完整响应无 answer、审计 failed、单次；2839@106 passed 但 usage 仍未知，报告/审计不泄 key。 |
| `lobsterai/inference_tests/probe_management.rs` | 2840@24 错误请求在发送前拒绝，临时/命名/账号计划准确执行并可查结果，四次正确 path/Bearer/model/cap，审计四条 completed/5 tokens/exact，配置 revision 不变；2841@84 不支持场景 HTTP OK 但结果 `unsupported`、peer 零调用。 |
| `lobsterai/inference_tests/probe_scheduler.rs`；`probe_scheduler/restart.rs` | 2842@164 不调度、无审计、额度不变；2843@128 失败批次零 passed、审计状态断言、再次无 due；2844@84 真实调度 tick 后核对二个 skip、审计、额度和 revision；该例明确等待真实 **60 秒 tick**；2845@24 两个 due 均 passed，旧 owner 释放、重开保留 ID/配置/结果/slot，随后同 slot 新时间再执行，不扣额度。 |
| `lobsterai/inference_tests/refresh.rs` | 2846@5 旧 access 被拒不扣、不露 key，确认收到轮换凭证且旧 generation 无权覆盖；后来显式请求成功，严格旧 Bearer→refresh→新 Bearer；2847@122 拒绝后无 refresh grant、仅一次 wire、不扣。 |
| `lobsterai/inference_tests/virtual_cash.rs`；`virtual_failures.rs`；`virtual_invalid.rs` | 2848@125 失败不完成、不扣、单次；2849@5 成功 18 micros、失败零，二者都清预留/无 pending；成功保留 cache 明细且独立 `yd-fast` quote，失败只调用一次、成功两次；2850@47 第一次失败后新请求才 refresh/resolve 并使用新 Bearer，四次；2851@5 失败不泄 key、不完成、不扣、一次；2852@110 另一失败只一次、不完成、不扣；2853@5 resolve 后遇无效回复，不完成、不扣、恰两次。 |
| `lobsterai/inference_tests/virtual_models.rs`；`virtual_race.rs`；`virtual_usage.rs` | 2854@77 各 preset/协议族返回公开别名，审计解析结果及协议、5 tokens、剩 1，恰两次；2855@130 双轮工具和结果，四次 wire、每轮独立 sessionId、续轮含 `lookup` 结果；2856@5 旧 owner 与当前不同，拒绝旧 generation 写入，失败不扣；仅 resolve→chat→refresh；2857@5 成功答案及 completed 不捏造 token，账本 `unresolved` 保留预留、实扣 0、pending 1、两次调用。 |
| `lobsterai/management_boundary.rs` | 2858@102 专用 payload 拒绝 generic，普通 OpenAI compatible 可用；2859@19 拒绝专用管理合同配置矩阵并校验错误 code。 |
| `lobsterai/messages_tests.rs`；`stream_tests.rs` | 2860@72 空工具参数填 `{}`、无 usage、仅正常 `[DONE]`；2861@99 无 usage 仍无、非法参数/事件失败；2862@86 校验 5 total/4 cache read/6 cache creation 且 finish 先于 usage；2863@37 错漏事件失败且不回显 `secret`；2864@4 输出顺序 tool→finish→usage→`[DONE]`；2865@24 返回错误时上游已 drop，不再出下一帧。 |
| `lobsterai/tests.rs` | 2866@39 非法回调 URI/nil UUID 拒绝；2867@5 登录 URL 只含允许参数，回调 code 绑定正确 state，拒绝非法 URI 和错 state；2868@186 catalog 不伪造能力/上限，保留显式 false 与 runtime profile；2869@205 无效 catalog 行拒绝；2870@142 核对 receipt 条件/绑定；2871@82 非法消息路径上的回执无法 admit；2872@62 拒绝错误 receipt、允许正确登录，Debug 不露材料且未知 expiry 明示；2873@101 轮换后 token/user 保持正确，换身份 `IdentityMismatch` 且 Debug 不泄露；2874@221 严格 JSON 拒绝重复字段但保留支持的各值类型；2875@169 首次 admit 后 `ReceiptConsumed`，轮换回执也只 admit 一次。 |
| `lobsterai/wire_tests.rs` | 2876@14 错/对回调 400/200、无 code 回显，真实 TCP/合成上游依次 exchange/catalog/refresh，逐段核请求方法、path、UUID、凭证、查询与端口释放；2877@358 合法解析成立、非法矩阵拒绝；2878@323 取消释放监听和连接；2879@240 catalog 失败类型、只请求 `/api/models/available` 一次；2880@200 exchange 错误和超时分别一次、无重放；2881@264 正常对照两次、拒绝路径仅一次并为 `Rejected`；2882@183 回执 admit 两个失败分支且请求一次；2883@125 异常矩阵分级、无敏感文本和重放；2884@221 刷新换身份 `IdentityMismatch`、一次；2885@346 回调过期且端口可立即重绑。 |

### #2886–2926：Luma Agents / Inference

| 文件 | 逐例证据 |
|---|---|
| `luma_agents/layering_tests.rs` | 2886@11 四种 source 可搭配空 prompt、发 `uni-1`/`layering`；2887@88 仅 layering probe 可省 guidance；2888@30 保留 Unicode 与 layering resolution，错误及缺字段拒绝；2889@53 foreign model/endpoint/跨 operation controls 拒绝。 |
| `luma_agents/tests.rs` | 2890@165 自有身份正常，拒绝 web/generic sender；2891@71 `image_edit` 保留 source，源与 refs 不混同且拒绝超限引用；2892@189 多 keyframe 接受之前生成的图像；2893@116 multipart 映射为 data/MIME，合计 inline bytes 超限拒绝；2894@16 保留 `中文 &amp; image` 并用解析后 model；2895@31 拒绝不支持的控制字段、错类型、模型/endpoint 组合；2896@131 保留有效 keyframes，拒绝无效 video 组合。 |
| `luma_agents/video_edit_tests.rs` | 2897@22 原样保留不同 source、使用 `ray-3.2`/`video_edit`；2898@99 保留单/多帧及最大边界，不伪造 source length；2899@140 HDR 只能用于合规标准视频，拒绝不可履约控制/错误 model；2900@50 自动/手动强度与 signal 原样装箱；2901@77 拒绝错类型、边界、未知控制和 auto 冲突；2902@117 拒绝不成对/重复/坏帧及互斥 anchor 混用。 |
| `luma_agents/video_reframe_tests.rs` | 2903@16 文档 source 原样装箱、`ray-3.2`/`video_reframe`，不是下载测试；2904@35 rect 边、duration/resolution 原样；2905@98 不合法矩形、跨 operation/model 不可装箱；2906@69 拒绝不支持控制与竖向 1080p，合法对照可装箱；2907@47 拒绝错 MIME、多义和坏引用。 |
| `luma_inference/wire_tests/boundaries.rs` | 2908@4 SSE 取消记 `cancelled`、无 usage、退款并释放源；2909@74 不支持 endpoint 非成功、peer 零请求、不记完成且保留额度；2910@49 未知拒绝无 key 泄露、不完成、不扣、不重发。 |
| `luma_inference/wire_tests/browser_host.rs`；`wire_tests.rs` | 2911@8 仅 opt-in 的正常 UI host，需 `tools/luma/inference-browser-check.mjs` 和全新 fixture root；2912@89 多 endpoint JSON/SSE 答案、终帧、审计和额度；2913@134 双轮 JSON/SSE tool calls，原参数与不同非空 IDs、第二轮答案。 |
| `luma_inference/wire_tests/probe.rs` | 2914@120 取消审计且无失败状态累积/扣额；2915@103 探测失败、不回显私有文本、failed 审计、一次请求；2916@24 成功探测 answer 中 `[redacted]`、不露 key、记实测 usage；2917@59 不完整/过大回复 failed、无 answer/usage、一请求、不扣额；2918@87 成功但未知 usage 仍 `None`。 |
| `luma_inference/wire_tests/probe_management.rs` | 2919@115→118–151 缺策略、disabled、wrong model 为 unsupported，peer 零请求；2920@25→28–109 无 grant 403/foreign 400 且零请求，临时、内联、命名、账号策略四次正确路径/Bearer/model，4 条 completed/5 tokens/`stable`，结果可查且不泄密。 |
| `luma_inference/wire_tests/response_contract.rs`；`stream_failures.rs`；`luma_inference_tests.rs` | 2921@4 非法成功体 502/`luma_inference_response_failed`，不露 key、不完成、一次、不扣；2922@70 畸形 JSON 同为 502、不完成且单次、不扣；2923@4 流错误/截断不假成功，不完成、不扣、一次；2924@16 独立 inference preset/adapter、非 Agents、无 session auth/默认模型；2925@79 正常配置可读、keep 绑定原产品；2926@38 拒跨产品 key/target 和不支持请求。 |

### #2927–2997：Luma MCP

| 文件 | 逐例证据 |
|---|---|
| `luma_mcp/browser_host.rs` | 2927@9 `#[ignore]`，依 `tools/luma/mcp-browser-check.mjs` 和全新绝对 `GATEWAY_LUMA_MCP_UI_ROOT`；47–90 验浏览器 `finish`、合成 wire、revision/API key/disabled 状态不变；不涉及真实上游或 OAuth 刷新。 |
| `luma_mcp/cleanup_tests.rs` | 2928@198 DELETE 等待中取消，恰一次 DELETE；2929@104 分类终态，第二次 close 为 `NotNeeded`，恰一次 DELETE；2930@30 DELETE 带本 session Bearer/ID/version、无 cookie/API key；2931@134 调用者提前取消，无 DELETE；2932@179 过期 token 得 `Unconfirmed`、无 DELETE；2933@82 限时控制，仍仅一次 DELETE；2934@166 redirect 不访问目标，源一次；2935@60 保留原 `Timeout`/`Transport` 或 `InvalidResponse`、一次 DELETE；2936@46 stateless 不 DELETE，清理遭拒不损原 catalog。 |
| `luma_mcp/creation_browser_test.rs` | 2937@9 `#[ignore]`，要正常 UI、Edge、全新输出根；95–138 对照 `r1`、完成、9 credits/settled、资产、账号/revision、15 次调用/5 DELETE，以及 Bearer 隔离。真实浏览器与本地管理，不是真实上游。 |
| `luma_mcp/creation_tests.rs` | 2938@262 断连/reopen 后同一 `r1` 保持 running，只有一次 generate；2939@246 丢失提交留 `unconfirmed`/`s1`/无 run ID，重试 409 且调用数不变；2940@116 草稿无调用、拒无效输入、running→completed、9 credits、end，日志不保留 prompt，wire 校验 workspace key/Bearer/无敏感头；2941@206 pending/unknown usage 不杜撰，拒非法 asset URL/ID；2942@177 foreign run 不改变原 running，原 run 可 cancel，非 ended。 |
| `luma_mcp/creation_model_tests.rs` | 2943@62 catalog 各模型 prepare 不 dispatch，start 绑定原选型号且重复 409，恰一次 generate；2944@109 比对 pack 的 parameters、refs、无多余 source 及 video 变体；2945@270 prepare 序列化保留 `quality:"high"` 和旧 null 字段，省略缺失 video 字段；2946@176 模型/控制负例不容静默修改或丢弃；2947@19 18 个 profile 对照捕获合同，校验 modality/ratios/maxReferences。 |
| `luma_mcp/creation_options_tests.rs` | 2948@181 Ray 3.2 timeline 接受 `[0,240]` 与对应末帧，拒非法组合；2949@14 native edit/第三方参数可保存但无远端调用，变造 400 且仍无调用；2950@103 老 payload 序列化不变，拒互斥输入、非法引用和未知字段；2951@200 坏 options 400、不新建审计、不打开 session。 |
| `luma_mcp/creation_recovery_tests.rs` | 2952@170 open 中账号变化后 409、仅三次前置调用、不能 read；2953@8 stale revision 409/零调用，继续旧 task 保留旧 revision；2954@50 已发布轮换且 restart 后旧任务可完成/9 credits，复用原 workspace；2955@96 替换账号/缺 archive 得 409 `luma_mcp_task_identity_unverified`、不泄账号或 dispatch；2956@123 无已发布 refresh 证据同样失败/零调用；2957@136 revision 改变后仍 `unconfirmed`，拒重 start，允许 end。 |
| `luma_mcp/creation_reuse_tests.rs` | 2958@59 图像/refs/视频绑定原 workspace，prepare 不发远端、篡改 400；2959@245 拒多义 reuse，旧序列化无 `reuse` 且往返一致；2960@156 未知/外部/未就绪素材在 admission 前拒绝，revision 409、其他 400、调用不增；2961@114 restart 后子孙沿用根 workspace，三次 open；2962@219 open 返回错误 workspace 只保存 `unconfirmed`/`s1`/无 run ID 与错误，不生成。 |
| `luma_mcp/creation_review_contract_tests.rs` | 2963@36 delivered 绑定原 run，session cursor 必须前进且原 session；2964@61 忽略 unsupported 或歧义 waiting action；2965@5 校验可答状态、asset kind、原 run 绑定及大小限制。 |
| `luma_mcp/creation_review_tests.rs` | 2966@291 session-only 问题在原 run 交付、cursor 7→8，过早响应 400；2967@155 follow 失败前先记 `delivered` 与 cursor5，后续 read 可完成；2968@195 断连仍保存 delivered、不记录回答文本、不偷偷 await；过期 intent 只留 `unconfirmed`；2969@51 review 资产与最终资产分栏，响应一次、按页继续；2970@255 session ended 但 `has_more`，继续读到 cursor7 和 completed；2971@175 自定义工具标 unsupported、隐私内容不外露、不发送，兼容旧 journal；2972@92 错题/动作/确认或未就绪媒体 400、peer 不增；2973@128 不确定交付跨 restart 保留 `unconfirmed`，read 可见 `needs_input` 但重答 409。 |
| `luma_mcp/creation_question_tests.rs` | 2974@70 waiting 页必须关联原 question/run，不能凭空造题；2975@94 保留 `destructive` 上下文与 asset ID，拒非法媒体/缺字段；2976@21 显式确认和答型校验，错误 400 且零 respond，合法回答原 run 一次。 |
| `luma_mcp/creation_server_tests.rs`；`creation_server_process_tests.rs` | 2977@16–246 PostgreSQL opt-in，跨 owner 的恢复/一致性和禁止重发，prepare 无上游调用；2978@293–298 是父例启动的精确子入口，验绝对 root、`initial`/`reopened` phase，**不是独立产品验收**；2979@25–166 PostgreSQL opt-in，验证操作系统杀子进程后重开的持久状态，仍用隔离/合成上游。 |
| `luma_mcp/decode_tests.rs`；`models_tests.rs` | 2980@18 拒错 ID/重复键/error/reverse request，错误不露 `private`；2981@6 对应 SSE result 不等 EOF 即返回；2982@32 部分 SSE/未知 notification 不能得到成功；2983@55 单个 JSON text 含绑定 model/kind、调用固定 describe 参数；2984@71 错误分级且不重试，三次协议调用/一次 DELETE；2985@132 非法 query 零送出；2986@36 固定 list tool，三次、准确 Bearer 并关闭；2987@103 拒重复行/错 describe 绑定。 |
| `luma_mcp/tests.rs` | 2988@282 累计 bytes 超限 `Limit`、五次；2989@191 timeout/cancellation/expired 不成功，过期零请求；2990@242 body/tool/page 三类预算返回 `Limit`；2991@29 初始化和分页 JSON/SSE 不等 EOF，保留 catalog 字段而无 `_meta`；2992@90 不合法 annotations 无部分 catalog，三次；2993@144 部分 catalog/重复名/cursor loop 拒绝，错误不泄密，四次；2994@163 重定向目标零访问，源一次；HTML/HTTP 错误拒绝；2995@123 拒 session switch/坏 notification ack；2996@107 不支持版本/能力，`Unsupported` 且一次；2997@267 stateless 不继承 session。 |

### #2998–3075：Luma OAuth / LumaLabs Web / MiniMax

| 文件 | 逐例证据 |
|---|---|
| `luma_oauth/context_tests.rs`；`material_tests.rs`；`offline_tests.rs` | 2998@79 过期 context 可读可序列化，但不复活，拒坏/超长 access；2999@48 拒 authority 篡改、未知/重复字段；3000@21 context 往返等同、重新恢复原 token、编码/Debug 无对应私有材料；3001@6 拒 expiry 溢出/过期和空/过长 secret；3002@70 拒过长/non-ASCII refresh；3003@15 强制合法 refresh、context offline、序列化无 secret。 |
| `luma_oauth/received_tests.rs` | 3004@20 畸形/重复远端响应原字节可往返，但不可 admit 且 Debug 不输出；3005@75 反序列化后重验边界、grant 和旧 token 绑定；3006@128 先保留响应再 admit，往返原始 body 且 mock 仅一次；3007@43 以发送时间算到期、保留未知有效期，显式轮换并拒绝已过期材料。 |
| `luma_oauth/refresh_tests.rs` | 3008@155 解码体超限，零预算不增加请求；3009@198 取消释放 body、一次；3010@176 header/body timeout 或 transport，一次；3011@47 精确 public form，省略 refresh 才保留旧值、未知 expiry、Debug 脱敏；3012@126 redirect/rejection 无重试、目标零访问；3013@82 非法输入不泄 secret，32768 边界可用；3014@98 坏轮换返回 `InvalidResponse` 不回退、一次、不露私料；3015@22 access 已过期也可轮换，保留新材料且 Debug 脱敏。 |
| `luma_oauth/registration_tests.rs` | 3016@178 拒超量解压/畸形 body，一次；3017@226 取消释放 body，一次；3018@198 deadline 包括 headers/body，一次；3019@146 禁 redirect 和 retry，目标零访问、不泄 server error；3020@7 offline 注册须显式且 exact grants，wire 为 `authorization_code`+`refresh_token`；3021@58 非绑定 redirect 为 `InvalidInput`；3022@120 一次精确 public request、无继承凭证；3023@74 验 exact redirect 和 public identity，不保留额外 secret，坏响应拒绝。 |
| `luma_oauth/tests.rs`；`transport_tests.rs` | 3024@24 authorize 精确 origin/path、client、redirect、resource 与 PKCE；3025@76 错 state 不消耗有效尝试，grant Debug 不露 code；3026@99 access_denied 分类，供应商描述不回显；3027@114 过期回调不可建 grant；3028@50 非标准 redirect/坏 client 拒绝；3029@179 取消释放 body、一次；3030@155 headers/body 受 deadline 一次、耗时小于 3 秒；3031@141 解码预算拒绝、一次；3032@25 精确表单、无默认凭证、绑定显式 client/redirect/有效期；3033@197 过期 grant `Expired`，不发送；3034@112 redirect/HTTP 错误无重试无回显，目标零请求；3035@87 坏/重复 token 字段 `InvalidResponse` 不泄密、一次；3036@75 无 expiry 不编造，Debug 不露未用材料。 |
| `lumalabs/tests/outputs.rs`；`requests.rs` | 3037@62 audio shape/`audio/mpeg`；3038@4 action output ID `0k57jd93`；3039@28 转义文本保留 `Signature`/`Key-Pair-Id`；3040@15 嵌套事件取得 `.png` 及 `Policy`；3041@36 从指定 artifact 取 `ray-video-123`；3042@50 video shape/`video/mp4`；3043@10 `uni-1` action 默认类型、16:9 和 optimistic ID；3044@4 OpenAI size 映射 16:9；3045@73 audio action/歌词/时长字段，省掉无关 voice；3046@18 默认 URL；3047@24 video runtime action、16:9、10 秒、不传通用 model 字段。 |
| `lumalabs/tests/runtime_config.rs` | 3048@241 请求显式 action 禁 auto-discovery；3049@216 runtime action override 禁 auto-discovery；3050@191 默认 action resolution 启用；3051@124 endpoint 映射 image/video/music，edit/chat 拒绝；3052@55 读取自定义 audio/video action 和 artifact；3053@4 读取 `realm_id`；3054@167 按媒体操作返回各自 unsupported count 400/code。 |
| `lumalabs/tests/worker_contracts.rs` | 3055@166 serialize 缺 `prompt`；3056@103 stdout 非法 JSON 与 parse cause；3057@148 spawn 原因保留且不露脚本路径；3058@133 stdin broken pipe；3059@118 wait pipe ended；3060@79 stderr 文本及 `<empty>` fallback。六例均断言各自 `lumalabs_browser_worker_*` code、500、`lumalabs_compatible`，**不是同名 `udio` 用例**。3061@58 本地 worker 签名 URL 有/无分别成功与专用 500；3062@37 远程 executor 对应字段与另一专用 500；3063@4 unsupported endpoint 错误构造 400/code/message；3064@12 实际 chat plan 被本地拒绝为同 code；3065@23 prompt-only，不接 uploads/mask、400 和专用 code。 |
| `minimax/tests.rs` | 3066@78 两区 messages 走绑定 sender 而非原生 Claude，base 指向各区 `/v1/messages`，精确 Bearer 和请求头；3067@118 原生 thinking/history/effort 保存 `messages` 与 `output_config`；3068@25 两区归同一实现、无默认模型；3069@48 provider/credential 无法覆盖区域身份和传输边界。 |
| `minimax/wire_tests/boundaries.rs`；`management.rs`；`wire_tests.rs` | 3070@4 SSE 取消记 cancelled、usage 空、额度恢复且释放源；3071@74 不支持 endpoint 发送前拒绝、peer 零调用、不完成/不扣；3072@49 未知拒绝不重放/不扣、不露 key；3073 `management.rs:69–137` 创建/覆盖都无 grant 403、有 grant 200 不回显、旧 revision 重发 409；ID `created` 与原账户 key 不变，只更新目标名/新 key、无 refresh；3074 `management.rs:46–65` 改 CN preset/base 后 `secret_keep_destination_changed`、draft 原封不动；3075 `wire_tests.rs:86` 多 endpoint JSON/SSE 返回答案及对应终帧，验证 completed、账务和实际 wire。 |

**覆盖边界：** 多组都断言失败不重放、无密钥泄漏、退款等，但上游 transport、协议和结算语义各不同，不能据相似断言判重复。`#3063` 是错误构造合同，`#3064` 是 plan 调用方合同，也不同。上表没有为每个参数矩阵展开所有具体输入；尤其 Kiro 设备挑战/transport 若要做合并或删减决策，还需按所列行核对完整 fixture、返回枚举和调用顺序。

## 记录 84

已按 `target/test-audit/rust-workspace-baseline.json` 的 `rust-suites.gateway.testcases` 原始键顺序核对 **#3076–3355，共 280 项**。下文路径相对 `src/protocol/`，行号为测试函数入口。按完整模块键消歧；例如 #3127–3133 的模块键是 `openai::chat_stream::tests`，文件在 `qwen/workspace_stream_tests.rs`，#3302–3312 只计 Producer，未把 Suno/Udio/Luma 同名测试算入。未改文件，未运行测试或构建；loopback 与合成报文不等于上游实测。

### #3076–3126：MiniMax、原生历史、Nous

- `minimax/wire_tests.rs` — **3076:131** 各入口 JSON/SSE 两轮，两个非空且不同的 tool ID、同一精确 name/args、第二轮结果、目标账户、完成审计和请求次数。
- `minimax/wire_tests/probe.rs` — **3077:163** 取消释放响应体，审计 `cancelled`、健康失败计数不变、额度退还。**3078:146** 错误状态 `Failed`、秘密不进报告、单次发送。**3079:25** 答案秘密被遮盖；真实响应 token 值和 credential ref 入审计，调用方 Key 不入；请求 prompt、`max_tokens: 256`、非 stream。**3080:65** 不完整/超限都失败且无答案/usage，单次请求、退额。**3081:130** 无 usage 的成功不凭空填 token。
- `minimax/wire_tests/probe_management.rs` — **3082:122** 禁用账户和错误模型返回 `unsupported`、零上游请求（`:140–158`）。**3083:25** 两地区的无/错 grant 不发请求；显式 probe、内联计划、命名计划、账户 probe 通过，四次固定 Messages wire、完成审计、命名结果及脱敏（`:29–116`）。
- `minimax/wire_tests/response_contract.rs` — **3084:35** 上游 HTTP 成功但 body 不合法，公开 502 和固定 code，不回显 Key、不重发、未完成且退额。**3085:4** Messages JSON/SSE 保留 thinking/signature，JSON 等于预期，usage 扣费和调用次数正确。
- `minimax/wire_tests/stream_failures.rs` — **3086:64** 坏 JSON 502，单次 wire、非完成、退额。**3087:4** 三入口对空/错误/截断/成功后坏尾流不发成功终帧、不泄 Key，非完成、单次请求、退额、上游连接关闭。
- `native_text_request/history.rs` — **3088:108** 重建历史后最后工具调用 ID 非空，结果引用同一 ID。**3089:127** 删除 continuation 后不能授权只有远端态认识的 alias。
- `nous_portal/device.rs` — **3090:178** challenge 已超时仍交付已经收到的 successor，且标记 terminal。
- `nous_portal/runtime_tests.rs` — **3091:14** 最终 `send_profiled_plan` 拒绝迟到目标/凭据或 header 变动。
- `nous_portal/runtime_tests/transport.rs` — **3092:67** 实际 sender 200/307 均只触发一个请求；固定 Chat 路径、Bearer 和 Accept，移除 ambient header，不重放 redirect。
- `nous_portal/tests.rs` — **3093:214** 目录 ID 保留 `/`、有效空目录不是错误、坏响应拒绝。**3094:89** 响应/JWT 时限取约束值，持久化重载不重计过期，错 subject/坏期限不通过。**3095:31** client 必须显式，两个准入推理地址精确往返，陌生目标 `UnsafeInferenceTarget`。**3096:198** 持久化 context 不能把过期延至 JWT 之后。**3097:237** 歧义/越界秘密或同 refresh successor 拒绝。**3098:58** admission 失败仍保留已收到的 refresh pair，可序列化恢复，Debug 脱敏。**3099:150** 继承确切旧目标需上下文，否则留下待解析收据，不能用另一 access token。**3100:182** scope 可来自响应/JWT，但缺必要 scope 返回 `ScopeMismatch`。**3101:119** subject 仅 hint，两个未知不相等，错 subject/client 拒绝，Debug 不泄 hint。
- `nous_portal/tests/wire.rs` — **3102:248** 默认五秒间隔，等待取消既不送 poll 也不泄 device code。**3103:313** 短 server deadline 后不发 poll。**3104:270** pending/slowdown 保完整间隔，具体表单和 token 路径正确、不混 refresh。**3105:330** 成功收据仅发一次，再 poll `Expired`。**3106:368** 固定目标 `GET /v1/models` 仅用对应 Bearer，无 body/refresh/ambient；错上下文拒绝。**3107:212** redirect、超长或歧义成功均不发第二次请求，redirect 目标零请求。**3108:139** dead/WAF/temporary/unknown 映射为预期错误，不泄秘密、不重试。**3109:102** refresh 只在专用 header，表单两字段、无 ambient；新收据先于 JWT admission，后者失败也保留。
- `nous_portal/wire_tests/boundaries.rs` — **3110:4** SSE 提前 drop 后取消审计、无 usage、退额、单请求、账户健康不变。**3111:50** 未识别拒绝不重发、不收费、不泄 access，实际打 `/v1/embeddings` 一次。
- `nous_portal/wire_tests/embeddings.rs` — **3112:5** 两固定目标、不同编码格式均原样转回 data/usage/model；入站实际 body 保留 input/dimensions/user、不注入 messages/stream，审计按输入用量。
- `nous_portal/wire_tests/legacy.rs` — **3113:59** 无法表达的 legacy 控制项报专用 code，普通产品原 owner 不受影响。**3114:6** 两目标 JSON/SSE 均桥接为 `text_completion`，文字、finish、usage、扣额及出站 Chat payload 正确。**3115:96** unsupported legacy HTTP 400、零请求、未完成、退额。
- `nous_portal/wire_tests.rs` — **3116:89** 三入口各 JSON/live SSE，返回答案、账户审计、一次请求及扣额。**3117:136** 三入口两轮工具 wire：两不同 ID、精确 name/args、结果桥接，第二轮答案、真实 token 审计和精确请求数。
- `nous_portal/wire_tests/probe.rs` — **3118:196** 取消释放 body，审计 cancelled、无健康变化、退额。**3119:179** 失败报告不回显私有上游错误，失败审计且一次发送。**3120:98** 成功脱敏，记录已有 usage/账户身份，无调用方 Key，wire 的 prompt/限额/stream 精确。**3121:60** foreign host 或 ambient Cookie 注入均在发送前拒绝，零请求。**3122:135** incomplete/oversize 不给答案或 usage，失败审计、单次发送、退额。**3123:24** 未启用、未配置或非明确模型返回 `Unsupported`，零上游请求和审计。**3124:163** 缺 usage 时保持未知。
- `nous_portal/wire_tests/probe_management.rs` — **3125:123** 禁用/错误模型 `unsupported` 且零请求。**3126:25** 两目标 grant 门槛，以及显式、内联、命名、账户计划四类调用，核对实际 Chat 路径/Bearer/model、真实审计和脱敏（`:29–118`）。

### #3127–3210：共享 Chat SSE 与 OpenAI

- `qwen/workspace_stream_tests.rs` — **3127:156** 已发可见文字后在途 pending，drop 时源恰好被释放一次。**3128:55** EOF/DONE/坏尾矩阵不交成功尾帧、不回显错误私料，先前文字仍在。**3129:79** 末段工具分片 live、finish reason 先投影 null，终态才 `tool_calls`。**3130:106** 帧、尾字节和对象数限制生效，失败同时清 inner/held，不继续。**3131:96** DONE 后坏 UTF-8 或残帧造成错误，无终态。**3132:40** BOM、CRLF、切片中文、cache usage 和真实 DONE 保留。**3133:180** DONE 后 transport error 原样传，不被协议错误覆盖且不 commit。
- `openai/chat_stream_model.rs` — **3134:86** 7 字节分片下保留完整 JSON 内容、嵌套 tool args、usage；仅顶层模型改 alias。heartbeat、id、外部 ping/retry 和 DONE 顺序保留。
- `qwen/workspace_stream_state_tests.rs` — **3135:65** 应答完成前或第二次 usage 被拒绝；坏用量、算术不一致等拒绝；合法 usage 被 held。**3136:36** 重复/缺失/未完成选择拒绝。**3137:114** 空 `data` 不是注释，无论 DONE 前后。**3138:21** 双 choice 的文本 live，各自完成才整体 complete，DONE 不可重复。**3139:154** nested Responses usage 不能成为 Chat 的消费来源。**3140:130** 冗余 input/output aliases 被移除、canonical cache 仍为 3，相冲突 alias 拒绝。**3141:100** 多行 JSON 重编成单 data 行，不注入 `event:`。**3142:57** 128 个接近 `u64::MAX` 的不同 index 可接受，第 129 个拒绝，不按最大下标限制。
- `openai/chat_stream_tool_tests.rs` — **3143:14** 四种 finish 下不完整 tool identity 都拒绝，legacy 缺 name 也不兜底。**3144:38** 两个交错 ID/name/args 片段可通过且 DONE 后 complete；**未直接断言参数无缓冲**。
- `openai/normalize_tests.rs` — **3145:268** 转录 prompt→filename→默认文字优先级，保留 raw/session，非流/正确 endpoint。**3146:56** 空 content、文本、cache raw、图像、输入音频、标量、工具角色/id/args 保真。**3147:130** Chat tools/schema/choice/reasoning/session/vendor extra/raw 保留且不双记字段。**3148:218** embeddings/speech 保留 endpoint/session/raw，非文本片段不扁平。**3149:179** legacy prompt 数组及原始值有序投影，session/raw 保留。**3150:9** 八种缺失/非法输入为 400 和精确文案。**3151:334** 基准文本、图像两种 typed parts。**3152:417** speech endpoint、模型、input 文本。**3153:429** 转录 endpoint、请求模型和显式 prompt。**3154:316** Chat 模型、两条角色和非流默认。**3155:358** 三个采样额外字段保留。**3156:398** embeddings 模型、文本顺序和 session。**3157:379** legacy completion 模型、stream、prompt、session。**3158:373** 指定模型但缺 messages 时报错。
- `openai/pack_tests.rs` — **3159:95** 混合 content/raw part、assistant call、tool result 和图片占位符的历史 wire。**3160:62** 命名 tool choice、schema、function 包装。**3161:41** reasoning 优先显式 `max_completion_tokens`，无旧限或采样字段，vendor flag 仍在。**3162:10** `stream_options` 缺时补 usage，显式 false、vendor 子字段乃至原非对象均不覆盖。
- `openai/response_builders.rs` — **3163:213** Chat usage 仅在已有时生成，cache 已知保留，不伪造未知。**3164:252** 公开 finish 保 `content_filter`，wire 映射矩阵不误报 stop。
- `openai/response_unpack_tests.rs` — **3165:71** 空/坏 choices 拒绝、空 finish 转无值。**3166:34** 主字段及 prompt cache 优先，保留上游 total。**3167:107** 缺 choices 拒绝。**3168:193** legacy function call 投影 tool、精确 args 和终态。**3169:135** 标准 tool ID/name/terminal。**3170:221** 文本 XML 工具被提升，文本清空。**3171:164** 参数实体解码到精确 JSON 字符串。**3172:113** 数组文本组合 `Hello world`、`stop`。**3173:81** 普通文本/模型/finish/三种计数。**3174:56** status 429 与 finish 映射独立保留。**3175:16** usage 别名提供 cache 和 total。
- `openai/stream_translate_error_tests.rs` — **3176:10** 超 8 字节是 typed `Protocol`，只 poll/drop 各一次、终止。**3177:66** pending drop 释放 upstream。**3178:37** 先发部分文字再保留 `BrokenPipe` typed transport，无 DONE，poll/drop 精确。
- `openai/stream_translate_tests.rs` — **3179:244** bounded decoder 的分片 UTF-8、CRLF、多行还原及终态。**3180:273** DONE 后同 chunk 内容被忽略。**3181:158** 有 finish 但缺 DONE 的 EOF 合成一次尾帧/DONE。**3182:135** 显式 alias 用于公共文本/尾帧。**3183:178** 坏帧忽略、后继有效文字顺序不丢。**3184:59** 原生 legacy 两帧逐字节直通。**3185:214** 8 字节超长未终止输入只生一条错误。**3186:80** 分片 `你`→`好`、上游模型、`length`、usage 与最后 DONE。**3187:196** 已发文字后保留 transport 错误及原因，不合成终结。**3188:113** finish 后 usage 仍等到 DONE 汇总。**3189:225** 同 chunk 先发完整帧，再发上限错误。
- `openai.rs` — **3190:260** delta `chat.completion.chunk` 结构、内容和 null finish。**3191:300** legacy 自定义 `length`。**3192:277** legacy 成功结构、文字、`stop`、总用量。**3193:270** Chat stop chunk 精确结构。**3194:161** tool 存在且无显式 finish 时默认 `tool_calls`。**3195:147** 无 tool 也传播显式 `tool_calls`。**3196:122** 非流 Chat ID/object/文本/stop/总用量。**3197:201** normalize 未知 vendor 字段保留。**3198:103** system 在 user 前打包。**3199:243** Anthropic 指定工具映射为 OpenAI function 对象。**3200:231** Anthropic `any` 映射 `required`。**3201:91** reasoning 旧 max 上限迁到 `max_completion_tokens`。**3202:75** 普通模型仍用 `max_tokens`，不写另一字段。**3203:181** tool JSON 内容字符串化、保留 role/call ID。**3204:219** 未知 vendor 字段从 normalize 到 pack 往返。
- `openai/tool_calls_tests.rs` — **3205:71** 标准空工具数组回退 legacy，ID/name 保留。**3206:48** legacy ID 和对象 args 字符串化。**3207:29** 标准结构比 legacy 优先，缺类型默认 function。**3208:90** 受支持实体组合解出精确字符串。
- `openai/usage.rs` — **3209:50** 缺失、空、非法计数均无 embeddings usage。**3210:33** 0 和 2 均合法输入用量，保持上游 total，不计 completion；通用 Chat parser 不接管。

### #3211–3269：OpenCode

- `opencode/chat_tests.rs` — **3211:6** 原生 messages 原样出站；canonical policy 变化时才替换指定内容、保留顺序且旧策略消失。
- `opencode/cli_identity_tests.rs` — **3212:20** header 顺序与首尾、授权敏感标记、无 Cookie、B3/traceparent 形状。**3213:69** Messages 只用 `x-api-key`，固定 Anthropic 版本/ beta，session affinity；embeddings 不发 session。**3214:106** hashed/显式 affinity 的 cache key、`store: false` 以及已对齐不重写。
- `opencode/cli_transport.rs` — **3215:29** profile 无浏览器头，ALPN 仅 HTTP1、类曲线清单、OCSP/SCT 开，ECH grease/ALPS 关。
- `opencode/free_tier/aliases_tests.rs` — **3216:116** 缺 alias 拒绝且 frame 不变。**3217:25** 重复注册同名幂等，未知不解析。**3218:35** 冲突的两个别名均可逆。**3219:12** `mcp_` 加 12 hex，碰撞后缀允许，错误形状不认。**3220:46** Chat 只改标准/legacy 工具位置，正文不替换。**3221:127** function alias 不能授权 hosted/custom tool。**3222:98** Messages `tool_use` 恢复。**3223:79** Responses 只恢复声明过的 function call，文本不变。**3224:138** arguments 中伪装的 envelope 不递归改写。
- `opencode/free_tier/stream_tests.rs` — **3225:236** 仅 ID/碎片 name 在授权完成前 pending，最终只发真名、保留 ID。**3226:63** 跨 chunks 恢复真名和合法分隔。**3227:107** 保留 CRLF `event` 行。**3228:51** 空表下普通 stream 字节原样。**3229:124** EOF 未验残帧不发，只报错即停。**3230:223** 转义字段、重复字段和残缺 alias 都不能通过。**3231:149** 超大的完整帧不发布。**3232:132** Messages tool block 恢复真名。**3233:258** multiline JSON 合并为单 data 行，CRLF/comment/id 原样。**3234:95** 非工具及 DONE 逐字节直通。**3235:179** 未完帧超限不透传，打断 source。**3236:81** BOM 情景仍恢复名称并保留分隔。**3237:282** tools arguments 续片须已有授权 slot，错/孤儿 slot 拒绝。**3238:208** 空表和非空表未知工具都失败、不发尾。**3239:162** split/EOF/transport error 前未修改字节依序直通，最后保留错误。
- `opencode/free_tier/rewrite_tests.rs` — **3240:264** Anthropic 历史 tool 别名可逆并与 schema 同名。**3241:321** `max_tokens` 迁到 `max_completion_tokens`，显式值优先。**3242:44** Chat CLI stream/usage/budget/prompt/env/tool 表及别名。**3243:22** env 单块、模型和固定日期 fixture，无应剔除的 gateway 注入字段。**3244:12** 免费 Chat 模型 ID 正反分类，embedding 不混入。**3245:225** Chat 历史调用引用出站 alias。**3246:78** Messages 保留输入预算，注入官方 prompt/tools，默认不授权工具。**3247:130** 命名选择不能选注入工具，失败 body 不改。**3248:308** 无调用方工具仍启授权恢复，choice 为 none。**3249:110** 官方 prompt 不重复。**3250:123** 项目 ID 40 ASCII hex。**3251:200** Responses 14 个扁平 function、保留 strict，别名解析。**3252:289** Responses 历史别名与 schema 一致。**3253:337** structured system 和 developer role/name/blocks 保留、幂等。**3254:188** choice 缺才补 auto，required 原样。**3255:162** 只计不同工具名，限内 alias 可逆、超限拒绝。**3256:366** 不支持工具结构在 rewrite 前失败，源对象不变。
- `opencode/tests.rs` — **3257:115** Metered/Go 的付费、免费、embedding、图像分类及可调用边界。**3258:32** 专用 origin、Key/credential override 合同正确，错误配置不能编译。**3259:249** 真实 planner 构造匿名免费 wire，拒绝非流、仅公开 auth、项目 ID/工具恢复正确；不等于打真实上游。**3260:225** rolling/weekly/monthly 来自响应，坏 meter 503 不填默认。**3261:166** stateful Responses 400；Chat session/UA/auth 精确，embedding 不带会话。**3262:57** Keep 不曝光 Key，合法 Keep 接受，跨产品报 `secret_keep_destination_changed`。**3263:81** 共享模型的候选排序/集合不从 Go 回退 Metered。
- `opencode/cli_parity_tests.rs` — **3264:72** CLI/Codex 入口都走真实 loopback Responses 路径；对比 header 名和值、直通 body、Codex affinity/cache/store，不带 originator/beta。
- `opencode/console_wire_tests.rs` — **3265:9** Go 429 不转 Metered、不扣额；两类 catalog 和 Go usage 的管理请求返回各自数据。
- `opencode/free_wire_tests.rs` — **3266:202** 非流/unsupported tool 400，零上游请求。**3267:114** 三端点实际 stream wire 校验 envelope、预算和 system，回包工具真名、终态、无 alias/error。**3268:148** 未知/注入工具流失败，不泄工具、不发成功终态、每次单请求。
- `opencode/wire_tests.rs` — **3269:333** Chat JSON/SSE、Responses、Messages、embeddings 五实发请求；逐类验证 Bearer vs API Key、会话头有无、无 Cookie、公开响应。

### #3270–3355：Perplexity Web、Producer

- `perplexity_web/negative_tests.rs` — **3270:81** 每个 chunk 切点仍还原 `你好🌍`，含 BOM/CRLF/多行。**3271:121** 未知 Markdown patch、普通文本不能当答案。**3272:164** 总字节、帧、答案、块、来源、事件上界，超限拒绝；空事件不产生答案。**3273:20** 不受支持面拒绝，不静默扁平化。**3274:137** 引文和 sources 独立，保留允许的三字段，私有字段不回显，超限拒绝。**3275:100** 只有最后事件的有效答案可终止，历史 partial 不行。
- `perplexity_web/schematized_tests.rs` — **3276:26** answer-only 物化终态接受。**3277:46** answer-only 不能遮住坏 chunks 或缺失 terminal。**3278:137** 仅终态来源，超 256 KiB 答案/错配拒绝。**3279:117** EOF 不能替代终态，混合 profile 拒绝。**3280:94** 未初始化、稀疏和未知 patch 拒绝。**3281:157** workflow 隐形/跨 profile、auto→patch 不允许。**3282:73** 中间快照替换，不能以 EOF 结束；真正物化快照可提交。
- `perplexity_web/snapshot_stream_tests.rs` — **3283:49** 公共 relay 接受合法 carrier、拒绝破坏字段/顺序/usage/native metadata 的载荷。**3284:34** 后帧坏不预消费前 snapshot，下次才报 `perplexity_web_invalid_json`。**3285:12** snapshot 依序 replace/clear，最终答案不是文本拼接。
- `perplexity_web/terminal_tests.rs` — **3286:46** 完整新快照不继承旧答或来源。**3287:71** error event 固定 code、不泄载荷、不转成功。**3288:13** terminal payload 不能盖过错误或替换最终答，报 `perplexity_web_unsupported_terminal_payload` 且不泄。
- `perplexity_web/tests.rs` — **3289:78** legacy 终态必须是可解析的内嵌 JSON，返回完成答案不泄私料。**3290:43** single-turn 固定 query、`turbo`/`concise`/`2.18`、web sources、空 attachments、两独立 ID。**3291:59** `A`→`AB` 是替换，只有显式终态可完成。
- `perplexity_web/workflow_boundary_tests.rs` — **3292:94** UI 前导与 UTF-8 分片下接受完整终态。**3293:58** tree/text 预算拒绝。**3294:14** 跨 profile 切换拒绝。**3295:30** 未观察 patch/hidden track 拒绝，错误不泄合成秘密。
- `perplexity_web/workflow_tests.rs` — **3296:29** 物化答案可在 EOF 前完成，私料及旧来源不输出。**3297:42** pending patch 只给空快照，EOF/end-of-stream 不能完成，之后完整物化才可。**3298:65** 歧义或残缺回答矩阵拒绝。
- `producer/browser_worker_errors.rs` — **3299:159** 动态 worker 原因走 `assert_sanitized`，保护 code、文本清洗与上界。**3300:207** 过大细节在清洗前整体省略、固定占位，消息≤512 字符且不泄尾部。**3301:192** spawn 错误保留类型/安全原因，不泄用户名或脚本路径。
- `producer/browser_worker_errors_tests.rs` — **3302:151** input serialize 500、固定 code 和原因。**3303:80** nonzero exit 500、provider、code、退出 23 和 stderr。**3304:66** stdout 分配失败 500/code/文案。**3305:38** parse 失败 500/code、含安全原因及 stdout 摘要。**3306:52** 超量 500/code、stderr 65536 限额。**3307:134** spawn 500/code、确切 OS 原因文案。**3308:120** stdin broken pipe 的 500/code/文案。**3309:109** timeout 500/code/文案。**3310:95** wait 失败 500/code/管道终止原因。**3311:18** 空输出的 500/code，stderr 实文或 `<empty>`。**3312:4** 声称成功但缺 result 时 500/code/文案。
- `producer/conversation_summary_tests.rs` — **3313:68** 从流取 conversation、工具调用和返回 job、suggestion、final 标记。**3314:5** EOF 最后一帧 flush，收 retry/文字/suggestions，不伪造 ID/final。**3315:41** 自定义错误 `quota wait` 的 500/provider/code。**3316:54** 非对象错误使用稳定默认文案、同 500/provider/code。
- `producer/endpoints_tests.rs` — **3317:91** clips URL 去尾 `/`。**3318:67** conversation 有/无尾 `/` 同路径。**3319:79** image generation 同类规则。**3320:99** message stream job 段。**3321:107** session conversation 段、不重复 `/`。**3322:135** video detail job 路径。**3323:143** library `/library/videos`。**3324:127** video status job 路径。**3325:119** 状态 URL 完整拼接。**3326:47** 精确 `.`/`..` 编码为单段。**3327:20** stream ID 不能变路径/query/fragment，已有 `%` 当数据编码。**3328:8** 普通 `-_ .` 内的合法字符保持、首尾空白去掉。**3329:36** 分隔符编码，不保留为语法；unreserved 稳定。**3330:28** Unicode/空格/反斜杠/CRLF 正确编码。**3331:59** 完整状态 URL 同样单段编码。
- `producer/flowmusic.rs` — **3332:23** FlowMusic 专用 client context 选 `Lyria 3.5`，不改 prompt/原始请求，仍发 legacy `producer:standard` wire。
- `producer/music_stream_tests.rs` — **3333:129** 单独 snake/camel job 字段均识别。**3334:7** 两者并存优先 trimmed snake，缺 ID 两条不同 code、稳定文案。**3335:95** 自定义错误去首尾空格，非 JSON 用默认文案，均 500/provider/固定 code。**3336:41** EOF flush、事件顺序，后 conversation/title 胜出；完成和 final 标记分别观察。**3337:80** 仅建议事件保持 pending。**3338:141** 完成流映射对象/provider/model/job/conversation/title/parts/suggestions 和确认标志。**3339:183** 单换行 EOF 的结构化 error 保留同 500/provider/code/message。
- `producer/request_body_tests.rs` — **3340:260** 显式 conversation ID 保留。**3341:244** conversation 默认模型/standard、project 和 prompt，未指定时不造 conversation ID。**3342:193** Image 用站点 `type` 字段、默认 model，不发 OpenAI `response_format`。**3343:227** 显式 `parts` 内容沿用。**3344:210** 无 parts 则用 prompt 生成 user part、默认 model/mode。**3345:271** 视频显式字段的确切 snake 名与值，包括 clip、参考图、render_lyrics、duration/aspect/resolution。**3346:95** Image exact native wire，保留 custom，剔除旧别名/边界字段。**3347:169** 非对象、缺音乐/图片 prompt、缺 clip ID 的错误合同。**3348:30** send 默认 parts/model/mode/project，保留 custom、删不应出站字段。**3349:75** 显式 parts、client_context、model/mode 优先。**3350:131** video 全对象相等：`songId`→`clip_id`，trim prompt，默认 `9:16`/`720p`/歌词启用，精确 client context。
- `producer/request_normalize_tests.rs` — **3351:210** Producer 不抢 Gemini business image 型号。**3352:252** 不抢 Gemini Canvas 视频型号。**3353:66** 缺 prompt、错误 response format、错误 count 各专用 code。**3354:105** trim model，默认 `type: clip` 及默认 image model。**3355:15** 多媒体归一对非对象给 400 和各自文案。

### 可行动候选

- **#3144 收窄名称或补断言。** `openai/chat_stream_tool_tests.rs:38–54` 实际只观察交错片段被接受、`state.complete()` 为真，不能证明标题中的 `without_buffering_arguments`。若保留内存合同，断言 state retained bytes 或首片即时出站；否则仅描述交错准入。
- **#3158 可并入 #3150。** `openai/normalize_tests.rs:12–17,49–52,373–376` 是同一缺 messages 路径；#3158 仅多一个显式 model 变量且只断言 `is_err()`。可把 `{"model":"gpt-4o"}` 作为精确错误矩阵的额外输入。
- **#3339 可并入 #3335 的矩阵，但保留两种 wire。** `producer/music_stream_tests.rs:95–125,183–200` 共用 parser、状态、provider、code 和自定义错误文案；一个覆盖消息 trim 和无行结束，另一个覆盖单换行 EOF。可共享断言，不把两个输入直接视为字节等价。
- **不要合并成同一分支 #3194 / #3195。** `openai.rs:147–177` 明确分别保护空工具数组下的显式 `Some("tool_calls")`，以及有工具时 `None` 的默认推断。
