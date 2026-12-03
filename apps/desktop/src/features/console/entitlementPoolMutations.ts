import type { ConsoleRouteDocument } from "../../api/contracts";
import type { AccountGroupModelRule } from "./accountCatalogTypes";
import { createAccountGroupDraftRow, type AccountGroupDraftRow } from "./accountGroupDraft";
import { isRecord } from "./routeDocument";

function rewriteStringList(
  list: unknown,
  previousId: string,
  nextId?: string,
): unknown[] | undefined {
  if (!Array.isArray(list)) return undefined;
  const seen = new Set<string>();
  return list.flatMap((entry) => {
    if (typeof entry !== "string") return [entry];
    if (entry === previousId && nextId === undefined) return [];
    const memberId = entry === previousId ? nextId : entry;
    if (memberId === undefined || seen.has(memberId)) return [];
    seen.add(memberId);
    return [memberId];
  });
}

export function rewriteAccountGroupMember(
  document: ConsoleRouteDocument,
  previousId: string,
  nextId?: string,
): void {
  const groups = document.account_groups;
  if (!Array.isArray(groups)) return;

  for (const group of groups) {
    if (!isRecord(group)) continue;
    for (const key of ["provider_credential_ids", "excluded_credential_ids", "disabled_credential_ids"]) {
      const nextList = rewriteStringList(group[key], previousId, nextId);
      if (nextList !== undefined) {
        if (key === "provider_credential_ids" || nextList.length > 0) group[key] = nextList;
        else delete group[key];
      }
    }
    if (isRecord(group.model_rules)) {
      for (const [modelKey, rule] of Object.entries(group.model_rules)) {
        if (!isRecord(rule)) continue;
        const nextDisabledCreds = rewriteStringList(rule.disabled_credential_ids, previousId, nextId);
        if (nextDisabledCreds !== undefined) {
          if (nextDisabledCreds.length > 0) rule.disabled_credential_ids = nextDisabledCreds;
          else delete rule.disabled_credential_ids;
        }
        const hasPids = Array.isArray(rule.disabled_provider_ids) && rule.disabled_provider_ids.length > 0;
        const hasCids = Array.isArray(rule.disabled_credential_ids) && rule.disabled_credential_ids.length > 0;
        if (!hasPids && !hasCids) delete group.model_rules[modelKey];
      }
      if (Object.keys(group.model_rules).length === 0) delete group.model_rules;
    }
  }
}

function uniqueStrings(values: readonly string[]): string[] {
  return [...new Set(values.map((v) => v.trim()).filter(Boolean))];
}

function withoutSet(values: readonly string[], remove: ReadonlySet<string>): string[] {
  return uniqueStrings(values).filter((value) => !remove.has(value));
}

export function serializeAccountGroupDraftRow(
  row: AccountGroupDraftRow,
  billingMultiplier: number,
): Record<string, unknown> {
  const serializedModelRules: Record<string, Record<string, string[]>> = {};
  for (const [rawModel, rule] of Object.entries(row.modelRules ?? {})) {
    const model = rawModel.trim();
    if (!model) continue;
    const disabledPids = uniqueStrings(rule.disabledProviderIds);
    const disabledCids = uniqueStrings(rule.disabledCredentialIds);
    if (disabledPids.length > 0 || disabledCids.length > 0) {
      serializedModelRules[model] = {
        ...(disabledPids.length > 0 ? { disabled_provider_ids: disabledPids } : {}),
        ...(disabledCids.length > 0 ? { disabled_credential_ids: disabledCids } : {}),
      };
    }
  }

  const providerIds = uniqueStrings(row.providerIds ?? []);
  const excludedIds = uniqueStrings(row.excludedCredentialIds ?? []);
  const disabledPids = uniqueStrings(row.disabledProviderIds ?? []);
  const disabledCids = uniqueStrings(row.disabledCredentialIds ?? []);
  const disabledModels = uniqueStrings(row.disabledModels ?? []);
  const serializedPreModelMappings: Record<string, string> = Object.create(null);
  for (const [rawSource, rawTarget] of Object.entries(row.preModelMappings ?? {})) {
    const source = rawSource.trim();
    const target = typeof rawTarget === "string" ? rawTarget.trim() : "";
    if (source && target && source !== target) {
      serializedPreModelMappings[source] = target;
    }
  }

  return {
    id: row.groupId.trim(),
    name: row.name.trim(),
    billing_multiplier: billingMultiplier,
    enabled: row.enabled,
    ...(row.description.trim().length > 0 ? { description: row.description.trim() } : {}),
    ...(row.notes.trim().length > 0 ? { notes: row.notes.trim() } : {}),
    provider_credential_ids: uniqueStrings(row.providerCredentialIds),
    ...(providerIds.length > 0 ? { provider_ids: providerIds } : {}),
    ...(excludedIds.length > 0 ? { excluded_credential_ids: excludedIds } : {}),
    ...(disabledPids.length > 0 ? { disabled_provider_ids: disabledPids } : {}),
    ...(disabledCids.length > 0 ? { disabled_credential_ids: disabledCids } : {}),
    ...(disabledModels.length > 0 ? { disabled_models: disabledModels } : {}),
    ...(Object.keys(serializedModelRules).length > 0 ? { model_rules: serializedModelRules } : {}),
    ...(row.preModelMappingEnabled ? { pre_model_mapping_enabled: true } : {}),
    ...(Object.keys(serializedPreModelMappings).length > 0
      ? { pre_model_mappings: serializedPreModelMappings }
      : {}),
  };
}

export function generateUniquePoolId(existingGroupIds: readonly string[]): string {
  const used = new Set(existingGroupIds.map((id) => id.trim()));
  let index = Math.max(1, used.size);
  while (used.has(`pool-${index}`)) {
    index += 1;
  }
  return `pool-${index}`;
}

export function createInlinePoolDraftRow(
  existingGroupIds: readonly string[],
  defaultName: string,
): AccountGroupDraftRow {
  const groupId = generateUniquePoolId(existingGroupIds);
  return createAccountGroupDraftRow({
    groupId,
    name: defaultName,
    billingMultiplier: "1",
    enabled: true,
  });
}

export function reduceWholeCredentialPoolToggle(
  row: AccountGroupDraftRow,
  providerIds: readonly string[],
  accountIds: readonly string[],
): AccountGroupDraftRow {
  const pidSet = new Set(providerIds);
  const accSet = new Set(accountIds);
  const isWhole =
    providerIds.length > 0 &&
    providerIds.every((pid) => row.providerIds.includes(pid)) &&
    !accountIds.some((accId) => row.excludedCredentialIds.includes(accId));

  if (isWhole) {
    return {
      ...row,
      providerIds: withoutSet(row.providerIds, pidSet),
      providerCredentialIds: withoutSet(row.providerCredentialIds, accSet),
      excludedCredentialIds: withoutSet(row.excludedCredentialIds, accSet),
      disabledProviderIds: withoutSet(row.disabledProviderIds, pidSet),
      disabledCredentialIds: withoutSet(row.disabledCredentialIds, accSet),
    };
  }
  return {
    ...row,
    providerIds: uniqueStrings([...row.providerIds, ...providerIds]),
    providerCredentialIds: withoutSet(row.providerCredentialIds, accSet),
    excludedCredentialIds: withoutSet(row.excludedCredentialIds, accSet),
  };
}

export function reduceSingleAccountSelectionToggle(
  row: AccountGroupDraftRow,
  providerIds: readonly string[],
  poolAccountIds: readonly string[],
  accountId: string,
): AccountGroupDraftRow {
  const pidSet = new Set(providerIds);
  const poolSet = new Set(poolAccountIds);
  const wasWhole = providerIds.some((pid) => row.providerIds.includes(pid));
  if (wasWhole) {
    const activeBefore = poolAccountIds.filter((id) => row.providerCredentialIds.includes(id) || !row.excludedCredentialIds.includes(id));
    const nextSelected = activeBefore.includes(accountId)
      ? activeBefore.filter((id) => id !== accountId)
      : [...activeBefore, accountId];
    return {
      ...row,
      providerIds: withoutSet(row.providerIds, pidSet),
      excludedCredentialIds: withoutSet(row.excludedCredentialIds, poolSet),
      providerCredentialIds: uniqueStrings([
        ...withoutSet(row.providerCredentialIds, poolSet),
        ...nextSelected,
      ]),
    };
  }
  const exists = row.providerCredentialIds.includes(accountId);
  return {
    ...row,
    excludedCredentialIds: row.excludedCredentialIds.filter((id) => id !== accountId),
    providerCredentialIds: exists
      ? row.providerCredentialIds.filter((id) => id !== accountId)
      : uniqueStrings([...row.providerCredentialIds, accountId]),
  };
}

export function reducePoolEnabledInGroup(
  row: AccountGroupDraftRow,
  providerIds: readonly string[],
  enabled: boolean,
): AccountGroupDraftRow {
  const pidSet = new Set(providerIds);
  return {
    ...row,
    disabledProviderIds: enabled
      ? withoutSet(row.disabledProviderIds, pidSet)
      : uniqueStrings([...row.disabledProviderIds, ...providerIds]),
  };
}

export function reduceRemovePoolFromGroup(
  row: AccountGroupDraftRow,
  providerIds: readonly string[],
  accountIds: readonly string[],
): AccountGroupDraftRow {
  const pidSet = new Set(providerIds);
  const accSet = new Set(accountIds);
  const isDefault = row.groupId.trim() === "default";
  return {
    ...row,
    providerIds: withoutSet(row.providerIds, pidSet),
    providerCredentialIds: withoutSet(row.providerCredentialIds, accSet),
    excludedCredentialIds: isDefault
      ? uniqueStrings([...row.excludedCredentialIds, ...accountIds])
      : withoutSet(row.excludedCredentialIds, accSet),
    disabledProviderIds: withoutSet(row.disabledProviderIds, pidSet),
    disabledCredentialIds: withoutSet(row.disabledCredentialIds, accSet),
  };
}

export function reduceAccountEnabledInGroup(
  row: AccountGroupDraftRow,
  accountId: string,
  enabled: boolean,
): AccountGroupDraftRow {
  return {
    ...row,
    disabledCredentialIds: enabled
      ? row.disabledCredentialIds.filter((id) => id !== accountId)
      : uniqueStrings([...row.disabledCredentialIds, accountId]),
  };
}

export function reduceRemoveAccountFromGroup(
  row: AccountGroupDraftRow,
  providerIds: readonly string[],
  poolAccountIds: readonly string[],
  accountId: string,
): AccountGroupDraftRow {
  const isDefault = row.groupId.trim() === "default";
  const isWhole = providerIds.some((pid) => row.providerIds.includes(pid));
  if (isWhole || isDefault) {
    const nextExcluded = uniqueStrings([...row.excludedCredentialIds, accountId]);
    const nextExplicit = row.providerCredentialIds.filter((id) => id !== accountId);
    if (!isDefault && isWhole && poolAccountIds.length > 0 && poolAccountIds.every((id) => nextExcluded.includes(id))) {
      const pidSet = new Set(providerIds);
      const poolSet = new Set(poolAccountIds);
      return {
        ...row,
        providerIds: withoutSet(row.providerIds, pidSet),
        excludedCredentialIds: withoutSet(nextExcluded, poolSet),
        providerCredentialIds: nextExplicit,
        disabledCredentialIds: row.disabledCredentialIds.filter((id) => id !== accountId),
      };
    }
    return {
      ...row,
      excludedCredentialIds: nextExcluded,
      providerCredentialIds: nextExplicit,
      disabledCredentialIds: row.disabledCredentialIds.filter((id) => id !== accountId),
    };
  }
  return {
    ...row,
    providerCredentialIds: row.providerCredentialIds.filter((id) => id !== accountId),
    disabledCredentialIds: row.disabledCredentialIds.filter((id) => id !== accountId),
  };
}

export function reduceModelEnabledInGroup(
  row: AccountGroupDraftRow,
  model: string,
  enabled: boolean,
): AccountGroupDraftRow {
  return {
    ...row,
    disabledModels: enabled
      ? row.disabledModels.filter((m) => m !== model)
      : uniqueStrings([...row.disabledModels, model]),
  };
}

export function reduceModelRuleInGroup(
  row: AccountGroupDraftRow,
  model: string,
  patch: {
    toggleProviderIds?: readonly string[];
    toggleAccountId?: string;
    reset?: boolean;
  },
): AccountGroupDraftRow {
  const nextRules: Record<string, AccountGroupModelRule> = { ...row.modelRules };
  if (patch.reset) {
    delete nextRules[model];
    return { ...row, modelRules: nextRules };
  }
  const current = nextRules[model] ?? { disabledProviderIds: [], disabledCredentialIds: [] };
  let disabledProviderIds = [...current.disabledProviderIds];
  let disabledCredentialIds = [...current.disabledCredentialIds];

  if (patch.toggleProviderIds?.length) {
    const pidSet = new Set(patch.toggleProviderIds);
    const allDisabled = patch.toggleProviderIds.every((pid) => disabledProviderIds.includes(pid));
    disabledProviderIds = allDisabled
      ? withoutSet(disabledProviderIds, pidSet)
      : uniqueStrings([...disabledProviderIds, ...patch.toggleProviderIds]);
  }
  if (patch.toggleAccountId) {
    const cid = patch.toggleAccountId;
    disabledCredentialIds = disabledCredentialIds.includes(cid)
      ? disabledCredentialIds.filter((id) => id !== cid)
      : uniqueStrings([...disabledCredentialIds, cid]);
  }

  if (disabledProviderIds.length === 0 && disabledCredentialIds.length === 0) {
    delete nextRules[model];
  } else {
    nextRules[model] = { disabledProviderIds, disabledCredentialIds };
  }
  return { ...row, modelRules: nextRules };
}

export function reducePreModelMappingInGroup(
  row: AccountGroupDraftRow,
  patch: { mappings?: Record<string, string>; enabled?: boolean },
): AccountGroupDraftRow {
  const nextMappings: Record<string, string> = Object.create(null);
  const rawMappings = patch.mappings ?? row.preModelMappings ?? {};
  for (const [rawSource, rawTarget] of Object.entries(rawMappings)) {
    const source = rawSource.trim();
    const target = rawTarget.trim();
    if (source && target && source !== target) {
      nextMappings[source] = target;
    }
  }
  return {
    ...row,
    preModelMappings: nextMappings,
    preModelMappingEnabled: patch.enabled ?? row.preModelMappingEnabled,
  };
}
