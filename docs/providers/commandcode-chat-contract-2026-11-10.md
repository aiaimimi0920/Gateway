# Command Code Provider API 合同

**2026-11-28 接入决定：已接受，免做本轮付费推理验收。** 本机 `4200` 已添加并读回 `commandcode-api` 空服务商；未配置账号、模型或路由，定时探测关闭。此决定不作为真实模型调用通过的凭据。

实现线 `commandcode-provider-api`，preset `commandcode-api`，profile `commandcode_chat`，auth mode `commandcode_api_key`。使用 Studio 手工创建的 API Key，不使用 Go 套餐私有生成接口。已验范围及真实账号边界见[交付与验收](first-three-closure-2026-11-13.md#1-command-code)。

## 官方来源与实际目录

- [Provider 文档](https://commandcode.ai/docs/provider)：Provider API 的 Chat、Responses、Messages、Models 与 System One 五条路由；Bearer API Key 可用于所有 Provider 路由，`x-api-key` 是 Messages 的另一种认证方式。
- [Studio API Keys](https://commandcode.ai/docs/studio#api-keys)：用户在 Studio 获取自己的 Key。官方允许 API 套餐在第三方兼容客户端使用；没有已核实的 Gateway OAuth client 注册合同。
- 2026-11-27 复核 [Provider 文档](https://commandcode.ai/docs/provider) 与 [Go 套餐](https://commandcode.ai/docs/plans/go)：Go 的套餐内额度不支付 Provider API 请求，但可用独立的免费或购买 credits；不能笼统判定 Go 账号无 API 权限。持有 Studio Key 不证明有可用免费余额；若无法排除扣用购买的 credits 或产生新费用，不进行零新增费用的真实验收。本次只阅读文档，未请求模型目录或使用账号。
- [官方 Pi provider](https://github.com/CommandCodeAI/pi-commandcode-provider/tree/26e5fe68c2ab4c4d92216cc6114b27eb9401b516)：固定 SHA `26e5fe68c2ab4c4d92216cc6114b27eb9401b516`。README 对单路由的描述与当前多路由目录不一致，以目录的 `supported_endpoints` 和源码处理为准。源码采用 `max_tokens`，并把 developer 转为 system；其默认 reasoning 标记不能当成每个模型的官方能力证据。
- [公开 Models API](https://api.commandcode.ai/provider/v1/models)：2026-11-10 的匿名 GET 得到 97 条，85 条包含 `/chat/completions`；12 条仅 Messages，72 条同时 Chat/Responses，13 条仅 Chat。数量不写死，未来刷新按实际目录筛选。

目录字段为 `id/object/created/owned_by/name/context_length/supported_endpoints`，没有价格、reasoning、模态或最大输出承诺；`created` 随请求变化，不作为模型发布时间。官方文档承诺流式末尾 usage，但本轮没有用真实账号生成，不能将合成 SSE 测试当成真实帧采样。

六份官方资料已保存 URL、UTC、SHA-256 和原文，位于 `C:/Users/Public/nas_home/AI/GameEditor/linshi/gateway-commandcode-20261110/contracts/`。目录快照时间为 `2026-11-10T14:51:29.792679+00:00`。

## Gateway 行为

1. 目录读取固定的 `https://api.commandcode.ai/provider/v1/models`，不发送 Key，也不保存配置。导入与专属探测按 `supported_endpoints` 保留 Chat、Messages 和 Responses 能力，不按模型名猜协议；目录不是账号权益证明。手工模型仍由普通配置机制管理。
2. Gateway 对具备相应声明的模型调用原生 Chat／Messages／Responses，支持 JSON／SSE；同协议保留已支持的富历史与工具，Chat 转换回退不放行会丢失语义的输入。System One/Jev 是独立非流式结构化端点，现金预付在发送前拒绝。
3. 生成只使用账号自身凭据，不接受 caller 身份，不读取 CLI 凭据、不刷新、不跟随重定向、不回退私有 `/alpha/*`。Key 创建、轮换／保留用既有秘密槽和 CAS；保留凭据受产品与目标约束。专属探测见[内部审计合同](commandcode-server-probe-audit-contract.md)。
4. HTTP 4xx／5xx 保留状态，不自动重放；3xx 不跟随。坏 JSON、截断、错误尾部不会伪造成功或完成本地计费。本地取消与预算释放不表示上游退款。ZDR 约束贯穿候选选择与发送。

## 2026-11-23 公开合同复核：图片与 reasoning

已读取 [Provider 文档](https://commandcode.ai/docs/provider) 与匿名 [Models API](https://api.commandcode.ai/provider/v1/models)。文档明确接受文本和图片，排除音频、文件和文档片段；模型不具备视觉能力时由上游拒绝，不按模型预筛。匿名目录本次返回 104 条，仅含 `context_length/created/id/name/object/owned_by/supported_endpoints`，没有逐模型视觉或 reasoning 能力字段；数量不作接入常量。公开说明指向各原生协议 schema，但没有给出逐模型的 Chat reasoning 参数或历史扩展合同。

Gateway 原生 Chat 路径允许用户消息中的标准 `image_url`（HTTP(S) URL 或 `data:image/...;base64,...`），保留图片描述字段 `detail`。Gateway 不下载图片，也不根据模型名称猜测视觉能力。此变更不放宽跨协议 Chat fallback、音频／文件／文档或非用户角色图片；原生 Messages／Responses 的现有媒体与 reasoning 能力、账号权限和真实上游结果继续按各自的验收证据判断。总体状态以 [首批收口清单](first-three-closure-2026-11-13.md#1-command-code) 为准。

## 2026-11-27 三个原生协议的隔离验收

Gateway 公共路由、适配器、SQLite 审计和本地余额处理均实际运行；出站目标是仅监听 `127.0.0.1` 的 HTTP 测试服务，模型回答、工具调用、上游用量和拒绝状态均为模拟数据。

| 验收项 | 本地结果与边界 |
| --- | --- |
| 原生 Chat／Responses／Messages | 分别核对对应 `/provider/v1/...` 出站路径，不以转为 Chat 的兼容请求代替。三者均覆盖 JSON、SSE 文本增量及各自终止标记。 |
| 工具与多轮 | 三者均以 JSON 和 SSE 测试工具定义，从首轮回复取出两次调用，再带对应结果发第二轮。另测普通对话：首轮 JSON 答案由客户端显式放入历史，第二轮从 SSE 增量读出新答案；不是远端托管会话测试。 |
| 修复 | 原生 Chat 续轮此前会拒绝含字面 HTML 实体的合法函数参数。仅对可与共享解码结果逐字对应、身份一致的调用保留原 JSON 对象字符串；没有放宽跨协议限制，也不以原文覆盖策略修改的参数。 |
| 错误 | Chat 的 400/401/402/403/429/500/503 均覆盖流式和非流式、有备用候选也只发一次。原生 Messages／Responses 各实测 401、429 非流式与 402、503 流式请求；每例只出站一次、不扣本地余额。另有坏 JSON、SSE 截断或失败终态的测试。这些断言不代表厂商退款。 |

本次从当前源码独立链接测试程序（标准输出文件被既有进程占用），先核对四个新增用例均在程序内，再运行 Command Code 定向集合：**71 passed，0 failed**。可复跑的筛选条件是 `test(protocol::commandcode::) - test(::systemone) - test(::server)`；Windows 测试线程使用 `RUST_MIN_STACK=16777216`。不包含 Server/System One 或 4200 生产实例验收。

**真实上游未验证。** [Provider 文档](https://commandcode.ai/docs/provider#pricing)列出了两个活动期有每日免费上限的模型，但已查资料没有保证额度耗尽或活动结束时请求必被拒绝而绝不扣购买余额；[用量限制](https://commandcode.ai/docs/resources/usage-limits)也不限制额外购买的 credits。未读取真实凭据，未调用实时模型目录、账户或推理 API。后续须先有厂商可核验的免费专用额度隔离，并确认目标模型支持所测端点；普通 Studio Key、套餐上限或 `:free` 后缀本身均不作为该证明。
