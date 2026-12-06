import { Button, Notice, Panel } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import {
  AuthCardHeader,
  AuthStandaloneToolbar,
  type AuthConnectionMode,
} from "./AuthCardChrome";

export type SessionErrorPageProps = {
  busy: boolean;
  error?: string | null;
  embedded?: boolean;
  connectionMode?: AuthConnectionMode;
  onRetry(): Promise<void>;
  onOpenNetworkSettings?(): void;
};

export function SessionErrorPage({
  busy,
  error,
  embedded = false,
  connectionMode,
  onRetry,
  onOpenNetworkSettings,
}: SessionErrorPageProps) {
  const { t } = useUiLocale();
  const Root = embedded ? "div" : "main";

  return (
    <Root
      className={`auth-page${embedded ? " auth-page--embedded" : ""}`}
      aria-labelledby="session-error-title"
    >
      <AuthStandaloneToolbar embedded={embedded} />
      <Panel className="auth-panel">
        <AuthCardHeader
          id="session-error-title"
          title={t("连接不可用", "Connection unavailable")}
          embedded={embedded}
          connectionMode={connectionMode}
          onOpenNetworkSettings={onOpenNetworkSettings}
        />
        <Notice tone="danger">
          {error ??
            t(
              "无法验证 Gateway 管理员状态。",
              "Gateway administrator status could not be verified.",
            )}
        </Notice>
        <div className="auth-error-actions">
          {onOpenNetworkSettings ? (
            <Button compact onClick={onOpenNetworkSettings}>
              {t("网络设置", "Network settings")}
            </Button>
          ) : null}
          <Button
            compact
            variant="primary"
            className="u-btn-52"
            loading={busy}
            onClick={() => void onRetry()}
          >
            {t("重试", "Retry")}
          </Button>
        </div>
      </Panel>
    </Root>
  );
}
