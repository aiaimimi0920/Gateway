import { Badge, DataTable, EmptyState, Notice } from "@neuro/ui";
import { useState } from "react";
import type { OperationsWorkspaceProps } from "./operations-contracts";
import {
  formatCount,
  formatTimeShort,
  formatTimestampFull,
  formatText,
  shortId,
  statusTone,
} from "./OperationsPrimitives";

type Props = Pick<
  OperationsWorkspaceProps,
  "t" | "remediationEffectiveness" | "remediationQueue" | "remediationRuns"
>;

export function OperationsRemediationPanels({
  t,
  remediationEffectiveness,
  remediationQueue,
  remediationRuns,
}: Props) {
  const [subTab, setSubTab] = useState<"queue" | "runs">("queue");

  const errors = [
    remediationEffectiveness.error,
    remediationQueue.error,
    remediationRuns.error,
  ].filter((err): err is string => Boolean(err));

  const eff = remediationEffectiveness.data;
  const queueItems = remediationQueue.data?.items ?? [];
  const runRows = remediationRuns.data ?? [];
  const queueCount = remediationQueue.data?.itemCount ?? (remediationQueue.data ? queueItems.length : null);
  const runsCount = remediationRuns.data ? runRows.length : eff?.totalRuns ?? null;

  return (
    <div className="nt-ops-drawer-tab">
      {errors.map((err, index) => (
        <Notice key={index} tone="warning">
          {err}
        </Notice>
      ))}

      <section
        className="nt-ops-summary-strip"
        aria-label={t("处置成效", "Remediation impact")}
      >
        <div className="nt-ops-summary-cell">
          <span>{t("执行次数", "Runs")}</span>
          <strong>{formatCount(eff?.totalRuns)}</strong>
        </div>
        <div className="nt-ops-summary-cell">
          <span>{t("失败率改善", "Failure rate improved")}</span>
          <strong data-tone="ok">
            {formatCount(eff?.failureRate.improvedRuns)}
          </strong>
        </div>
        <div className="nt-ops-summary-cell">
          <span>{t("失败率恶化", "Failure rate regressed")}</span>
          <strong
            data-tone={
              eff && eff.failureRate.regressedRuns > 0 ? "danger" : undefined
            }
          >
            {formatCount(eff?.failureRate.regressedRuns)}
          </strong>
        </div>
        <div className="nt-ops-summary-cell">
          <span>{t("首字延迟改善", "First-token improved")}</span>
          <strong data-tone="info">
            {formatCount(eff?.firstTokenLatencyMsAvg.improvedRuns)}
          </strong>
        </div>
      </section>

      <div className="nt-ops-subbar">
        <div
          className="nt-ops-segments"
          role="group"
          aria-label={t("处置记录切换", "Remediation view")}
        >
          <button
            type="button"
            aria-pressed={subTab === "queue"}
            onClick={() => setSubTab("queue")}
          >
            <span>{t("待处置队列", "Remediation queue")}</span>
            {queueCount !== null ? <small>{queueCount}</small> : null}
          </button>
          <button
            type="button"
            aria-pressed={subTab === "runs"}
            onClick={() => setSubTab("runs")}
          >
            <span>{t("历史执行记录", "Remediation runs")}</span>
            {runsCount !== null ? <small>{runsCount}</small> : null}
          </button>
        </div>
        {eff ? (
          <small className="n-muted nt-request-cell-num">
            {t(`评估窗口 ${eff.windowMinutes}m`, `Window ${eff.windowMinutes}m`)}
          </small>
        ) : null}
      </div>

      {subTab === "queue" ? (
        remediationQueue.loading && remediationQueue.data === null ? (
          <Notice>{t("正在读取…", "Loading…")}</Notice>
        ) : queueItems.length === 0 ? (
          <div role="status">
            <EmptyState
              compact
              title={t("处置队列为空", "Remediation queue is empty")}
            />
          </div>
        ) : (
          <div className="nt-operations-table nt-operations-table--remediation-queue">
            <DataTable
              label={t("待处置动作", "Queued remediation")}
              rows={queueItems}
              getRowKey={(item) => `${item.incident.id}-${item.action.actionKey}`}
              columns={[
                {
                  key: "action",
                  header: t("处置动作", "Action"),
                  width: "30%",
                  rowHeader: true,
                  cell: (item) => (
                    <span
                      className="nt-request-cell-truncate"
                      title={item.action.description}
                    >
                      {formatText(item.action.title || item.action.actionKey)}
                    </span>
                  ),
                },
                {
                  key: "incident",
                  header: t("关联事件", "Incident"),
                  width: "22%",
                  cell: (item) => (
                    <span
                      className="nt-request-cell-truncate"
                      title={item.incident.id}
                    >
                      {formatText(item.incident.code)}
                    </span>
                  ),
                },
                {
                  key: "nextRun",
                  header: t("下次执行", "Next run"),
                  width: "24%",
                  cell: (item) => (
                    <span className="n-row" style={{ gap: 4 }}>
                      <span
                        className="nt-request-cell-num"
                        title={formatTimestampFull(item.nextRunDueAt)}
                      >
                        {formatTimeShort(item.nextRunDueAt)}
                      </span>
                      {item.remediationDue ? (
                        <Badge tone="warning">{t("到期", "Due")}</Badge>
                      ) : null}
                    </span>
                  ),
                },
                {
                  key: "blocked",
                  header: t("阻塞原因", "Blocked by"),
                  width: "24%",
                  cell: (item) => (
                    <span
                      className="nt-request-cell-truncate n-muted"
                      title={formatText(item.blockedReason)}
                    >
                      {formatText(item.blockedReason)}
                    </span>
                  ),
                },
              ]}
            />
          </div>
        )
      ) : remediationRuns.loading && remediationRuns.data === null ? (
        <Notice>{t("正在读取…", "Loading…")}</Notice>
      ) : runRows.length === 0 ? (
        <div role="status">
          <EmptyState
            compact
            title={t("暂无处置记录", "No remediation runs yet")}
          />
        </div>
      ) : (
        <div className="nt-operations-table nt-operations-table--remediation-runs">
          <DataTable
            label={t("处置记录", "Remediation runs")}
            rows={runRows}
            getRowKey={(run) => run.id}
            columns={[
              {
                key: "action",
                header: t("处置动作", "Action"),
                width: "30%",
                rowHeader: true,
                cell: (run) => (
                  <span
                    className="nt-request-cell-truncate"
                    title={run.actionKey}
                  >
                    {formatText(run.title || run.actionKey)}
                  </span>
                ),
              },
              {
                key: "incident",
                header: t("关联事件", "Incident"),
                width: "22%",
                cell: (run) => (
                  <span className="nt-request-cell-num" title={run.incidentId}>
                    {shortId(run.incidentId)}
                  </span>
                ),
              },
              {
                key: "status",
                header: t("状态", "Status"),
                width: "26%",
                cell: (run) => (
                  <span className="n-row" style={{ gap: 4, flexWrap: "wrap" }}>
                    <Badge tone={statusTone(run.status)}>
                      {formatText(run.status)}
                    </Badge>
                    {run.dryRun ? (
                      <Badge>{t("演练", "Dry run")}</Badge>
                    ) : null}
                  </span>
                ),
              },
              {
                key: "executedAt",
                header: t("执行时间", "Executed at"),
                width: "22%",
                cell: (run) => (
                  <span
                    className="nt-request-cell-num n-muted"
                    title={
                      run.errorSummary
                        ? `${formatTimestampFull(run.completedAt ?? run.createdAt)} · ${run.errorSummary}`
                        : formatTimestampFull(run.completedAt ?? run.createdAt)
                    }
                  >
                    {formatTimeShort(run.completedAt ?? run.createdAt)}
                  </span>
                ),
              },
            ]}
          />
        </div>
      )}
    </div>
  );
}
