import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ConsoleApi } from "../../api/console";
import type { ConsoleGeminiAuthFamily, ConsoleGeminiAuthSession } from "../../api/contracts";
import { GatewayApiError, isAuthenticationError } from "../../api/errors";
import { canManuallyCompleteGeminiAuthSession, isGeminiAuthSessionTerminal } from "./geminiCredentialDraft";

type GeminiManualAddDialogState = {
  targetFamily: ConsoleGeminiAuthFamily;
  providerId: string;
  session: ConsoleGeminiAuthSession | null;
  busy: boolean;
  importMethod?: "browser" | "system_browser" | "json";
};

type GeminiManualAddSessionOptions = {
  api: ConsoleApi;
  managementToken: string | null;
  applyGeminiManualAddSessionResult: (session: ConsoleGeminiAuthSession) => void;
  setError: (error: string | null) => void;
  t: (zh: string, en: string) => string;
  jsonImportContext?: { revision?: string; secretGrant: string | null; draftDirty?: boolean };
};

export function useGeminiManualAddSession({
  api, managementToken, applyGeminiManualAddSessionResult, setError, t, jsonImportContext,
}: GeminiManualAddSessionOptions) {
  const [geminiManualAddDialogState, setGeminiManualAddDialogState] =
    useState<GeminiManualAddDialogState | null>(null);
  const [pollRevision, setPollRevision] = useState(0);
  const geminiManualAddPollTimeoutRef = useRef<number | null>(null);
  const lifecycleGeneration = useRef(0);
  const responseSequence = useRef(0);
  const completionPending = useRef(false);
  const applyLatestResult = useRef(applyGeminiManualAddSessionResult);
  useLayoutEffect(() => {
    applyLatestResult.current = applyGeminiManualAddSessionResult;
  }, [applyGeminiManualAddSessionResult]);
  const jsonContext = useRef(jsonImportContext);
  const jsonContextEpoch = useRef(0);
  const systemContextEpoch = useRef(0);
  const systemBinding = useRef<{ epoch: number; providerId: string; family: ConsoleGeminiAuthFamily; ownerGrant: string; id?: string } | null>(null);
  useLayoutEffect(() => {
    jsonContext.current = jsonImportContext;
    jsonContextEpoch.current += 1;
  }, [jsonImportContext?.revision, jsonImportContext?.secretGrant, jsonImportContext?.draftDirty]);
  // A routine nonempty grant renewal is not revocation. Losing access even briefly is.
  // Keep the original owner capability in memory; every poll still needs a current grant.
  const hasSecretAccess = Boolean(jsonImportContext?.secretGrant);
  useLayoutEffect(() => {
    systemContextEpoch.current += 1;
  }, [jsonImportContext?.revision, hasSecretAccess, jsonImportContext?.draftDirty]);

  // Closing, replacing the host/session, or unmounting invalidates pending results.
  useLayoutEffect(() => {
    setGeminiManualAddDialogState(null);
    completionPending.current = false;
    return () => {
      lifecycleGeneration.current += 1;
      systemBinding.current = null;
      if (geminiManualAddPollTimeoutRef.current !== null) {
        window.clearTimeout(geminiManualAddPollTimeoutRef.current);
        geminiManualAddPollTimeoutRef.current = null;
      }
    };
  }, [api, managementToken]);

  const rejectSystemResult = useCallback((message: string) => {
    lifecycleGeneration.current += 1;
    systemBinding.current = null;
    if (geminiManualAddPollTimeoutRef.current !== null) window.clearTimeout(geminiManualAddPollTimeoutRef.current);
    geminiManualAddPollTimeoutRef.current = null;
    setGeminiManualAddDialogState(null);
    setError(message);
  }, [setError]);
  const matchesSystemResult = (session: ConsoleGeminiAuthSession, binding: NonNullable<typeof systemBinding.current>) =>
    session.browserMode === "system" && (!binding.id || session.id === binding.id)
    && session.providerId === binding.providerId && session.targetFamily === binding.family
    && (session.status !== "succeeded" || (session.generatedDrafts.length > 0
      && session.generatedDrafts.every(draft => draft.providerId === binding.providerId)));

  const refreshGeminiManualAddSession = useCallback(
    async (sessionId: string) => {
      if (!managementToken || completionPending.current) {
        return;
      }
      const generation = lifecycleGeneration.current;
      const sequence = ++responseSequence.current;
      const binding = systemBinding.current;
      const requestGrant = jsonContext.current?.secretGrant;
      if (binding && binding.epoch !== systemContextEpoch.current) {
        rejectSystemResult(t("配置草稿或敏感信息授权已改变，请保存当前编辑后重新开始登录导入。", "Configuration draft or secret access changed; save your edits and restart sign-in import."));
        return;
      }
      let response: Awaited<ReturnType<ConsoleApi["getGeminiAuthSession"]>>;
      try {
        response = binding
          ? await api.getGeminiAuthSession(managementToken, sessionId, requestGrant ?? undefined, binding.ownerGrant)
          : await api.getGeminiAuthSession(managementToken, sessionId);
      } catch (cause) {
        if (generation === lifecycleGeneration.current && sequence === responseSequence.current) {
          if (binding && binding.epoch !== systemContextEpoch.current) {
            rejectSystemResult(t("配置草稿或授权已改变，请重新开始登录导入。", "Configuration draft or access changed; restart sign-in import."));
            return;
          }
          if (binding && isAuthenticationError(cause)) {
            // Only a stale in-flight grant rejection may retry after a successful renewal.
            if (cause.status === 403 && cause.code === "console_secret_access_required"
              && jsonContext.current?.secretGrant && jsonContext.current.secretGrant !== requestGrant) return;
            rejectSystemResult(t("登录导入授权已失效，请重新确认敏感信息权限后重试。", "Import authorization expired; confirm secret access and try again."));
            return;
          }
          if (binding && cause instanceof GatewayApiError && (cause.status === 404 || cause.status === 405)) {
            rejectSystemResult(t("登录会话已失效或服务端不支持授权查询，请关闭录入浏览器，使用配套版本重新导入。", "The login session is unavailable or the server does not support authorized polling. Close the sign-in browser and restart import with matching versions."));
            return;
          }
          setError(cause instanceof Error ? cause.message : String(cause));
        }
        return;
      } finally {
        // A waiting response may keep the same updatedAt; every settled read must rearm polling.
        if (generation === lifecycleGeneration.current && sequence === responseSequence.current) {
          setPollRevision((revision) => revision + 1);
        }
      }
      if (generation !== lifecycleGeneration.current || sequence !== responseSequence.current) return;
      if (binding && (binding.epoch !== systemContextEpoch.current || !matchesSystemResult(response.session, binding))) {
        rejectSystemResult(t("登录结果与本次授权或目标不匹配，请重新导入。", "The login result does not match this authorization or target; import again."));
        return;
      }
      setGeminiManualAddDialogState((current) => {
        if (!current || current.session?.id !== sessionId) {
          return current;
        }
        return {
          ...current,
          busy: false,
          session: response.session,
        };
      });
      if (isGeminiAuthSessionTerminal(response.session.status)) {
        systemBinding.current = null;
        applyLatestResult.current(response.session);
      }
    },
    [api, applyGeminiManualAddSessionResult, managementToken, setError, rejectSystemResult, t],
  );

  const requestGeminiManualAddCompletion = useCallback(async () => {
    const session = geminiManualAddDialogState?.session ?? null;
    if (!managementToken || !session || completionPending.current || !canManuallyCompleteGeminiAuthSession(session)) {
      return;
    }
    const sessionId = session.id;
    const generation = lifecycleGeneration.current;
    // A completion supersedes earlier reads; polls wait until it settles.
    const sequence = ++responseSequence.current;
    completionPending.current = true;
    setError(null);
    setGeminiManualAddDialogState((current) =>
      current
        ? {
            ...current,
            busy: true,
          }
        : current,
    );

    try {
      const response = await api.completeGeminiAuthSession(managementToken, sessionId);
      if (generation !== lifecycleGeneration.current || sequence !== responseSequence.current) return;
      completionPending.current = false;
      setGeminiManualAddDialogState((current) => {
        if (!current || current.session?.id !== sessionId) {
          return current;
        }
        return {
          ...current,
          busy: false,
          session: response.session,
        };
      });
      if (isGeminiAuthSessionTerminal(response.session.status)) {
        applyLatestResult.current(response.session);
      } else {
        void refreshGeminiManualAddSession(response.session.id);
      }
    } catch (cause) {
      if (generation !== lifecycleGeneration.current || sequence !== responseSequence.current) return;
      completionPending.current = false;
      setGeminiManualAddDialogState((current) =>
        current
          ? {
              ...current,
              busy: false,
            }
          : current,
      );
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  }, [
    api,
    applyGeminiManualAddSessionResult,
    geminiManualAddDialogState?.session,
    managementToken,
    refreshGeminiManualAddSession,
    setError,
    t,
  ]);

  const closeGeminiManualAddDialog = useCallback(() => {
    lifecycleGeneration.current += 1;
    systemBinding.current = null;
    completionPending.current = false;
    if (geminiManualAddPollTimeoutRef.current !== null) {
      window.clearTimeout(geminiManualAddPollTimeoutRef.current);
      geminiManualAddPollTimeoutRef.current = null;
    }
    setGeminiManualAddDialogState(null);
  }, []);

  const openGeminiManualAddDialog = useCallback(
    async (targetFamily: ConsoleGeminiAuthFamily, providerId: string, accountLabel?: string, webSessionJson?: string) => {
      if (!managementToken) {
        setError(t("当前没有可用的 Gateway 管理密钥。", "Gateway management token is unavailable."));
        return;
      }
      const context = jsonContext.current;
      const contextEpoch = jsonContextEpoch.current;
      const systemEpoch = systemContextEpoch.current;
      const systemBrowser = webSessionJson === undefined && (targetFamily === "gemini-web" || targetFamily === "gemini-canvas");
      const importMethod = webSessionJson !== undefined ? "json" : systemBrowser ? "system_browser" : "browser";
      if ((webSessionJson !== undefined || systemBrowser) && (!context?.revision || !context.secretGrant)) {
        setError(t("请确认敏感信息访问权限并刷新配置后重试。", "Confirm secret access and refresh configuration first.")); return;
      }
      if (systemBrowser && context?.draftDirty) {
        setError(t("请先保存当前配置草稿，再开始普通浏览器登录导入。", "Save the current configuration draft before starting browser sign-in import."));
        return;
      }

      const generation = ++lifecycleGeneration.current;
      systemBinding.current = systemBrowser ? { epoch: systemEpoch, providerId, family: targetFamily, ownerGrant: context!.secretGrant! } : null;
      completionPending.current = false;
      if (geminiManualAddPollTimeoutRef.current !== null) {
        window.clearTimeout(geminiManualAddPollTimeoutRef.current);
        geminiManualAddPollTimeoutRef.current = null;
      }
      setError(null);
      setGeminiManualAddDialogState({
        targetFamily,
        providerId,
        session: null,
        busy: true,
        importMethod,
      });

      try {
        const request = {
          targetFamily,
          providerId,
          ...(accountLabel ? { accountLabel } : {}),
        };
        const response = systemBrowser
          ? await api.createGeminiAuthSession(managementToken, { ...request, browserMode: "system", expectedRevision: context!.revision }, context!.secretGrant!)
          : webSessionJson === undefined ? await api.createGeminiAuthSession(managementToken, request)
          : await api.createGeminiAuthSession(managementToken, { ...request, webSessionJson, expectedRevision: context!.revision }, context!.secretGrant!);
        if (generation !== lifecycleGeneration.current) return;
        if (systemBrowser && (systemEpoch !== systemContextEpoch.current
          || !systemBinding.current || !matchesSystemResult(response.session, systemBinding.current))) {
          rejectSystemResult(t("服务端登录结果、配置或授权已改变，请更新 Gateway 或重新导入。", "The login result, configuration or access changed; update Gateway or import again."));
          return;
        }
        if (systemBinding.current) systemBinding.current.id = response.session.id;
        if (webSessionJson !== undefined && (contextEpoch !== jsonContextEpoch.current
          || response.session.providerId !== providerId || response.session.targetFamily !== targetFamily)) {
          setGeminiManualAddDialogState(null); setError(t("导入目标、配置或授权已改变，请重新导入。", "Import target, revision or access changed; import again.")); return;
        }
        // Offline imports are one-shot drafts, never managed browser sessions to poll.
        if (webSessionJson !== undefined && (response.session.status !== "succeeded" || response.session.generatedDrafts.length === 0
          || response.session.generatedDrafts.some(draft => draft.providerId !== providerId))) {
          setGeminiManualAddDialogState(null); setError(t("网页 JSON 未返回有效的目标账号草稿，请重新导入。", "Web JSON did not return a valid target account draft; import again.")); return;
        }
        setGeminiManualAddDialogState({
          targetFamily,
          providerId,
          session: response.session,
          busy: false,
          importMethod,
        });
        if (isGeminiAuthSessionTerminal(response.session.status)) {
          systemBinding.current = null;
          applyLatestResult.current(response.session);
        } else {
          void refreshGeminiManualAddSession(response.session.id);
        }
      } catch (cause) {
        if (generation !== lifecycleGeneration.current) return;
        systemBinding.current = null;
        setGeminiManualAddDialogState(null);
        if (systemBrowser && systemEpoch !== systemContextEpoch.current) return;
        if (webSessionJson !== undefined && contextEpoch !== jsonContextEpoch.current) return;
        setError(cause instanceof Error ? cause.message : String(cause));
      }
    },
    [api, applyGeminiManualAddSessionResult, managementToken, refreshGeminiManualAddSession, rejectSystemResult, t],
  );

  useEffect(() => {
    if (geminiManualAddPollTimeoutRef.current !== null) {
      window.clearTimeout(geminiManualAddPollTimeoutRef.current);
      geminiManualAddPollTimeoutRef.current = null;
    }
    const sessionId = geminiManualAddDialogState?.session?.id;
    const sessionStatus = geminiManualAddDialogState?.session?.status;
    if (!sessionId || !sessionStatus || isGeminiAuthSessionTerminal(sessionStatus)) {
      return;
    }
    geminiManualAddPollTimeoutRef.current = window.setTimeout(() => {
      geminiManualAddPollTimeoutRef.current = null;
      void refreshGeminiManualAddSession(sessionId);
    }, 1500);
    return () => {
      if (geminiManualAddPollTimeoutRef.current !== null) {
        window.clearTimeout(geminiManualAddPollTimeoutRef.current);
        geminiManualAddPollTimeoutRef.current = null;
      }
    };
  }, [
    geminiManualAddDialogState?.session?.id,
    geminiManualAddDialogState?.session?.status,
    geminiManualAddDialogState?.session?.updatedAt,
    pollRevision,
    refreshGeminiManualAddSession,
  ]);

  return {
    geminiManualAddDialogState,
    requestGeminiManualAddCompletion,
    closeGeminiManualAddDialog,
    openGeminiManualAddDialog,
  };
}
