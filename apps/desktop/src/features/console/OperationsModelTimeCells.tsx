import type { ConsoleRequestAudit } from "../../api/contracts";
import type { TranslateFn } from "./operations-contracts";
import { HoverDetailCard } from "./OperationsHoverDetail";
import {
  formatCount,
  formatText,
  formatTimeShort,
  formatTimestampFull,
  isRequestModelMismatch,
} from "./OperationsPrimitives";

/** Shows `HH:mm:ss` inline; hovering or focusing reveals full `YYYY-MM-DD HH:mm:ss` timestamp. */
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
  return (
    <HoverDetailCard
      interactiveChild
      renderDetail={() => (
        <div className="nt-request-hover-body">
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
        {shortTime}
      </button>
    </HoverDetailCard>
  );
}

/** Shows requested model inline (red when resolved model differs) and reveals both models on hover. */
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
    (typeof readTokens === "number" && readTokens > 0) ||
    (typeof writeTokens === "number" && writeTokens > 0);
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
    totalInput && typeof readTokens === "number" && readTokens > 0
      ? `${((readTokens / totalInput) * 100).toFixed(1)}%`
      : null;

  return (
    <HoverDetailCard
      align="end"
      className="nt-request-hover-trigger--end"
      renderDetail={() => (
        <div className="nt-request-hover-body">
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
