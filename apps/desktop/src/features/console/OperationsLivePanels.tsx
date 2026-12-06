import { Badge, DataTable, EmptyState, Notice } from "@neuro/ui";
import type { ConsoleDependencyReadiness } from "../../api/contracts";
import type { OperationsWorkspaceProps, TranslateFn } from "./operations-contracts";
import { displayLabel } from "./displayLabel";
import { DEFAULT_OPERATIONS_LIST_VIEW, selectOperationsRows } from "./operationsListView";
import {
  formatCount,
  formatTimestamp,
  formatText,
  statusTone,
  PLACEHOLDER,
} from "./OperationsPrimitives";

type Props = Pick<
  OperationsWorkspaceProps,
  "t" | "pressure" | "readiness" | "operatorSummary" | "listView"
>;

function describeDependency(
  id: string,
  dep: ConsoleDependencyReadiness | null | undefined,
  hasData: boolean,
  t: TranslateFn,
): { tone: "ok" | "danger" | "muted"; label: string; detail: string } {
  if (!hasData) {
    return { tone: "muted", label: PLACEHOLDER, detail: "" };
  }
  if (!dep) {
    return { tone: "muted", label: t("未启用", "Disabled"), detail: "" };
  }
  const detail = [
    dep.required ? t("必需", "Required") : null,
    dep.timedOut ? t("检查超时", "Check timed out") : null,
    dep.driver,
  ]
    .filter(Boolean)
    .join(" · ");
  if (!dep.configured && !dep.required) {
    return { tone: "muted", label: t("未配置", "Unconfigured"), detail };
  }
  if (dep.ready) {
    const readyText = t("就绪", "Ready");
    const showDriver = dep.driver && dep.driver.toLowerCase() !== id;
    return {
      tone: "ok",
      label: showDriver ? `${dep.driver} · ${readyText}` : readyText,
      detail,
    };
  }
  return {
    tone: "danger",
    label: dep.timedOut ? t("超时", "Timed out") : t("异常", "Failing"),
    detail,
  };
}

export function OperationsLivePanels({
  t,
  pressure,
  readiness,
  operatorSummary,
  listView = DEFAULT_OPERATIONS_LIST_VIEW,
}: Props) {
  const readyData = readiness.data;
  const loadData = pressure.data;
  const summaryData = operatorSummary.data;

  const providers = selectOperationsRows(
    loadData?.providers ?? [],
    listView,
    (row) => ({
      name: displayLabel(row.label),
      text: [row.providerAccountId, row.status],
    }),
  );
  const projects = selectOperationsRows(
    loadData?.projects ?? [],
    listView,
    (row) => ({
      name: row.displayName,
      text: [row.projectId],
    }),
  );

  const errors = [readiness.error, pressure.error, operatorSummary.error].filter(
    (err): err is string => Boolean(err),
  );
  const initialLoading =
    (readiness.loading || pressure.loading || operatorSummary.loading) &&
    !readyData &&
    !loadData &&
    !summaryData;

  const depItems = [
    ["sqlite", "SQLite", readyData?.dependencies.sqlite],
    ["postgresql", "PostgreSQL", readyData?.dependencies.postgresql],
    ["redis", "Redis", readyData?.dependencies.redis],
    [
      "objectstorage",
      t("对象存储", "Object storage"),
      readyData?.dependencies.objectStorage,
    ],
  ] as const;

  const allProvidersHaveLimit =
    Boolean(loadData?.providers.length) &&
    loadData!.providers.every((p) => p.concurrencyLimit !== null);
  const totalProviderLimit = allProvidersHaveLimit
    ? loadData!.providers.reduce((sum, p) => sum + (p.concurrencyLimit ?? 0), 0)
    : null;
  const providerConcurrencyText = loadData
    ? totalProviderLimit !== null
      ? `${loadData.totalProviderConcurrency} / ${totalProviderLimit}`
      : formatCount(loadData.totalProviderConcurrency)
    : PLACEHOLDER;

  const openBreakerCount = (loadData?.providers ?? []).filter(
    (p) => p.breakerOpen,
  ).length;

  const facts: ReadonlyArray<[string, string]> = [
    [
      t("进行中请求", "Running requests"),
      formatCount(
        loadData?.totalRunningRequests ??
          summaryData?.requestMetrics.requestInFlight,
      ),
    ],
    [t("服务商并发", "Provider concurrency"), providerConcurrencyText],
    [t("项目并发", "Project concurrency"), formatCount(loadData?.totalProjectConcurrency)],
    [
      t("模型与路由", "Models / routes"),
      summaryData
        ? `${formatCount(summaryData.routing.publishedModelCount)} / ${formatCount(summaryData.routing.routeCount)}`
        : PLACEHOLDER,
    ],
    [
      t("限流拒绝", "Rate-limit rejections"),
      formatCount(summaryData?.requestMetrics.rateLimitRejectionsTotal),
    ],
    [
      t("端口角色", "Role / port"),
      summaryData
        ? `${formatText(summaryData.runtime.role)} :${summaryData.runtime.port}`
        : PLACEHOLDER,
    ],
  ];

  return (
    <div className="nt-ops-live-modal">
      {errors.map((err, idx) => (
        <Notice key={idx} tone="warning">
          {err}
        </Notice>
      ))}
      {initialLoading ? <Notice>{t("正在读取…", "Loading…")}</Notice> : null}

      <div className="nt-ops-live-head">
        <span className="nt-ops-live-head__title">
          {t("服务状态", "Service status")}
        </span>
        <div className="nt-ops-live-head__badges">
          {readyData ? (
            <Badge tone={readyData.ok ? "success" : "danger"}>
              {readyData.ok ? t("服务就绪", "Ready") : t("未就绪", "Not ready")}
            </Badge>
          ) : null}
          {readyData?.draining ? (
            <Badge
              tone="danger"
              title={[readyData.drainReason, formatTimestamp(readyData.drainStartedAt)]
                .filter(Boolean)
                .join(" · ")}
            >
              {`${t("排空中", "Draining")} · ${formatCount(readyData.activeRequests)}${readyData.drainReason ? ` · ${readyData.drainReason}` : ""}`}
            </Badge>
          ) : null}
          {openBreakerCount > 0 ? (
            <Badge tone="danger">
              {t(`${openBreakerCount} 熔断`, `${openBreakerCount} breaker`)}
            </Badge>
          ) : null}
        </div>
      </div>

      <div
        className="nt-ops-dep-grid"
        role="group"
        aria-label={t("依赖就绪度", "Dependency readiness")}
      >
        {depItems.map(([id, name, dep]) => {
          const info = describeDependency(id, dep, Boolean(readyData), t);
          return (
            <div
              key={id}
              className="nt-ops-dep-card"
              title={info.detail || undefined}
            >
              <span className="nt-ops-dep-card__name">{name}</span>
              <span className="nt-ops-dep-card__state" data-tone={info.tone}>
                ● {info.label}
              </span>
            </div>
          );
        })}
      </div>

      <dl className="nt-ops-facts-strip">
        {facts.map(([label, value]) => (
          <div key={label}>
            <dt>{label}：</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>

      {loadData && providers.length === 0 ? (
        <div role="status">
          <EmptyState
            compact
            title={
              loadData.providers.length
                ? t("没有匹配的服务商账号", "No matching provider accounts")
                : t("暂无活跃服务商账号", "No active provider accounts")
            }
          />
        </div>
      ) : providers.length > 0 ? (
        <div className="nt-operations-table nt-operations-table--pressure">
          <DataTable
            label={t("服务商账号负载", "Provider account load")}
            rows={providers}
            getRowKey={(provider) => provider.providerAccountId}
            columns={[
              {
                key: "account",
                header: t("活跃服务商账号", "Provider account"),
                width: "36%",
                rowHeader: true,
                cell: (provider) => (
                  <span
                    className="nt-request-cell-truncate"
                    title={provider.providerAccountId}
                  >
                    {displayLabel(formatText(provider.label))}
                  </span>
                ),
              },
              {
                key: "status",
                header: t("状态", "Status"),
                width: "26%",
                cell: (provider) => (
                  <span className="n-row" style={{ gap: 4 }}>
                    <Badge tone={statusTone(provider.status)}>
                      {formatText(provider.status)}
                    </Badge>
                    {provider.breakerOpen ? (
                      <Badge tone="danger">{t("熔断", "Breaker")}</Badge>
                    ) : null}
                  </span>
                ),
              },
              {
                key: "concurrency",
                header: t("并发占用", "Concurrency"),
                width: "20%",
                cell: (provider) => (
                  <span className="nt-request-cell-num">
                    {provider.concurrencyLimit === null
                      ? formatCount(provider.activeConcurrency)
                      : `${provider.activeConcurrency} / ${provider.concurrencyLimit}`}
                  </span>
                ),
              },
              {
                key: "running",
                header: t("进行中请求", "Running"),
                width: "18%",
                cell: (provider) => (
                  <span className="nt-request-cell-num">
                    {formatCount(provider.runningRequestCount)}
                  </span>
                ),
              },
            ]}
          />
        </div>
      ) : null}

      {projects.length > 0 ? (
        <div className="nt-operations-table nt-operations-table--pressure-projects">
          <DataTable
            label={t("项目负载", "Project load")}
            rows={projects}
            getRowKey={(project) => project.projectId}
            columns={[
              {
                key: "project",
                header: t("项目", "Project"),
                width: "44%",
                rowHeader: true,
                cell: (project) => (
                  <span
                    className="nt-request-cell-truncate"
                    title={project.projectId}
                  >
                    {formatText(project.displayName)}
                  </span>
                ),
              },
              {
                key: "concurrency",
                header: t("并发占用", "Concurrency"),
                width: "28%",
                cell: (project) => (
                  <span className="nt-request-cell-num">
                    {formatCount(project.activeConcurrency)}
                  </span>
                ),
              },
              {
                key: "running",
                header: t("进行中请求", "Running"),
                width: "28%",
                cell: (project) => (
                  <span className="nt-request-cell-num">
                    {formatCount(project.runningRequestCount)}
                  </span>
                ),
              },
            ]}
          />
        </div>
      ) : null}
    </div>
  );
}
