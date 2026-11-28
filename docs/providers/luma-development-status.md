# Luma 四渠道当前状态与收口边界

更新时间：2026-11-28

本文记录 LumaLabs 四条渠道（`lumalabs-api`、`lumalabs-mcp`、`lumalabs-web`、`lumalabs-inference-api`）的现行收口结论、已归档回执与暂缓边界。完整协议细则见 [Luma 四渠道协议合同](../provider-luma-channel-contract.md) 与 [LLM Inference 合同](lumalabs-inference-contract.md)。

---

## 1. 总体收口结论（`已实现未实测` / 额度阻塞已获豁免）

- **源码与手测包交付已收口**：四条渠道获准范围内的非收费代码、5 GiB 流式签名上传、Local/Server 持久任务恢复、强杀追账、MCP 18 模型创作/编辑/素材复用/四种交互审阅、Web UA 透传与 `wos-session` 轮换持久化均已实现并通过本地 Rust / Node / Edge 回环与隔离 PostgreSQL/Redis 回归（历史交付包如 `gateway-devtest-20261121-luma-complete-gaps`、`gateway-devtest-20261121-luma-web-session`）。
- **额度阻塞豁免规则（不反复试生成）**：
  - `lumalabs-mcp` 已通过真实账号完成 OAuth 授权、显式刷新、26 项完整工具合同快照及全部 18 个官方模型的管理端真实只读拉取（见 [MCP 真实只读合同回执](../progress/2026-11-20-luma-mcp-live-contract.md)）；MCP 分层（最低 75 credits，当前账号仅余 5 credits）暂缓不实现。
  - `lumalabs-web` 已在本机已登录 Edge 验证只读菜单/签名/事件流路径，唯一一次真实单图提交返回 `HTTP 402 Not enough credits`；依赖扣费受理后的真实生成/完成帧/远端取消按用户确认的额度不足豁免放行，**不计入真实生成通过，也不再反复重试扣费**。
  - `lumalabs-api`（Agents REST）与 `lumalabs-inference-api` 均已完成完整本地合成与管理网页联合校验，待未来具备明确业务场景与付费密钥预算时再按需补真实调用验收。

---

## 2. 分渠道状态矩阵

| 渠道 | 已实现并通过本地/只读验证的能力 | 当前未验或暂缓边界 |
| --- | --- | --- |
| **OAuth / MCP** (`lumalabs-mcp`) | 动态客户端注册及回执恢复、OAuth 登录与显式刷新、26 项工具目录真实读取、18 个模型详情真实读取、[Local/Server 显式创作](../progress/2026-11-20-luma-mcp-creation.md)、[参数与编辑](../progress/2026-11-20-luma-mcp-options.md)、同工作区素材复用、跨配置修订恢复、[四类审阅答复](../progress/2026-11-20-luma-mcp-review.md) | 真实扣费生成与远端取消按额度豁免暂缓；MCP 分层（Layering）因缺输出布局样本暂缓；未开启后台定时自动刷新 |
| **Agents REST** (`lumalabs-api`) | 图片生成/编辑/分层、视频生成/扩画/重绘（含 guide frames 与 HDR）、≤5 GiB Files 签名流式上传与管理、单任务手工查询、晚到 credits 有界自动追账（SQLite / PG CAS） | 待真实 `luma-api-*` 付费账号验证生成、文件摄取复用与实际账单（当前不虚构 credits → USD 现金换算） |
| **App Web** (`lumalabs-web`) | Session 材料 `Keep` 归属保护、UA 全链路透传、`wos-session` 轮换写回与跨重启恢复、单次提交防重定向、图片/音视频签名 URL 准入、`402` 额度硬停止 | 真实单图提交因 `402 Not enough credits` 豁免跳过；不重做逆向录制 |
| **LLM Inference** (`lumalabs-inference-api`) | 独立 `inference.lumalabs.ai/v1` 空池模板、Chat / 无状态 Responses & Messages 桥接、`function` 工具、JSON/SSE、单点探测与 token 计量审计 | 待销售开通真实 Inference Key 后按「聊天可用」标准补验 |

---

## 3. 长期工具与归档证据入口

- **可重复检查脚本**：[`tools/luma/README.md`](../../tools/luma/README.md)
- **公开合同、模型参数与验证日志归档**：[`docs/evidence/luma/README.md`](../evidence/luma/README.md)
