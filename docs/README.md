# Gateway 文档导航

第一次使用？从 [Windows 桌面版快速开始](../README.zh-CN.md#快速开始) 或 [Docker Compose 部署](../deploy/README.md#quick-start) 进入。已安装的用户可以直接按下表查找。

## 使用与运维

排查零缓存、协议转换或断流：[完整上下文 Debug 审计](debug-audit.md)（默认关闭，仅本机管理连接）。

| 要做什么 | 相关文档 |
| --- | --- |
| **连接客户端、选择模型接口** | [发送第一条消息](../README.zh-CN.md#3-发出第一条消息)、[API 一览](../ARCHITECTURE.md#public--internal-http-surface)、[网页搜索与抓取](search-fetch-tools.md)、[服务商与渠道支持情况](providers/roadmap.md) |
| **部署、升级和排查故障** | [版本选择](release-editions.md)、[Docker 部署与迁移](../deploy/README.md)、[公网 VPS 与 Nginx](../deploy/vps-nginx.md)、[服务器模式统一存储与 VPS 迁移](server-storage-authority.md)、[运维手册](operations-manual.md)、[SLI / SLO](sli-slo.md) |
| **配置凭据池、发现、分组与访问密钥** | [凭据池与容量管理](credential-pool-capacity.md)、[账号发现、模型选择与默认分组](account-discovery.md)、[网页会话材料导入](provider-session-material-import.md)、[服务商池云存储](provider-pool-cloud-storage.md)、[本地数据目录](local-data-storage.md)、[本地访问密钥](local-access-keys.md)、[现金计费密钥](key-cash-billing.md) |
| **调整路由、重试、预算与站点健康** | [服务商调用流程](provider-call-flow.md)、[智能路由与延迟加权](smart-routing.md)、[重试与恢复等待策略](retry-wait-policy.md)、[请求预算](request-budget.md)、[网络与模型健康恢复](gateway-network-recovery.md)、[官方站点健康](official-site-health.md)、[Basispoints 与站点健康](basispoints-and-site-health.md)、[上游客户端参数配置](request-client-profiles.md)、[Codex 与 OAuth 网络保真](codex-wire-fidelity.md) |
| **调整控制台设置、管理密钥与备份** | [控制台设置与局域网/更新](settings.md)、[Neuro UI 组件集成](neuro-ui.md)、[管理密钥双槽](management-key-slots.md)、[出站代理策略](http-client-proxy-policy.md)、[同步与备份](sync-backup.md)、[凭证测试策略](credential-test-policies.md) |

## 开发与发布

所有新需求立项与渠道验收均遵循 **[场景驱动开发模式与验收标准](development-mode.md)**。

| 要做什么 | 相关文档 |
| --- | --- |
| **了解架构、开发流程与当前排期** | [系统架构](../ARCHITECTURE.md)、[服务商接入路线图与决策总表](providers/roadmap.md)、[有效代码行数门禁](effective-code-lines.md)、[日常快速手测包](devtest-build.md) |
| **降低运行占用、请求延迟与并发排队** | [运行时性能开发方案：指定测试包基线、实验顺序与验收门槛](runtime-performance.md) |
| **查阅具体服务商协议与收口边界** | [Cursor 协议与编码实测](providers/cursor-responses-tools.md)（[账号导入](providers/cursor-account-import.md)）、[Cline 请求核对](providers/cline-chat.md)、[云知声 U Plan](providers/unisound-u-plan.md)、[Vercel AI Gateway](providers/vercel-ai-gateway.md)、[Kilo 免费池](providers/kilo-free.md)、[首批三家收口](providers/first-three-closure-2026-11-13.md)、[跨项目集成合同](../INTEGRATION_CONTRACT.md) |
| **正式构建、安全扫描与发布门禁** | [发布版本形态](release-editions.md)、[模型展示目录发布审查](model-display-catalog-release.md)、[安全发布门槛](security-release-gates.md)、[CI 验证策略](ci-validation.md)、[服务商证据规范](provider-evidence.md) |

## 目录结构约定

- `docs/` 根目录：网关核心架构、运行时策略、控制台设置、运维与安全规范，以及受清单报告锁定的核心渠道合同。
- `docs/providers/`：服务商接入路线图（[`roadmap.md`](providers/roadmap.md)）、各独立服务商唯一协议合同与路由配置示例（`examples/`）。
- `docs/plan/`：仅保留重构收口说明（[`parallel-refactor-board.md`](plan/parallel-refactor-board.md)）、受清单引用的 Kiro 合同及受行数门禁锁定的基线元数据。
- `docs/progress/`：仅归档受模板注册表、实现线清单或源码 `REFERENCE.md` 引用的里程碑验收回执（见 [`progress/README.md`](progress/README.md)），不再写入日常过程切片。
- `docs/evidence/`、`docs/design/` 与 `docs/third-party/`：受打包契约、设计基线与开源许可约束的证据及许可证说明。
