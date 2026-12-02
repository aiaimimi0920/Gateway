import { Switch } from "@neuro/ui";
import { Trash2 } from "lucide-react";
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
  const statusClass = !account.enabled
    ? "nt-cp-status-tag nt-cp-status-tag--ok"
    : seg.invalid > 0
      ? "nt-cp-status-tag nt-cp-status-tag--err"
      : seg.rateLimited > 0
        ? "nt-cp-status-tag nt-cp-status-tag--warn"
        : "nt-cp-status-tag nt-cp-status-tag--ok";
  const statusText = !account.enabled
    ? t("停用", "Disabled")
    : seg.available > 0
      ? t("可用", "Active")
      : account.statusLabel || t("待检", "Pending");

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
            title={account.accountId}
            onClick={onInspect}
          >
            {account.displayName}
          </button>
          {account.libraryName ? (
            <span className="nt-cp-pill nt-cp-pill--muted">{account.libraryName}</span>
          ) : null}
          {account.logicalLabels[0] ? (
            <span className="nt-cp-pill nt-cp-pill--muted">{account.logicalLabels[0]}</span>
          ) : null}
        </div>
      </td>

      <td className={dimClass}>
        <div className="nt-cp-status-cell">
          <div className="nt-cp-status-main">
            <AvailabilityHeatmap
              cells={cells}
              scope="account"
              label={`${account.displayName} ${t("可用分格", "availability")}`}
              t={t}
            />
            <span className="nt-cp-rate-text">{rate}</span>
            <span className={statusClass}>{statusText}</span>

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

          <div className="nt-cp-row-tools">
            <button
              type="button"
              className="nt-mp-quiet-btn"
              disabled={editorLocked || isReadOnlyDefault}
              aria-label={t(`编辑账号 ${account.displayName}`, `Edit account ${account.displayName}`)}
              onClick={onEdit}
            >
              {t("编辑", "Edit")}
            </button>
            <button
              type="button"
              className="nt-mp-quiet-btn"
              disabled={editorLocked || account.previewOnly}
              aria-label={t(`测试账号 ${account.displayName}`, `Test account ${account.displayName}`)}
              onClick={onProbe}
            >
              {t("测试", "Test")}
            </button>
            <button
              type="button"
              className="nt-mp-quiet-btn"
              disabled={editorLocked || isReadOnlyDefault}
              aria-label={t(`克隆账号 ${account.displayName}`, `Clone account ${account.displayName}`)}
              onClick={onDuplicate}
            >
              {t("克隆", "Clone")}
            </button>
          </div>
        </div>
      </td>

      <td className={`nt-ep-col-right nt-cp-num-cell ${dimClass}`.trim()}>
        {account.requestCount == null ? "—" : account.requestCount.toLocaleString("en-US")}
      </td>

      <td className={`nt-ep-col-right ${dimClass}`.trim()}>
        <button
          type="button"
          className="nt-ep-model-jump"
          aria-label={t(`查看 ${account.displayName} 模型调用`, `View ${account.displayName} model traffic`)}
          onClick={onInspect}
        >
          {modelCount}
        </button>
      </td>

      <td className="nt-ep-col-right">
        <div className="nt-ep-row-actions">
          <Switch
            checked={account.enabled}
            aria-label={`${t("调度", "Dispatch")} ${account.displayName}`}
            disabled={editorLocked || isReadOnlyDefault || !account.dispatchEditable}
            onChange={(event) => onToggleDispatch(event.target.checked)}
          />
          <button
            type="button"
            className="nt-ep-icon-btn nt-ep-icon-btn--danger"
            title={t("删除账号", "Delete account")}
            aria-label={t(`删除账号 ${account.displayName}`, `Delete account ${account.displayName}`)}
            disabled={editorLocked || isReadOnlyDefault}
            onClick={onRequestRemoval}
          >
            <Trash2 size={13} aria-hidden="true" />
          </button>
        </div>
      </td>
    </tr>
  );
}
