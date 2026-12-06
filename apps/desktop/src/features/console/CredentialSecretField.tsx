import { IconButton, Input } from "@neuro/ui";
import { Eye, EyeOff } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";

export function CredentialSecretField(props: {
  value: string;
  existing: boolean;
  disabled: boolean;
  hasSecretAccess: boolean;
  label?: string;
  onRequestSecretAccess(): void;
  onReveal?: (signal: AbortSignal) => Promise<string>;
  onLoaded(value: string): void;
  onChange(value: string): void;
}) {
  const { t } = useUiLocale();
  const inputId = useId();
  const [visible, setVisible] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const active = useRef<AbortController | null>(null);
  const labelText = props.label ?? "API Key";
  const prefixText = props.label ?? "Key";

  useEffect(() => {
    setVisible(false);
    setBusy(false);
    setError(null);
    return () => {
      active.current?.abort();
    };
  }, [props.onReveal]);

  useEffect(() => {
    if (!props.hasSecretAccess) {
      active.current?.abort();
      setVisible(false);
      setBusy(false);
    }
  }, [props.hasSecretAccess]);

  const reveal = async () => {
    if (visible) {
      setVisible(false);
      return;
    }
    if (!props.hasSecretAccess) {
      props.onRequestSecretAccess();
      return;
    }
    if (props.value || !props.existing) {
      setVisible(true);
      return;
    }
    if (!props.onReveal || busy) return;
    const request = new AbortController();
    active.current = request;
    setBusy(true);
    setError(null);
    try {
      const key = await props.onReveal(request.signal);
      if (!request.signal.aborted) {
        props.onLoaded(key);
        setVisible(true);
      }
    } catch (cause) {
      if (!request.signal.aborted) {
        setError(cause instanceof Error ? cause.message : t("读取失败", "Unable to read key"));
      }
    } finally {
      if (!request.signal.aborted) setBusy(false);
    }
  };

  return (
    <div className="nt-credential-secret-wrap">
      <div className="nt-credential-secret-capsule" data-error={error ? "true" : undefined}>
        <label htmlFor={inputId} className="nt-credential-secret-capsule__prefix" title={labelText}>
          {prefixText}
        </label>
        <Input
          id={inputId}
          compact
          aria-label={labelText}
          type={visible && props.hasSecretAccess ? "text" : "password"}
          autoComplete="new-password"
          spellCheck={false}
          value={props.value}
          placeholder={props.existing ? "••••••••" : t("粘贴密钥…", "Paste secret…")}
          disabled={props.disabled || busy || !props.hasSecretAccess}
          aria-invalid={error ? true : undefined}
          onChange={(event) => {
            active.current?.abort();
            setBusy(false);
            setError(null);
            props.onChange(event.currentTarget.value);
          }}
        />
        <IconButton
          compact
          variant="quiet"
          className="u-prefix-field__reveal nt-credential-secret-capsule__reveal"
          disabled={props.disabled}
          loading={busy}
          label={
            visible
              ? t(`隐藏 ${labelText}`, `Hide ${props.label ?? "API key"}`)
              : t(`显示 ${labelText}`, `Show ${props.label ?? "API key"}`)
          }
          aria-pressed={visible}
          onClick={() => void reveal()}
        >
          {visible ? <EyeOff size={14} /> : <Eye size={14} />}
        </IconButton>
      </div>
      {error ? (
        <div className="nt-credential-secret-error" role="alert">
          {error}
        </div>
      ) : null}
      {busy ? (
        <span className="n-sr-only" role="status">
          {t("读取中…", "Loading…")}
        </span>
      ) : null}
    </div>
  );
}
