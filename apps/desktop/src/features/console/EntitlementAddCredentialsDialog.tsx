import { useState } from "react";
import { Button, Dialog, SegmentedControl } from "@neuro/ui";
import { ChevronDown, ChevronRight, Search } from "lucide-react";
import type { AccountGroupDraftRow } from "./accountGroupDraft";
import type { EntitlementCredentialPool } from "./entitlementPoolViewModel";
import type { TranslateFn } from "./credentialGroupsWorkspaceTypes";

export type EntitlementAddCredentialsDialogProps = {
  open: boolean;
  t: TranslateFn;
  locked: boolean;
  groupDraft: AccountGroupDraftRow;
  credentialPools: readonly EntitlementCredentialPool[];
  totalPools: number;
  totalAccounts: number;
  onClose: () => void;
  onToggleWholePool: (providerIds: readonly string[], accountIds: readonly string[]) => void;
  onToggleSingleAccount: (
    providerIds: readonly string[],
    poolAccountIds: readonly string[],
    accountId: string,
  ) => void;
};

export function EntitlementAddCredentialsDialog({
  open,
  t,
  locked,
  groupDraft,
  credentialPools,
  totalPools,
  totalAccounts,
  onClose,
  onToggleWholePool,
  onToggleSingleAccount,
}: EntitlementAddCredentialsDialogProps) {
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<"all" | "selected">("all");
  const [expandedIds, setExpandedIds] = useState<Set<string>>(() => new Set());
  const normalizedQuery = query.trim().toLowerCase();

  const toggleExpand = (poolId: string) => {
    setExpandedIds((current) => {
      const next = new Set(current);
      if (next.has(poolId)) next.delete(poolId);
      else next.add(poolId);
      return next;
    });
  };

  const poolSelectedAccountIds = (pool: EntitlementCredentialPool) =>
    pool.accounts
      .filter(
        (acc) =>
          groupDraft.providerCredentialIds.includes(acc.accountId) ||
          (groupDraft.providerIds.includes(acc.providerId) &&
            !groupDraft.excludedCredentialIds.includes(acc.accountId)),
      )
      .map((acc) => acc.accountId);

  const selectedPoolCount = credentialPools.filter(
    (pool) => poolSelectedAccountIds(pool).length > 0,
  ).length;

  const filteredPools = credentialPools.filter((pool) => {
    if (scope === "selected" && poolSelectedAccountIds(pool).length === 0) {
      return false;
    }
    if (!normalizedQuery) return true;
    if (pool.label.toLowerCase().includes(normalizedQuery)) return true;
    return pool.accounts.some((acc) => acc.displayName.toLowerCase().includes(normalizedQuery));
  });

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
      title={t("添加凭据", "Add credentials")}
      closeLabel={t("关闭", "Close")}
      className="nt-ep-dialog u-modal--460"
    >
      <div style={{ display: "grid", gap: 10 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <div className="u-topbar-search" style={{ flex: 1, width: "auto" }}>
            <Search size={13} aria-hidden="true" />
            <input
              type="search"
              aria-label={t("搜索凭据池或账号", "Search credential pools or accounts")}
              placeholder={t("搜索凭据…", "Search credentials…")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          <SegmentedControl
            hideLabel
            name="entitlement-add-scope"
            label={t("筛选范围", "Scope")}
            value={scope}
            options={[
              { value: "all", label: `${t("全部", "All")} ${credentialPools.length}` },
              { value: "selected", label: `${t("已选", "Selected")} ${selectedPoolCount}` },
            ]}
            onValueChange={(next) => setScope(next as "all" | "selected")}
          />
        </div>

        <div className="u-track-list nt-ep-dialog-list">
          {filteredPools.length === 0 ? (
            <div className="nt-ep-empty n-muted">{t("无匹配项", "No matches")}</div>
          ) : (
            filteredPools.map((pool) => {
              const poolAccountIds = pool.accounts.map((a) => a.accountId);
              const isWhole =
                pool.providerIds.length > 0 &&
                pool.providerIds.every((pid) => groupDraft.providerIds.includes(pid)) &&
                !poolAccountIds.some((id) => groupDraft.excludedCredentialIds.includes(id));

              const selectedAccountIds = poolSelectedAccountIds(pool);
              const expanded = expandedIds.has(pool.poolId) || Boolean(normalizedQuery);
              const visibleAccounts =
                normalizedQuery && !pool.label.toLowerCase().includes(normalizedQuery)
                  ? pool.accounts.filter((acc) =>
                      acc.displayName.toLowerCase().includes(normalizedQuery),
                    )
                  : pool.accounts;

              return (
                <div key={pool.poolId} className="nt-ep-dialog-group">
                  <div className="u-track-item nt-ep-dialog-row">
                    <button
                      type="button"
                      className="nt-ep-expand-btn"
                      aria-expanded={expanded}
                      onClick={() => toggleExpand(pool.poolId)}
                    >
                      {expanded ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                      <span className="nt-ep-truncate">{pool.label}</span>
                      <span className="n-muted nt-directory-cell-num" style={{ fontWeight: 500 }}>
                        {selectedAccountIds.length > 0
                          ? `${selectedAccountIds.length}/${pool.accounts.length}`
                          : pool.accounts.length}
                      </span>
                    </button>
                    <button
                      type="button"
                      className="u-row-btn nt-ep-whole-btn"
                      aria-pressed={isWhole}
                      disabled={locked}
                      onClick={() => onToggleWholePool(pool.providerIds, poolAccountIds)}
                    >
                      {t("整池", "Pool")}
                    </button>
                  </div>

                  {expanded && visibleAccounts.length > 0 ? (
                    <div className="nt-ep-dialog-sublist">
                      {visibleAccounts.map((acc) => {
                        const checked = selectedAccountIds.includes(acc.accountId);
                        return (
                          <label key={acc.accountId} className="nt-ep-dialog-subrow">
                            <span style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}>
                              <input
                                type="checkbox"
                                checked={checked}
                                disabled={locked}
                                onChange={() =>
                                  onToggleSingleAccount(
                                    [acc.providerId],
                                    pool.accounts
                                      .filter((a) => a.providerId === acc.providerId)
                                      .map((a) => a.accountId),
                                    acc.accountId,
                                  )
                                }
                              />
                              <span className="nt-ep-truncate">{acc.displayName}</span>
                              {!acc.globalEnabled ? (
                                <span style={{ color: "var(--n-warning)", flexShrink: 0 }}>
                                  {t("源停用", "Source off")}
                                </span>
                              ) : null}
                            </span>
                            <span
                              className="n-muted nt-ep-truncate"
                              style={{ maxWidth: 140, fontFamily: "var(--nt-font-mono)" }}
                            >
                              {acc.supportedModels.slice(0, 2).join(", ")}
                            </span>
                          </label>
                        );
                      })}
                    </div>
                  ) : null}
                </div>
              );
            })
          )}
        </div>
      </div>

      <div className="u-modal-footer">
        <span className="n-muted nt-directory-cell-num">
          {t(`${totalPools}池 · ${totalAccounts}号`, `${totalPools}P · ${totalAccounts}A`)}
        </span>
        <Button compact variant="primary" className="u-btn-52" onClick={onClose}>
          {t("完成", "Done")}
        </Button>
      </div>
    </Dialog>
  );
}
