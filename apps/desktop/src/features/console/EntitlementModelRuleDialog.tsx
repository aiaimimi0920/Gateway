import { Fragment, useState } from "react";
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

  let activePools = 0;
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
    if (hitting > 0) activePools += 1;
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
      title={`${model} · ${t(`${activePools}/${groups.length}池 ${activeAccounts}/${totalAccounts}号`, `${activePools}/${groups.length} pools · ${activeAccounts}/${totalAccounts} accounts`)}`}
      closeLabel={t("关闭", "Close")}
      className="nt-ep-dialog"
    >
      <div style={{ display: "grid", gap: 12 }}>
        <div className="nt-ep-dialog-list">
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
              <Fragment key={g.pool.poolId}>
                <div className="nt-ep-dialog-row">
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
                      {t(`${poolActiveAccs}/${g.accounts.length}号`, `${poolActiveAccs}/${g.accounts.length}`)}
                    </span>
                  </button>
                  <div className="nt-ep-row-actions">
                    {!g.enabledInPool ? (
                      <span className="n-muted">{t("池停用", "Pool off")}</span>
                    ) : null}
                    <Switch
                      aria-label={t(`${g.pool.label} 模型状态`, `${g.pool.label} model enabled`)}
                      checked={poolModelEnabled}
                      disabled={locked || !g.enabledInPool}
                      onChange={() =>
                        onUpdateRule(model, { toggleProviderIds: g.pool.providerIds })
                      }
                    />
                  </div>
                </div>

                {expanded ? (
                  <div className="nt-ep-dialog-sublist">
                    {g.accounts.map((acc, idx) => {
                      const isLast = idx === g.accounts.length - 1;
                      const accModelEnabled = !rule.disabledCredentialIds.includes(acc.accountId);
                      const baseOk = g.enabledInPool && acc.effectiveActive;
                      const hitting = baseOk && poolModelEnabled && accModelEnabled;
                      const dimAcc = !hitting ? "nt-ep-dim" : "";

                      const stateNode = !acc.globalEnabled ? (
                        <span style={{ color: "var(--n-signal)" }}>{t("源停用", "Source off")}</span>
                      ) : !g.enabledInPool || !acc.enabledInPool ? (
                        <span className="n-muted">{t("池停用", "Pool off")}</span>
                      ) : !poolModelEnabled || !accModelEnabled ? (
                        <span className="n-muted">{t("已停用", "Disabled")}</span>
                      ) : (
                        <span style={{ color: "var(--n-success)" }}>{t("可用", "Active")}</span>
                      );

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
                          <div className="nt-ep-row-actions">
                            <span className={dimAcc}>{stateNode}</span>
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
                        </div>
                      );
                    })}
                  </div>
                ) : null}
              </Fragment>
            );
          })}
        </div>

        <div className="n-dialog-actions" style={{ justifyContent: "space-between", alignItems: "center" }}>
          {hasCustom ? (
            <Button
              compact
              variant="quiet"
              disabled={locked}
              onClick={() => onUpdateRule(model, { reset: true })}
            >
              {t("重置规则", "Reset")}
            </Button>
          ) : (
            <span className="n-muted">{t("未设单独排除", "No overrides")}</span>
          )}
          <Button variant="primary" onClick={onClose}>
            {t("完成", "Done")}
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
