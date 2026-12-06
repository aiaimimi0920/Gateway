import { useState } from "react";
import { Button, Dialog, Switch } from "@neuro/ui";
import { ChevronDown, ChevronRight } from "lucide-react";
import type { AccountGroupDraftRow } from "./accountGroupDraft";
import type { EntitlementResolvedBinding } from "./entitlementPoolViewModel";
import type { TranslateFn } from "./credentialGroupsWorkspaceTypes";

export type EntitlementModelRuleDialogProps = {
  model: string | null;
  t: TranslateFn;
  locked: boolean;
  groupDraft: AccountGroupDraftRow;
  bindings: readonly EntitlementResolvedBinding[];
  onClose: () => void;
  onUpdateRule: (
    model: string,
    patch: { toggleProviderIds?: readonly string[]; toggleAccountId?: string; reset?: boolean },
  ) => void;
};

export function EntitlementModelRuleDialog({
  model,
  t,
  locked,
  groupDraft,
  bindings,
  onClose,
  onUpdateRule,
}: EntitlementModelRuleDialogProps) {
  const [collapsedIds, setCollapsedIds] = useState<Set<string>>(() => new Set());
  if (!model) return null;

  const rule = groupDraft.modelRules[model] ?? {
    disabledProviderIds: [],
    disabledCredentialIds: [],
  };
  const hasCustom =
    rule.disabledProviderIds.length > 0 || rule.disabledCredentialIds.length > 0;

  const groups = bindings
    .map((b) => ({
      pool: b.pool,
      enabledInPool: b.enabledInPool,
      accounts: b.rows.filter((r) => r.supportedModels.includes(model)),
    }))
    .filter((g) => g.accounts.length > 0);

  let activeAccounts = 0;
  let totalAccounts = 0;
  for (const g of groups) {
    totalAccounts += g.accounts.length;
    const poolAllowedForModel = !g.pool.providerIds.every((pid) =>
      rule.disabledProviderIds.includes(pid),
    );
    const hitting = g.accounts.filter(
      (acc) =>
        g.enabledInPool &&
        poolAllowedForModel &&
        acc.effectiveActive &&
        !rule.disabledCredentialIds.includes(acc.accountId),
    ).length;
    activeAccounts += hitting;
  }

  const toggleCollapse = (poolId: string) => {
    setCollapsedIds((current) => {
      const next = new Set(current);
      if (next.has(poolId)) next.delete(poolId);
      else next.add(poolId);
      return next;
    });
  };

  return (
    <Dialog
      open={Boolean(model)}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
      title={`${t("模型过滤", "Model filter")} · ${model}`}
      closeLabel={t("关闭", "Close")}
      className="nt-ep-dialog nt-ep-dialog--rule u-modal--440"
    >
      <div className="u-modal-head-right">
        <span className="n-muted" style={{ fontFamily: "var(--nt-font-mono)", fontSize: 12 }}>
          {activeAccounts}/{totalAccounts}
        </span>
      </div>

      <div className="u-track-list nt-ep-dialog-list">
        {groups.map((g) => {
          const expanded = !collapsedIds.has(g.pool.poolId);
          const poolModelEnabled = !g.pool.providerIds.every((pid) =>
            rule.disabledProviderIds.includes(pid),
          );
          const poolEffective = g.enabledInPool && poolModelEnabled;
          const poolActiveAccs = g.accounts.filter(
            (acc) =>
              poolEffective &&
              acc.effectiveActive &&
              !rule.disabledCredentialIds.includes(acc.accountId),
          ).length;

          return (
            <div key={g.pool.poolId} className="nt-ep-dialog-group">
              <div className="u-track-item nt-ep-dialog-row">
                <button
                  type="button"
                  className={`nt-ep-expand-btn${!poolEffective ? " nt-ep-dim" : ""}`}
                  aria-expanded={expanded}
                  onClick={() => toggleCollapse(g.pool.poolId)}
                >
                  {expanded ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                  <span className="nt-ep-truncate">{g.pool.label}</span>
                  <span
                    className="n-muted nt-directory-cell-num"
                    style={{ fontFamily: "var(--nt-font-mono)", fontWeight: 400 }}
                  >
                    {poolActiveAccs}/{g.accounts.length}
                  </span>
                </button>
                <Switch
                  aria-label={t(`${g.pool.label} 模型状态`, `${g.pool.label} model enabled`)}
                  checked={poolModelEnabled}
                  disabled={locked || !g.enabledInPool}
                  onChange={() =>
                    onUpdateRule(model, { toggleProviderIds: g.pool.providerIds })
                  }
                />
              </div>

              {expanded ? (
                <div className="nt-ep-dialog-sublist">
                  {g.accounts.map((acc, idx) => {
                    const isLast = idx === g.accounts.length - 1;
                    const accModelEnabled = !rule.disabledCredentialIds.includes(acc.accountId);
                    const baseOk = g.enabledInPool && acc.effectiveActive;
                    const hitting = baseOk && poolModelEnabled && accModelEnabled;
                    const dimAcc = !hitting ? "nt-ep-dim" : "";

                    return (
                      <div key={acc.accountId} className="nt-ep-dialog-subrow">
                        <div
                          className={dimAcc}
                          style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}
                        >
                          <span className="nt-ep-tree-branch" aria-hidden="true">
                            {isLast ? "└─" : "├─"}
                          </span>
                          <span className="nt-ep-truncate">{acc.displayName}</span>
                        </div>
                        <Switch
                          aria-label={t(
                            `${acc.displayName} 模型状态`,
                            `${acc.displayName} model enabled`,
                          )}
                          checked={accModelEnabled}
                          disabled={locked || !baseOk || !poolModelEnabled}
                          onChange={() =>
                            onUpdateRule(model, { toggleAccountId: acc.accountId })
                          }
                        />
                      </div>
                    );
                  })}
                </div>
              ) : null}
            </div>
          );
        })}
      </div>

      <div className="u-modal-footer">
        <Button
          compact
          className="u-btn-52"
          disabled={locked || !hasCustom}
          onClick={() => onUpdateRule(model, { reset: true })}
        >
          {t("重置", "Reset")}
        </Button>
        <Button compact variant="primary" className="u-btn-52" onClick={onClose}>
          {t("完成", "Done")}
        </Button>
      </div>
    </Dialog>
  );
}
