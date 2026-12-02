import { LanguageToggleButton } from "../../i18n/LanguageToggleButton";
import { Button, Notice, Panel } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";

export type SessionErrorPageProps = {
  busy: boolean;
  error?: string | null;
  embedded?: boolean;
  onRetry(): Promise<void>;
  onOpenNetworkSettings?(): void;
};

export function SessionErrorPage({
  busy,
  error,
  embedded = false,
  onRetry,
  onOpenNetworkSettings,
}: SessionErrorPageProps) {
  const { t } = useUiLocale();
  const Root = embedded ? "div" : "main";

  return (
    <Root className={`auth-page${embedded ? " auth-page--embedded" : ""}`} aria-labelledby="session-error-title">
      {!embedded ? (
        <div className="auth-page__toolbar">
          <LanguageToggleButton />
        </div>
      ) : null}
      <Panel className="auth-panel">
        <h1 id="session-error-title">{t("会话不可用", "Session unavailable")}</h1>
        <Notice tone="danger">
          {error ?? t("无法验证 Gateway 管理员状态。", "Gateway administrator status could not be verified.")}
        </Notice>
        <div className="n-dialog-actions">
          {onOpenNetworkSettings ? (
            <Button onClick={onOpenNetworkSettings}>{t("网络设置", "Network settings")}</Button>
          ) : null}
          <Button variant="primary" loading={busy} onClick={() => void onRetry()}>
            {t("重新初始化", "Retry initialization")}
          </Button>
        </div>
      </Panel>
    </Root>
  );
}
