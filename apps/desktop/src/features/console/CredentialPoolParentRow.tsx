import { Checkbox } from "@neuro/ui";
import { ChevronDown, ChevronRight } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { formatQuotaReset } from "./accountCardQuota";
import type {
  AccountsLedgerPilotAccount,
  AccountsLedgerPilotSection,
  TranslateFn,
} from "./accountsLedgerTypes";
import { AvailabilityHeatmap } from "./AvailabilityHeatmap";
import { recentAvailabilityWindows } from "./availabilityWindows";
import { CredentialPoolChildRow } from "./CredentialPoolChildRow";
import { PagerA } from "./OperationsPaginationBar";
import { ProviderBrandIcon } from "./ProviderBrandIcon";
import { providerAccessKind } from "./providerAccessKind";
import {
  buildProviderAvailabilityCells,
  buildProviderPoolSegments,
  formatAggregateMoney,
  formatAggregateRate,
} from "./providerCardMetrics";
import type { ProviderCardSnapshot } from "./providerCardSnapshot";
import { providerCardVisual } from "./providerCardVisual";

const CHILD_PAGE_SIZE = 10;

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
  onInspectAccountModels?(account: AccountsLedgerPilotAccount): void;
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
  const [childPage, setChildPage] = useState(1);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (renaming && inputRef.current) {
      inputRef.current.focus();
      inputRef.current.select();
    }
  }, [renaming]);

  useEffect(() => {
    setChildPage(1);
  }, [query, section.providerId]);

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
        ? t("特殊", "Special")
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
  const availDotState =
    allDisabled || totalAccounts === 0 ? "off" : availZero ? "err" : availWarn ? "warn" : "ok";
  const availDotColors = {
    off: "var(--u-muted, var(--n-muted, #64748b))",
    err: "var(--u-danger, var(--n-danger, #ef4444))",
    warn: "var(--u-warn, var(--n-warning, #f59e0b))",
    ok: "var(--u-ok, var(--n-success, #22c55e))",
  } as const;
  const renderDotBtn = (
    active: boolean, label: string, ariaLabel: string, title: string | undefined, onClick: () => void,
  ) => (
    <button
      type="button"
      className="u-dot-btn"
      data-active={active ? "true" : undefined}
      disabled={editorLocked}
      title={title}
      aria-label={ariaLabel}
      onClick={onClick}
    >
      <span className="u-dot-btn__dot" aria-hidden="true" />
      <span>{label}</span>
    </button>
  );
  const actionableCount = snapshot.actionableAccounts.length;
  const enabledActionableCount = snapshot.actionableAccounts.filter((account) => account.enabled).length;

  const slotCount = 8;
  const recentProviderCells = buildProviderAvailabilityCells(
    recentAvailabilityWindows(snapshot.successWindows),
  );
  const slotStates = Array.from({ length: slotCount }, (_, idx) => {
    const account = snapshot.accounts[idx];
    if (!account || !account.enabled) {
      return {
        cls: "",
        tip: account ? `${account.displayName}: ${t("停用", "Off")}` : t("空位", "Empty"),
      };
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

  const childPageCount = Math.max(1, Math.ceil(visibleAccounts.length / CHILD_PAGE_SIZE));
  const safeChildPage = Math.min(childPage, childPageCount);
  const pagedAccounts =
    visibleAccounts.length > CHILD_PAGE_SIZE
      ? visibleAccounts.slice(
          (safeChildPage - 1) * CHILD_PAGE_SIZE,
          safeChildPage * CHILD_PAGE_SIZE,
        )
      : visibleAccounts;

  const totalModels = snapshot.supportedModels.length;
  const hasSchedule = Boolean(scheduleMinutes && scheduleMinutes > 0);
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
          <div
            className="nt-cp-status-main nt-cp-status-main--parent nt-cp-status-main--clickable"
            onClick={onToggleExpand}
          >
            <span
              className="nt-cp-avail-count"
              data-zero={availZero ? "true" : undefined}
              data-warn={availWarn ? "true" : undefined}
              style={{ display: "inline-flex", alignItems: "center", gap: 5 }}
            >
              <span
                className="nt-cp-avail-dot"
                data-state={availDotState}
                aria-hidden="true"
                style={{ width: 6, height: 6, borderRadius: 999, flexShrink: 0, background: availDotColors[availDotState] }}
              />
              <span>
                {t(
                  `${snapshot.availablePoolCount}/${totalAccounts} 可用`,
                  `${snapshot.availablePoolCount}/${totalAccounts} active`,
                )}
              </span>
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
              cells={recentProviderCells}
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
        </td>

        <td className={`nt-cp-num-cell ${dimClass}`.trim()}>
          {snapshot.requestCount === null ? "—" : snapshot.requestCount.toLocaleString("en-US")}
        </td>

        <td className={dimClass}>
          <button
            type="button"
            className="nt-ep-model-jump"
            aria-label={t(
              `查看 ${section.providerLabel} 模型调用`,
              `View ${section.providerLabel} model traffic`,
            )}
            onClick={onInspectProviderModels}
          >
            {snapshot.availablePoolCount === 0 && totalModels > 0 ? (
              <span className="n-muted">0/{totalModels}</span>
            ) : (
              <span>{totalModels}</span>
            )}
            <span aria-hidden="true" style={{ marginLeft: 3, opacity: 0.72 }}>
              ›
            </span>
          </button>
        </td>

        <td>
          <div
            className="nt-cp-parent-actions"
            style={{ gridTemplateColumns: "32px 44px 52px 52px 44px 44px" }}
          >
            <Checkbox
              aria-label={t(
                `${section.providerLabel} 服务商调度`,
                `${section.providerLabel} provider dispatch`,
              )}
              checked={actionableCount > 0 && enabledActionableCount === actionableCount}
              indeterminate={enabledActionableCount > 0 && enabledActionableCount < actionableCount}
              disabled={editorLocked || actionableCount === 0}
              onChange={(event) => onToggleProviderDispatch(event.target.checked)}
            />
            <button
              type="button"
              className="u-row-btn"
              disabled={editorLocked}
              aria-label={t(`添加账号 · ${section.providerLabel}`, `Add account · ${section.providerLabel}`)}
              onClick={onAddAccount}
            >
              {t("添号", "Add")}
            </button>
            {renderDotBtn(
              mapCount > 0,
              t("映射", "Map"),
              t(`模型映射 · ${section.providerLabel}`, `Model mapping · ${section.providerLabel}`),
              mapCount > 0 ? `${mapCount}` : undefined,
              onOpenMapping,
            )}
            {renderDotBtn(
              hasSchedule,
              t("测试", "Test"),
              t(`测试 · ${section.providerLabel}`, `Test · ${section.providerLabel}`),
              hasSchedule ? `${scheduleMinutes}m` : undefined,
              onOpenTest,
            )}
            <button
              type="button"
              className="u-row-btn"
              aria-label={t(`服务商设置 · ${section.providerLabel}`, `Provider settings · ${section.providerLabel}`)}
              onClick={onOpenSettings}
            >
              {t("设置", "Set")}
            </button>
            <button
              type="button"
              className="u-row-btn u-row-btn--danger"
              title={t("删除服务商", "Delete provider")}
              aria-label={t(`删除服务商 ${section.providerLabel}`, `Delete provider ${section.providerLabel}`)}
              disabled={editorLocked}
              onClick={onRemoveProvider}
            >
              {t("删除", "Del")}
            </button>
          </div>
        </td>
      </tr>

      {expanded ? (
        visibleAccounts.length === 0 ? (
          <tr className="nt-ep-child-row">
            <td colSpan={4}>
              <div className="nt-cp-child-name">
                <span className="nt-ep-tree-branch" aria-hidden="true">
                  └─
                </span>
                <span className="n-muted">{t("尚未添加账号", "No accounts yet")}</span>
              </div>
            </td>
            <td>
              <button
                type="button"
                className="u-row-btn"
                aria-label={t("添加账号", "Add account")}
                disabled={editorLocked}
                onClick={onAddAccount}
              >
                {t("添号", "Add")}
              </button>
            </td>
          </tr>
        ) : (
          <>
            {pagedAccounts.map((account, index) => (
              <CredentialPoolChildRow
                key={`${account.providerId}:${account.accountId}`}
                account={account}
                isLast={index === pagedAccounts.length - 1 && childPageCount <= 1}
                editorLocked={editorLocked}
                t={t}
                onInspect={() => props.onInspectAccount(account)}
                onInspectModels={
                  props.onInspectAccountModels
                    ? () => props.onInspectAccountModels?.(account)
                    : undefined
                }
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
            ))}
            {childPageCount > 1 ? (
              <tr className="nt-ep-child-row nt-cp-subpager-row">
                <td colSpan={5}>
                  <div className="nt-cp-subpager">
                    <span className="nt-cp-subpager__summary">
                      <span className="nt-ep-tree-branch" aria-hidden="true">
                        └─
                      </span>
                      {t(
                        `账号 ${(safeChildPage - 1) * CHILD_PAGE_SIZE + 1}–${Math.min(
                          safeChildPage * CHILD_PAGE_SIZE,
                          visibleAccounts.length,
                        )} / ${visibleAccounts.length}`,
                        `Accounts ${(safeChildPage - 1) * CHILD_PAGE_SIZE + 1}–${Math.min(
                          safeChildPage * CHILD_PAGE_SIZE,
                          visibleAccounts.length,
                        )} / ${visibleAccounts.length}`,
                      )}
                    </span>
                    <PagerA
                      currentPage={safeChildPage}
                      pageCount={childPageCount}
                      onPageChange={setChildPage}
                      t={t}
                    />
                  </div>
                </td>
              </tr>
            ) : null}
          </>
        )
      ) : null}
    </>
  );
}
