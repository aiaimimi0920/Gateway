import { Fragment } from "react";
import { Button, Switch } from "@neuro/ui";
import { ChevronDown, ChevronRight, Trash2 } from "lucide-react";
import { ProviderBrandIcon } from "./ProviderBrandIcon";
import { providerCardVisual } from "./providerCardVisual";
import type { EntitlementResolvedBinding } from "./entitlementPoolViewModel";
import type { TranslateFn } from "./credentialGroupsWorkspaceTypes";

export type EntitlementResourcesTableProps = {
  t: TranslateFn;
  bindings: readonly EntitlementResolvedBinding[];
  query: string;
  expandedPoolIds: ReadonlySet<string>;
  locked: boolean;
  onToggleExpand: (poolId: string) => void;
  onOpenAdd: () => void;
  onJumpToModels: (poolLabel: string) => void;
  onTogglePoolEnabled: (providerIds: readonly string[], enabled: boolean) => void;
  onRemovePool: (providerIds: readonly string[], accountIds: readonly string[]) => void;
  onToggleAccountEnabled: (accountId: string, enabled: boolean) => void;
  onRemoveAccount: (
    providerIds: readonly string[],
    poolAccountIds: readonly string[],
    accountId: string,
  ) => void;
};

export function EntitlementResourcesTable({
  t,
  bindings,
  query,
  expandedPoolIds,
  locked,
  onToggleExpand,
  onOpenAdd,
  onJumpToModels,
  onTogglePoolEnabled,
  onRemovePool,
  onToggleAccountEnabled,
  onRemoveAccount,
}: EntitlementResourcesTableProps) {
  const normalizedQuery = query.trim().toLowerCase();
  const filtered = bindings.filter((b) => {
    if (!normalizedQuery) return true;
    if (b.pool.label.toLowerCase().includes(normalizedQuery)) return true;
    return b.rows.some((r) =>
      `${r.displayName} ${r.supportedModels.join(" ")}`.toLowerCase().includes(normalizedQuery),
    );
  });

  if (filtered.length === 0) {
    return (
      <div className="nt-ep-empty">
        <p className="n-muted">
          {normalizedQuery ? t("无匹配项", "No matches") : t("暂无凭据", "No credentials")}
        </p>
        {!normalizedQuery ? (
          <Button compact variant="primary" disabled={locked} onClick={onOpenAdd}>
            {t("+ 添加", "+ Add")}
          </Button>
        ) : null}
      </div>
    );
  }

  return (
    <table className="nt-ep-table" aria-label={t("凭据列表", "Credentials")}>
      <colgroup>
        <col style={{ width: "42%" }} />
        <col style={{ width: "22%" }} />
        <col style={{ width: "22%" }} />
        <col style={{ width: "14%" }} />
      </colgroup>
      <thead>
        <tr>
          <th scope="col">{t("凭据", "Credential")}</th>
          <th scope="col">{t("状态", "Status")}</th>
          <th scope="col">{t("模型", "Models")}</th>
          <th scope="col" className="nt-ep-col-right">
            {t("操作", "Actions")}
          </th>
        </tr>
      </thead>
      <tbody>
        {filtered.map((b) => {
          const expanded = expandedPoolIds.has(b.pool.poolId) || Boolean(normalizedQuery);
          const dimParent = !b.enabledInPool ? "nt-ep-dim" : "";
          const poolAccountIds = b.pool.accounts.map((a) => a.accountId);
          const visibleRows =
            normalizedQuery && !b.pool.label.toLowerCase().includes(normalizedQuery)
              ? b.rows.filter((r) =>
                  `${r.displayName} ${r.supportedModels.join(" ")}`
                    .toLowerCase()
                    .includes(normalizedQuery),
                )
              : b.rows;

          const visual = providerCardVisual({
            providerId: b.pool.providerIds[0] ?? b.pool.poolId,
            providerLabel: b.pool.label,
            providerPreset: null,
          });

          return (
            <Fragment key={b.pool.poolId}>
              <tr className="nt-ep-parent-row">
                <td className={dimParent}>
                  <button
                    type="button"
                    className="nt-ep-expand-btn"
                    aria-expanded={expanded}
                    onClick={() => onToggleExpand(b.pool.poolId)}
                  >
                    {expanded ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                    <ProviderBrandIcon size="sm" iconKey={visual.iconKey} fallback={visual.iconLabel} />
                    <span className="nt-ep-truncate" title={b.pool.label}>
                      {b.pool.label}
                    </span>
                    {b.mode === "whole" ? (
                      <span className="nt-ep-mode-pill">{t("整池", "Pool")}</span>
                    ) : null}
                  </button>
                </td>
                <td className={dimParent}>
                  {!b.enabledInPool ? (
                    <span className="n-muted">{t("已停用", "Disabled")}</span>
                  ) : b.activeCount < b.totalCount ? (
                    <span className="nt-directory-cell-num">
                      {t(`${b.activeCount}/${b.totalCount} 可用`, `${b.activeCount}/${b.totalCount} active`)}
                    </span>
                  ) : (
                    <span className="nt-directory-cell-num">
                      {t(`${b.totalCount}号可用`, `${b.totalCount} active`)}
                    </span>
                  )}
                </td>
                <td className={dimParent}>
                  {b.activeModelCount > 0 ? (
                    <button
                      type="button"
                      className="nt-ep-model-jump"
                      onClick={() => onJumpToModels(b.pool.label)}
                    >
                      {b.activeModelCount}
                    </button>
                  ) : (
                    <span className="n-muted nt-directory-cell-num">
                      0/{b.allModelCount}
                    </span>
                  )}
                </td>
                <td className="nt-ep-col-right">
                  <div className="nt-ep-row-actions">
                    <Switch
                      aria-label={t(`${b.pool.label} 池状态`, `${b.pool.label} enabled`)}
                      checked={b.enabledInPool}
                      disabled={locked}
                      onChange={(e) => onTogglePoolEnabled(b.pool.providerIds, e.target.checked)}
                    />
                    <button
                      type="button"
                      className="nt-ep-icon-btn nt-ep-icon-btn--danger"
                      title={t("删除", "Delete")}
                      aria-label={t(`删除 ${b.pool.label}`, `Delete ${b.pool.label}`)}
                      disabled={locked}
                      onClick={() => onRemovePool(b.pool.providerIds, poolAccountIds)}
                    >
                      <Trash2 size={13} aria-hidden="true" />
                    </button>
                  </div>
                </td>
              </tr>

              {expanded &&
                visibleRows.map((acc, idx) => {
                  const isLast = idx === visibleRows.length - 1;
                  const dimChild = !acc.effectiveActive ? "nt-ep-dim" : "";
                  const modelsText = acc.supportedModels.join(", ");
                  return (
                    <tr key={acc.accountId} className="nt-ep-child-row">
                      <td className={dimChild}>
                        <div className="nt-ep-child-name">
                          <span className="nt-ep-tree-branch" aria-hidden="true">
                            {isLast ? "└─" : "├─"}
                          </span>
                          <span className="nt-ep-truncate" title={acc.displayName}>
                            {acc.displayName}
                          </span>
                        </div>
                      </td>
                      <td className={dimChild}>
                        {!acc.globalEnabled ? (
                          <span style={{ color: "var(--n-signal)" }}>{t("源停用", "Source off")}</span>
                        ) : !b.enabledInPool || !acc.enabledInPool ? (
                          <span className="n-muted">{t("已停用", "Disabled")}</span>
                        ) : (
                          <span style={{ color: "var(--n-success)" }}>{t("可用", "Active")}</span>
                        )}
                      </td>
                      <td className={dimChild}>
                        <span
                          className="nt-ep-truncate"
                          style={{ display: "block", fontFamily: "var(--nt-font-mono)", color: "var(--n-muted)" }}
                          title={modelsText}
                        >
                          {modelsText || "—"}
                        </span>
                      </td>
                      <td className="nt-ep-col-right">
                        <div className="nt-ep-row-actions">
                          <Switch
                            aria-label={t(`${acc.displayName} 状态`, `${acc.displayName} enabled`)}
                            checked={acc.enabledInPool}
                            disabled={locked || !acc.globalEnabled}
                            onChange={(e) => onToggleAccountEnabled(acc.accountId, e.target.checked)}
                          />
                          <button
                            type="button"
                            className="nt-ep-icon-btn nt-ep-icon-btn--danger"
                            title={t("删除", "Delete")}
                            aria-label={t(`删除 ${acc.displayName}`, `Delete ${acc.displayName}`)}
                            disabled={locked}
                            onClick={() =>
                              onRemoveAccount([acc.providerId], b.pool.accounts.filter((a) => a.providerId === acc.providerId).map((a) => a.accountId), acc.accountId)
                            }
                          >
                            <Trash2 size={13} aria-hidden="true" />
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
            </Fragment>
          );
        })}
      </tbody>
    </table>
  );
}
