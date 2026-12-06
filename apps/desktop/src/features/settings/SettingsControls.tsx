import { Check, Copy, Eye, EyeOff } from "lucide-react";
import { useState, type ReactNode } from "react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { pushAppToast } from "../../components/AppToast";

export function SettingRow({
  id,
  label,
  badge,
  children,
  note,
}: {
  id: string;
  label: string;
  badge?: ReactNode;
  children: ReactNode;
  note?: string;
}) {
  return (
    <div className="nt-setting-row" data-setting-id={id} tabIndex={-1}>
      <div className="nt-setting-identity">
        <div className="nt-setting-identity__head">
          <span className="nt-setting-label">{label}</span>
          {badge}
        </div>
        {note && <small>{note}</small>}
      </div>
      <div className="nt-setting-control">{children}</div>
    </div>
  );
}

export function JoinedCopyCapsule({
  value,
  disabled = false,
  onCopy,
}: {
  value: string;
  disabled?: boolean;
  onCopy?: () => Promise<void> | void;
}) {
  const { t } = useUiLocale();
  const [copied, setCopied] = useState(false);

  const handleCopy = async () => {
    if (!value || disabled) return;
    try {
      if (onCopy) {
        await onCopy();
      } else {
        await navigator.clipboard.writeText(value);
      }
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1400);
    } catch {
      setCopied(false);
      pushAppToast("error", t("复制失败，请检查剪贴板权限。", "Copy failed. Check clipboard permissions."));
    }
  };

  return (
    <div className="u-copy-capsule" title={value || undefined}>
      <code className="nt-settings-address">{value || "—"}</code>
      <button
        type="button"
        disabled={!value || disabled}
        aria-label={copied ? t("已复制", "Copied") : t("复制", "Copy")}
        title={copied ? t("已复制", "Copied") : t("复制", "Copy")}
        onClick={() => void handleCopy()}
      >
        {copied ? (
          <Check size={13} aria-hidden="true" />
        ) : (
          <Copy size={13} aria-hidden="true" />
        )}
      </button>
    </div>
  );
}

export function PrefixTextInput({
  label,
  ariaLabel,
  value,
  placeholder,
  secret = false,
  disabled = false,
  autoComplete = "off",
  maxLength = 4096,
  onChange,
}: {
  label: string;
  ariaLabel?: string;
  value: string;
  placeholder?: string;
  secret?: boolean;
  disabled?: boolean;
  autoComplete?: string;
  maxLength?: number;
  onChange(next: string): void;
}) {
  const { t } = useUiLocale();
  const [revealed, setRevealed] = useState(false);

  return (
    <label className="u-prefix-field">
      <span className="u-prefix-field__label">{label}</span>
      <input
        type={secret && !revealed ? "password" : "text"}
        aria-label={ariaLabel ?? label}
        value={value}
        placeholder={placeholder}
        disabled={disabled}
        autoComplete={autoComplete}
        spellCheck={false}
        maxLength={maxLength}
        onChange={(event) => onChange(event.currentTarget.value)}
      />
      {secret ? (
        <button
          type="button"
          className="u-prefix-field__reveal"
          tabIndex={-1}
          disabled={disabled}
          aria-label={
            revealed
              ? t("隐藏密钥", "Hide secret")
              : t("显示密钥", "Show secret")
          }
          onClick={() => setRevealed((current) => !current)}
        >
          {revealed ? (
            <EyeOff size={14} aria-hidden="true" />
          ) : (
            <Eye size={14} aria-hidden="true" />
          )}
        </button>
      ) : null}
    </label>
  );
}
