import { useCallback, useState, type Dispatch, type SetStateAction } from "react";
import type { ConsoleRouteDocument } from "../../api/contracts";
import { pushAppToast } from "../../components/AppToast";
import { parseRouteDocument } from "./routeDocument";
import {
  type AccountGroupDraftRow,
  type AccountGroupCreateValue,
  accountGroupCreateValidation,
  createAccountGroupDraftRow,
  accountGroupDraftHasInput,
  accountGroupDraftNeedsId,
  parseAccountGroupBillingMultiplier,
} from "./accountGroupDraft";
import {
  createInlinePoolDraftRow,
  reduceAccountEnabledInGroup,
  reduceModelEnabledInGroup,
  reduceModelRuleInGroup,
  reducePoolEnabledInGroup,
  reducePreModelMappingInGroup,
  reduceRemoveAccountFromGroup,
  reduceRemovePoolFromGroup,
  reduceSingleAccountSelectionToggle,
  reduceWholeCredentialPoolToggle,
  serializeAccountGroupDraftRow,
} from "./entitlementPoolMutations";
import {
  ACCOUNT_GROUP_ID_REQUIRED_ERROR_ZH,
  ACCOUNT_GROUP_ID_REQUIRED_ERROR_EN,
  ACCOUNT_GROUP_BILLING_MULTIPLIER_ERROR_ZH,
  ACCOUNT_GROUP_BILLING_MULTIPLIER_ERROR_EN,
} from "./useConsoleRouteDraft";

const ACCOUNT_GROUP_EDITOR_JSON_ERROR =
  "Fix Route document JSON before using the structured account-group editor.";

type AccountGroupEditorOptions = {
  editorText: string;
  accountGroupDraftRows: AccountGroupDraftRow[];
  setAccountGroupDraftRows: Dispatch<SetStateAction<AccountGroupDraftRow[]>>;
  setError: Dispatch<SetStateAction<string | null>>;
  replaceEditorDocument: (document: ConsoleRouteDocument, syncStructuredEditors?: boolean) => void;
  setSelectedAccountGroupRowId: Dispatch<SetStateAction<string | null>>;
  setGroupMemberQuery: Dispatch<SetStateAction<string>>;
  setGroupMemberMode: Dispatch<SetStateAction<"all" | "members" | "ungrouped">>;
  t: (zh: string, en: string) => string;
};

export function useAccountGroupEditor({
  editorText,
  accountGroupDraftRows,
  setAccountGroupDraftRows,
  setError,
  replaceEditorDocument,
  setSelectedAccountGroupRowId,
  setGroupMemberQuery,
  setGroupMemberMode,
  t,
}: AccountGroupEditorOptions) {
  const [accountGroupDialogOpen, setAccountGroupDialogOpen] = useState(false);

  const applyAccountGroupDraftRows = useCallback(
    (nextRows: AccountGroupDraftRow[]) => {
      let document: ConsoleRouteDocument;
      try {
        document = parseRouteDocument(editorText);
      } catch {
        setError(ACCOUNT_GROUP_EDITOR_JSON_ERROR);
        return false;
      }
      setError((current) =>
        current === ACCOUNT_GROUP_EDITOR_JSON_ERROR ||
        current === ACCOUNT_GROUP_ID_REQUIRED_ERROR_ZH ||
        current === ACCOUNT_GROUP_ID_REQUIRED_ERROR_EN ||
        current === ACCOUNT_GROUP_BILLING_MULTIPLIER_ERROR_ZH ||
        current === ACCOUNT_GROUP_BILLING_MULTIPLIER_ERROR_EN
          ? null
          : current,
      );

      const nextGroups = [];
      for (const row of nextRows) {
        if (!accountGroupDraftHasInput(row)) {
          continue;
        }
        if (accountGroupDraftNeedsId(row)) {
          setAccountGroupDraftRows(nextRows);
          setError(t(ACCOUNT_GROUP_ID_REQUIRED_ERROR_ZH, ACCOUNT_GROUP_ID_REQUIRED_ERROR_EN));
          return false;
        }
        const billingMultiplier = parseAccountGroupBillingMultiplier(row.billingMultiplier);
        if (billingMultiplier === null) {
          setAccountGroupDraftRows(nextRows);
          setError(
            t(ACCOUNT_GROUP_BILLING_MULTIPLIER_ERROR_ZH, ACCOUNT_GROUP_BILLING_MULTIPLIER_ERROR_EN),
          );
          return false;
        }
        nextGroups.push(serializeAccountGroupDraftRow(row, billingMultiplier));
      }

      if (nextGroups.length > 0) {
        (document as Record<string, unknown>).account_groups = nextGroups;
      } else {
        delete (document as Record<string, unknown>).account_groups;
      }
      setAccountGroupDraftRows(nextRows);
      replaceEditorDocument(document);
      return true;
    },
    [editorText, replaceEditorDocument, setAccountGroupDraftRows, setError, t],
  );

  const mutateRow = useCallback(
    (rowId: string, updater: (row: AccountGroupDraftRow) => AccountGroupDraftRow) => {
      applyAccountGroupDraftRows(
        accountGroupDraftRows.map((row) => (row.id === rowId ? updater(row) : row)),
      );
    },
    [accountGroupDraftRows, applyAccountGroupDraftRows],
  );

  const addAccountGroupRow = useCallback(() => setAccountGroupDialogOpen(true), []);

  const createEntitlementPoolInline = useCallback(
    (name?: string): string | null => {
      const nextRow = createInlinePoolDraftRow(
        accountGroupDraftRows.map((row) => row.groupId),
        name?.trim() || t("新权益池", "New pool"),
      );
      if (!applyAccountGroupDraftRows([...accountGroupDraftRows, nextRow])) return null;
      setSelectedAccountGroupRowId(nextRow.id);
      return nextRow.id;
    },
    [accountGroupDraftRows, applyAccountGroupDraftRows, setSelectedAccountGroupRowId, t],
  );

  const submitAccountGroup = useCallback(
    (value: AccountGroupCreateValue) => {
      if (accountGroupCreateValidation(value, accountGroupDraftRows.map((row) => row.groupId))) {
        return false;
      }
      const nextRow = createAccountGroupDraftRow(value);
      if (!applyAccountGroupDraftRows([...accountGroupDraftRows, nextRow])) return false;
      setSelectedAccountGroupRowId(nextRow.id);
      setGroupMemberQuery("");
      setGroupMemberMode("all");
      return true;
    },
    [accountGroupDraftRows, applyAccountGroupDraftRows, setGroupMemberMode, setGroupMemberQuery, setSelectedAccountGroupRowId],
  );

  const updateAccountGroupRow = useCallback(
    (
      rowId: string,
      field: "groupId" | "name" | "description" | "billingMultiplier" | "notes",
      value: string,
    ) => mutateRow(rowId, (row) => ({ ...row, [field]: value })),
    [mutateRow],
  );

  const updateAccountGroupEnabled = useCallback(
    (rowId: string, enabled: boolean) => mutateRow(rowId, (row) => ({ ...row, enabled })),
    [mutateRow],
  );

  const toggleAccountGroupMember = useCallback(
    (rowId: string, providerCredentialId: string) =>
      mutateRow(rowId, (row) => {
        const exists = row.providerCredentialIds.includes(providerCredentialId);
        return {
          ...row,
          providerCredentialIds: exists
            ? row.providerCredentialIds.filter((v) => v !== providerCredentialId)
            : [...row.providerCredentialIds, providerCredentialId],
        };
      }),
    [mutateRow],
  );

  const toggleGroupWholeCredentialPool = useCallback(
    (rowId: string, providerIds: readonly string[], accountIds: readonly string[]) =>
      mutateRow(rowId, (row) => reduceWholeCredentialPoolToggle(row, providerIds, accountIds)),
    [mutateRow],
  );

  const toggleGroupSingleAccount = useCallback(
    (rowId: string, providerIds: readonly string[], poolAccountIds: readonly string[], accountId: string) =>
      mutateRow(rowId, (row) => reduceSingleAccountSelectionToggle(row, providerIds, poolAccountIds, accountId)),
    [mutateRow],
  );

  const toggleGroupCredentialPoolEnabled = useCallback(
    (rowId: string, providerIds: readonly string[], enabled: boolean) =>
      mutateRow(rowId, (row) => reducePoolEnabledInGroup(row, providerIds, enabled)),
    [mutateRow],
  );

  const removeGroupCredentialPool = useCallback(
    (rowId: string, providerIds: readonly string[], accountIds: readonly string[]) =>
      mutateRow(rowId, (row) => reduceRemovePoolFromGroup(row, providerIds, accountIds)),
    [mutateRow],
  );

  const toggleGroupAccountEnabled = useCallback(
    (rowId: string, accountId: string, enabled: boolean) =>
      mutateRow(rowId, (row) => reduceAccountEnabledInGroup(row, accountId, enabled)),
    [mutateRow],
  );

  const removeGroupAccount = useCallback(
    (rowId: string, providerIds: readonly string[], poolAccountIds: readonly string[], accountId: string) =>
      mutateRow(rowId, (row) => reduceRemoveAccountFromGroup(row, providerIds, poolAccountIds, accountId)),
    [mutateRow],
  );

  const toggleGroupModelEnabled = useCallback(
    (rowId: string, model: string, enabled: boolean) =>
      mutateRow(rowId, (row) => reduceModelEnabledInGroup(row, model, enabled)),
    [mutateRow],
  );

  const updateGroupModelRule = useCallback(
    (
      rowId: string,
      model: string,
      patch: { toggleProviderIds?: readonly string[]; toggleAccountId?: string; reset?: boolean },
    ) => mutateRow(rowId, (row) => reduceModelRuleInGroup(row, model, patch)),
    [mutateRow],
  );

  const updateGroupPreModelMapping = useCallback(
    (
      rowId: string,
      patch: { mappings?: Record<string, string>; enabled?: boolean },
    ) => mutateRow(rowId, (row) => reducePreModelMappingInGroup(row, patch)),
    [mutateRow],
  );

  const setAccountRoutingGroup = useCallback(
    (providerCredentialId: string, groupId: string) => {
      const normalizedGroupId = groupId.trim();
      if (
        normalizedGroupId.length > 0 &&
        !accountGroupDraftRows.some((row) => row.groupId.trim() === normalizedGroupId)
      ) {
        setError(t("所选分组池不存在。", "The selected routing pool does not exist."));
        return;
      }
      applyAccountGroupDraftRows(
        accountGroupDraftRows.map((row) => {
          const withoutAccount = row.providerCredentialIds.filter(
            (value) => value !== providerCredentialId,
          );
          if (row.groupId.trim() === normalizedGroupId) {
            return {
              ...row,
              excludedCredentialIds: row.excludedCredentialIds.filter((v) => v !== providerCredentialId),
              providerCredentialIds: [...withoutAccount, providerCredentialId],
            };
          }
          const isWholeBound = row.providerIds.length > 0;
          return {
            ...row,
            providerCredentialIds: withoutAccount,
            excludedCredentialIds:
              isWholeBound && row.groupId.trim() !== "default" && !row.excludedCredentialIds.includes(providerCredentialId)
                ? [...row.excludedCredentialIds, providerCredentialId]
                : row.excludedCredentialIds,
          };
        }),
      );
      pushAppToast(
        "info",
        normalizedGroupId.length > 0
          ? t(
              `账号已绑定到分组池 ${normalizedGroupId}，保存路由配置后生效。`,
              `The account is assigned to ${normalizedGroupId}; save the route config to apply it.`,
            )
          : t(
              "账号已设为未分组，保存路由配置后生效。",
              "The account is now ungrouped; save the route config to apply it.",
            ),
      );
    },
    [accountGroupDraftRows, applyAccountGroupDraftRows, setError, t],
  );

  const removeAccountGroupRow = useCallback(
    (rowId: string) => {
      const nextRows = accountGroupDraftRows.filter((row) => row.id !== rowId);
      applyAccountGroupDraftRows(nextRows);
      setSelectedAccountGroupRowId((current) =>
        current === rowId ? nextRows[0]?.id ?? null : current,
      );
    },
    [accountGroupDraftRows, applyAccountGroupDraftRows, setSelectedAccountGroupRowId],
  );

  return {
    accountGroupDialogOpen,
    setAccountGroupDialogOpen,
    submitAccountGroup,
    addAccountGroupRow,
    createEntitlementPoolInline,
    updateAccountGroupRow,
    updateAccountGroupEnabled,
    toggleAccountGroupMember,
    toggleGroupWholeCredentialPool,
    toggleGroupSingleAccount,
    toggleGroupCredentialPoolEnabled,
    removeGroupCredentialPool,
    toggleGroupAccountEnabled,
    removeGroupAccount,
    toggleGroupModelEnabled,
    updateGroupModelRule,
    updateGroupPreModelMapping,
    setAccountRoutingGroup,
    removeAccountGroupRow,
  };
}
