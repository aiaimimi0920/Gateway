import type { ConsoleRouteDocument } from "../../api/contracts";
import type { AccountGroupModelRule } from "./accountCatalogTypes";
import { isRecord } from "./routeDocument";
import { readStringArray, routeAccountGroupsFromDocument } from "./routeAccountCatalog";

export type AccountGroupDraftRow = {
  id: string;
  groupId: string;
  name: string;
  description: string;
  billingMultiplier: string;
  enabled: boolean;
  notes: string;
  providerCredentialIds: string[];
  providerIds: string[];
  excludedCredentialIds: string[];
  disabledProviderIds: string[];
  disabledCredentialIds: string[];
  disabledModels: string[];
  modelRules: Record<string, AccountGroupModelRule>;
  preModelMappingEnabled: boolean;
  preModelMappings: Record<string, string>;
};

export type AccountGroupCreateValue = Omit<
  AccountGroupDraftRow,
  | "id"
  | "providerCredentialIds"
  | "providerIds"
  | "excludedCredentialIds"
  | "disabledProviderIds"
  | "disabledCredentialIds"
  | "disabledModels"
  | "modelRules"
  | "preModelMappingEnabled"
  | "preModelMappings"
> & {
  providerCredentialIds?: string[];
  providerIds?: string[];
};

export function readAccountGroupModelRules(value: unknown): Record<string, AccountGroupModelRule> {
  if (!isRecord(value)) return {};
  const rules: Record<string, AccountGroupModelRule> = {};
  for (const [rawModel, rawRule] of Object.entries(value)) {
    const model = rawModel.trim();
    if (!model || !isRecord(rawRule)) continue;
    const disabledProviderIds = readStringArray(rawRule.disabled_provider_ids);
    const disabledCredentialIds = readStringArray(rawRule.disabled_credential_ids);
    if (disabledProviderIds.length > 0 || disabledCredentialIds.length > 0) {
      rules[model] = { disabledProviderIds, disabledCredentialIds };
    }
  }
  return rules;
}

export function accountGroupCreateValidation(
  value: AccountGroupCreateValue,
  existingGroupIds: readonly string[],
): "groupId" | "duplicate" | "billingMultiplier" | null {
  const groupId = value.groupId.trim();
  if (!groupId) return "groupId";
  if (existingGroupIds.some((id) => id.trim() === groupId)) return "duplicate";
  return parseAccountGroupBillingMultiplier(value.billingMultiplier) === null
    ? "billingMultiplier"
    : null;
}

export function createAccountGroupDraftRow(
  overrides: Partial<Omit<AccountGroupDraftRow, "id">> = {},
): AccountGroupDraftRow {
  return {
    id: `account-group-${Math.random().toString(36).slice(2, 10)}`,
    groupId: overrides.groupId ?? "",
    name: overrides.name ?? "",
    description: overrides.description ?? "",
    billingMultiplier: overrides.billingMultiplier ?? "1",
    enabled: overrides.enabled ?? true,
    notes: overrides.notes ?? "",
    providerCredentialIds: overrides.providerCredentialIds ?? [],
    providerIds: overrides.providerIds ?? [],
    excludedCredentialIds: overrides.excludedCredentialIds ?? [],
    disabledProviderIds: overrides.disabledProviderIds ?? [],
    disabledCredentialIds: overrides.disabledCredentialIds ?? [],
    disabledModels: overrides.disabledModels ?? [],
    modelRules: overrides.modelRules ?? {},
    preModelMappingEnabled: overrides.preModelMappingEnabled ?? false,
    preModelMappings: overrides.preModelMappings ?? {},
  };
}

export function accountGroupDraftRowsFromDocument(
  document: ConsoleRouteDocument,
): AccountGroupDraftRow[] {
  const rawGroups = Array.isArray((document as Record<string, unknown>).account_groups)
    ? ((document as Record<string, unknown>).account_groups as unknown[])
    : [];
  const rawExplicitCredsById = new Map<string, string[]>();
  for (const entry of rawGroups) {
    if (isRecord(entry) && typeof entry.id === "string" && entry.id.trim()) {
      rawExplicitCredsById.set(entry.id.trim(), readStringArray(entry.provider_credential_ids));
    }
  }

  return routeAccountGroupsFromDocument(document).map((group) =>
    createAccountGroupDraftRow({
      groupId: group.id,
      name: group.name,
      description: group.description ?? "",
      billingMultiplier: String(group.billingMultiplier),
      enabled: group.enabled,
      notes: group.notes ?? "",
      // Preserve raw explicit credentials on custom groups so whole-pool `providerIds`
      // never flatten into static credential arrays on subsequent saves.
      providerCredentialIds:
        group.id !== "default" && rawExplicitCredsById.has(group.id)
          ? rawExplicitCredsById.get(group.id)!
          : group.providerCredentialIds,
      providerIds: group.providerIds ?? [],
      excludedCredentialIds: group.excludedCredentialIds ?? [],
      disabledProviderIds: group.disabledProviderIds ?? [],
      disabledCredentialIds: group.disabledCredentialIds ?? [],
      disabledModels: group.disabledModels ?? [],
      modelRules: group.modelRules ?? {},
      preModelMappingEnabled: group.preModelMappingEnabled ?? false,
      preModelMappings: group.preModelMappings ?? {},
    }),
  );
}

export function parseAccountGroupBillingMultiplier(value: string): number | null {
  const normalized = value.trim();
  if (normalized.length === 0) {
    return 1;
  }
  if (!/^(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$/.test(normalized)) {
    return null;
  }
  const parsed = Number(normalized);
  return Number.isFinite(parsed) && parsed >= 0 ? parsed : null;
}

export type AccountGroupDraftInputLike = Pick<
  AccountGroupDraftRow,
  "groupId" | "name" | "description" | "notes" | "providerCredentialIds"
> &
  Partial<AccountGroupDraftRow>;

export function accountGroupDraftHasInput(row: AccountGroupDraftInputLike): boolean {
  return (
    row.groupId.trim().length > 0 ||
    row.name.trim().length > 0 ||
    row.description.trim().length > 0 ||
    row.notes.trim().length > 0 ||
    row.providerCredentialIds.length > 0 ||
    (row.providerIds?.length ?? 0) > 0 ||
    (row.excludedCredentialIds?.length ?? 0) > 0 ||
    (row.disabledProviderIds?.length ?? 0) > 0 ||
    (row.disabledCredentialIds?.length ?? 0) > 0 ||
    (row.disabledModels?.length ?? 0) > 0 ||
    Object.keys(row.modelRules ?? {}).length > 0 ||
    Boolean(row.preModelMappingEnabled) ||
    Object.keys(row.preModelMappings ?? {}).length > 0
  );
}

export function accountGroupDraftNeedsId(row: AccountGroupDraftInputLike): boolean {
  return accountGroupDraftHasInput(row) && row.groupId.trim().length === 0;
}

export function documentHasIncompleteAccountGroup(document: ConsoleRouteDocument): boolean {
  const groupsValue = (document as Record<string, unknown>).account_groups;
  if (!Array.isArray(groupsValue)) {
    return false;
  }
  return groupsValue.some((entry) => {
    if (!isRecord(entry)) {
      return false;
    }
    const groupId = typeof entry.id === "string" ? entry.id.trim() : "";
    const hasInput =
      groupId.length > 0 ||
      (typeof entry.name === "string" && entry.name.trim().length > 0) ||
      (typeof entry.description === "string" && entry.description.trim().length > 0) ||
      (typeof entry.notes === "string" && entry.notes.trim().length > 0) ||
      (Array.isArray(entry.provider_credential_ids) && entry.provider_credential_ids.length > 0) ||
      (Array.isArray(entry.provider_ids) && entry.provider_ids.length > 0);
    return hasInput && groupId.length === 0;
  });
}

export function documentHasInvalidAccountGroupBillingMultiplier(
  document: ConsoleRouteDocument,
): boolean {
  const groupsValue = (document as Record<string, unknown>).account_groups;
  if (!Array.isArray(groupsValue)) {
    return false;
  }
  return groupsValue.some(
    (entry) =>
      isRecord(entry) &&
      "billing_multiplier" in entry &&
      (typeof entry.billing_multiplier !== "number" ||
        !Number.isFinite(entry.billing_multiplier) ||
        entry.billing_multiplier < 0),
  );
}
