import { Switch } from "@neuro/ui";
import { formatQuotaReset, quotaWindowRemainingRatio } from "./accountCardQuota";
import type { AccountsLedgerPilotAccount, TranslateFn } from "./accountsLedgerTypes";
import { AvailabilityHeatmap } from "./AvailabilityHeatmap";
import { recentAvailabilityWindows } from "./availabilityWindows";
import {
  aggregateSuccessWindows,
  buildProviderAvailabilityCells,
  buildProviderPoolSegments,
  formatAggregateMoney,
  formatAggregateRate,
} from "./providerCardMetrics";

export type CredentialPoolChildRowProps = {
  account: AccountsLedgerPilotAccount;
  isLast: boolean;
  editorLocked: boolean;
  t: TranslateFn;
  onInspect(): void;
  onInspectModels?(): void;
  onEdit(): void;
  onProbe(): void;
  onDuplicate(): void;
  onToggleDispatch(checked: boolean): void;
  onRequestRemoval(): void;
};

export function CredentialPoolChildRow({
  account,
  isLast,
  editorLocked,
  t,
  onInspect,
  onInspectModels,
  onEdit,
  onProbe,
  onDuplicate,
  onToggleDispatch,
  onRequestRemoval,
}: CredentialPoolChildRowProps) {
  const dimClass = !account.enabled ? "nt-ep-dim" : "";
  const windows = recentAvailabilityWindows(
    aggregateSuccessWindows([{ successWindows: account.successWindows ?? [] }]),
  );
  const cells = buildProviderAvailabilityCells(windows);
  const totals = windows.reduce(
    (acc, item) => ({ success: acc.success + item.success, requests: acc.requests + item.requests }),
    { success: 0, requests: 0 },
  );
  const rate = formatAggregateRate(totals.requests > 0 ? totals.success / totals.requests : null);

  const seg = buildProviderPoolSegments([account], 1);
  const statusTone = !account.enabled
    ? "muted"
    : seg.invalid > 0
      ? "err"
      : seg.rateLimited > 0
        ? "warn"
        : seg.available > 0
          ? "ok"
          : "muted";
  const statusClass = `nt-cp-status-tag nt-cp-status-tag--${statusTone}`;
  const statusText = !account.enabled
    ? t("停用", "Disabled")
    : seg.available > 0
      ? t("可用", "Active")
      : account.statusLabel || t("待检", "Pending");

  const pills: string[] = [];
  if (account.libraryName && account.libraryName !== "default") {
    pills.push(account.libraryName);
  }
  if (account.logicalLabels[0] && !pills.includes(account.logicalLabels[0])) {
    pills.push(account.logicalLabels[0]);
  }

  const firstWindow = account.quota?.windows?.[0] ?? null;
  const remainingRatio = firstWindow ? quotaWindowRemainingRatio(firstWindow) : null;
  const quotaPct = remainingRatio === null ? null : Math.round(remainingRatio * 100);
  const hasQuota = account.quotaRemainingUsd != null || firstWindow !== null;
  const isReadOnlyDefault = account.previewOnly || account.mode === "provider-default";
  const modelCount = account.supportedModels?.length ?? 0;

  return (
    <tr className="nt-ep-child-row" data-account-row={account.accountId}>
      <td className={dimClass}>
        <div className="nt-cp-child-name">
          <span className="nt-ep-tree-branch" aria-hidden="true">
            {isLast ? "└─" : "├─"}
          </span>
          <button
            type="button"
            className="nt-cp-acc-btn"
            title={account.displayName}
            onClick={onInspect}
          >
            {account.displayName}
          </button>
          {pills.length > 0 ? (
            <span className="nt-cp-child-pills">
              {pills.map((pill) => (
                <span key={pill} className="nt-cp-pill nt-cp-pill--muted">
                  {pill}
                </span>
              ))}
            </span>
          ) : null}
        </div>
      </td>

      <td className={dimClass}>
        <div className="nt-cp-status-main nt-cp-status-main--child">
          <span className={statusClass} title={statusText}>
            <span className="nt-cp-status-dot" aria-hidden="true" />
            <span className="nt-ep-truncate">{statusText}</span>
          </span>
          <AvailabilityHeatmap
            cells={cells}
            scope="account"
            label={`${account.displayName} ${t("可用分格", "availability")}`}
            t={t}
          />
          <span className="nt-cp-rate-text">{rate}</span>

          {hasQuota ? (
            <span className="nt-cp-quota-chip" data-quota-scope="account">
              {account.quotaRemainingUsd != null ? (
                <span>≈${formatAggregateMoney(account.quotaRemainingUsd)}</span>
              ) : null}
              {firstWindow ? (
                <span
                  data-quota-window={firstWindow.key}
                  title={formatQuotaReset(firstWindow.resetAt, t)}
                  style={{ display: "inline-flex", alignItems: "center", gap: 5 }}
                >
                  <span>
                    {firstWindow.label} {quotaPct === null ? "—" : `${quotaPct}%`}
                  </span>
                  {quotaPct !== null ? (
                    <span className="nt-cp-quota-bar" aria-hidden="true">
                      <span style={{ width: `${quotaPct}%` }} />
                    </span>
                  ) : null}
                </span>
              ) : null}
            </span>
          ) : null}
        </div>
      </td>

      <td className={`nt-cp-num-cell ${dimClass}`.trim()}>
        {account.requestCount == null ? "—" : account.requestCount.toLocaleString("en-US")}
      </td>

      <td className={dimClass}>
        <button
          type="button"
          className="nt-ep-model-jump"
          aria-label={t(`查看 ${account.displayName} 模型调用`, `View ${account.displayName} model traffic`)}
          onClick={onInspectModels ?? onInspect}
        >
          <span>{modelCount}</span>
          <span aria-hidden="true" style={{ marginLeft: 3, opacity: 0.72 }}>
            ›
          </span>
        </button>
      </td>

      <td>
        <div className="nt-cp-child-actions">
          <Switch
            checked={account.enabled}
            aria-label={`${t("调度", "Dispatch")} ${account.displayName}`}
            disabled={editorLocked || isReadOnlyDefault || !account.dispatchEditable}
            onChange={(event) => onToggleDispatch(event.target.checked)}
          />
          <button
            type="button"
            className="u-row-btn"
            disabled={editorLocked || isReadOnlyDefault}
            aria-label={t(`编辑账号 ${account.displayName}`, `Edit account ${account.displayName}`)}
            onClick={onEdit}
          >
            {t("编辑", "Edit")}
          </button>
          <button
            type="button"
            className="u-row-btn"
            disabled={editorLocked || account.previewOnly}
            aria-label={t(`测试账号 ${account.displayName}`, `Test account ${account.displayName}`)}
            onClick={onProbe}
          >
            {t("测试", "Test")}
          </button>
          <button
            type="button"
            className="u-row-btn"
            disabled={editorLocked || isReadOnlyDefault}
            aria-label={t(`克隆账号 ${account.displayName}`, `Clone account ${account.displayName}`)}
            onClick={onDuplicate}
          >
            {t("克隆", "Clone")}
          </button>
          <button
            type="button"
            className="u-row-btn u-row-btn--danger"
            title={t("删除账号", "Delete account")}
            aria-label={t(`删除账号 ${account.displayName}`, `Delete account ${account.displayName}`)}
            disabled={editorLocked || isReadOnlyDefault}
            onClick={onRequestRemoval}
          >
            {t("删除", "Del")}
          </button>
        </div>
      </td>
    </tr>
  );
}
