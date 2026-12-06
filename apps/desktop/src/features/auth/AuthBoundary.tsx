import type { ReactNode } from "react";
import { Notice, Panel } from "@neuro/ui";
import { useManagementSession } from "../../session/useManagementSession";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { AuthCardHeader, AuthStandaloneToolbar } from "./AuthCardChrome";
import { BootstrapPage } from "./BootstrapPage";
import { LoginPage } from "./LoginPage";
import { SessionErrorPage } from "./SessionErrorPage";

export type AuthBoundaryProps = {
  children: ReactNode;
};

export function AuthBoundary({ children }: AuthBoundaryProps) {
  const session = useManagementSession();
  const { t } = useUiLocale();

  if (session.phase === "checking") {
    return (
      <main className="auth-page auth-page--status" aria-labelledby="auth-checking-title">
        <AuthStandaloneToolbar embedded={false} />
        <Panel className="auth-panel">
          <AuthCardHeader
            id="auth-checking-title"
            title={t("正在检查状态", "Checking status")}
            embedded={false}
          />
          <Notice>{t("正在检查 Gateway 管理员初始化状态...", "Checking Gateway administrator setup...")}</Notice>
        </Panel>
      </main>
    );
  }
  if (session.phase === "bootstrap-required") {
    return (
      <BootstrapPage busy={session.busy} error={session.error} onSubmit={session.bootstrap} />
    );
  }
  if (session.phase === "authenticated") {
    return <>{children}</>;
  }
  if (session.phase === "error") {
    return (
      <SessionErrorPage
        busy={session.busy}
        error={session.error}
        onRetry={session.retryInitialization}
      />
    );
  }
  return <LoginPage busy={session.busy} error={session.error} onSubmit={session.login} />;
}
