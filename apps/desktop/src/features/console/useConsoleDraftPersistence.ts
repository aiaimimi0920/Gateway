import { useCallback, useEffect, useMemo, useRef } from "react";
import { pushAppToast } from "../../components/AppToast";
import type { useConsoleRouteDraft } from "./useConsoleRouteDraft";
import type { useConsoleRouteData } from "./useConsoleRouteData";
import type { useConsoleActionIdentity } from "./useConsoleActionIdentity";
import { commitRouteDraft } from "./commitRouteDraft";

type RouteDraft = ReturnType<typeof useConsoleRouteDraft>;
type RouteData = ReturnType<typeof useConsoleRouteData>;
type ActionIdentity = ReturnType<typeof useConsoleActionIdentity>;
type ConsoleDraftPersistenceOptions = {
  routeConfig: RouteData["routeConfig"];
  managementToken: string | null;
  secretGrant: string | null;
  editorLocked: boolean;
  selectedGroupIdInvalid: boolean;
  selectedGroupBillingInvalid: boolean;
  editorText: RouteDraft["editorText"];
  commitMessage: RouteDraft["commitMessage"];
  secretPatches: RouteDraft["secretPatches"];
  draftDirty: RouteDraft["draftDirty"];
  draftDocumentState: RouteDraft["draftDocumentState"];
  incompleteAccountGroupDraftCount: RouteDraft["incompleteAccountGroupDraftCount"];
  parseDraft: RouteDraft["parseDraft"];
  setRouteConfig: RouteData["setRouteConfig"];
  refresh: RouteData["refresh"];
  setError: RouteData["setError"];
  consoleActionGenerationRef: ActionIdentity["consoleActionGenerationRef"];
  beginConsoleActionRequest: ActionIdentity["beginConsoleActionRequest"];
  isConsoleActionRequestCurrent: ActionIdentity["isConsoleActionRequestCurrent"];
  isConsoleActionRecoveryCurrent: ActionIdentity["isConsoleActionRecoveryCurrent"];
  setActionBusy: ActionIdentity["setActionBusy"];
  handleSecretAccessRequiredError: (cause: unknown, isCurrentRequest: () => boolean) => "not-required" | "recovered" | "stale";
  t: (zh: string, en: string) => string;
};

export function useConsoleDraftPersistence({
  routeConfig,
  managementToken,
  secretGrant,
  editorLocked,
  selectedGroupIdInvalid,
  selectedGroupBillingInvalid,
  editorText,
  commitMessage,
  secretPatches,
  draftDirty,
  draftDocumentState,
  incompleteAccountGroupDraftCount,
  parseDraft,
  setRouteConfig,
  refresh,
  setError,
  consoleActionGenerationRef,
  beginConsoleActionRequest,
  isConsoleActionRequestCurrent,
  isConsoleActionRecoveryCurrent,
  setActionBusy,
  handleSecretAccessRequiredError,
  t,
}: ConsoleDraftPersistenceOptions) {
  /** The draft state autosave has already committed, so it commits it once. */
  const autosaveSignatureRef = useRef<{
    editorText: string;
    commitMessage: string;
    secretPatchesKey: string;
    grantKey: string;
  } | null>(null);
  const saving = useRef<ReturnType<ActionIdentity["beginConsoleActionRequest"]> | null>(null);

  // Persistence also owns the navigation guard until the same draft is saved.
  useEffect(() => {
    if (!draftDirty) return;
    const preventAccidentalNavigation = (event: BeforeUnloadEvent) => {
      event.preventDefault();
      event.returnValue = "";
    };
    window.addEventListener("beforeunload", preventAccidentalNavigation);
    return () => window.removeEventListener("beforeunload", preventAccidentalNavigation);
  }, [draftDirty]);

  const handleSave = useCallback(
    async (options?: { silent?: boolean }) => {
      if (saving.current && isConsoleActionRequestCurrent(saving.current)) return;
      if (!managementToken) {
        setError(t("当前没有可用的 Gateway 管理密钥。", "Gateway management token is unavailable."));
        return;
      }
      const actionRequest = beginConsoleActionRequest(managementToken);
      saving.current = actionRequest;
      setActionBusy("save");
      setError(null);
      try {
        const draft = parseDraft();
        const result = await commitRouteDraft(actionRequest, routeConfig, draft, () => isConsoleActionRequestCurrent(actionRequest));
        if (!result || !isConsoleActionRequestCurrent(actionRequest)) {
          return;
        }
        setRouteConfig({ routeConfig: result.routeConfig });
        // Autosave commits on every settled edit, so its successes stay quiet.
        if (!options?.silent) {
          pushAppToast(
            "success",
            t(
              `已将路由配置保存为激活修订 ${result.routeConfig.revision.id}。`,
              `Saved route config as active revision ${result.routeConfig.revision.id}.`,
            ),
          );
        }
        await refresh();
      } catch (cause) {
        const secretRecovery = handleSecretAccessRequiredError(
          cause,
          () => isConsoleActionRecoveryCurrent(actionRequest),
        );
        if (secretRecovery !== "not-required") {
          return;
        }
        if (!isConsoleActionRequestCurrent(actionRequest)) {
          return;
        }
        setError(cause instanceof Error ? cause.message : String(cause));
      } finally {
        if (saving.current === actionRequest) {
          saving.current = null;
          if (actionRequest.generation === consoleActionGenerationRef.current) setActionBusy(null);
        }
      }
    },
    [
      beginConsoleActionRequest,
      consoleActionGenerationRef,
      handleSecretAccessRequiredError,
      isConsoleActionRecoveryCurrent,
      isConsoleActionRequestCurrent,
      managementToken,
      parseDraft,
      routeConfig,
      refresh,
      setActionBusy,
      setError,
      setRouteConfig,
      t,
    ],
  );
  // Every card edit stages into the same draft, and there is no commit button
  // any more, so a settled draft commits itself. The signature ref makes each
  // draft state commit at most once: a rejected commit surfaces through
  // `error` and waits for the next edit instead of retrying in a loop.
  const { changesSecrets, secretPatchesKey } = useMemo(() => {
    const hasChanges = secretPatches.some((patch) => patch.operation !== "keep");
    return {
      changesSecrets: hasChanges,
      secretPatchesKey: hasChanges ? JSON.stringify(secretPatches) : "",
    };
  }, [secretPatches]);
  // A newly confirmed grant permits one retry of the same rejected secret edit.
  // Other failures still wait for an edit; never loop on network/server errors.
  const grantKey = changesSecrets ? secretGrant ?? "" : "";
  const autosaveReady =
    !editorLocked &&
    (!changesSecrets || Boolean(secretGrant)) &&
    draftDirty &&
    !draftDocumentState.invalid &&
    incompleteAccountGroupDraftCount === 0 &&
    !selectedGroupIdInvalid &&
    !selectedGroupBillingInvalid;
  const committed = autosaveSignatureRef.current;
  const alreadyCommitted =
    committed !== null &&
    committed.editorText === editorText &&
    committed.commitMessage === commitMessage &&
    committed.secretPatchesKey === secretPatchesKey &&
    committed.grantKey === grantKey;
  const autosavePending = autosaveReady && !alreadyCommitted;
  useEffect(() => {
    if (!autosavePending) {
      return;
    }
    // Inline id/name fields fire per keystroke, so the draft has to settle first.
    const timer = window.setTimeout(() => {
      autosaveSignatureRef.current = {
        editorText,
        commitMessage,
        secretPatchesKey,
        grantKey,
      };
      void handleSave({ silent: true });
    }, 1200);
    return () => window.clearTimeout(timer);
  }, [autosavePending, commitMessage, editorText, grantKey, handleSave, secretPatchesKey]);

  return { autosavePending, retrySave: handleSave };
}
