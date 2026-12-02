import { Button, Notice } from "@neuro/ui";
import { UserRound } from "lucide-react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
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

export function ConsoleAccountWorkspace({
  session,
}: {
  session: ReturnType<typeof useNAccountSession>;
}) {
  const { t } = useUiLocale();
  const {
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
    startSignIn,
    openBrowserAuth,
    openAccountCenter,
    cancelOrSignOut,
  } = session;

  const showSecondaryEmail =
    Boolean(email) && email.toLowerCase() !== displayName.toLowerCase();

  return (
    <section
      className="nt-account-workspace"
      aria-label={t("账户", "Account")}
    >
      <div className="nt-account-card">
        {!signedIn && !pendingUrl ? (
          <div className="nt-account-card__row">
            <div className="nt-account-card__person">
              <span
                className="nt-account-card__avatar nt-account-card__avatar--placeholder"
                aria-hidden="true"
              >
                <UserRound size={15} aria-hidden="true" />
              </span>
              <div className="nt-account-card__inline">
                <strong>NAccount</strong>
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
                <UserRound size={15} aria-hidden="true" />
              </span>
              <div className="nt-account-card__inline">
                <strong>{t("登录中…", "Signing in...")}</strong>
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
              <div className="nt-account-card__inline">
                <strong>{displayName}</strong>
                {showSecondaryEmail ? (
                  <span className="nt-account-card__email">{email}</span>
                ) : null}
              </div>
            </div>
            <div className="nt-account-card__actions">
              <Button compact variant="quiet" onClick={openAccountCenter}>
                {t("账号中心 ↗", "Account Center ↗")}
              </Button>
              <Button
                compact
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
    </section>
  );
}
