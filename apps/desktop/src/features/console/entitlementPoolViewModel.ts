import type { AccountsLedgerPilotSection } from "./accountsLedgerTypes";
import { createAccountGroupDraftRow, type AccountGroupDraftRow } from "./accountGroupDraft";
import type { RouteAccountCatalog } from "./accountCatalogTypes";
import type {
  CredentialGroupDirectoryItem,
  GroupMemberCandidate,
} from "./accountManagementViewModel";

export type EntitlementCredentialPoolAccount = {
  accountId: string;
  providerId: string;
  displayName: string;
  globalEnabled: boolean;
  supportedModels: string[];
};

export type EntitlementCredentialPool = {
  poolId: string;
  label: string;
  providerIds: string[];
  accounts: EntitlementCredentialPoolAccount[];
};

export type EntitlementResolvedAccountRow = EntitlementCredentialPoolAccount & {
  enabledInPool: boolean;
  effectiveActive: boolean;
};

export type EntitlementResolvedBinding = {
  pool: EntitlementCredentialPool;
  mode: "whole" | "accounts";
  enabledInPool: boolean;
  rows: EntitlementResolvedAccountRow[];
  activeCount: number;
  totalCount: number;
  activeModelCount: number;
  allModelCount: number;
};

export type EntitlementModelSource = {
  poolId: string;
  poolName: string;
  providerIds: string[];
  activeCount: number;
  totalCount: number;
};

export type EntitlementModelRow = {
  model: string;
  modelEnabled: boolean;
  hasOverride: boolean;
  callable: boolean;
  activeAccountCount: number;
  totalAccountCount: number;
  sources: EntitlementModelSource[];
};

export type EntitlementPoolDetails = {
  rowId: string;
  groupId: string;
  name: string;
  billingMultiplier: string;
  enabled: boolean;
  isDefault: boolean;
  bindings: EntitlementResolvedBinding[];
  totalPools: number;
  totalAccounts: number;
  activeAccounts: number;
  models: EntitlementModelRow[];
  activeModelCount: number;
};

export function fallbackPoolsFromLegacyProps(
  groups: readonly CredentialGroupDirectoryItem[],
  selectedGroup: { id: string; providerCredentialIds: string[] } | null,
  selectedGroupMembers: readonly GroupMemberCandidate[],
  memberCandidates: readonly GroupMemberCandidate[],
): {
  rows: AccountGroupDraftRow[];
  credentialPools: EntitlementCredentialPool[];
} {
  const modelsByAccountId = new Map<string, Set<string>>();
  for (const g of groups) {
    for (const scope of g.modelScopes) {
      for (const m of scope.members) {
        let set = modelsByAccountId.get(m.accountId);
        if (!set) {
          set = new Set();
          modelsByAccountId.set(m.accountId, set);
        }
        set.add(scope.model);
      }
    }
  }

  const seenAccounts = new Set<string>();
  const byProvider = new Map<string, EntitlementCredentialPool>();
  for (const candidate of [...memberCandidates, ...selectedGroupMembers]) {
    if (seenAccounts.has(candidate.accountId)) continue;
    seenAccounts.add(candidate.accountId);
    let pool = byProvider.get(candidate.providerId);
    if (!pool) {
      pool = {
        poolId: candidate.providerId,
        label: candidate.providerLabel,
        providerIds: [candidate.providerId],
        accounts: [],
      };
      byProvider.set(candidate.providerId, pool);
    }
    pool.accounts.push({
      accountId: candidate.accountId,
      providerId: candidate.providerId,
      displayName: candidate.displayName,
      globalEnabled: candidate.enabled,
      supportedModels: [...(modelsByAccountId.get(candidate.accountId) ?? [])],
    });
  }

  const rows = groups.map((g) => {
    const selectedIds =
      selectedGroup && selectedGroup.id === g.rowId
        ? selectedGroup.providerCredentialIds.length > 0
          ? selectedGroup.providerCredentialIds
          : selectedGroupMembers.map((m) => m.accountId)
        : [];
    return {
      ...createAccountGroupDraftRow({
        groupId: g.groupId,
        name: g.name,
        description: g.description,
        billingMultiplier: g.billingMultiplier,
        enabled: g.enabled,
        notes: g.notes,
        providerCredentialIds: selectedIds,
      }),
      id: g.rowId,
    };
  });

  return { rows, credentialPools: [...byProvider.values()] };
}

export function buildEntitlementCredentialPools(
  sections?: readonly AccountsLedgerPilotSection[],
  catalog?: RouteAccountCatalog,
): EntitlementCredentialPool[] {
  if (sections && sections.length > 0) {
    return sections.map((section) => {
      const seen = new Set<string>();
      const accounts: EntitlementCredentialPoolAccount[] = [];
      for (const acc of [
        ...section.directAccounts,
        ...section.identityCategories.flatMap((cat) => cat.accounts),
      ]) {
        if (seen.has(acc.accountId)) continue;
        seen.add(acc.accountId);
        accounts.push({
          accountId: acc.accountId,
          providerId: acc.providerId,
          displayName: acc.displayName,
          globalEnabled: acc.enabled,
          supportedModels: [...new Set(acc.supportedModels ?? [])],
        });
      }
      return {
        poolId: section.providerId,
        label: section.providerLabel,
        providerIds: section.providerIds.length > 0 ? [...section.providerIds] : [section.providerId],
        accounts,
      };
    });
  }

  if (!catalog) return [];
  const byProvider = new Map<string, EntitlementCredentialPool>();
  for (const acc of catalog.accounts) {
    let entry = byProvider.get(acc.providerId);
    if (!entry) {
      entry = {
        poolId: acc.providerId,
        label: acc.providerLabel,
        providerIds: [acc.providerId],
        accounts: [],
      };
      byProvider.set(acc.providerId, entry);
    }
    entry.accounts.push({
      accountId: acc.id,
      providerId: acc.providerId,
      displayName: acc.displayName,
      globalEnabled: acc.enabled,
      supportedModels: [...new Set(acc.supportedModels)],
    });
  }
  return [...byProvider.values()];
}

export function buildAllEntitlementPoolDetails(
  draftRows: readonly AccountGroupDraftRow[],
  credentialPools: readonly EntitlementCredentialPool[],
): EntitlementPoolDetails[] {
  const assignedCustomAccountIds = new Set<string>();
  for (const row of draftRows) {
    if (row.groupId.trim() === "default") continue;
    const excluded = new Set(row.excludedCredentialIds);
    for (const id of row.providerCredentialIds) assignedCustomAccountIds.add(id);
    for (const cp of credentialPools) {
      if (cp.providerIds.some((pid) => row.providerIds.includes(pid))) {
        for (const acc of cp.accounts) {
          if (row.providerIds.includes(acc.providerId) && !excluded.has(acc.accountId)) assignedCustomAccountIds.add(acc.accountId);
        }
      }
    }
  }

  return draftRows.map((row) =>
    buildSingleEntitlementPoolDetails(row, credentialPools, assignedCustomAccountIds),
  );
}

function buildSingleEntitlementPoolDetails(
  row: AccountGroupDraftRow,
  credentialPools: readonly EntitlementCredentialPool[],
  assignedCustomAccountIds: ReadonlySet<string>,
): EntitlementPoolDetails {
  const isDefault = row.groupId.trim() === "default";
  const explicitCredSet = new Set(row.providerCredentialIds);
  const wholeProviderSet = new Set(row.providerIds);
  const excludedSet = new Set(row.excludedCredentialIds);
  const disabledProviderSet = new Set(row.disabledProviderIds);
  const disabledCredSet = new Set(row.disabledCredentialIds);
  const disabledModelSet = new Set(row.disabledModels);

  const bindings: EntitlementResolvedBinding[] = [];

  for (const pool of credentialPools) {
    const isWholeConfigured = pool.providerIds.length > 0 && pool.providerIds.every((pid) => wholeProviderSet.has(pid));
    let memberAccounts: EntitlementCredentialPoolAccount[] = [];
    let mode: "whole" | "accounts" = isWholeConfigured ? "whole" : "accounts";

    if (isDefault) {
      memberAccounts = pool.accounts.filter(
        (acc) =>
          !excludedSet.has(acc.accountId) &&
          (wholeProviderSet.has(acc.providerId) || !assignedCustomAccountIds.has(acc.accountId)),
      );
      if (memberAccounts.length === 0 && !isWholeConfigured) continue;
      if (
        memberAccounts.length === pool.accounts.length &&
        pool.accounts.length > 0 &&
        !pool.accounts.some((acc) => assignedCustomAccountIds.has(acc.accountId))
      ) {
        mode = "whole";
      }
    } else {
      memberAccounts = pool.accounts.filter((acc) => explicitCredSet.has(acc.accountId) ||
        (wholeProviderSet.has(acc.providerId) && !excludedSet.has(acc.accountId)));
      if (!memberAccounts.length && (!isWholeConfigured || pool.accounts.length > 0)) continue;
    }

    const enabledInPool = !pool.providerIds.every((pid) => disabledProviderSet.has(pid));
    const rows: EntitlementResolvedAccountRow[] = memberAccounts.map((acc) => {
      const accEnabledInPool = !disabledCredSet.has(acc.accountId);
      const effectiveActive = !disabledProviderSet.has(acc.providerId) && acc.globalEnabled && accEnabledInPool;
      return {
        ...acc,
        enabledInPool: accEnabledInPool,
        effectiveActive,
      };
    });

    const allModels = [...new Set(rows.flatMap((r) => r.supportedModels))];
    const activeModels = allModels.filter((mod) => {
      if (disabledModelSet.has(mod)) return false;
      const rule = row.modelRules[mod];
      return rows.some(
        (r) =>
          r.effectiveActive &&
          r.supportedModels.includes(mod) &&
          !(rule?.disabledProviderIds.includes(r.providerId)) &&
          !(rule?.disabledCredentialIds.includes(r.accountId)),
      );
    });

    bindings.push({
      pool,
      mode,
      enabledInPool,
      rows,
      activeCount: rows.filter((r) => r.effectiveActive).length,
      totalCount: rows.length,
      activeModelCount: activeModels.length,
      allModelCount: allModels.length,
    });
  }

  const totalAccounts = bindings.reduce((sum, b) => sum + b.totalCount, 0);
  const activeAccounts = row.enabled
    ? bindings.reduce((sum, b) => sum + b.activeCount, 0)
    : 0;

  const modelMap = new Map<
    string,
    {
      model: string;
      modelEnabled: boolean;
      hasOverride: boolean;
      activeAccountCount: number;
      totalAccountCount: number;
      sourcesByPool: Map<string, EntitlementModelSource>;
    }
  >();

  for (const b of bindings) {
    for (const acc of b.rows) {
      for (const mod of acc.supportedModels) {
        const rule = row.modelRules[mod];
        const hasOverride = Boolean(
          rule && (rule.disabledProviderIds.length > 0 || rule.disabledCredentialIds.length > 0),
        );
        let entry = modelMap.get(mod);
        if (!entry) {
          entry = {
            model: mod,
            modelEnabled: !disabledModelSet.has(mod),
            hasOverride,
            activeAccountCount: 0,
            totalAccountCount: 0,
            sourcesByPool: new Map(),
          };
          modelMap.set(mod, entry);
        }
        entry.totalAccountCount += 1;
        const allowedForModel =
          !(rule?.disabledProviderIds.includes(acc.providerId)) &&
          !(rule?.disabledCredentialIds.includes(acc.accountId));
        const isServing = row.enabled && acc.effectiveActive && allowedForModel;
        if (isServing) entry.activeAccountCount += 1;

        let src = entry.sourcesByPool.get(b.pool.poolId);
        if (!src) {
          src = {
            poolId: b.pool.poolId,
            poolName: b.pool.label,
            providerIds: b.pool.providerIds,
            activeCount: 0,
            totalCount: 0,
          };
          entry.sourcesByPool.set(b.pool.poolId, src);
        }
        src.totalCount += 1;
        if (isServing) src.activeCount += 1;
      }
    }
  }

  const models: EntitlementModelRow[] = [...modelMap.values()]
    .map((m) => ({
      model: m.model,
      modelEnabled: m.modelEnabled,
      hasOverride: m.hasOverride,
      callable: row.enabled && m.modelEnabled && m.activeAccountCount > 0,
      activeAccountCount: m.activeAccountCount,
      totalAccountCount: m.totalAccountCount,
      sources: [...m.sourcesByPool.values()],
    }))
    .sort((left, right) => left.model.localeCompare(right.model));

  return {
    rowId: row.id,
    groupId: row.groupId,
    name: row.name.trim() || row.groupId.trim(),
    billingMultiplier: row.billingMultiplier.trim() || "1",
    enabled: row.enabled,
    isDefault,
    bindings,
    totalPools: bindings.length,
    totalAccounts,
    activeAccounts,
    models,
    activeModelCount: models.filter((m) => m.callable).length,
  };
}
