import * as Tooltip from "@radix-ui/react-tooltip";
import { Fragment, useEffect, useState } from "react";
import { CopyButton } from "@neuro/ui";
import type { ConsoleRequestAudit } from "../../api/contracts";
import type { TranslateFn } from "./operations-contracts";
import {
  formatCostMicros,
  formatCount,
  formatMs,
  formatSpeedTps,
  formatText,
  formatTimestampFull,
  isRequestModelMismatch,
} from "./OperationsPrimitives";
import {
  OperationsPaginationBar,
  REQUEST_PAGE_SIZE,
} from "./OperationsPaginationBar";
import {
  RequestProviderCell,
  RequestStatusCell,
} from "./OperationsHoverDetail";
import {
  RequestCacheCell,
  RequestMetricHoverCell,
  RequestModelCell,
  RequestTimeCell,
} from "./OperationsModelTimeCells";
import { requestOrigin, rejectionReason } from "./operationsRequestOrigin";
import { OperationsLumaTask } from "./OperationsLumaTask";
import { DebugAuditDialog } from "./DebugAuditDialog";
export { REQUEST_PAGE_SIZE } from "./OperationsPaginationBar";
export { compactFailureSummary, requestOrigin } from "./operationsRequestOrigin";

const REQUEST_COLUMN_WIDTHS = [
  "8.5%",
  "19.5%",
  "10%",
  "8%",
  "7.5%",
  "8%",
  "8.5%",
  "8%",
  "8%",
  "14%",
] as const;

/** The row expands in place; stable request IDs preserve selection across refreshes. */
export function OperationsRequestTable({
  rows,
  t,
  hidePager = false,
}: {
  rows: ConsoleRequestAudit[];
  t: TranslateFn;
  hidePager?: boolean;
}) {
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [page, setPage] = useState(1);
  useEffect(() => {
    if (!hidePager) setPage(1);
  }, [hidePager, rows]);
  const pageCount = Math.max(1, Math.ceil(rows.length / REQUEST_PAGE_SIZE));
  const currentPage = Math.min(page, pageCount);
  const pagedRows = hidePager
    ? rows
    : rows.length > REQUEST_PAGE_SIZE
      ? rows.slice(
          (currentPage - 1) * REQUEST_PAGE_SIZE,
          currentPage * REQUEST_PAGE_SIZE,
        )
      : rows;
  const missing = t("未记录", "Not recorded");
  const status = (row: ConsoleRequestAudit) =>
    (
      {
        completed: t("成功", "Completed"),
        failed: t("失败", "Failed"),
        running: t("进行中", "Running"),
        pending: t("待处理", "Pending"),
        cancelled: t("已取消", "Cancelled"),
      } as Record<string, string>
    )[row.status] ?? row.status;
  const toggle = (id: string) =>
    setSelectedId((current) => (current === id ? null : id));
  const columns: ReadonlyArray<{ label: string; align?: "num" | "status" }> = [
    { label: t("时间", "Time") },
    { label: t("请求模型", "Requested model") },
    { label: t("供应商", "Provider") },
    { label: t("输入", "Input"), align: "num" },
    { label: t("输出", "Output"), align: "num" },
    { label: t("缓存", "Cache"), align: "num" },
    { label: t("速度 (t/s)", "Speed (t/s)"), align: "num" },
    { label: t("费用", "Cost"), align: "num" },
    { label: t("耗时", "Duration"), align: "num" },
    { label: t("状态", "Status"), align: "status" },
  ];
  return (
    <Tooltip.Provider delayDuration={140} skipDelayDuration={100}>
      <div className="nt-operations-table nt-operations-table--requests nt-request-ledger">
        {!hidePager && rows.length > REQUEST_PAGE_SIZE && (
          <OperationsPaginationBar
            summary={
              <small className="n-muted">
                {t(
                  `共 ${rows.length} 条记录`,
                  `${rows.length} records`,
                )}
              </small>
            }
            currentPage={currentPage}
            pageCount={pageCount}
            onPageChange={setPage}
            t={t}
          />
        )}
        <div className="n-table-scroll">
          <table className="n-table" aria-label={t("请求列表", "Requests")}>
            <colgroup>
              {REQUEST_COLUMN_WIDTHS.map((width, index) => (
                <col key={index} style={{ width }} />
              ))}
            </colgroup>
            <thead>
              <tr>
                {columns.map((col) => (
                  <th
                    key={col.label}
                    scope="col"
                    title={col.label}
                    className={
                      col.align === "num"
                        ? "nt-request-cell-num"
                        : col.align === "status"
                          ? "nt-request-cell-status"
                          : undefined
                    }
                  >
                    {col.label}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {pagedRows.map((row) => {
                const origin = requestOrigin(row);
                const open = selectedId === row.id;
                const detailId = `request-detail-${encodeURIComponent(row.id)}`;
                const requestedModelText = formatText(row.requestedModel);
                const resolvedModelText = formatText(row.resolvedModel);
                return (
                  <Fragment key={row.id}>
                    <tr
                      className="nt-request-ledger-row"
                      data-open={open}
                      onClick={() => {
                        if (!window.getSelection()?.toString()) toggle(row.id);
                      }}
                    >
                      <td>
                        <RequestTimeCell
                          row={row}
                          open={open}
                          detailId={detailId}
                          onToggle={toggle}
                          t={t}
                        />
                      </td>
                      <td>
                        <RequestModelCell row={row} missing={missing} t={t} />
                      </td>
                      <td>
                        <RequestProviderCell
                          row={row}
                          origin={origin}
                          missing={missing}
                          t={t}
                        />
                      </td>
                      <td className="nt-request-cell-num">
                        <RequestMetricHoverCell row={row} t={t}>
                          {formatCount(row.promptTokens)}
                        </RequestMetricHoverCell>
                      </td>
                      <td className="nt-request-cell-num">
                        <RequestMetricHoverCell row={row} t={t}>
                          {formatCount(row.completionTokens)}
                        </RequestMetricHoverCell>
                      </td>
                      <td className="nt-request-cell-num">
                        <RequestCacheCell row={row} t={t} />
                      </td>
                      <td className="nt-request-cell-num">
                        <RequestMetricHoverCell row={row} t={t}>
                          {formatSpeedTps(row.completionTokens, row.durationMs)}
                        </RequestMetricHoverCell>
                      </td>
                      <td className="nt-request-cell-num">
                        <RequestMetricHoverCell row={row} t={t}>
                          {formatCostMicros(row.costMicros)}
                        </RequestMetricHoverCell>
                      </td>
                      <td className="nt-request-cell-num">
                        <RequestMetricHoverCell row={row} t={t}>
                          {formatMs(row.durationMs)}
                        </RequestMetricHoverCell>
                      </td>
                      <td className="nt-request-cell-status">
                        <RequestStatusCell
                          row={row}
                          origin={origin}
                          statusLabel={status(row)}
                          missing={missing}
                          t={t}
                        />
                      </td>
                    </tr>
                    {open && (
                      <tr className="nt-request-ledger-detail">
                        <td colSpan={columns.length}>
                          <section
                            id={detailId}
                            className="nt-request-detail-panel"
                            aria-label={t("请求详情", "Request details")}
                          >
                            <dl className="nt-request-inline-fields">
                              {(
                                [
                                  {
                                    label: t("请求时间", "Request time"),
                                    value: formatTimestampFull(row.createdAt),
                                    mono: true,
                                  },
                                  {
                                    label: t("接口类型", "Endpoint type"),
                                    value: row.endpointKind,
                                    mono: true,
                                  },
                                  {
                                    label: t("状态", "Status"),
                                    value: status(row),
                                  },
                                  ...(row.upstreamStatus != null
                                    ? [
                                        {
                                          label: t("上游状态码", "Upstream status"),
                                          value: String(row.upstreamStatus),
                                          mono: true,
                                        },
                                      ]
                                    : []),
                                  {
                                    label: t("耗时", "Duration"),
                                    value: formatMs(row.durationMs),
                                    mono: true,
                                  },
                                  ...(typeof row.costMicros === "number"
                                    ? [
                                        {
                                          label: t("费用", "Cost"),
                                          value: formatCostMicros(row.costMicros),
                                          mono: true,
                                        },
                                      ]
                                    : []),
                                  {
                                    label: t("请求模型", "Requested model"),
                                    value: requestedModelText,
                                    mono: true,
                                  },
                                  {
                                    label: t("实际模型", "Resolved model"),
                                    value: resolvedModelText,
                                    mono: true,
                                    danger: isRequestModelMismatch(row),
                                  },
                                  ...(origin.account
                                    ? [
                                        {
                                          label: t("命中账号", "Account"),
                                          value: origin.account,
                                          mono: true,
                                        },
                                      ]
                                    : []),
                                  ...(origin.code
                                    ? [
                                        {
                                          label: t("错误码", "Error code"),
                                          value: origin.code,
                                          mono: true,
                                          danger: true,
                                        },
                                      ]
                                    : []),
                                  ...(origin.attempts.length
                                    ? [
                                        {
                                          label: t(
                                            "尝试过的供应商",
                                            "Attempted providers",
                                          ),
                                          value: origin.attempts.join(" → "),
                                          mono: true,
                                          span2: true,
                                        },
                                      ]
                                    : []),
                                  ...(row.sessionId
                                    ? [
                                        {
                                          label: t("会话 ID", "Session ID"),
                                          value: row.sessionId,
                                          mono: true,
                                        },
                                      ]
                                    : []),
                                ] as Array<{
                                  label: string;
                                  value: string;
                                  mono?: boolean;
                                  danger?: boolean;
                                  span2?: boolean;
                                }>
                              ).map((field) => (
                                <div
                                  key={field.label}
                                  data-span={field.span2 ? "2" : undefined}
                                >
                                  <dt>{field.label}</dt>
                                  <dd
                                    data-mono={field.mono ? "true" : undefined}
                                    data-danger={field.danger ? "true" : undefined}
                                  >
                                    {field.value}
                                  </dd>
                                </div>
                              ))}
                            </dl>
                            {row.errorSummary && (
                              <div className="nt-request-inline-error">
                                <span className="nt-request-inline-error__kind">
                                  {origin.noSend
                                    ? t("网关错误", "Gateway error")
                                    : t("上游返回", "Upstream response")}
                                </span>
                                <span className="nt-request-inline-error__msg">
                                  {row.errorSummary}
                                </span>
                                {origin.terminationReason && (
                                  <code className="nt-request-inline-error__term">
                                    {origin.terminationReason}
                                  </code>
                                )}
                              </div>
                            )}
                            {!!origin.rejected.length && (
                              <div className="nt-request-inline-skipped">
                                <span className="n-muted">
                                  {t(
                                    "发送前跳过的账号",
                                    "Accounts skipped before sending",
                                  )}{" "}
                                  ({origin.rejected.length})
                                </span>
                                <ul>
                                  {origin.rejected.map((candidate, index) => (
                                    <li key={index}>
                                      {candidate.provider} ·{" "}
                                      <code>{candidate.account ?? missing}</code> ·{" "}
                                      <span>
                                        {rejectionReason(candidate.reason, t)}
                                      </span>
                                    </li>
                                  ))}
                                </ul>
                              </div>
                            )}
                            <div className="nt-request-inline-id">
                              <DebugAuditDialog t={t} id={row.id} />
                              <span className="n-muted">
                                {t("请求 ID", "Request ID")}
                              </span>
                              <div className="nt-request-copy-pill">
                                <code>{row.id}</code>
                                <CopyButton
                                  compact
                                  label={t("复制请求 ID", "Copy request ID")}
                                  onCopy={() =>
                                    navigator.clipboard.writeText(row.id)
                                  }
                                />
                              </div>
                            </div>
                            <OperationsLumaTask row={row} />
                          </section>
                        </td>
                      </tr>
                    )}
                  </Fragment>
                );
              })}
              {!rows.length && (
                <tr>
                  <td colSpan={columns.length} className="n-muted">
                    <span role="status" aria-live="polite">
                      {t("没有匹配的请求", "No matching requests")}
                    </span>
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </Tooltip.Provider>
  );
}
