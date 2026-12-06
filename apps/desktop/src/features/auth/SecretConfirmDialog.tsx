import { Button, Dialog, Notice } from "@neuro/ui";
import { Eye, EyeOff } from "lucide-react";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";

export type SecretConfirmDialogProps = {
  open: boolean;
  busy: boolean;
  error?: string | null;
  onOpenChange(open: boolean): void;
  onConfirm(token: string): Promise<void>;
};

export function SecretConfirmDialog({
  open,
  busy,
  error,
  onOpenChange,
  onConfirm,
}: SecretConfirmDialogProps) {
  const [token, setToken] = useState("");
  const [revealed, setRevealed] = useState(false);
  const tokenRef = useRef<HTMLInputElement>(null);
  const { t } = useUiLocale();

  useEffect(() => {
    if (!open) {
      setToken("");
      setRevealed(false);
    }
  }, [open]);

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    try {
      await onConfirm(token);
      onOpenChange(false);
    } catch {
      // The session provider exposes the server-safe error message.
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      busy={busy}
      initialFocusRef={tokenRef}
      title={t("确认敏感信息访问权限", "Confirm secret access")}
      closeLabel={t("关闭", "Close")}
      className="gateway-secret-dialog u-modal--360"
    >
      <form className="gateway-secret-form" onSubmit={(event) => void submit(event)}>
        <div className="gateway-secret-body">
          <label className="u-prefix-field">
            <span className="u-prefix-field__label">{t("管理密钥", "Token")}</span>
            <input
              ref={tokenRef}
              id="secret-confirm-token"
              type={revealed ? "text" : "password"}
              aria-label={t("管理密钥", "Management token")}
              placeholder={t("输入管理密钥", "Enter management token")}
              autoComplete="current-password"
              value={token}
              onChange={(event) => setToken(event.currentTarget.value)}
              required
              disabled={busy}
            />
            <button
              type="button"
              className="u-prefix-field__reveal"
              tabIndex={-1}
              disabled={busy}
              aria-label={
                revealed
                  ? t("隐藏管理密钥", "Hide management token")
                  : t("显示管理密钥", "Show management token")
              }
              onClick={() => setRevealed((current) => !current)}
            >
              {revealed ? (
                <EyeOff size={14} aria-hidden="true" />
              ) : (
                <Eye size={14} aria-hidden="true" />
              )}
            </button>
          </label>
          {error && <Notice tone="danger">{error}</Notice>}
        </div>
        <div className="n-dialog-actions">
          <Button
            compact
            className="u-btn-52"
            disabled={busy}
            onClick={() => onOpenChange(false)}
          >
            {t("取消", "Cancel")}
          </Button>
          <Button
            compact
            variant="primary"
            className="u-btn-52"
            type="submit"
            loading={busy}
          >
            {t("确认", "Confirm")}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
