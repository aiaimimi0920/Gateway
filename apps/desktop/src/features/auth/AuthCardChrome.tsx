import { Eye, EyeOff } from "lucide-react";
import { useState } from "react";
import { LanguageToggleButton } from "../../i18n/LanguageToggleButton";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { GatewayMark, ThemeToggleButton } from "../shell/AppShell";

export type AuthConnectionMode = "local" | "remote";

export function inferAuthConnectionMode(origin?: string): AuthConnectionMode {
  const raw =
    origin ||
    (typeof window !== "undefined" ? window.location.origin : "http://127.0.0.1");
  try {
    const host = new URL(raw).hostname.toLowerCase();
    if (
      host === "127.0.0.1" ||
      host === "localhost" ||
      host === "::1" ||
      host === "[::1]"
    ) {
      return "local";
    }
    return "remote";
  } catch {
    return "local";
  }
}

export function AuthStandaloneToolbar({ embedded }: { embedded: boolean }) {
  if (embedded) return null;
  return (
    <div className="auth-page__toolbar">
      <ThemeToggleButton />
      <LanguageToggleButton />
    </div>
  );
}

export function AuthCardHeader({
  id,
  title,
  embedded,
  connectionMode,
  onOpenNetworkSettings,
}: {
  id: string;
  title: string;
  embedded: boolean;
  connectionMode?: AuthConnectionMode;
  onOpenNetworkSettings?(): void;
}) {
  const { t } = useUiLocale();
  const mode = connectionMode ?? inferAuthConnectionMode();
  const label = mode === "local" ? t("本机", "Local") : t("远程", "Remote");

  return (
    <div className="auth-panel__header">
      <div className="auth-panel__title-row">
        {!embedded ? (
          <span className="auth-panel__mark" aria-hidden="true">
            <GatewayMark />
          </span>
        ) : null}
        <h1 id={id}>{title}</h1>
      </div>
      {onOpenNetworkSettings ? (
        <button
          type="button"
          className="auth-conn-pill auth-conn-pill--clickable"
          data-remote={mode === "remote" || undefined}
          title={t("打开网络设置", "Open network settings")}
          onClick={onOpenNetworkSettings}
        >
          <span className="auth-conn-pill__dot" aria-hidden="true" />
          {label}
        </button>
      ) : (
        <span
          className="auth-conn-pill"
          data-remote={mode === "remote" || undefined}
        >
          <span className="auth-conn-pill__dot" aria-hidden="true" />
          {label}
        </span>
      )}
    </div>
  );
}

export function AuthPasswordInput({
  id,
  name,
  autoComplete,
  ariaLabel,
  placeholder,
  value,
  onChange,
  autoFocus = false,
}: {
  id: string;
  name: string;
  autoComplete: string;
  ariaLabel: string;
  placeholder: string;
  value: string;
  onChange(next: string): void;
  autoFocus?: boolean;
}) {
  const { t } = useUiLocale();
  const [revealed, setRevealed] = useState(false);

  return (
    <div className="auth-secret-input">
      <input
        id={id}
        name={name}
        type={revealed ? "text" : "password"}
        autoComplete={autoComplete}
        aria-label={ariaLabel}
        placeholder={placeholder}
        value={value}
        onChange={(event) => onChange(event.currentTarget.value)}
        required
        autoFocus={autoFocus}
      />
      <button
        type="button"
        className="auth-secret-reveal"
        tabIndex={-1}
        aria-label={
          revealed
            ? t("隐藏管理密钥", "Hide management token")
            : t("显示管理密钥", "Show management token")
        }
        onClick={() => setRevealed((current) => !current)}
      >
        {revealed ? (
          <EyeOff size={15} aria-hidden="true" />
        ) : (
          <Eye size={15} aria-hidden="true" />
        )}
      </button>
    </div>
  );
}
