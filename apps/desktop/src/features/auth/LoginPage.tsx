import { type FormEvent, useState } from "react";
import { Button, Notice, Panel } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import {
  AuthCardHeader,
  AuthPasswordInput,
  AuthStandaloneToolbar,
  type AuthConnectionMode,
} from "./AuthCardChrome";

export type LoginPageProps = {
  busy: boolean;
  error?: string | null;
  embedded?: boolean;
  connectionMode?: AuthConnectionMode;
  onOpenNetworkSettings?(): void;
  onSubmit(token: string): Promise<void>;
};

export function LoginPage({
  busy,
  error,
  embedded = false,
  connectionMode,
  onOpenNetworkSettings,
  onSubmit,
}: LoginPageProps) {
  const [token, setToken] = useState("");
  const { t } = useUiLocale();

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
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
      aria-labelledby="login-title"
    >
      <AuthStandaloneToolbar embedded={embedded} />
      <Panel className="auth-panel">
        <form className="auth-form" onSubmit={(event) => void submit(event)}>
          <AuthCardHeader
            id="login-title"
            title={t("登录", "Sign in")}
            embedded={embedded}
            connectionMode={connectionMode}
            onOpenNetworkSettings={onOpenNetworkSettings}
          />
          <AuthPasswordInput
            id="login-token"
            name="management-token"
            autoComplete="current-password"
            ariaLabel={t("管理密钥", "Management token")}
            placeholder={t("输入管理密钥", "Enter management token")}
            value={token}
            onChange={setToken}
            autoFocus
          />
          {error && <Notice tone="danger">{error}</Notice>}
          <Button
            variant="primary"
            className="auth-submit-btn"
            type="submit"
            loading={busy}
          >
            {t("登录", "Sign in")}
          </Button>
        </form>
      </Panel>
    </Root>
  );
}
