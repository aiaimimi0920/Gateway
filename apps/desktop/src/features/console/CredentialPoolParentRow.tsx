import { Switch } from "@neuro/ui";
import { ChevronDown, ChevronRight, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { formatQuotaReset } from "./accountCardQuota";
import type { AccountsLedgerPilotAccount, AccountsLedgerPilotSection, TranslateFn } from "./accountsLedgerTypes";
import { AvailabilityHeatmap } from "./AvailabilityHeatmap";
import { CredentialPoolChildRow } from "./CredentialPoolChildRow";
import { ProviderBrandIcon } from "./ProviderBrandIcon";
import { providerAccessKind } from "./providerAccessKind";
import { buildProviderPoolSegments, formatAggregateMoney, formatAggregateRate } from "./providerCardMetrics";
import type { ProviderCardSnapshot } from "./providerCardSnapshot";
import { providerCardVisual } from "./providerCardVisual";

export type CredentialPoolParentRowProps = {
  section: AccountsLedgerPilotSection;
  snapshot: ProviderCardSnapshot;
  expanded: boolean;
  query: string;
  editorLocked: boolean;
  mapCount: number;
  scheduleMinutes: number | null;
  canRename: boolean;
  t: TranslateFn;
  onToggleExpand(): void;
  onRenameProvider?(nextLabel: string): void;
  onAddAccount(): void;
  onOpenMapping(): void;
  onOpenTest(): void;
  onOpenSettings(): void;
  onInspectProviderModels(): void;
  onRemoveProvider(): void;
  onToggleProviderDispatch(checked: boolean): void;
  onInspectAccount(account: AccountsLedgerPilotAccount): void;
  onEditAccount(account: AccountsLedgerPilotAccount): void;
  onProbeAccount(account: AccountsLedgerPilotAccount): void;
  onDuplicateAccount(account: AccountsLedgerPilotAccount): void;
  onToggleAccountDispatch(providerId: string, accountId: string, checked: boolean): void;
  onRequestAccountRemoval(providerId: string, accountId: string, displayName: string): void;
};

export function CredentialPoolParentRow(props: CredentialPoolParentRowProps) {
  const {
    section,
    snapshot,
    expanded,
    query,
    editorLocked,
    mapCount,
    scheduleMinutes,
    canRename,
    t,
    onToggleExpand,
    onRenameProvider,
    onAddAccount,
    onOpenMapping,
    onOpenTest,
    onOpenSettings,
    onInspectProviderModels,
    onRemoveProvider,
    onToggleProviderDispatch,
  } = props;

  const [renaming, setRenaming] = useState(false);
  const [renameDraft, setRenameDraft] = useState(section.providerLabel);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (renaming && inputRef.current) {
      inputRef.current.focus();
      inputRef.current.select();
    }
  }, [renaming]);

  const visual = providerCardVisual({
    providerId: section.providerId,
    providerLabel: section.providerLabel,
    providerPreset: section.providerPreset,
    adapter: section.adapter,
    protocolProfile: section.protocolProfile,
  });

  const accessKind = providerAccessKind(section);
  const kindLabel =
    accessKind === "oauth"
      ? "OAuth"
      : accessKind === "web"
        ? t("网页", "Web")
        : accessKind === "custom"
          ? t("自定义", "Custom")
          : "API";
  const pillClass =
    accessKind === "oauth"
      ? "nt-cp-pill nt-cp-pill--oauth"
      : accessKind === "web"
        ? "nt-cp-pill nt-cp-pill--web"
        : "nt-cp-pill";

  const totalAccounts = snapshot.accounts.length;
  const allDisabled = totalAccounts > 0 && snapshot.accounts.every((account) => !account.enabled);
  const dimClass = allDisabled ? "nt-ep-dim" : "";
  const availZero = !allDisabled && totalAccounts > 0 && snapshot.availablePoolCount === 0;
  const availWarn =
    !availZero && (snapshot.poolSegments.rateLimited > 0 || snapshot.poolSegments.invalid > 0);
  const allActionableEnabled =
    snapshot.actionableAccounts.length > 0 &&
    snapshot.actionableAccounts.every((account) => account.enabled);

  const slotCount = Math.min(Math.max(totalAccounts, section.poolTargetSize || totalAccounts, 1), 8);
  const slotStates = Array.from({ length: slotCount }, (_, idx) => {
    const account = snapshot.accounts[idx];
    if (!account || !account.enabled) {
      return { cls: "", tip: account ? `${account.displayName}: ${t("停用", "Off")}` : t("空位", "Empty") };
    }
    const seg = buildProviderPoolSegments([account], 1);
    if (seg.available > 0) {
      return { cls: "nt-cp-pool-seg--ok", tip: `${account.displayName}: ${t("可用", "Active")}` };
    }
    if (seg.rateLimited > 0) {
      return { cls: "nt-cp-pool-seg--cooling", tip: `${account.displayName}: ${account.statusLabel}` };
    }
    if (seg.invalid > 0) {
      return { cls: "nt-cp-pool-seg--invalid", tip: `${account.displayName}: ${account.statusLabel}` };
    }
    return { cls: "", tip: `${account.displayName}: ${account.statusLabel}` };
  });

  const commitRename = () => {
    setRenaming(false);
    const trimmed = renameDraft.trim();
    if (trimmed && trimmed !== section.providerLabel) {
      onRenameProvider?.(trimmed);
    }
  };

  const normalizedQuery = query.trim().toLowerCase();
  const matchesParent =
    !normalizedQuery ||
    `${section.providerLabel} ${section.providerId} ${section.hostLabel ?? ""}`
      .toLowerCase()
      .includes(normalizedQuery);
  const visibleAccounts = matchesParent
    ? snapshot.accounts
    : snapshot.accounts.filter((account) =>
        `${account.displayName} ${account.accountId} ${account.statusLabel}`
          .toLowerCase()
          .includes(normalizedQuery),
      );

  const totalModels = snapshot.supportedModels.length;
  const testButtonLabel =
    scheduleMinutes && scheduleMinutes > 0
      ? t(`测试(${scheduleMinutes}m)`, `Test(${scheduleMinutes}m)`)
      : t("测试", "Test");
  const firstQuota = snapshot.quotaWindows[0] ?? null;
  const firstQuotaPct =
    firstQuota && firstQuota.remainingRatio !== null
      ? Math.round(firstQuota.remainingRatio * 100)
      : null;

  return (
    <>
      <tr className="nt-ep-parent-row" data-provider-row={section.providerId}>
        <td className={dimClass}>
          {renaming ? (
            <input
              ref={inputRef}
              className="nt-cp-rename-input"
              aria-label={t(`重命名 ${section.providerLabel}`, `Rename ${section.providerLabel}`)}
              value={renameDraft}
              onChange={(event) => setRenameDraft(event.currentTarget.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  commitRename();
                } else if (event.key === "Escape") {
                  event.preventDefault();
                  setRenaming(false);
                }
              }}
              onBlur={commitRename}
            />
          ) : (
            <button
              type="button"
              className="nt-cp-expand-btn"
              aria-expanded={expanded}
              title={section.hostLabel ?? section.providerId}
              onClick={onToggleExpand}
              onDoubleClick={(event) => {
                if (!editorLocked && canRename && onRenameProvider) {
                  event.stopPropagation();
                  setRenameDraft(section.providerLabel);
                  setRenaming(true);
                }
              }}
            >
              {expanded ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
              <ProviderBrandIcon size="sm" iconKey={visual.iconKey} fallback={visual.iconLabel} />
              <span className="nt-cp-title">{section.providerLabel}</span>
              <span className={pillClass}>{kindLabel}</span>
            </button>
          )}
        </td>

        <td className={dimClass}>
          <div className="nt-cp-status-cell">
            <div
              className="nt-cp-status-main nt-cp-status-main--clickable"
              onClick={onToggleExpand}
            >
              <span
                className="nt-cp-avail-count"
                data-zero={availZero ? "true" : undefined}
                data-warn={availWarn ? "true" : undefined}
              >
                {t(
                  `${snapshot.availablePoolCount}/${totalAccounts} 可用`,
                  `${snapshot.availablePoolCount}/${totalAccounts} active`,
                )}
              </span>

              <span className="nt-cp-pool-segments" aria-hidden="true">
                {slotStates.map((slot, index) => (
                  <span
                    key={index}
                    className={`nt-cp-pool-seg ${slot.cls}`.trim()}
                    title={slot.tip}
                  />
                ))}
              </span>

              <AvailabilityHeatmap
                cells={snapshot.availabilityCells}
                scope="provider"
                label={`${section.providerLabel} ${t("可用分格", "availability")}`}
                t={t}
              />

              <span className="nt-cp-rate-text">{formatAggregateRate(snapshot.successRate)}</span>

              {snapshot.quotaRemainingUsd !== null || firstQuota ? (
                <span className="nt-cp-quota-chip" data-quota-scope="provider">
                  {snapshot.quotaRemainingUsd !== null ? (
                    <span>≈${formatAggregateMoney(snapshot.quotaRemainingUsd)}</span>
                  ) : null}
                  {firstQuota ? (
                    <span title={formatQuotaReset(firstQuota.resetAt, t)}>
                      {firstQuota.label} {firstQuotaPct === null ? "—" : `${firstQuotaPct}%`}
                    </span>
                  ) : null}
                </span>
              ) : null}
            </div>

            <div className="nt-cp-row-tools" data-expanded={expanded ? "true" : undefined}>
              <button
                type="button"
                className="nt-mp-quiet-btn"
                disabled={editorLocked}
                aria-label={t(`添加账号 · ${section.providerLabel}`, `Add account · ${section.providerLabel}`)}
                onClick={onAddAccount}
              >
                {t("+ 账号", "+ Account")}
              </button>
              <button
                type="button"
                className="nt-mp-quiet-btn"
                disabled={editorLocked}
                aria-label={t(`模型映射 · ${section.providerLabel}`, `Model mapping · ${section.providerLabel}`)}
                onClick={onOpenMapping}
              >
                {mapCount > 0 ? t(`映射(${mapCount})`, `Map(${mapCount})`) : t("映射", "Map")}
              </button>
              <button
                type="button"
                className="nt-mp-quiet-btn"
                disabled={editorLocked}
                aria-label={t(`测试 · ${section.providerLabel}`, `Test · ${section.providerLabel}`)}
                onClick={onOpenTest}
              >
                {testButtonLabel}
              </button>
              <button
                type="button"
                className="nt-mp-quiet-btn"
                aria-label={t(`服务商设置 · ${section.providerLabel}`, `Provider settings · ${section.providerLabel}`)}
                onClick={onOpenSettings}
              >
                {t("设置", "Settings")}
              </button>
            </div>
          </div>
        </td>

        <td className={`nt-ep-col-right nt-cp-num-cell ${dimClass}`.trim()}>
          {snapshot.requestCount === null ? "—" : snapshot.requestCount.toLocaleString("en-US")}
        </td>

        <td className={`nt-ep-col-right ${dimClass}`.trim()}>
          <button
            type="button"
            className="nt-ep-model-jump"
            aria-label={t(`查看 ${section.providerLabel} 模型调用`, `View ${section.providerLabel} model traffic`)}
            onClick={onInspectProviderModels}
          >
            {snapshot.availablePoolCount === 0 && totalModels > 0 ? (
              <span className="n-muted">0/{totalModels}</span>
            ) : (
              totalModels
            )}
          </button>
        </td>

        <td className="nt-ep-col-right">
          <div className="nt-ep-row-actions">
            <Switch
              aria-label={t(`${section.providerLabel} 服务商调度`, `${section.providerLabel} provider dispatch`)}
              checked={allActionableEnabled}
              disabled={editorLocked || snapshot.actionableAccounts.length === 0}
              onChange={(event) => onToggleProviderDispatch(event.target.checked)}
            />
            <button
              type="button"
              className="nt-ep-icon-btn nt-ep-icon-btn--danger"
              title={t("删除服务商", "Delete provider")}
              aria-label={t(`删除服务商 ${section.providerLabel}`, `Delete provider ${section.providerLabel}`)}
              disabled={editorLocked}
              onClick={onRemoveProvider}
            >
              <Trash2 size={13} aria-hidden="true" />
            </button>
          </div>
        </td>
      </tr>

      {expanded ? (
        visibleAccounts.length === 0 ? (
          <tr className="nt-ep-child-row">
            <td colSpan={5}>
              <div className="nt-cp-status-cell">
                <div className="nt-cp-child-name">
                  <span className="nt-ep-tree-branch" aria-hidden="true">
                    └─
                  </span>
                  <span className="n-muted">{t("尚未添加账号", "No accounts yet")}</span>
                </div>
                <button
                  type="button"
                  className="nt-mp-quiet-btn"
                  disabled={editorLocked}
                  onClick={onAddAccount}
                >
                  {t("添加账号", "Add account")}
                </button>
              </div>
            </td>
          </tr>
        ) : (
          visibleAccounts.map((account, index) => (
            <CredentialPoolChildRow
              key={`${account.providerId}:${account.accountId}`}
              account={account}
              isLast={index === visibleAccounts.length - 1}
              editorLocked={editorLocked}
              t={t}
              onInspect={() => props.onInspectAccount(account)}
              onEdit={() => props.onEditAccount(account)}
              onProbe={() => props.onProbeAccount(account)}
              onDuplicate={() => props.onDuplicateAccount(account)}
              onToggleDispatch={(checked) =>
                props.onToggleAccountDispatch(account.providerId, account.accountId, checked)
              }
              onRequestRemoval={() =>
                props.onRequestAccountRemoval(
                  account.providerId,
                  account.accountId,
                  account.displayName,
                )
              }
            />
          ))
        )
      ) : null}
    </>
  );
}
