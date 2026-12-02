import * as Tooltip from "@radix-ui/react-tooltip";
import { useRef, useState, type ReactNode } from "react";
import type { ConsoleRequestAudit } from "../../api/contracts";
import type { TranslateFn } from "./operations-contracts";
import {
  compactFailureSummary,
  rejectionReason,
  type RequestOrigin,
} from "./operationsRequestOrigin";

const MAX_TOOLTIP_SKIPPED = 8;

/** Lazily mounts the portal and detail tree only while open so 50-row tables stay lightweight. */
export function HoverDetailCard({
  renderDetail,
  children,
  className,
  interactiveChild = false,
  align = "start",
}: {
  renderDetail: () => ReactNode;
  children: ReactNode;
  className?: string;
  interactiveChild?: boolean;
  align?: "start" | "center" | "end";
}) {
  const [open, setOpen] = useState(false);
  const triggerRef = useRef<HTMLSpanElement | null>(null);
  const portalContainer = open
    ? (triggerRef.current
        ?.closest(".neuro-root")
        ?.querySelector<HTMLElement>(".n-portal-host") ?? undefined)
    : undefined;
  return (
    <Tooltip.Root open={open} onOpenChange={setOpen}>
      <Tooltip.Trigger asChild>
        <span
          ref={triggerRef}
          tabIndex={interactiveChild ? undefined : 0}
          className={
            className
              ? `nt-request-hover-trigger ${className}`
              : "nt-request-hover-trigger"
          }
        >
          {children}
        </span>
      </Tooltip.Trigger>
      {open && (
        <Tooltip.Portal container={portalContainer}>
          <Tooltip.Content
            className="nt-request-hover-card"
            side="top"
            align={align}
            sideOffset={6}
            collisionPadding={10}
          >
            {renderDetail()}
            <Tooltip.Arrow className="nt-request-hover-arrow" />
          </Tooltip.Content>
        </Tooltip.Portal>
      )}
    </Tooltip.Root>
  );
}

/** Displays only the provider inline; reveals dense account and routing facts on hover/focus. */
export function RequestProviderCell({
  row,
  origin,
  missing,
  t,
}: {
  row: ConsoleRequestAudit;
  origin: RequestOrigin;
  missing: string;
  t: TranslateFn;
}) {
  const providerLabel = origin.provider ?? missing;
  return (
    <HoverDetailCard
      renderDetail={() => {
        const skippedSlice = origin.rejected.slice(0, MAX_TOOLTIP_SKIPPED);
        const hiddenSkippedCount = origin.rejected.length - skippedSlice.length;
        return (
          <div className="nt-request-hover-body">
            <dl className="nt-request-hover-dl">
              <div>
                <dt>{t("供应商", "Provider")}</dt>
                <dd>{providerLabel}</dd>
              </div>
              {origin.providerId && origin.providerId !== origin.provider && (
                <div>
                  <dt>{t("渠道 ID", "Channel ID")}</dt>
                  <dd>
                    <code>{origin.providerId}</code>
                  </dd>
                </div>
              )}
              {(!origin.noSend || origin.account) && (
                <div>
                  <dt>{t("账号", "Account")}</dt>
                  <dd>
                    <code>{origin.account ?? missing}</code>
                  </dd>
                </div>
              )}
              {origin.noSend && (
                <div>
                  <dt>{t("发送状态", "Delivery")}</dt>
                  <dd>{t("未发送到上游", "Not sent upstream")}</dd>
                </div>
              )}
              {origin.attempts.length > 1 && (
                <div>
                  <dt>{t("尝试链路", "Attempted")}</dt>
                  <dd>{origin.attempts.join(" → ")}</dd>
                </div>
              )}
              {row.resolvedModel &&
                row.resolvedModel !== row.requestedModel && (
                  <div>
                    <dt>{t("实际模型", "Resolved model")}</dt>
                    <dd>
                      <code>{row.resolvedModel}</code>
                    </dd>
                  </div>
                )}
            </dl>
            {skippedSlice.length > 0 && (
              <div className="nt-request-hover-section">
                <small className="n-muted">
                  {t("发送前跳过的账号", "Accounts skipped before sending")} (
                  {origin.rejected.length})
                </small>
                <ul className="nt-request-hover-list">
                  {skippedSlice.map((candidate, index) => (
                    <li key={index}>
                      <strong>{candidate.provider}</strong> ·{" "}
                      {t("账号：", "Account: ")}
                      {candidate.account ?? missing} ·{" "}
                      {rejectionReason(candidate.reason, t)}
                    </li>
                  ))}
                </ul>
                {hiddenSkippedCount > 0 && (
                  <small className="n-muted">
                    {t(
                      `另有 ${hiddenSkippedCount} 个跳过记录，点击行展开查看全部`,
                      `${hiddenSkippedCount} more skipped accounts; click row for full list`,
                    )}
                  </small>
                )}
              </div>
            )}
          </div>
        );
      }}
    >
      <span className="nt-request-cell-truncate">{providerLabel}</span>
    </HoverDetailCard>
  );
}

/** Shows a concise status/failure summary inline; reveals full failure diagnostics on hover/focus. */
export function RequestStatusCell({
  row,
  origin,
  statusLabel,
  missing,
  t,
}: {
  row: ConsoleRequestAudit;
  origin: RequestOrigin;
  statusLabel: string;
  missing: string;
  t: TranslateFn;
}) {
  const isFailed = row.status === "failed";
  const hasDiagnosticDetail =
    isFailed ||
    Boolean(
      row.errorSummary ||
        origin.code ||
        origin.terminationReason ||
        origin.networkCategory,
    );
  const inlineText = isFailed
    ? `× ${compactFailureSummary(row, origin, t)}`
    : `${row.status === "completed" ? "✓ " : ""}${statusLabel}`;

  if (!hasDiagnosticDetail) {
    return (
      <span className="nt-request-status nt-request-status--end" data-status={row.status}>
        {inlineText}
      </span>
    );
  }

  return (
    <HoverDetailCard
      align="end"
      className="nt-request-hover-trigger--end"
      renderDetail={() => {
        const skippedSlice = origin.noSend
          ? origin.rejected.slice(0, MAX_TOOLTIP_SKIPPED)
          : [];
        return (
          <div className="nt-request-hover-body">
            <dl className="nt-request-hover-dl">
              <div>
                <dt>{t("状态", "Status")}</dt>
                <dd>
                  {row.upstreamStatus !== null
                    ? `${statusLabel} (HTTP ${row.upstreamStatus})`
                    : statusLabel}
                </dd>
              </div>
              {origin.noSend && (
                <div>
                  <dt>{t("发送状态", "Delivery")}</dt>
                  <dd>{t("未发送到上游", "Not sent upstream")}</dd>
                </div>
              )}
              {origin.code && (
                <div>
                  <dt>{t("错误码", "Error code")}</dt>
                  <dd>
                    <code>{origin.code}</code>
                  </dd>
                </div>
              )}
              {origin.terminationReason && (
                <div>
                  <dt>{t("终止原因", "Termination")}</dt>
                  <dd>
                    <code>{origin.terminationReason}</code>
                  </dd>
                </div>
              )}
              {origin.networkCategory && (
                <div>
                  <dt>{t("网络分类", "Network")}</dt>
                  <dd>
                    <code>{origin.networkCategory}</code>
                  </dd>
                </div>
              )}
              {origin.attempts.length > 0 && (
                <div>
                  <dt>{t("尝试过的供应商", "Attempted providers")}</dt>
                  <dd>{origin.attempts.join(" → ")}</dd>
                </div>
              )}
            </dl>
            {row.errorSummary && (
              <div className="nt-request-hover-section">
                <small className="n-muted">
                  {origin.noSend
                    ? t("网关错误", "Gateway error")
                    : t("上游返回", "Upstream response")}
                </small>
                <p className="nt-request-hover-message">{row.errorSummary}</p>
              </div>
            )}
            {skippedSlice.length > 0 && (
              <div className="nt-request-hover-section">
                <small className="n-muted">
                  {t("发送前跳过的账号", "Accounts skipped before sending")}
                </small>
                <ul className="nt-request-hover-list">
                  {skippedSlice.map((candidate, index) => (
                    <li key={index}>
                      <strong>{candidate.provider}</strong> ·{" "}
                      {t("账号：", "Account: ")}
                      {candidate.account ?? missing} ·{" "}
                      {rejectionReason(candidate.reason, t)}
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        );
      }}
    >
      <span
        className="nt-request-status nt-request-status--end nt-request-cell-truncate"
        data-status={row.status}
      >
        {inlineText}
      </span>
    </HoverDetailCard>
  );
}
