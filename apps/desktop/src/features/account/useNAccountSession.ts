import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { useGatewayHost } from "../../platform/HostProvider";
import { useManagementSession } from "../../session/useManagementSession";
import {
  DEFAULT_ACCOUNT_CENTER_URL,
  gatewayNAccountApi,
  type NAccountView,
} from "./naccountApi";

function formatNAccountError(
  error: unknown,
  t: (zh: string, en: string) => string,
): string {
  const message = error instanceof Error ? error.message : String(error);
  if (message.includes("naccount_callback_port_required")) {
    return t(
      "本地 OAuth 回调端口（14285）被占用，请释放端口或切回 4200 端口后重试。",
      "Local OAuth callback port (14285) is busy. Free the port or use port 4200.",
    );
  }
  if (message.includes("naccount_logout_required")) {
    return t("请先退出当前账号后再重新登录。", "Sign out before signing in again.");
  }
  if (message.includes("naccount_network_unavailable")) {
    return t(
      "无法连接云端账户认证服务，请检查网络设置后重试。",
      "Cannot reach cloud account authentication service. Check your network settings.",
    );
  }
  if (message.includes("naccount_discovery_invalid")) {
    return t(
      "云端账户认证服务配置校验未通过，已停止登录。",
      "Cloud account authentication discovery verification failed.",
    );
  }
  return t("无法完成账号操作，请稍后重试。", "Could not complete account action. Please try again.");
}

export function useNAccountSession() {
  const { t } = useUiLocale();
  const host = useGatewayHost();
  const { phase, managementToken } = useManagementSession();
  const api = useMemo(() => gatewayNAccountApi(host), [host]);
  const online = phase === "authenticated" && Boolean(managementToken);

  const [view, setView] = useState<NAccountView | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const generation = useRef(0);

  const hydrate = useCallback(async () => {
    const seq = ++generation.current;
    if (!online || !managementToken) {
      setBusy(false);
      setError("");
      setView(null);
      return;
    }
    setBusy(true);
    setError("");
    let loadedStatus = false;
    try {
      const current = await api.act(managementToken, "status");
      if (generation.current !== seq) return;
      setView(current);
      loadedStatus = true;
      if (current.status === "signed_in") {
        const refreshed = await api.act(managementToken, "refresh");
        if (generation.current === seq) {
          setView(refreshed);
        }
      }
    } catch (failure) {
      if (generation.current === seq) {
        if (loadedStatus) {
          setError(formatNAccountError(failure, t));
        } else {
          setView(null);
        }
      }
    } finally {
      if (generation.current === seq) {
        setBusy(false);
      }
    }
  }, [api, managementToken, online, t]);

  useEffect(() => {
    void hydrate();
    return () => {
      generation.current += 1;
    };
  }, [hydrate]);

  useEffect(() => {
    const onBrowserFailed = () => {
      setError(
        t(
          "未能唤起系统浏览器，请检查系统默认浏览器设置。",
          "Could not open your default browser.",
        ),
      );
    };
    window.addEventListener("gateway:oauth-browser-failed", onBrowserFailed);
    return () =>
      window.removeEventListener("gateway:oauth-browser-failed", onBrowserFailed);
  }, [t]);

  useEffect(() => {
    if (busy || !online || !managementToken || view?.status !== "pending" || error) {
      return;
    }
    const seq = generation.current;
    let active = true;
    let timer: number;
    const schedule = () => {
      timer = window.setTimeout(async () => {
        if (!active || generation.current !== seq) return;
        try {
          const next = await api.act(managementToken, "status");
          if (!active || generation.current !== seq) return;
          setView(next);
          if (next.status !== "pending") return;
        } catch {
          if (!active || generation.current !== seq) return;
        }
        schedule();
      }, 2000);
    };
    schedule();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [api, busy, error, managementToken, online, view?.status]);

  const openExternal = useCallback(
    (url: string) => {
      try {
        window.open(url, "_blank", "noopener,noreferrer");
      } catch {
        setError(
          t(
            "未能唤起系统浏览器，请检查系统默认浏览器设置。",
            "Could not open your default browser.",
          ),
        );
      }
    },
    [t],
  );

  const startSignIn = useCallback(async () => {
    if (busy || !online || !managementToken) return;
    const seq = ++generation.current;
    setBusy(true);
    setError("");
    try {
      const next = await api.act(managementToken, "start");
      if (generation.current !== seq) return;
      setView(next);
      if (next.status === "pending") {
        openExternal(next.authorizationUrl);
      }
    } catch (failure) {
      if (generation.current === seq) {
        setError(formatNAccountError(failure, t));
      }
    } finally {
      if (generation.current === seq) {
        setBusy(false);
      }
    }
  }, [api, busy, managementToken, online, openExternal, t]);

  const openBrowserAuth = useCallback(() => {
    if (view?.status !== "pending") return;
    setError("");
    openExternal(view.authorizationUrl);
  }, [openExternal, view]);

  const openAccountCenter = useCallback(() => {
    const target =
      (view && "accountCenterUrl" in view && view.accountCenterUrl) ||
      DEFAULT_ACCOUNT_CENTER_URL;
    openExternal(target);
  }, [openExternal, view]);

  const cancelOrSignOut = useCallback(async () => {
    if (busy || !managementToken) return;
    const seq = ++generation.current;
    setBusy(true);
    setError("");
    try {
      const next = await api.act(managementToken, "logout");
      if (generation.current === seq) {
        setView(next);
      }
    } catch (failure) {
      if (generation.current === seq) {
        setError(formatNAccountError(failure, t));
      }
    } finally {
      if (generation.current === seq) {
        setBusy(false);
      }
    }
  }, [api, busy, managementToken, t]);

  const signedInView = view?.status === "signed_in" ? view : null;
  const signedIn = Boolean(signedInView);
  const displayName = signedInView
    ? signedInView.name || signedInView.principal
    : "";
  const email = signedInView?.email ?? "";
  const avatarUrl = signedInView?.avatarUrl ?? "";
  const avatarInitial = displayName
    ? Array.from(displayName.trim())[0]?.toUpperCase() ?? ""
    : "";
  const pendingUrl = view?.status === "pending" ? view.authorizationUrl : null;
  const remoteRevokeWarning =
    view?.status === "signed_out" && view.remoteRevoked === false
      ? t(
          "已清除本机登录态；远端令牌撤销未确认，可在账号中心检查设备会话。",
          "Signed out locally; remote token revocation could not be confirmed.",
        )
      : null;
  const canStartSignIn = Boolean(
    online && !busy && (!view || (view.status === "signed_out" && view.configured)),
  );

  return {
    view,
    signedIn,
    displayName,
    email,
    avatarUrl,
    avatarInitial,
    pendingUrl,
    remoteRevokeWarning,
    busy,
    error,
    canStartSignIn,
    refreshSession: hydrate,
    startSignIn,
    openBrowserAuth,
    openAccountCenter,
    cancelOrSignOut,
  };
}
