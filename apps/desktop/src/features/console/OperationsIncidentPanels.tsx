import { Badge, DataTable, EmptyState, Notice } from "@neuro/ui";
import { useMemo, useState } from "react";
import type { OperationsWorkspaceProps } from "./operations-contracts";
import {
  PLACEHOLDER,
  formatCount,
  formatTimeShort,
  formatTimestampFull,
  formatText,
  severityTone,
  statusTone,
} from "./OperationsPrimitives";

type Props = Pick<
  OperationsWorkspaceProps,
  | "t"
  | "incidentSummary"
  | "alertQueue"
  | "incidents"
  | "policies"
  | "editorLocked"
  | "incidentBusyId"
  | "onAcknowledgeIncident"
  | "onResolveIncident"
> & {
  sortedIncidents: NonNullable<OperationsWorkspaceProps["incidents"]["data"]>;
};

export function OperationsIncidentPanels({
  t,
  incidentSummary,
  alertQueue,
  incidents,
  policies,
  editorLocked,
  incidentBusyId,
  onAcknowledgeIncident,
  onResolveIncident,
  sortedIncidents,
}: Props) {
  const [policiesOpen, setPoliciesOpen] = useState(false);

  const alertMap = useMemo(() => {
    const map = new Map<
      string,
      NonNullable<OperationsWorkspaceProps["alertQueue"]["data"]>["items"][number]
    >();
    for (const item of alertQueue.data?.items ?? []) {
      map.set(item.incident.id, item);
    }
    return map;
  }, [alertQueue.data]);

  const errors = [
    incidentSummary.error,
    incidents.error,
    alertQueue.error,
    policies.error,
  ].filter((err): err is string => Boolean(err));

  const totalCount =
    incidentSummary.data?.totalIncidents ??
    (incidents.data ? incidents.data.length : null);
  const openCount =
    incidentSummary.data?.openIncidents ??
    (incidents.data
      ? incidents.data.filter((item) => item.status.toLowerCase() === "open").length
      : null);
  const dueCount = alertQueue.data?.dueCount ?? null;
  const escalatedCount = incidentSummary.data?.escalatedIncidents ?? null;
  const policyRows = policies.data ?? [];

  return (
    <div className="nt-ops-drawer-tab">
      {errors.map((err, index) => (
        <Notice key={index} tone="warning">
          {err}
        </Notice>
      ))}

      <section
        className="nt-ops-summary-strip"
        aria-label={t("异常概况", "Incident summary")}
      >
        <div className="nt-ops-summary-cell">
          <span>{t("总事件", "Incidents")}</span>
          <strong>{formatCount(totalCount)}</strong>
        </div>
        <div className="nt-ops-summary-cell">
          <span>{t("未处理", "Open")}</span>
          <strong
            data-tone={
              openCount !== null && openCount > 0
                ? "danger"
                : openCount === 0
                  ? "ok"
                  : undefined
            }
          >
            {formatCount(openCount)}
          </strong>
        </div>
        <div className="nt-ops-summary-cell">
          <span>{t("到期告警", "Due alerts")}</span>
          <strong data-tone={dueCount && dueCount > 0 ? "warn" : undefined}>
            {formatCount(dueCount)}
          </strong>
        </div>
        <div className="nt-ops-summary-cell">
          <span>{t("已升级", "Escalated")}</span>
          <strong>{formatCount(escalatedCount)}</strong>
        </div>
      </section>

      {alertQueue.data && alertQueue.data.items.length > 0 ? (
        <details className="n-disclosure">
          <summary>{t("待告警队列", "Alert queue")} · {formatCount(alertQueue.data.incidentCount)}</summary>
          <div className="nt-operations-table nt-operations-table--alert-queue">
            <DataTable
              label={t("待告警事件", "Queued alerts")}
              rows={alertQueue.data.items}
              getRowKey={(item) => item.incident.id}
              columns={[
                { key: "id", header: t("事件", "Incident"), rowHeader: true,
                  cell: (item) => <span title={item.incident.summary}>{item.incident.id} · {formatText(item.incident.code)}</span> },
                { key: "severity", header: t("等级", "Severity"),
                  cell: (item) => <Badge tone={severityTone(item.webhookSeverity)}>{formatText(item.webhookSeverity)}</Badge> },
                { key: "next", header: t("下次告警", "Next alert"),
                  cell: (item) => <span title={formatTimestampFull(item.nextAlertDueAt)}>{formatTimeShort(item.nextAlertDueAt)} {item.alertDue ? t("到期", "Due") : null}</span> },
                { key: "actions", header: t("处置动作", "Actions"),
                  cell: (item) => item.remediationActionKeys.join(", ") || PLACEHOLDER },
              ]}
            />
          </div>
        </details>
      ) : null}

      {incidents.loading && incidents.data === null ? (
        <Notice>{t("正在读取…", "Loading…")}</Notice>
      ) : sortedIncidents.length === 0 ? (
        <div role="status">
          <EmptyState compact title={t("暂无异常事件", "No incidents yet")} />
        </div>
      ) : (
        <div className="nt-operations-table nt-operations-table--incidents">
          <DataTable
            label={t("异常事件", "Incidents")}
            rows={sortedIncidents}
            getRowKey={(incident) => incident.id}
            columns={[
              {
                key: "code",
                header: t("事件代码", "Code"),
                width: "29%",
                rowHeader: true,
                cell: (incident) => (
                  <span
                    className="nt-request-cell-truncate"
                    title={incident.summary}
                  >
                    {formatText(incident.code)}
                  </span>
                ),
              },
              {
                key: "severity",
                header: t("等级", "Severity"),
                width: "12%",
                cell: (incident) => (
                  <Badge tone={severityTone(incident.severity)}>
                    {formatText(incident.severity)}
                  </Badge>
                ),
              },
              {
                key: "status",
                header: t("状态 / 到期", "Status / due"),
                width: "22%",
                cell: (incident) => {
                  const queued = alertMap.get(incident.id);
                  return (
                    <span className="n-row" style={{ gap: 4, flexWrap: "wrap" }}>
                      <Badge tone={statusTone(incident.status)}>
                        {formatText(incident.status)}
                      </Badge>
                      {queued?.alertDue ? (
                        <Badge tone="warning">{t("到期", "Due")}</Badge>
                      ) : null}
                      {incident.escalationStatus !== "none" ? (
                        <Badge>{formatText(incident.escalationStatus)}</Badge>
                      ) : null}
                    </span>
                  );
                },
              },
              {
                key: "seen",
                header: t("最近出现", "Last seen"),
                width: "16%",
                cell: (incident) => (
                  <span
                    className="nt-request-cell-num n-muted"
                    title={formatTimestampFull(incident.lastSeenAt)}
                  >
                    {formatTimeShort(incident.lastSeenAt)}
                  </span>
                ),
              },
              {
                key: "actions",
                header: t("操作", "Actions"),
                width: "21%",
                cell: (incident) => {
                  const busy = incidentBusyId === incident.id;
                  const normalized = incident.status.toLowerCase();
                  const resolved = normalized === "resolved";
                  return (
                    <span className="nt-ops-row-actions">
                      <button
                        className="u-row-btn"
                        disabled={editorLocked || busy || normalized !== "open"}
                        onClick={() => onAcknowledgeIncident(incident.id)}
                        type="button"
                      >
                        {t("确认", "Acknowledge")}
                      </button>
                      <button
                        className="u-row-btn"
                        disabled={editorLocked || busy || resolved}
                        onClick={() => onResolveIncident(incident.id)}
                        type="button"
                      >
                        {t("解决", "Resolve")}
                      </button>
                    </span>
                  );
                },
              },
            ]}
          />
        </div>
      )}

      <div className="nt-ops-policy-strip">
        <button
          type="button"
          className="nt-ops-policy-toggle"
          aria-expanded={policiesOpen}
          onClick={() => setPoliciesOpen((prev) => !prev)}
        >
          <span className="nt-ops-policy-toggle__left">
            <span aria-hidden="true">{policiesOpen ? "▾" : "▸"}</span>
            <span>{t("异常自动化策略", "Anomaly policies")}</span>
            {policies.data ? (
              <small className="n-muted">({policyRows.length})</small>
            ) : null}
          </span>
          <small className="n-muted">
            {t("同步 · 告警 · 升级 · 自动处置", "Sync · Alerts · Escalate · Remediate")}
          </small>
        </button>
        {policiesOpen ? (
          <div className="nt-ops-policy-body">
            {policies.loading && policies.data === null ? (
              <Notice>{t("正在读取…", "Loading…")}</Notice>
            ) : policyRows.length === 0 ? (
              <div role="status">
                <EmptyState
                  compact
                  title={t("暂无异常策略", "No policies yet")}
                />
              </div>
            ) : (
              <div className="nt-operations-table nt-operations-table--policies">
                <DataTable
                  label={t("异常策略", "Anomaly policies")}
                  rows={policyRows}
                  getRowKey={(policy) => policy.id}
                  columns={[
                    {
                      key: "name",
                      header: t("策略", "Policy"),
                      width: "28%",
                      rowHeader: true,
                      cell: (policy) => (
                        <span
                          className="nt-request-cell-truncate"
                          title={policy.id}
                        >
                          {formatText(policy.name)}
                        </span>
                      ),
                    },
                    {
                      key: "status",
                      header: t("状态", "Status"),
                      width: "18%",
                      cell: (policy) => (
                        <Badge tone={statusTone(policy.status)}>
                          {formatText(policy.status)}
                        </Badge>
                      ),
                    },
                    {
                      key: "automation",
                      header: t("自动化", "Automation"),
                      width: "34%",
                      cell: (policy) => (
                        <span className="n-row" style={{ gap: 4, flexWrap: "wrap" }}>
                          {policy.autoSyncEnabled ? (
                            <Badge>{t("同步", "Sync")}</Badge>
                          ) : null}
                          {policy.alertingEnabled ? (
                            <Badge>{t("告警", "Alerts")}</Badge>
                          ) : null}
                          {policy.autoEscalateEnabled ? (
                            <Badge>{t("升级", "Escalate")}</Badge>
                          ) : null}
                          {policy.autoRemediationEnabled ? (
                            <Badge>{t("处置", "Remediate")}</Badge>
                          ) : null}
                          {!policy.autoSyncEnabled &&
                          !policy.alertingEnabled &&
                          !policy.autoEscalateEnabled &&
                          !policy.autoRemediationEnabled
                            ? PLACEHOLDER
                            : null}
                        </span>
                      ),
                    },
                    {
                      key: "sync",
                      header: t("下次同步", "Next sync"),
                      width: "20%",
                      cell: (policy) => (
                        <span className="n-row" style={{ gap: 4 }}>
                          <span
                            className="nt-request-cell-num"
                            title={formatTimestampFull(policy.nextSyncDueAt)}
                          >
                            {formatTimeShort(policy.nextSyncDueAt)}
                          </span>
                          {policy.syncDue ? (
                            <Badge tone="warning">{t("到期", "Due")}</Badge>
                          ) : null}
                        </span>
                      ),
                    },
                  ]}
                />
              </div>
            )}
          </div>
        ) : null}
      </div>
    </div>
  );
}
