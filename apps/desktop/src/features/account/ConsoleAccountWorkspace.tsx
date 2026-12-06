import { Button, Notice } from "@neuro/ui";
import { RefreshCw, ShieldCheck, UserRound } from "lucide-react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { DEFAULT_ACCOUNT_CENTER_URL } from "./naccountApi";
import type { useNAccountSession } from "./useNAccountSession";
import "./ConsoleAccountWorkspace.css";

export function AccountRailAvatar({
  signedIn,
  avatarUrl,
  avatarInitial,
}: {
  signedIn: boolean;
  avatarUrl: string;
  avatarInitial: string;
}) {
  if (!signedIn) {
    return <UserRound size={17} aria-hidden="true" />;
  }
  return (
    <span className="nt-rail-account-avatar-wrap" aria-hidden="true">
      <span className="nt-rail-account-avatar">
        {avatarUrl ? (
          <img className="nt-rail-account-avatar__img" src={avatarUrl} alt="" />
        ) : (
          avatarInitial || "U"
        )}
      </span>
      <span className="nt-rail-account-online-dot" />
    </span>
  );
}

function formatPortalHost(rawUrl: string): string {
  try {
    return new URL(rawUrl).host;
  } catch {
    return "account.aiaimimi.com";
  }
}

export function ConsoleAccountWorkspace({
  session,
}: {
  session: ReturnType<typeof useNAccountSession>;
}) {
  const { t } = useUiLocale();
  const {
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
    refreshSession,
    startSignIn,
    openBrowserAuth,
    openAccountCenter,
    cancelOrSignOut,
  } = session;

  const showSecondaryEmail =
    Boolean(email) && email.toLowerCase() !== displayName.toLowerCase();
  const principal = view?.status === "signed_in" ? view.principal : "";
  const portalUrl =
    (view && "accountCenterUrl" in view && view.accountCenterUrl) ||
    DEFAULT_ACCOUNT_CENTER_URL;
  const portalHost = formatPortalHost(portalUrl);

  return (
    <section
      className="nt-account-workspace"
      aria-label={t("账户", "Account")}
    >
      <div className="nt-account-card nt-account-hero">
        {!signedIn && !pendingUrl ? (
          <div className="nt-account-card__row">
            <div className="nt-account-card__person">
              <span
                className="nt-account-card__avatar nt-account-card__avatar--placeholder"
                aria-hidden="true"
              >
                <UserRound size={18} aria-hidden="true" />
              </span>
              <div className="nt-account-card__identity">
                <div className="nt-account-card__inline">
                  <strong>{t("未登录云端账户", "Not signed in to cloud account")}</strong>
                  <span className="nt-account-badge nt-account-badge--muted">
                    {t("本地运行", "Local mode")}
                  </span>
                </div>
                <span className="nt-account-card__sub">
                  {t(
                    "登录后可绑定云端账户身份；所有上游模型密钥仍仅保存在本机。",
                    "Sign in to link your cloud identity; upstream credentials stay local.",
                  )}
                </span>
              </div>
            </div>
            <div className="nt-account-card__actions">
              <Button
                compact
                variant="primary"
                loading={busy}
                disabled={!canStartSignIn}
                onClick={() => void startSignIn()}
              >
                {t("登录 / 注册", "Sign in / Register")}
              </Button>
            </div>
          </div>
        ) : null}

        {!signedIn && pendingUrl ? (
          <div className="nt-account-card__row">
            <div className="nt-account-card__person">
              <span
                className="nt-account-card__avatar nt-account-card__avatar--placeholder"
                aria-hidden="true"
              >
                <UserRound size={18} aria-hidden="true" />
              </span>
              <div className="nt-account-card__identity">
                <div className="nt-account-card__inline">
                  <strong>{t("登录中…", "Signing in...")}</strong>
                  <span className="nt-account-badge nt-account-badge--pending">
                    {t("等待浏览器授权", "Awaiting browser")}
                  </span>
                </div>
                <span className="nt-account-card__sub">
                  {t(
                    "请在弹出的系统浏览器页面完成登录确认，完成后将自动同步会话。",
                    "Complete sign-in in your browser; session syncs automatically.",
                  )}
                </span>
              </div>
            </div>
            <div className="nt-account-card__actions">
              <Button
                compact
                variant="primary"
                disabled={busy}
                onClick={openBrowserAuth}
              >
                {t("打开网页", "Open Browser")}
              </Button>
              <Button
                compact
                className="u-btn-52"
                loading={busy}
                disabled={busy}
                onClick={() => void cancelOrSignOut()}
              >
                {t("取消", "Cancel")}
              </Button>
            </div>
          </div>
        ) : null}

        {signedIn ? (
          <div className="nt-account-card__row">
            <div className="nt-account-card__person">
              <span className="nt-account-card__avatar-wrap" aria-hidden="true">
                <span className="nt-account-card__avatar">
                  {avatarUrl ? (
                    <img
                      className="nt-account-card__avatar-img"
                      src={avatarUrl}
                      alt=""
                    />
                  ) : (
                    avatarInitial || "U"
                  )}
                </span>
                <span className="nt-account-card__online-dot" />
              </span>
              <div className="nt-account-card__identity">
                <div className="nt-account-card__inline">
                  <strong>{displayName}</strong>
                  <span className="nt-account-badge nt-account-badge--ok">
                    {t("已登录", "Signed in")}
                  </span>
                </div>
                <span className="nt-account-card__email">
                  {showSecondaryEmail
                    ? email
                    : t("云端账户会话已连接", "Cloud account session active")}
                </span>
              </div>
            </div>
            <div className="nt-account-card__actions">
              <Button
                compact
                className="nt-account-portal-btn"
                onClick={openAccountCenter}
              >
                {t("账号中心 ↗", "Account Center ↗")}
              </Button>
              <Button
                compact
                className="u-btn-52"
                loading={busy}
                disabled={busy}
                onClick={() => void cancelOrSignOut()}
              >
                {t("退出", "Sign out")}
              </Button>
            </div>
          </div>
        ) : null}

        {remoteRevokeWarning ? (
          <Notice tone="warning">{remoteRevokeWarning}</Notice>
        ) : null}
        {error ? <Notice tone="danger">{error}</Notice> : null}
      </div>

      <div className="nt-account-grid">
        <div className="nt-account-panel">
          <header className="nt-account-panel__head">
            <span>{t("会话与认证", "Session & Authentication")}</span>
            <button
              type="button"
              className="nt-account-sync-btn"
              disabled={busy}
              aria-label={t("刷新账户状态", "Refresh account status")}
              onClick={() => void refreshSession()}
            >
              <RefreshCw size={11} aria-hidden="true" />
              <span>{t("刷新", "Sync")}</span>
            </button>
          </header>
          <div className="nt-account-kv">
            <span className="nt-account-kv__k">{t("当前状态", "Status")}</span>
            <span className="nt-account-kv__v">
              {signedIn
                ? t("已连接", "Connected")
                : pendingUrl
                  ? t("等待网页回调", "Pending callback")
                  : t("未登录", "Signed out")}
            </span>
          </div>
          <div className="nt-account-kv">
            <span className="nt-account-kv__k">{t("账户标识", "Principal ID")}</span>
            <span className="nt-account-kv__v nt-account-kv__v--mono">
              {principal || "—"}
            </span>
          </div>
          <div className="nt-account-kv">
            <span className="nt-account-kv__k">{t("认证协议", "Protocol")}</span>
            <span className="nt-account-kv__v nt-account-kv__v--mono">
              OAuth 2.0 + PKCE
            </span>
          </div>
        </div>

        <div className="nt-account-panel">
          <header className="nt-account-panel__head">
            <span>{t("本地数据与安全边界", "Data & Security Boundary")}</span>
            <ShieldCheck size={13} className="nt-account-panel__icon" aria-hidden="true" />
          </header>
          <div className="nt-account-kv">
            <span className="nt-account-kv__k">{t("凭据存储", "Credentials")}</span>
            <span className="nt-account-kv__v">
              {t("仅保存在本机数据库", "Stored locally on device")}
            </span>
          </div>
          <div className="nt-account-kv">
            <span className="nt-account-kv__k">{t("访问密钥", "Gateway keys")}</span>
            <span className="nt-account-kv__v">
              {t("本地签发与校验", "Issued & verified locally")}
            </span>
          </div>
          <div className="nt-account-kv">
            <span className="nt-account-kv__k">{t("账号门户", "Account portal")}</span>
            <button
              type="button"
              className="nt-account-link-btn"
              aria-label={t("打开账号中心网页", "Open account portal")}
              onClick={openAccountCenter}
            >
              {portalHost} ↗
            </button>
          </div>
        </div>
      </div>
    </section>
  );
}
