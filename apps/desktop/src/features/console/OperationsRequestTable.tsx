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
  RequestModelCell,
  RequestTimeCell,
} from "./OperationsModelTimeCells";
import { requestOrigin, rejectionReason } from "./operationsRequestOrigin";
import { OperationsLumaTask } from "./OperationsLumaTask";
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
                        {formatCount(row.promptTokens)}
                      </td>
                      <td className="nt-request-cell-num">
                        {formatCount(row.completionTokens)}
                      </td>
                      <td className="nt-request-cell-num">
                        <RequestCacheCell row={row} t={t} />
                      </td>
                      <td className="nt-request-cell-num">
                        {formatSpeedTps(row.completionTokens, row.durationMs)}
                      </td>
                      <td className="nt-request-cell-num">
                        {formatCostMicros(row.costMicros)}
                      </td>
                      <td className="nt-request-cell-num">
                        {formatMs(row.durationMs)}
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
                            aria-label={t("请求详情", "Request details")}
                          >
                            <dl className="nt-request-inline-fields">
                              {[
                                [t("状态", "Status"), status(row)],
                                [
                                  t("请求时间", "Request time"),
                                  formatTimestampFull(row.createdAt),
                                ],
                                ...(row.errorSummary
                                  ? [
                                      [
                                        origin.noSend
                                          ? t("网关错误", "Gateway error")
                                          : t("上游返回", "Upstream response"),
                                        row.errorSummary,
                                      ],
                                    ]
                                  : []),
                                ...(origin.code
                                  ? [[t("错误码", "Error code"), origin.code]]
                                  : []),
                                [t("耗时", "Duration"), formatMs(row.durationMs)],
                                [t("接口类型", "Endpoint type"), row.endpointKind],
                                [
                                  t("请求模型", "Requested model"),
                                  requestedModelText,
                                ],
                                [
                                  t("实际模型", "Resolved model"),
                                  resolvedModelText,
                                ],
                                ...(typeof row.costMicros === "number"
                                  ? [
                                      [
                                        t("费用", "Cost"),
                                        formatCostMicros(row.costMicros),
                                      ],
                                    ]
                                  : []),
                                ...(row.upstreamStatus != null
                                  ? [
                                      [
                                        t("上游状态码", "Upstream status"),
                                        String(row.upstreamStatus),
                                      ],
                                    ]
                                  : []),
                                ...(origin.attempts.length
                                  ? [
                                      [
                                        t("尝试过的供应商", "Attempted providers"),
                                        origin.attempts.join(" → "),
                                      ],
                                    ]
                                  : []),
                                ...(row.sessionId
                                  ? [[t("会话 ID", "Session ID"), row.sessionId]]
                                  : []),
                              ].map(([label, value]) => (
                                <div key={label}>
                                  <dt>{label}</dt>
                                  <dd>{value}</dd>
                                </div>
                              ))}
                            </dl>
                            {!!origin.rejected.length && (
                              <div>
                                <span className="n-muted">
                                  {t(
                                    "发送前跳过的账号",
                                    "Accounts skipped before sending",
                                  )}
                                </span>
                                <ul>
                                  {origin.rejected.map((candidate, index) => (
                                    <li key={index}>
                                      {candidate.provider} ·{" "}
                                      {candidate.account ?? missing} ·{" "}
                                      {rejectionReason(candidate.reason, t)}
                                    </li>
                                  ))}
                                </ul>
                              </div>
                            )}
                            <div className="nt-request-inline-id">
                              <span className="n-muted">
                                {t("请求 ID", "Request ID")}
                              </span>
                              <code>{row.id}</code>
                              <CopyButton
                                compact
                                label={t("复制请求 ID", "Copy request ID")}
                                onCopy={() =>
                                  navigator.clipboard.writeText(row.id)
                                }
                              />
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
