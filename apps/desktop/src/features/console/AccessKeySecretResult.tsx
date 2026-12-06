import { Button } from "@neuro/ui";
import { CheckCircle2 } from "lucide-react";
import type { RefObject } from "react";
import { CopyButton } from "./AccessWorkspacePrimitives";
import type { AccessRevealedSecret, TranslateFn } from "./accessKeysTypes";

/** Result stays in the dialog; plaintext is never copied into the list or persistent UI state. */
export function AccessKeySecretResult({
  secret,
  apiBaseUrl,
  inputRef,
  onClose,
  t,
}: {
  secret: AccessRevealedSecret;
  apiBaseUrl: string;
  inputRef: RefObject<HTMLInputElement | null>;
  onClose(): void;
  t: TranslateFn;
}) {
  return (
    <>
      <div className="nt-key-dialog__body nt-key-secret-result">
        <div className="nt-key-result-status">
          <span className="nt-key-result-status__name">
            <CheckCircle2 size={15} aria-hidden="true" />
            <strong>{secret.label}</strong>
          </span>
          <small className="n-muted">{t("仅展示一次", "Shown once")}</small>
        </div>
        <div className="u-prefix-field">
          <span className="u-prefix-field__label">API Key</span>
          <input
            ref={inputRef}
            className="nt-key-secret-value"
            aria-label="API Key"
            readOnly
            value={secret.secret}
            spellCheck={false}
          />
          <CopyButton
            t={t}
            value={secret.secret}
            label={t("复制 API Key", "Copy API Key")}
          />
        </div>
        <div className="u-prefix-field">
          <span className="u-prefix-field__label">
            {t("API 地址", "API URL")}
          </span>
          <input
            className="nt-key-secret-value"
            aria-label="API Base URL"
            readOnly
            value={apiBaseUrl}
          />
          <CopyButton
            t={t}
            value={apiBaseUrl}
            label={t("复制 API 地址", "Copy API URL")}
          />
        </div>
      </div>
      <footer className="u-modal-footer u-modal-footer--end">
        <Button
          compact
          variant="primary"
          className="u-btn-52"
          onClick={onClose}
        >
          {t("完成", "Done")}
        </Button>
      </footer>
    </>
  );
}
