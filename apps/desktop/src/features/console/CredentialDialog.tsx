import { Button, Dialog, Field, Notice, Select } from "@neuro/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { CredentialAccountFields } from "./CredentialAccountFields";
import type { CredentialDialogProps } from "./credentialDialogTypes";
import { CredentialProtocolList } from "./CredentialProtocolList";
import { ModelTrafficSheet } from "./ModelTrafficSheet";
import { ProviderBrandIcon } from "./ProviderBrandIcon";
import { providerCardVisual } from "./providerCardVisual";
import { useCredentialDialog } from "./useCredentialDialog";
import "./CredentialPoolDialogs.css";
import "./CredentialDialog.css";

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
    supportsBasispoints,
    discoveryProvider,
    onDiscover,
    initialPanel = "config",
    accountTraffic,
    providerOptions,
  } = props;
  const {
    value,
    setValue,
    authenticationMode,
    setAuthenticationMode,
    authenticationActive,
    setValidationError,
    oauth,
    manual,
    authentication,
    reauthentication,
    reauthorizing,
    setReauthorizing,
    localEdits,
    busy,
    secretMutationRequested,
    productSession,
    bedrock,
    qwen,
    discovery,
    catalog,
    official,
    customCatalog,
    submit,
    refreshProtocols,
    validationError,
  } = model;

  const [panel, setPanel] = useState<"traffic" | "config">(initialPanel);
  useEffect(() => {
    if (open) {
      setPanel(mode === "edit" && accountTraffic ? initialPanel : "config");
    }
  }, [open, mode, initialPanel, props.initialValue, Boolean(accountTraffic)]);

  const error =
    validationError ?? discovery.error ?? catalog.error ?? official.error ?? customCatalog.error;
  const showDualTabs = mode === "edit" && Boolean(accountTraffic);
  const viewingTraffic = showDualTabs && panel === "traffic";

  const selectedProvider = providerOptions.find((item) => item.id === value.providerId);
  const brandVisual = selectedProvider
    ? providerCardVisual({
        providerId: selectedProvider.id,
        providerLabel: selectedProvider.label,
        providerPreset: selectedProvider.preset ?? null,
      })
    : null;

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      className="nt-credential-dialog"
      title={mode === "add" ? t("新增账号", "Add account") : t("编辑账号", "Edit account")}
      closeLabel={t("关闭", "Close")}
      initialFocusRef={initialFocus}
    >
      {brandVisual ? (
        <div className="nt-dlg-head-badge" style={{ marginBottom: showDualTabs ? 4 : 8 }}>
          <ProviderBrandIcon
            size="xs"
            iconKey={brandVisual.iconKey}
            fallback={brandVisual.iconLabel}
          />
          <span className="nt-cp-pill">{selectedProvider?.label}</span>
        </div>
      ) : null}

      {showDualTabs ? (
        <div className="nt-dlg-tabs" role="tablist">
          <button
            type="button"
            role="tab"
            className="nt-dlg-tab"
            aria-selected={panel === "traffic"}
            onClick={() => setPanel("traffic")}
          >
            {t("模型调用", "Model traffic")}
          </button>
          <button
            type="button"
            role="tab"
            className="nt-dlg-tab"
            aria-selected={panel === "config"}
            onClick={() => setPanel("config")}
          >
            {t("账号配置", "Account settings")}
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
            // OAuth is supplied by the application; keep its first available action as the initial target.
            initialFocus.current =
              node?.querySelector<HTMLElement>(
                "button:not(:disabled),input:not(:disabled),select:not(:disabled),textarea:not(:disabled),a[href]",
              ) ?? null;
          }}
        >
          {oauth && (supportsBasispoints?.(value.providerId) || manual) && (
            <div className="nt-dlg-sheet">
              <div className="nt-catalog-sheet-row">
                <Field label={t("录入方式", "Import method")}>
                  <Select
                    compact
                    value={authenticationMode}
                    disabled={locked || authenticationActive}
                    onChange={(event) => {
                      if (authenticationActive) return;
                      setAuthenticationMode(event.target.value);
                      setValidationError(null);
                      setValue((current) => ({
                        ...current,
                        apiKeyValue: "",
                        chatgptAccountId: "",
                        apiKeyOperation: "replace",
                      }));
                    }}
                  >
                    <option value="oauth">
                      {manual?.oauthLabel ?? t("ChatGPT 登录", "ChatGPT sign-in")}
                    </option>
                    <option value="token">
                      {manual?.manualLabel ?? t("现有 Access Token", "Existing access token")}
                    </option>
                  </Select>
                </Field>
              </div>
            </div>
          )}

          {authentication}

          {reauthentication && (
            <div className="nt-dlg-sheet">
              <div className="nt-dlg-row">
                <span className="nt-dlg-label">{t("授权状态", "Auth status")}</span>
                <div className="nt-dlg-ctrl">
                  <Button
                    compact
                    disabled={locked || busy || authenticationActive || (!reauthorizing && localEdits)}
                    onClick={() => {
                      if (!authenticationActive) setReauthorizing((current) => !current);
                    }}
                  >
                    {reauthorizing
                      ? t("返回账号编辑", "Back to account editing")
                      : t("重新授权此账号", "Reauthorize this account")}
                  </Button>
                </div>
              </div>
              {!reauthorizing && localEdits && (
                <div style={{ padding: "8px 12px" }}>
                  <Notice tone="warning">
                    {t(
                      "请先保存或放弃当前表单修改，再重新授权。",
                      "Save or discard local form changes before reauthorization.",
                    )}
                  </Notice>
                </div>
              )}
            </div>
          )}

          <form id={formId} className="nt-stack" onSubmit={submit}>
            <CredentialAccountFields {...props} model={model} />

            {!authentication &&
              (secretMutationRequested || productSession || bedrock) &&
              !hasSecretAccess && (
                <Notice tone="warning">
                  <strong>{t("需要敏感信息访问权限", "Secret access is required")}</strong>
                  <Button compact onClick={onRequestSecretAccess}>
                    {t("确认敏感信息访问权限", "Confirm secret access")}
                  </Button>
                </Notice>
              )}

            {!authentication && !bedrock && !qwen && discoveryProvider?.(value.providerId) && onDiscover && (
              <div className="nt-dlg-sheet nt-credential-protocols">
                <div className="nt-dlg-row">
                  <span className="nt-dlg-label">{t("可用协议", "Protocols")}</span>
                  <div className="nt-dlg-ctrl">
                    <div
                      className="nt-credential-protocol-status"
                      tabIndex={
                        value.discoveryStatus === "pending" ||
                        value.discoveryStatus === "unconfirmed"
                          ? 0
                          : undefined
                      }
                      aria-label={t("协议识别状态", "Protocol discovery status")}
                    >
                      {value.discoveryStatus === "pending" && (
                        <span className="n-muted">{t("后台识别中", "Discovering…")}</span>
                      )}
                      {value.discoveryStatus === "unconfirmed" && (
                        <span style={{ color: "var(--n-warning)" }}>
                          {t("尚未确认可用协议，可重新刷新", "Protocols unconfirmed")}
                        </span>
                      )}
                    </div>
                    <Button
                      compact
                      variant="quiet"
                      disabled={locked || busy}
                      loading={discovery.busy}
                      onClick={refreshProtocols}
                    >
                      {t("刷新协议", "Refresh protocols")}
                    </Button>
                  </div>
                </div>
                <div style={{ padding: "8px 12px" }}>
                  <CredentialProtocolList discovery={value.discovery} />
                </div>
              </div>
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
        <div className="n-dialog-actions">
          <Button onClick={() => onOpenChange(false)}>{t("取消", "Cancel")}</Button>
          {!authentication && (
            <Button
              variant="primary"
              type="submit"
              form={formId}
              disabled={locked || busy}
              loading={busy}
            >
              {t("保存", "Save")}
            </Button>
          )}
        </div>
      ) : null}
    </Dialog>
  );
}
