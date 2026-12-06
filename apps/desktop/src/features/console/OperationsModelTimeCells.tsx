import type { ConsoleRequestAudit } from "../../api/contracts";
import type { TranslateFn } from "./operations-contracts";
import { HoverCardHeader, HoverDetailCard } from "./OperationsHoverDetail";
import {
  formatCostMicros,
  formatCount,
  formatMs,
  formatSpeedTps,
  formatText,
  formatTimeShort,
  formatTimestampFull,
  isRequestModelMismatch,
} from "./OperationsPrimitives";

/** Shows `HH:mm:ss` inline; hovering or focusing reveals full `YYYY-MM-DD HH:mm:ss` timestamp & duration. */
export function RequestTimeCell({
  row,
  open,
  detailId,
  onToggle,
  t,
}: {
  row: ConsoleRequestAudit;
  open: boolean;
  detailId: string;
  onToggle: (id: string) => void;
  t: TranslateFn;
}) {
  const shortTime = formatTimeShort(row.createdAt);
  const fullCreated = formatTimestampFull(row.createdAt);
  const fullCompleted = row.completedAt
    ? formatTimestampFull(row.completedAt)
    : null;
  const durationLabel =
    typeof row.durationMs === "number" ? formatMs(row.durationMs) : null;

  return (
    <HoverDetailCard
      interactiveChild
      renderDetail={() => (
        <div className="nt-request-hover-body">
          <HoverCardHeader
            title={t("时间明细", "Timing details")}
            badge={durationLabel}
            tone="info"
          />
          <dl className="nt-request-hover-dl">
            <div>
              <dt>{t("请求时间", "Request time")}</dt>
              <dd>
                <code>{fullCreated}</code>
              </dd>
            </div>
            {fullCompleted && (
              <div>
                <dt>{t("完成时间", "Completed at")}</dt>
                <dd>
                  <code>{fullCompleted}</code>
                </dd>
              </div>
            )}
            <div>
              <dt>{t("请求 ID", "Request ID")}</dt>
              <dd>
                <code>{row.id}</code>
              </dd>
            </div>
          </dl>
        </div>
      )}
    >
      <button
        type="button"
        className="nt-request-row-toggle"
        aria-label={`${t("请求详情", "Request details")}: ${row.id}`}
        aria-expanded={open}
        aria-controls={open ? detailId : undefined}
        onClick={(event) => {
          event.stopPropagation();
          onToggle(row.id);
        }}
      >
        <span className="nt-request-row-chevron" aria-hidden="true">
          {open ? "▾" : "▸"}
        </span>
        <span>{shortTime}</span>
      </button>
    </HoverDetailCard>
  );
}

/** Shows requested model inline (red + pill when resolved model differs) and reveals model diagnostics on hover. */
export function RequestModelCell({
  row,
  missing,
  t,
}: {
  row: ConsoleRequestAudit;
  missing: string;
  t: TranslateFn;
}) {
  const mismatch = isRequestModelMismatch(row);
  const requestedText = formatText(row.requestedModel);
  const resolvedText = row.resolvedModel?.trim() || missing;
  return (
    <HoverDetailCard
      renderDetail={() => (
        <div className="nt-request-hover-body">
          <HoverCardHeader
            title={t("模型诊断", "Model diagnostics")}
            badge={mismatch ? t("模型不符", "Mismatch") : t("模型一致", "Matched")}
            tone={mismatch ? "danger" : "ok"}
          />
          <dl className="nt-request-hover-dl">
            <div>
              <dt>{t("请求模型", "Requested model")}</dt>
              <dd>
                <code>{requestedText}</code>
              </dd>
            </div>
            <div>
              <dt>{t("实际模型", "Resolved model")}</dt>
              <dd>
                <code
                  className={
                    mismatch ? "nt-request-hover-mismatch-value" : undefined
                  }
                >
                  {resolvedText}
                </code>
              </dd>
            </div>
            {row.modelAlias && (
              <div>
                <dt>{t("模型别名", "Model alias")}</dt>
                <dd>
                  <code>{row.modelAlias}</code>
                </dd>
              </div>
            )}
            {row.endpointKind ? (
              <div>
                <dt>{t("接口端点", "Endpoint")}</dt>
                <dd>
                  <code>{row.endpointKind}</code>
                </dd>
              </div>
            ) : null}
          </dl>
          {mismatch && (
            <div className="nt-request-hover-section">
              <p className="nt-request-hover-message">
                {t(
                  "实际响应模型与请求模型不一致",
                  "Resolved model differs from requested model",
                )}
              </p>
            </div>
          )}
        </div>
      )}
    >
      <span
        className="nt-request-model nt-request-cell-truncate"
        data-mismatch={mismatch ? "true" : undefined}
      >
        {requestedText}
      </span>
      {mismatch ? (
        <span className="nt-request-mismatch-pill" aria-hidden="true">
          {t("不符", "Diff")}
        </span>
      ) : null}
    </HoverDetailCard>
  );
}

/** Shows cached read tokens inline (`—` when unrecorded) with write/read breakdown on hover. */
export function RequestCacheCell({
  row,
  t,
}: {
  row: ConsoleRequestAudit;
  t: TranslateFn;
}) {
  const readTokens = row.cacheReadInputTokens;
  const writeTokens = row.cacheCreationInputTokens;
  const hasCacheDetail =
    typeof readTokens === "number" || typeof writeTokens === "number";
  const inlineValue = formatCount(readTokens);
  const hit = typeof readTokens === "number" && readTokens > 0;

  if (!hasCacheDetail) {
    return (
      <span className="nt-request-cache" data-hit={hit ? "true" : undefined}>
        {inlineValue}
      </span>
    );
  }

  const totalInput =
    typeof row.promptTokens === "number" && row.promptTokens > 0
      ? typeof readTokens === "number" && readTokens > row.promptTokens
        ? row.promptTokens + readTokens + (writeTokens ?? 0)
        : row.promptTokens
      : null;
  const hitRatio =
    totalInput && typeof readTokens === "number" && readTokens >= 0
      ? `${((readTokens / totalInput) * 100).toFixed(1)}%`
      : null;

  return (
    <HoverDetailCard
      align="end"
      className="nt-request-hover-trigger--end"
      renderDetail={() => (
        <div className="nt-request-hover-body">
          <HoverCardHeader
            title={t("缓存明细", "Cache breakdown")}
            badge={hitRatio}
            tone={hit ? "ok" : "muted"}
          />
          <dl className="nt-request-hover-dl">
            <div>
              <dt>{t("缓存命中", "Cache read")}</dt>
              <dd>
                <code>{formatCount(readTokens)}</code>
              </dd>
            </div>
            {typeof writeTokens === "number" && (
              <div>
                <dt>{t("缓存创建", "Cache write")}</dt>
                <dd>
                  <code>{formatCount(writeTokens)}</code>
                </dd>
              </div>
            )}
            {typeof row.promptTokens === "number" && (
              <div>
                <dt>{t("输入 Token", "Input tokens")}</dt>
                <dd>
                  <code>{formatCount(row.promptTokens)}</code>
                </dd>
              </div>
            )}
            {hitRatio && (
              <div>
                <dt>{t("命中占比", "Hit ratio")}</dt>
                <dd>{hitRatio}</dd>
              </div>
            )}
          </dl>
        </div>
      )}
    >
      <span className="nt-request-cache" data-hit={hit ? "true" : undefined}>
        {inlineValue}
      </span>
    </HoverDetailCard>
  );
}

/** Wraps Cost / Speed / Duration numeric cells with a concise billing & throughput hover micro-card. */
export function RequestMetricHoverCell({
  row,
  children,
  t,
}: {
  row: ConsoleRequestAudit;
  children: string;
  t: TranslateFn;
}) {
  const hasAny =
    typeof row.promptTokens === "number" ||
    typeof row.completionTokens === "number" ||
    typeof row.costMicros === "number" ||
    typeof row.durationMs === "number";
  if (!hasAny) {
    return <span>{children}</span>;
  }
  const speed = formatSpeedTps(row.completionTokens, row.durationMs);
  return (
    <HoverDetailCard
      align="end"
      className="nt-request-hover-trigger--end"
      renderDetail={() => (
        <div className="nt-request-hover-body">
          <HoverCardHeader
            title={t("用量与计费", "Usage & billing")}
            badge={typeof row.costMicros === "number" ? formatCostMicros(row.costMicros) : null}
            tone="info"
          />
          <dl className="nt-request-hover-dl">
            <div>
              <dt>{t("输入 / 输出", "In / Out")}</dt>
              <dd>
                {formatCount(row.promptTokens)} / {formatCount(row.completionTokens)}
              </dd>
            </div>
            {typeof row.totalTokens === "number" ? (
              <div>
                <dt>{t("总 Token", "Total tokens")}</dt>
                <dd>{formatCount(row.totalTokens)}</dd>
              </div>
            ) : null}
            <div>
              <dt>{t("输出速度", "Output speed")}</dt>
              <dd>{speed === "—" ? "—" : `${speed} t/s`}</dd>
            </div>
            <div>
              <dt>{t("总耗时", "Duration")}</dt>
              <dd>{formatMs(row.durationMs)}</dd>
            </div>
          </dl>
        </div>
      )}
    >
      <span>{children}</span>
    </HoverDetailCard>
  );
}
