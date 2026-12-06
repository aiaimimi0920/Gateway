import { type FormEvent, useState } from "react";
import { Button, Notice, Panel } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import {
  AuthCardHeader,
  AuthPasswordInput,
  AuthStandaloneToolbar,
  type AuthConnectionMode,
} from "./AuthCardChrome";

export type BootstrapPageProps = {
  busy: boolean;
  error?: string | null;
  embedded?: boolean;
  connectionMode?: AuthConnectionMode;
  onOpenNetworkSettings?(): void;
  onSubmit(token: string): Promise<void>;
};

export function BootstrapPage({
  busy,
  error,
  embedded = false,
  connectionMode,
  onOpenNetworkSettings,
  onSubmit,
}: BootstrapPageProps) {
  const [token, setToken] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [localError, setLocalError] = useState<string | null>(null);
  const { t } = useUiLocale();

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (token.trim() !== confirmation.trim()) {
      setLocalError(
        t(
          "两次输入的管理密钥不一致。",
          "The management token confirmation does not match.",
        ),
      );
      return;
    }
    setLocalError(null);
    try {
      await onSubmit(token);
    } catch {
      // The session provider exposes the server-safe error message.
    }
  };

  const Root = embedded ? "div" : "main";
  return (
    <Root
      className={`auth-page${embedded ? " auth-page--embedded" : ""}`}
      aria-labelledby="bootstrap-title"
    >
      <AuthStandaloneToolbar embedded={embedded} />
      <Panel className="auth-panel">
        <form className="auth-form" onSubmit={(event) => void submit(event)}>
          <AuthCardHeader
            id="bootstrap-title"
            title={t("初始化管理员", "Set up administrator")}
            embedded={embedded}
            connectionMode={connectionMode}
            onOpenNetworkSettings={onOpenNetworkSettings}
          />
          <AuthPasswordInput
            id="bootstrap-token"
            name="management-token"
            autoComplete="new-password"
            ariaLabel={t("管理密钥", "Management token")}
            placeholder={t("设置管理密钥", "Set management token")}
            value={token}
            onChange={setToken}
          />
          <AuthPasswordInput
            id="bootstrap-confirmation"
            name="management-token-confirmation"
            autoComplete="new-password"
            ariaLabel={t("确认管理密钥", "Confirm management token")}
            placeholder={t("确认管理密钥", "Confirm management token")}
            value={confirmation}
            onChange={setConfirmation}
          />
          {(localError || error) && (
            <Notice tone="danger">{localError ?? error}</Notice>
          )}
          <Button
            variant="primary"
            className="auth-submit-btn"
            type="submit"
            loading={busy}
          >
            {t("创建", "Create")}
          </Button>
        </form>
      </Panel>
    </Root>
  );
}
