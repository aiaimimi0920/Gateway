import { useEffect, useRef } from "react";
import { dismissAppToast, pushAppToast, type AppToastLevel } from "../../components/AppToast";

type RouteDiagnosticLike = {
  code: string;
  path: string;
  message: string;
};

export type ConsoleFeedbackToastsInput = {
  routeLoaded: boolean;
  mutationSupported: boolean;
  error: string | null;
  activeRouteDiagnostics: readonly RouteDiagnosticLike[];
  accountGroupSummaryError: string | null;
  draftInvalid: boolean;
  providerCredentialInventoryError: string | null;
  credentialPoolAutomationError: string | null;
  credentialRefillError: string | null;
  telemetryError: string | null;
  t: (zh: string, en: string) => string;
};

function useChannelToast(key: string | null, level: AppToastLevel, message: string | null) {
  const lastKeyRef = useRef<string | null>(null);
  const toastIdRef = useRef<number | null>(null);
  useEffect(() => {
    if (!key || !message) {
      if (toastIdRef.current !== null) {
        dismissAppToast(toastIdRef.current);
        toastIdRef.current = null;
      }
      lastKeyRef.current = null;
      return;
    }
    if (lastKeyRef.current === key) {
      return;
    }
    if (toastIdRef.current !== null) {
      dismissAppToast(toastIdRef.current);
    }
    lastKeyRef.current = key;
    toastIdRef.current = pushAppToast(level, message);
  }, [key, level, message]);
}

/**
 * Emits transient top-right toast notifications instead of mounting inline
 * alert banners inside workspace layouts.
 */
export function useConsoleFeedbackToasts({
  routeLoaded,
  mutationSupported,
  error,
  activeRouteDiagnostics,
  accountGroupSummaryError,
  draftInvalid,
  providerCredentialInventoryError,
  credentialPoolAutomationError,
  credentialRefillError,
  telemetryError,
  t,
}: ConsoleFeedbackToastsInput) {
  const readOnlyMessage =
    routeLoaded && !mutationSupported
      ? t(
          "当前实例是只读模式：route-config runtime 没有启用写入支持，浏览器控制台暂时只能查看。",
          "This instance is read only: route-config mutation support is disabled, so this browser console is currently view-only.",
        )
      : null;
  useChannelToast(readOnlyMessage ? "readonly" : null, "warning", readOnlyMessage);

  useChannelToast(error ? `err:${error}` : null, "error", error);

  const diagKey =
    activeRouteDiagnostics.length > 0
      ? activeRouteDiagnostics.map((d) => `${d.code}:${d.path}:${d.message}`).join("|")
      : null;
  const diagMessage =
    activeRouteDiagnostics.length > 0
      ? `${t(
          `当前激活路由有 ${activeRouteDiagnostics.length} 条需要处理的诊断：`,
          `${activeRouteDiagnostics.length} active route diagnostic(s): `,
        )}${activeRouteDiagnostics.map((d) => `${d.code} (${d.path}) ${d.message}`).join("；")}`
      : null;
  useChannelToast(diagKey, "error", diagMessage);

  const summaryMsg = accountGroupSummaryError
    ? t(
        `后端账号汇总暂不可用，当前显示本地可解析快照：${accountGroupSummaryError}`,
        `Backend account summary unavailable; showing local snapshot: ${accountGroupSummaryError}`,
      )
    : null;
  useChannelToast(accountGroupSummaryError ? `sum:${accountGroupSummaryError}` : null, "warning", summaryMsg);

  const draftMsg = draftInvalid
    ? t(
        "当前 JSON 草稿不可解析，已回退到上一份可解析快照。",
        "Current JSON draft is invalid; falling back to the last parseable snapshot.",
      )
    : null;
  useChannelToast(draftInvalid ? "draft-invalid" : null, "warning", draftMsg);

  const invMsg = providerCredentialInventoryError
    ? t(
        `账号库与额度状态暂时不可用：${providerCredentialInventoryError}`,
        `Account library status unavailable: ${providerCredentialInventoryError}`,
      )
    : null;
  useChannelToast(providerCredentialInventoryError ? `inv:${providerCredentialInventoryError}` : null, "warning", invMsg);

  const autoMsg = credentialPoolAutomationError
    ? t(
        `自动补号状态暂时不可用：${credentialPoolAutomationError}`,
        `Pool automation status unavailable: ${credentialPoolAutomationError}`,
      )
    : null;
  useChannelToast(credentialPoolAutomationError ? `auto:${credentialPoolAutomationError}` : null, "warning", autoMsg);

  const refillMsg = credentialRefillError
    ? t(
        `补号任务状态暂时不可用：${credentialRefillError}`,
        `Credential refill status unavailable: ${credentialRefillError}`,
      )
    : null;
  useChannelToast(credentialRefillError ? `refill:${credentialRefillError}` : null, "warning", refillMsg);

  const telemetryMsg = telemetryError
    ? t(
        `实时并发、费用与成功率暂时不可用：${telemetryError}`,
        `Live telemetry temporarily unavailable: ${telemetryError}`,
      )
    : null;
  useChannelToast(telemetryError ? `tel:${telemetryError}` : null, "warning", telemetryMsg);
}
