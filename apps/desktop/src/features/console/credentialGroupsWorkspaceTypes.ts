import type { ReactNode } from "react";
import type { ProviderPoolView } from "./providerPoolView";
import type { AccountsLedgerPilotSection } from "./accountsLedgerTypes";
import type { AccountGroupDraftRow } from "./accountGroupDraft";
import type { RouteAccountCatalog } from "./accountCatalogTypes";

import type {
  AccountGroupDraftLike,
  CredentialGroupDirectoryItem,
  GroupMemberCandidate,
} from "./accountManagementViewModel";
import type {
  AccountCardGroupOption,
  AccountCardAction,
  AccountsLedgerPilotAccount,
  ProviderAccountCardHandlers,
} from "./ProviderAccountCard";

export type TranslateFn = (zh: string, en: string) => string;

export type EntitlementAccountCardBridge = {
  accountsById: ReadonlyMap<string, AccountsLedgerPilotAccount>;
  groupOptions: AccountCardGroupOption[];
  handlers: ProviderAccountCardHandlers;
  onAccountAction: AccountCardAction;
};

export type CredentialGroupsWorkspaceProps = {
  t: TranslateFn;
  notice?: ReactNode;
  error?: string | null;
  editorLocked: boolean;
  groups: CredentialGroupDirectoryItem[];
  draftRows?: AccountGroupDraftRow[];
  pilotSections?: readonly AccountsLedgerPilotSection[];
  accountCatalog?: RouteAccountCatalog;
  modelPoolOptions?: readonly string[];
  poolView?: ProviderPoolView;
  selectedGroupRowId: string | null;
  selectedGroup: AccountGroupDraftLike | null;
  selectedGroupIdInvalid: boolean;
  selectedGroupBillingInvalid: boolean;
  selectedGroupMembers: GroupMemberCandidate[];
  memberCandidates: GroupMemberCandidate[];
  memberQuery: string;
  memberMode: "all" | "members" | "ungrouped";
  accountCards?: EntitlementAccountCardBridge;
  onSelectGroup: (rowId: string) => void;
  onAddGroup: () => void;
  onCreatePoolInline?: (name?: string) => string | null;
  onUpdateField: (
    rowId: string,
    field: "groupId" | "name" | "description" | "billingMultiplier" | "notes",
    value: string,
  ) => void;
  onToggleEnabled: (rowId: string, enabled: boolean) => void;
  onRemoveGroup: (rowId: string) => void;
  onMemberQueryChange: (value: string) => void;
  onMemberModeChange: (value: "all" | "members" | "ungrouped") => void;
  onToggleMember: (rowId: string, accountId: string) => void;
  onToggleWholePool?: (
    rowId: string,
    providerIds: readonly string[],
    accountIds: readonly string[],
  ) => void;
  onToggleSingleAccount?: (
    rowId: string,
    providerIds: readonly string[],
    poolAccountIds: readonly string[],
    accountId: string,
  ) => void;
  onTogglePoolEnabledInGroup?: (
    rowId: string,
    providerIds: readonly string[],
    enabled: boolean,
  ) => void;
  onRemovePoolFromGroup?: (
    rowId: string,
    providerIds: readonly string[],
    accountIds: readonly string[],
  ) => void;
  onToggleAccountEnabledInGroup?: (
    rowId: string,
    accountId: string,
    enabled: boolean,
  ) => void;
  onRemoveAccountFromGroup?: (
    rowId: string,
    providerIds: readonly string[],
    poolAccountIds: readonly string[],
    accountId: string,
  ) => void;
  onToggleModelEnabledInGroup?: (
    rowId: string,
    model: string,
    enabled: boolean,
  ) => void;
  onUpdateModelRuleInGroup?: (
    rowId: string,
    model: string,
    patch: { toggleProviderIds?: readonly string[]; toggleAccountId?: string; reset?: boolean },
  ) => void;
  onUpdatePreModelMappingInGroup?: (
    rowId: string,
    patch: { mappings?: Record<string, string>; enabled?: boolean },
  ) => void;
};
