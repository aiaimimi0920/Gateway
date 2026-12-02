import type {
  ConsoleAccessCatalog,
  ConsoleAccessKey,
  ConsoleAccessKeyGroup,
} from "../../api/contracts";
import { keyGroupIds, keyGroupUpdate, validKeyGroups } from "./accessKeyGroups";
import { keyQuotaDraft, keyQuotaInput, validKeyQuota } from "./accessKeyQuota";
import type { AccessKeyBatchPatch, AccessKeyDraft } from "./accessKeysTypes";

export function editAccessKeyDraft(
  key: ConsoleAccessKey,
  catalog: ConsoleAccessCatalog,
): AccessKeyDraft {
  return {
    ownerType: key.ownerType,
    ownerId: key.ownerId,
    resolvedProjectId: key.resolvedProjectId,
    resolvedTenantId: key.resolvedTenantId,
    keyKind: key.keyKind,
    publicKeyPrefix: key.publicKeyPrefix,
    displayName: key.displayName,
    expiresAt: key.expiresAt ?? "",
    accountGroupIds: keyGroupIds(key) ?? [],
    bundleIds: catalog.keyBundleBindings
      .filter((binding) => binding.accessKeyId === key.id)
      .map((binding) => binding.bundleId),
    ...keyQuotaDraft(
      catalog.balances.find((balance) => balance.accessKeyId === key.id),
    ),
  };
}

export function editedAccessKeyInput(
  key: ConsoleAccessKey,
  draft: AccessKeyDraft,
  catalog: ConsoleAccessCatalog,
) {
  const original = keyQuotaDraft(
    catalog.balances.find((balance) => balance.accessKeyId === key.id),
  );
  return {
    ...keyGroupUpdate(key, draft.accountGroupIds, catalog),
    displayName: draft.displayName.trim(),
    expiresAt: draft.expiresAt || null,
    ownerType: draft.ownerType.trim(),
    ownerId: draft.ownerId.trim(),
    bundleIds: draft.bundleIds,
    // Name/group edits must not reset consumed credit or a concurrent reservation.
    quota:
      original.quotaMode === draft.quotaMode &&
      original.quotaLimit === draft.quotaLimit
        ? undefined
        : keyQuotaInput(draft),
  };
}

export function hasBatchKeyChanges(patch: AccessKeyBatchPatch): boolean {
  return (
    patch.groupMode !== "keep" ||
    patch.expiryMode !== "keep" ||
    patch.quotaMode !== "keep"
  );
}

export function validBatchKeyPatch(
  patch: AccessKeyBatchPatch,
  groups: ConsoleAccessKeyGroup[] | undefined,
  cashQuotaSupported = false,
): boolean {
  if (!hasBatchKeyChanges(patch)) return false;
  if (
    patch.groupMode !== "keep" &&
    !validKeyGroups(patch.accountGroupIds, groups)
  ) {
    return false;
  }
  if (patch.expiryMode === "custom") {
    const parsed = Date.parse(patch.customExpiresAt);
    if (!Number.isFinite(parsed) || parsed <= Date.now()) return false;
  }
  if (patch.quotaMode !== "keep") {
    if (patch.quotaMode === "cash_prepaid" && !cashQuotaSupported) return false;
    if (
      !validKeyQuota({
        quotaMode: patch.quotaMode,
        quotaLimit: patch.quotaLimit,
      })
    ) {
      return false;
    }
  }
  return true;
}

/** Applies only the opted-in batch fields while preserving each key's own name, restrictions, and untouched quota. */
export function buildBatchEditedKeyInput(
  key: ConsoleAccessKey,
  patch: AccessKeyBatchPatch,
  catalog: ConsoleAccessCatalog,
) {
  const existingGroups = keyGroupIds(key);
  const enabledGroupIds = new Set(
    (catalog.accountGroups ?? [])
      .filter((group) => group.enabled)
      .map((group) => group.id),
  );
  const mergedGroups =
    patch.groupMode === "replace"
      ? patch.accountGroupIds
      : patch.groupMode === "append"
        ? [
            ...new Set([
              ...(existingGroups ?? []).filter((id) => enabledGroupIds.has(id)),
              ...patch.accountGroupIds,
            ]),
          ]
        : existingGroups;

  const base =
    mergedGroups !== null
      ? keyGroupUpdate(key, mergedGroups, catalog)
      : {
          ownerType: key.ownerType,
          ownerId: key.ownerId,
          resolvedProjectId: key.resolvedProjectId,
          resolvedTenantId: key.resolvedTenantId,
          keyKind: key.keyKind,
          publicKeyPrefix: key.publicKeyPrefix,
          displayName: key.displayName,
          expiresAt: key.expiresAt,
          metadata: key.metadata ?? undefined,
          bundleIds: catalog.keyBundleBindings
            .filter((binding) => binding.accessKeyId === key.id)
            .map((binding) => binding.bundleId),
        };

  const expiresAt =
    patch.expiryMode === "keep"
      ? key.expiresAt
      : patch.expiryMode === "never"
        ? null
        : patch.expiryMode === "custom"
          ? new Date(patch.customExpiresAt).toISOString()
          : new Date(
              Date.now() + Number(patch.expiryMode) * 86_400_000,
            ).toISOString();

  return {
    ...base,
    expiresAt,
    quota:
      patch.quotaMode === "keep"
        ? undefined
        : keyQuotaInput({
            quotaMode: patch.quotaMode,
            quotaLimit: patch.quotaLimit,
          }),
  };
}
