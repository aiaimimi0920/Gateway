import { buildStorageConnectionPatches, readStorageConnection, storageConnectionField, storageConnectionIdentity, storageConnectionEditError, validateStorageConnection, type StorageConnection, type StorageConnectionEdit, type StorageSecretChanges, type StorageTarget } from "./providerStorageConnection";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ConsoleRouteConfigResponse, ConsoleRouteDocument, ConsoleRouteConfigCommitRequest, ConsoleSecretPatch } from "../../api/contracts";
import { pushAppToast } from "../../components/AppToast";
import { type SecretPatchDraft, buildSecretPatches, createSecretPatchDrafts } from "./secretPatchDraft";
import { type CredentialSecretEdit, buildCredentialSecretPatches } from "./credentialDocument";
import { type ModelRouteDraftRow, modelRouteDraftRowsFromDocument } from "./modelRouteDraft";
import { type ProviderDraftRow, providerDraftRowsFromDocument } from "./providerCredentialDraft";
import { type AccountGroupDraftRow, accountGroupDraftNeedsId, parseAccountGroupBillingMultiplier, documentHasInvalidAccountGroupBillingMultiplier, documentHasIncompleteAccountGroup } from "./accountGroupDraft";
import { parseRouteDocument, formatRouteDocument, isRecord, isRouteDocument } from "./routeDocument";
import { useSiteHealthDraft } from "./useSiteHealthDraft";
import { buildSiteHealthSecretPatches, siteHealthSecretEditError } from "./siteHealthSecretDraft";
import { captureProviderCreationSecrets, providerCreationSecretPatches, type ProviderCreationSecret } from "./providerCreationSecrets";
import type { ProviderCatalogDraft } from "./providerCatalog";
import { catalogFirstAccountSecret } from "./catalogFirstAccount";

export const ACCOUNT_GROUP_ID_REQUIRED_ERROR_ZH = "分组 ID 必须填写。";
export const ACCOUNT_GROUP_ID_REQUIRED_ERROR_EN = "Group ID is required.";
export const ACCOUNT_GROUP_BILLING_MULTIPLIER_ERROR_ZH =
  "分组计费倍率必须是大于等于 0 的数字。";
export const ACCOUNT_GROUP_BILLING_MULTIPLIER_ERROR_EN =
  "Group billing multiplier must be a number greater than or equal to 0.";

type ConsoleRouteDraftOptions = {
  routeConfig: ConsoleRouteConfigResponse | null;
  hasSecretAccess: boolean;
  t: (zh: string, en: string) => string;
  invalidateCredentialProbes: () => void;
  accountGroupDraftRowsFromDocument: (document: ConsoleRouteDocument) => AccountGroupDraftRow[];
  onRouteConfigHydrated: () => void;
  setError: (value: string | null) => void;
  setSecretDialogOpen: (value: boolean) => void;
};

export function useConsoleRouteDraft({
  routeConfig,
  hasSecretAccess,
  t,
  invalidateCredentialProbes,
  accountGroupDraftRowsFromDocument,
  onRouteConfigHydrated,
  setError,
  setSecretDialogOpen,
}: ConsoleRouteDraftOptions) {
  const [editorText, setEditorText] = useState("");

  const [commitMessage, setCommitMessage] = useState("");

  const [secretDrafts, setSecretDrafts] = useState<Record<string, SecretPatchDraft>>({});

  const [storageConnectionEdits, setStorageConnectionEdits] = useState<StorageConnectionEdit[]>([]);
  const [credentialSecretEdits, setCredentialSecretEdits] = useState<CredentialSecretEdit[]>([]);
  const [creationSecrets, setCreationSecrets] = useState<ProviderCreationSecret[]>([]);
  const stageProviderCreationSecrets = useCallback((document: ConsoleRouteDocument, value: ProviderCatalogDraft) => {
    const edits = captureProviderCreationSecrets(document, value.providerId, value.secrets ?? {});
    const credentialEdit = catalogFirstAccountSecret(value);
    if ((edits.length || credentialEdit) && !hasSecretAccess) throw new Error("保存认证信息需要敏感信息权限。");
    if (credentialEdit) buildCredentialSecretPatches({ activeDocument: document, draftDocument: document, activeSecrets: [], credentialSecretEdits: [credentialEdit] });
    setCreationSecrets((current) => [...current.filter((edit) => edit.providerId !== value.providerId), ...edits]);
    if (credentialEdit) setCredentialSecretEdits(current => [...current, credentialEdit]);
  }, [hasSecretAccess]);


  const [modelRouteDraftRows, setModelRouteDraftRows] = useState<ModelRouteDraftRow[]>([]);

  const [providerDraftRows, setProviderDraftRows] = useState<ProviderDraftRow[]>([]);

  const [accountGroupDraftRows, setAccountGroupDraftRows] = useState<AccountGroupDraftRow[]>([]);

  const parsedEditorCacheRef = useRef<{
    text: string;
    document: ConsoleRouteDocument;
  } | null>(null);

  const formattedServerDocument = useMemo(
    () => (routeConfig ? formatRouteDocument(routeConfig.routeConfig.document) : ""),
    [routeConfig?.routeConfig.revision.id, routeConfig?.routeConfig.document],
  );

  const replaceEditorDocument = useCallback(
    (document: ConsoleRouteDocument, syncStructuredEditors = false) => {
      invalidateCredentialProbes();
      const formatted = formatRouteDocument(document);
      if (isRouteDocument(document)) {
        parsedEditorCacheRef.current = { text: formatted, document };
      }
      setEditorText(formatted);
      if (syncStructuredEditors) {
        setModelRouteDraftRows(modelRouteDraftRowsFromDocument(document));
        setProviderDraftRows(providerDraftRowsFromDocument(document));
        setAccountGroupDraftRows(accountGroupDraftRowsFromDocument(document));
      }
    },
    [invalidateCredentialProbes, accountGroupDraftRowsFromDocument],
  );
  const requestHealthSecretAccess = useCallback(() => setSecretDialogOpen(true), [setSecretDialogOpen]);
  const { siteHealthSecretEdits, applySiteHealth } = useSiteHealthDraft({ editorText, routeConfig, hasSecretAccess,
    replace: replaceEditorDocument, setError, requestSecretAccess: requestHealthSecretAccess });

  const activeSecretPatches = useMemo(
    () => buildSecretPatches(routeConfig, secretDrafts),
    [routeConfig, secretDrafts],
  );

  const draftDocumentState = useMemo(() => {
    if (editorText.trim().length === 0) {
      return {
        document: routeConfig?.routeConfig.document ?? null,
        invalid: false,
      };
    }
    if (parsedEditorCacheRef.current?.text === editorText) {
      return {
        document: parsedEditorCacheRef.current.document,
        invalid: false,
      };
    }
    try {
      const parsed = parseRouteDocument(editorText);
      parsedEditorCacheRef.current = { text: editorText, document: parsed };
      return {
        document: parsed,
        invalid: false,
      };
    } catch {
      return {
        document: routeConfig?.routeConfig.document ?? null,
        invalid: true,
      };
    }
  }, [editorText, routeConfig]);

  const secretPatchDraftDocument = routeConfig ? draftDocumentState.document : null;

  const secretPatches = useMemo(() => {
    if (!routeConfig || !secretPatchDraftDocument) {
      return activeSecretPatches;
    }
    return [...buildSiteHealthSecretPatches(secretPatchDraftDocument, buildStorageConnectionPatches(secretPatchDraftDocument, buildCredentialSecretPatches({
      activeDocument: routeConfig.routeConfig.document,
      draftDocument: secretPatchDraftDocument,
      activeSecrets: routeConfig.routeConfig.secrets,
      activeSecretPatches,
      credentialSecretEdits,
      strictSessionBindings: false,
    }), storageConnectionEdits), siteHealthSecretEdits), ...providerCreationSecretPatches(secretPatchDraftDocument, creationSecrets, false)];
  }, [activeSecretPatches, credentialSecretEdits, storageConnectionEdits, siteHealthSecretEdits, creationSecrets, routeConfig, secretPatchDraftDocument]);

  const draftMatchesActiveRevision = useMemo(() => {
    if (!routeConfig || draftDocumentState.invalid) {
      return false;
    }
    if (editorText.trim().length === 0) {
      return true;
    }
    return editorText === formattedServerDocument;
  }, [draftDocumentState.invalid, editorText, formattedServerDocument, routeConfig]);

  const incompleteAccountGroupDraftCount = useMemo(
    () => accountGroupDraftRows.filter(accountGroupDraftNeedsId).length,
    [accountGroupDraftRows],
  );

  const draftDirty = useMemo(() => {
    if (!routeConfig) {
      return false;
    }
    const documentChanged = editorText.trim().length > 0 && editorText !== formattedServerDocument;
    const messageChanged =
      commitMessage.trim() !== (routeConfig.routeConfig.revision.message ?? "").trim();
    const secretChanged = secretPatches.some((patch) => patch.operation !== "keep");
    return (
      documentChanged ||
      messageChanged ||
      secretChanged ||
      incompleteAccountGroupDraftCount > 0
    );
  }, [commitMessage, editorText, formattedServerDocument, incompleteAccountGroupDraftCount, routeConfig, secretPatches]);

  const buildCommitRequest = useCallback(
    (
      document: ConsoleRouteDocument,
      messageOverride?: string,
      secretPatchOverride?: ConsoleSecretPatch[],
    ): ConsoleRouteConfigCommitRequest => {
      if (!routeConfig) {
        throw new Error("Route configuration is not loaded yet.");
      }
      // Validate against the final request document, including explicit secretPatchOverride callers.
      buildCredentialSecretPatches({ activeDocument: routeConfig.routeConfig.document, draftDocument: document,
        activeSecrets: routeConfig.routeConfig.secrets, credentialSecretEdits });
      providerCreationSecretPatches(document, creationSecrets);
      const connectionError = storageConnectionEditError(document, storageConnectionEdits);
      if (connectionError) throw new Error(connectionError);
      const healthError = siteHealthSecretEditError(document, siteHealthSecretEdits);
      if (healthError) throw new Error(healthError);
      const message = messageOverride?.trim() || commitMessage.trim();
      const commitSecretPatches = secretPatchOverride ?? secretPatches;
      for (const patch of commitSecretPatches) {
        if (patch.operation !== "keep" && !hasSecretAccess) {
          throw new Error(
            t(
              "执行敏感字段替换或清空前，需要先确认敏感信息访问权限。",
              "Secret replacement or clearing requires confirmed secret access.",
            ),
          );
        }
        if (patch.operation === "replace" && (!patch.value || patch.value.trim().length === 0)) {
          throw new Error(
            t(
              `${patch.path} 的替换值不能为空。`,
              `Replacement secret for ${patch.path} cannot be empty.`,
            ),
          );
        }
      }
      return {
        expectedRevision: routeConfig.routeConfig.revision.id,
        document,
        secretPatches: commitSecretPatches,
        ...(message ? { message } : {}),
      };
    },
    [commitMessage, hasSecretAccess, routeConfig, secretPatches, credentialSecretEdits, storageConnectionEdits, siteHealthSecretEdits, creationSecrets, t],
  );

  const parseDraft = useCallback((): ConsoleRouteConfigCommitRequest => {
    const document = parseRouteDocument(editorText);
    if (
      accountGroupDraftRows.some(accountGroupDraftNeedsId)
    ) {
      throw new Error(
        t(
          ACCOUNT_GROUP_ID_REQUIRED_ERROR_ZH,
          ACCOUNT_GROUP_ID_REQUIRED_ERROR_EN,
        ),
      );
    }
    if (
      accountGroupDraftRows.some(
        (row) => parseAccountGroupBillingMultiplier(row.billingMultiplier) === null,
      ) ||
      documentHasInvalidAccountGroupBillingMultiplier(document)
    ) {
      throw new Error(
        t(
          ACCOUNT_GROUP_BILLING_MULTIPLIER_ERROR_ZH,
          ACCOUNT_GROUP_BILLING_MULTIPLIER_ERROR_EN,
        ),
      );
    }
    if (documentHasIncompleteAccountGroup(document)) {
      throw new Error(
        t(
          ACCOUNT_GROUP_ID_REQUIRED_ERROR_ZH,
          ACCOUNT_GROUP_ID_REQUIRED_ERROR_EN,
        ),
      );
    }
    return buildCommitRequest(document);
  }, [accountGroupDraftRows, buildCommitRequest, editorText, t]);

  const updateProviderStoragePassword = useCallback(
    (providerId: string, password: string): boolean => {
      if (!hasSecretAccess) {
        setSecretDialogOpen(true);
        pushAppToast(
          "info",
          t(
            "编辑存储密码前需要先确认敏感信息访问权限。",
            "Confirm secret access before editing the storage password.",
          ),
        );
        return false;
      }
      const providerIndex = routeConfig?.routeConfig.document.providers.findIndex(
        (provider) => isRecord(provider) && provider.id === providerId,
      );
      if (providerIndex === undefined || providerIndex < 0) {
        setError(t(`找不到服务商 ${providerId}。`, `Provider ${providerId} could not be found.`));
        return false;
      }
      const path = `/providers/${providerIndex}/credential_storage_password`;
      if (!routeConfig?.routeConfig.secrets.some((secret) => secret.path === path)) {
        setError(t("当前服务商未提供存储密码字段。", "The provider has no storage password field."));
        return false;
      }
      setSecretDrafts((current) => ({
        ...current,
        [path]: { operation: "replace", value: password },
      }));
      setError(null);
      pushAppToast(
        "success",
        t("存储密码已写入当前路由草稿，请保存配置后生效。", "Storage password added to the route draft; save the configuration to apply it."),
      );
      return true;
    },
    [hasSecretAccess, routeConfig, setError, setSecretDialogOpen, t],
  );

  const updateProviderStorageConnection = useCallback((providerId: string, target: StorageTarget,
    connection: StorageConnection, secrets: StorageSecretChanges): boolean => {
    const clean = readStorageConnection(connection);
    const invalid = clean ? validateStorageConnection(clean) : "Invalid storage connection";
    if (!clean || invalid) { setError(invalid); return false; }
    try {
      const document = parseRouteDocument(editorText);
      const provider = document.providers.find((entry) => isRecord(entry) && entry.id === providerId);
      if (!isRecord(provider)) return false;
      const field = storageConnectionField(target);
      const changedIdentity = storageConnectionIdentity(readStorageConnection(provider[field])) !== storageConnectionIdentity(clean);
      const activeIndex = routeConfig?.routeConfig.document.providers.findIndex((entry) => isRecord(entry) && entry.id === providerId);
      const configured = routeConfig?.routeConfig.secrets.some((entry) => entry.configured && entry.path.startsWith(`/providers/${activeIndex}/${field}/`));
      const prior = storageConnectionEdits.find((entry) => entry.providerId === providerId && entry.target === target);
      if (!hasSecretAccess && (Object.keys(secrets).length > 0 || (changedIdentity && (configured || prior)))) {
        setSecretDialogOpen(true);
        pushAppToast("info", t("修改云存储认证前需要先确认敏感信息访问权限。", "Confirm secret access before changing cloud authentication."));
        return false;
      }
      provider[field] = clean;
      setStorageConnectionEdits((current) => [...current.filter((entry) => entry.providerId !== providerId || entry.target !== target),
        { providerId, target, connectionIdentity: storageConnectionIdentity(clean),
          secrets: { ...(prior?.connectionIdentity === storageConnectionIdentity(clean) ? prior.secrets : {}), ...secrets } }]);
      replaceEditorDocument(document, true);
      setError(null);
      return true;
    } catch {
      setError(t("当前路由草稿不可解析。", "The current route draft is invalid."));
      return false;
    }
  }, [editorText, hasSecretAccess, routeConfig, storageConnectionEdits, replaceEditorDocument, setError, setSecretDialogOpen, t]);

  useEffect(() => {
    if (!routeConfig) {
      return;
    }
    if (isRouteDocument(routeConfig.routeConfig.document)) {
      parsedEditorCacheRef.current = {
        text: formattedServerDocument,
        document: routeConfig.routeConfig.document,
      };
    }
    setEditorText(formattedServerDocument);
    setCommitMessage(routeConfig.routeConfig.revision.message ?? "");
    setSecretDrafts(createSecretPatchDrafts(routeConfig));
    setCredentialSecretEdits([]);
    setCreationSecrets([]);
    setStorageConnectionEdits([]);
    // Preserve dependent UI/probe resets between draft-value and row hydration.
    onRouteConfigHydrated();
    setModelRouteDraftRows(modelRouteDraftRowsFromDocument(routeConfig.routeConfig.document));
    setProviderDraftRows(providerDraftRowsFromDocument(routeConfig.routeConfig.document));
    setAccountGroupDraftRows(accountGroupDraftRowsFromDocument(routeConfig.routeConfig.document));
  }, [accountGroupDraftRowsFromDocument, formattedServerDocument, onRouteConfigHydrated, routeConfig]);

  return {
    stageProviderCreationSecrets,
    applySiteHealth,
    siteHealthSecretEdits,
    editorText,
    setEditorText,
    commitMessage,
    setCommitMessage,
    secretDrafts,
    setSecretDrafts,
    credentialSecretEdits,
    setCredentialSecretEdits,
    modelRouteDraftRows,
    setModelRouteDraftRows,
    providerDraftRows,
    setProviderDraftRows,
    accountGroupDraftRows,
    setAccountGroupDraftRows,
    activeSecretPatches,
    secretPatches,
    draftDocumentState,
    draftMatchesActiveRevision,
    incompleteAccountGroupDraftCount,
    draftDirty,
    buildCommitRequest,
    parseDraft,
    replaceEditorDocument,
    updateProviderStoragePassword,
    updateProviderStorageConnection,
  };
}
