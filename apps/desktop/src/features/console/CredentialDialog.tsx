import { Button, Dialog, Notice } from "@neuro/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { CredentialAccountFields } from "./CredentialAccountFields";
import type { CredentialDialogProps } from "./credentialDialogTypes";
import { ModelTrafficSheet } from "./ModelTrafficSheet";
import { useCredentialDialog } from "./useCredentialDialog";
import "./CredentialPoolDialogs.css";
import "./CredentialDialog.css";
import "./CredentialAuthPanels.css";

export type {
  CredentialApiKeyOperation,
  CredentialDialogMode,
  CredentialDialogProps,
  CredentialDialogProviderOption,
  CredentialDialogValue,
} from "./credentialDialogTypes";

export function CredentialDialog(props: CredentialDialogProps) {
  const { t } = useUiLocale();
  const model = useCredentialDialog(props);
  const formId = useId();
  const initialFocus = useRef<HTMLElement | null>(null);
  const {
    open,
    mode,
    locked,
    hasSecretAccess,
    onOpenChange,
    onRequestSecretAccess,
    initialPanel = "config",
    accountTraffic,
  } = props;
  const {
    value,
    setValue,
    authenticationMode,
    setAuthenticationMode,
    authenticationActive,
    setValidationError,
    authentication,
    localEdits,
    busy,
    secretMutationRequested,
    productSession,
    bedrock,
    discovery,
    catalog,
    official,
    customCatalog,
    submit,
    validationError,
  } = model;

  const [panel, setPanel] = useState<"traffic" | "config">(initialPanel);
  useEffect(() => {
    if (open) {
      setPanel(mode === "edit" && accountTraffic ? initialPanel : "config");
    }
  }, [open, mode, initialPanel, props.initialValue, Boolean(accountTraffic)]);

  const switchAuthMode = (nextMode: string) => {
    if (authenticationActive || locked || nextMode === authenticationMode) return;
    setAuthenticationMode(nextMode);
    setValidationError(null);
    setValue((current) => ({
      ...current,
      apiKeyValue: "",
      chatgptAccountId: "",
      apiKeyOperation: "replace",
    }));
  };

  const error =
    validationError ?? discovery.error ?? catalog.error ?? official.error ?? customCatalog.error;
  const showDualTabs = mode === "edit" && Boolean(accountTraffic);
  const viewingTraffic = showDualTabs && panel === "traffic";

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      className="nt-credential-dialog u-modal--420"
      title={mode === "add" ? t("添加账号", "Add account") : t("编辑账号", "Edit account")}
      closeLabel={t("关闭", "Close")}
      initialFocusRef={initialFocus}
    >
      {showDualTabs ? (
        <div className="u-modal-head-right u-segments" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={panel === "config"}
            aria-label={t("账号配置", "Account settings")}
            onClick={() => setPanel("config")}
          >
            {t("配置", "Config")}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={panel === "traffic"}
            aria-label={t("模型调用", "Model traffic")}
            onClick={() => setPanel("traffic")}
          >
            {t("调用", "Traffic")}
          </button>
        </div>
      ) : null}

      {viewingTraffic && accountTraffic ? (
        <ModelTrafficSheet
          models={accountTraffic.models}
          traffic={accountTraffic.traffic}
          providerId={value.providerId}
          label={accountTraffic.displayName ?? value.credentialId}
          t={t}
        />
      ) : (
        <div
          className="nt-credential-scroll nt-credential-editor"
          ref={(node) => {
            // Focus the first available action in the provider's authentication panel.
            initialFocus.current =
              node?.querySelector<HTMLElement>(
                '[data-auth-slot] button:not(:disabled):not([tabindex="-1"]),[data-auth-slot] input:not(:disabled):not([tabindex="-1"]),[data-auth-slot] a[href]',
              ) ??
              node?.querySelector<HTMLElement>(
                'button:not(:disabled):not([tabindex="-1"]),input:not(:disabled):not([tabindex="-1"]),select:not(:disabled):not([tabindex="-1"]),textarea:not(:disabled):not([tabindex="-1"]),a[href]',
              ) ??
              null;
          }}
        >
          <form id={formId} className="nt-stack" style={{ gap: 8 }} onSubmit={submit}>
            <CredentialAccountFields {...props} model={model} switchAuthMode={switchAuthMode} />

            {!authentication &&
              !model.dots && (secretMutationRequested || productSession || bedrock) &&
              !hasSecretAccess && (
                <Notice tone="warning">
                  <strong>{t("需要敏感信息访问权限", "Secret access is required")}</strong>
                  <Button compact onClick={onRequestSecretAccess}>
                    {t("确认敏感信息访问权限", "Confirm secret access")}
                  </Button>
                </Notice>
              )}

            {error && <Notice tone="danger">{error}</Notice>}
          </form>

          {open &&
            mode === "edit" &&
            !authentication &&
            props.initialValue &&
            props.renderStoredAccountTools?.(
              props.initialValue.providerId,
              props.initialValue.credentialId,
              locked || busy || localEdits,
              (update) => {
                if (locked || busy || localEdits) return false;
                try {
                  setValue(update(value));
                  setValidationError(null);
                  return true;
                } catch {
                  setValidationError(
                    t("目录无法应用到当前账号。", "The catalog cannot be applied to this account."),
                  );
                  return false;
                }
              },
            )}
        </div>
      )}

      {!viewingTraffic ? (
        <div className="n-dialog-actions u-modal-footer">
          <Button compact className="u-btn-52" onClick={() => onOpenChange(false)}>
            {t("取消", "Cancel")}
          </Button>
          {!authentication && (
            <Button
              compact
              variant="primary"
              className="u-btn-52"
              type="submit"
              form={formId}
              disabled={locked || busy || model.dotsAuthReading}
              loading={busy || model.dotsAuthReading}
            >
              {t("保存", "Save")}
            </Button>
          )}
        </div>
      ) : null}
    </Dialog>
  );
}
