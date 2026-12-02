import { Button, Input } from "@neuro/ui";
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
          <CheckCircle2 size={17} aria-hidden="true" />
          <strong>{secret.label}</strong>
        </div>
        <p className="nt-key-form__hint">
          {t(
            "完整密钥仅在此时展示一次，请立即复制保存。",
            "The full key is shown only once. Copy and save it now.",
          )}
        </p>
        <section className="nt-key-result-field">
          <span className="nt-key-field-label">API Key</span>
          <div className="nt-key-result-copy-row">
            <Input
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
              variant="secondary"
            />
          </div>
        </section>
        <section className="nt-key-result-field">
          <span className="nt-key-field-label">API Base URL</span>
          <div className="nt-key-result-copy-row">
            <Input aria-label="API Base URL" readOnly value={apiBaseUrl} />
            <CopyButton
              t={t}
              value={apiBaseUrl}
              label={t("复制 API 地址", "Copy API URL")}
              variant="outline"
            />
          </div>
        </section>
      </div>
      <footer className="nt-key-dialog__footer">
        <div className="n-dialog-actions">
          <Button variant="primary" onClick={onClose}>
            {t("完成", "Done")}
          </Button>
        </div>
      </footer>
    </>
  );
}
