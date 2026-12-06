import type {
  ConsoleAccessCatalog,
  ConsoleAccessKey,
  ConsoleAccessKeyBalance,
} from "../../api/contracts";
import { cashRemaining, formatCashMicros } from "./cashAmount";
import {
  ACCESS_DEFAULT_KEY_DRAFT,
  type AccessKeyDraft,
  type TranslateFn,
} from "./accessKeysTypes";

export type AccessKeyStatus = "active" | "expired" | "revoked" | "inactive";

export type AccessKeySort =
  | "active-first"
  | "newest"
  | "oldest"
  | "name"
  | "name-desc";

export type AccessKeyStatusCounts = {
  all: number;
  active: number;
  inactive: number;
  expired: number;
  revoked: number;
};

export function accessKeyStatus(
  key: ConsoleAccessKey,
  now = Date.now(),
): AccessKeyStatus {
  if (key.revokedAt || key.status === "revoked") return "revoked";
  if (key.expiresAt && Date.parse(key.expiresAt) <= now) return "expired";
  return key.status === "active" ? "active" : "inactive";
}

export function accessKeyStatusLabel(
  status: AccessKeyStatus,
  t: TranslateFn,
): string {
  return {
    active: t("生效", "Active"),
    expired: t("已过期", "Expired"),
    revoked: t("已吊销", "Revoked"),
    inactive: t("停用", "Disabled"),
  }[status];
}

function statusOrder(status: AccessKeyStatus): number {
  if (status === "active") return 0;
  if (status === "inactive") return 1;
  if (status === "expired") return 2;
  return 3;
}

/** Sort public metadata only; never read or expose a key's secret. */
export function compareAccessKeys(
  left: ConsoleAccessKey,
  right: ConsoleAccessKey,
  sort: AccessKeySort,
) {
  if (sort === "active-first") {
    const rankDiff =
      statusOrder(accessKeyStatus(left)) - statusOrder(accessKeyStatus(right));
    if (rankDiff !== 0) return rankDiff;
    return right.createdAt.localeCompare(left.createdAt);
  }
  if (sort === "oldest") return left.createdAt.localeCompare(right.createdAt);
  if (sort === "newest") return right.createdAt.localeCompare(left.createdAt);
  const order = left.displayName.localeCompare(right.displayName, undefined, {
    numeric: true,
    sensitivity: "base",
  });
  return sort === "name-desc" ? -order : order;
}

export function newAccessKeyDraft(
  catalog: ConsoleAccessCatalog | null,
): AccessKeyDraft {
  // These are local attribution namespaces, not invented Platform identities.
  const local = catalog?.storageMode === "local";
  const enabledGroups = (catalog?.accountGroups ?? []).filter(
    (group) => group.enabled,
  );
  const defaultGroup = enabledGroups.find(
    (group) =>
      group.id.toLowerCase() === "default" ||
      group.name.trim().toLowerCase() === "default",
  );
  const preselectedGroups = defaultGroup
    ? [defaultGroup.id]
    : enabledGroups.length === 1
      ? [enabledGroups[0].id]
      : [];
  return {
    ...ACCESS_DEFAULT_KEY_DRAFT,
    keyKind: "normal",
    ownerId: local ? "local" : "",
    resolvedProjectId: local ? "local" : "",
    resolvedTenantId: local ? "local" : "",
    bundleIds: [],
    accountGroupIds: preselectedGroups,
  };
}

export function accessKeyDraftValid(draft: AccessKeyDraft): boolean {
  return (
    [
      draft.displayName,
      draft.ownerType,
      draft.ownerId,
      draft.resolvedProjectId,
      draft.resolvedTenantId,
      draft.keyKind,
      draft.publicKeyPrefix,
    ].every((value) => value.trim()) &&
    (!draft.expiresAt || Date.parse(draft.expiresAt) > Date.now()) &&
    draft.accountGroupIds.length > 0
  );
}

export function accessKeyBalanceLabel(
  balance: ConsoleAccessKeyBalance | undefined,
  t: TranslateFn,
): string {
  if (!balance) return "—";
  if (balance.status !== "active") return t("不可用", "Unavailable");
  switch (balance.balanceMode) {
    case "unlimited":
      return t("不限额", "Unlimited");
    case "time_pass":
      return t("按时段", "Time pass");
    case "message_prepaid":
    case "request_prepaid":
      return balance.remainingMessages == null
        ? "—"
        : t(
            `${balance.remainingMessages.toLocaleString()} 次`,
            `${balance.remainingMessages.toLocaleString()} requests`,
          );
    case "token_prepaid":
      return balance.remainingTokens == null
        ? "—"
        : `${balance.remainingTokens.toLocaleString()} tokens`;
    case "cash_prepaid":
      return balance.cash
        ? `${formatCashMicros(cashRemaining(balance.cash))} USD`
        : "—";
    default:
      return "—";
  }
}
