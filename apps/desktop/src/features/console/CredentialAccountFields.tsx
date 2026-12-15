import { Button, Field, Input, Notice, Select } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { AccountRoutingPoolSelect } from "./AccountRoutingPoolSelect";
import { CredentialModelEditors } from "./CredentialModelEditors";
import {
  CredentialProviderEndpointFields,
  CredentialProviderMaterialFields,
  CredentialProviderTopFields,
} from "./CredentialProviderSpecificFields";
import { CredentialSecretField } from "./CredentialSecretField";
import { isWorkBuddy } from "./workbuddyCatalog";
import { DotsCredentialFields } from "./DotsCredentialFields";
import { cloudflareEndpoint } from "./cloudflareWorkersAi";
import { isAutoCredentialIdForProvider, nextAutoCredentialId } from "./credentialAutoId";
import type { CredentialDialogProps } from "./credentialDialogTypes";
import { clearQwenEvidence } from "./qwenCredentialDraft";
import type { CredentialDialogState } from "./useCredentialDialog";

/** Account-specific fields and secret audience transitions remain owned by Gateway. */
export function CredentialAccountFields({
  model,
  switchAuthMode,
  ...props
}: CredentialDialogProps & {
  model: CredentialDialogState;
  switchAuthMode: (nextMode: string) => void;
}) {
  const { t } = useUiLocale();
  const {
    open,
    mode,
    locked,
    providerOptions,
    existingCredentialIds,
    hasSecretAccess,
    onRequestSecretAccess,
    onRevealKey,
    supportsBasispoints,
  } = props;
  const {
    value,
    setValue,
    authentication,
    authenticationMode,
    authenticationActive,
    oauth,
    reauthentication,
    reauthorizing,
    setReauthorizing,
    localEdits,
    qwen,
    canFetch,
    fetchModels,
    busy,
    discovery,
    catalog,
    official,
    customCatalog,
    webSession,
    managedWeb,
    productSession,
    bedrock,
    manual,
    refreshProtocols,
    ensureAutoCredentialId,
  } = model;
  const cloudflare = props.catalogProviderKind?.(value.providerId) === "cloudflare-workers-ai";
  const buddy = isWorkBuddy(props.catalogProviderKind?.(value.providerId));
  const cloudflareId =
    value.cloudflareAccountId ?? cloudflareEndpoint(value.baseUrl)?.accountId ?? "";
  const billingNode =
    mode === "edit" && value.providerId && value.credentialId
      ? props.renderBillingRow?.(value.providerId, value.credentialId, locked || busy)
      : null;
  const hasRoutingGroup = Boolean(props.routingGroupOptions);
  const hasOauthModeToggle = Boolean(oauth && (supportsBasispoints?.(value.providerId) || manual));
  const showProtocols = Boolean(
    !buddy && !model.dots && !bedrock && !qwen && props.discoveryProvider?.(value.providerId) && props.onDiscover,
  );

  return (
    <fieldset className="nt-credential-fields" disabled={locked || busy}>
      <div className="nt-credential-sheet">
        <div className="nt-catalog-sheet-row">
          <Field label={t("服务商", "Provider")}>
            <Select
              compact
              aria-label="Provider"
              value={value.providerId}
              disabled={locked || mode === "edit" || authenticationActive}
              onChange={(event) => {
                const providerId = event.currentTarget.value;
                setValue((current) => ({
                  ...current,
                  providerId,
                  credentialId:
                    mode === "add" &&
                    isAutoCredentialIdForProvider(current.credentialId, current.providerId)
                      ? nextAutoCredentialId(providerId, existingCredentialIds)
                      : current.credentialId,
                  accountName: "",
                  maxConcurrentRequestsText: "",
                  baseUrl: "",
                  qwenEndpoint: undefined,
                  apiKeyValue: "",
                  webSessionMaterial: undefined,
                  sessionMaterial: undefined,
                  bedrockMaterial: undefined,
                  chatgptAccountId: "",
                  chatgptGroup: undefined,
                  apiKeyOperation: "replace",
                  discovery: undefined,
                  commandcodeZdr: undefined,
                  cloudflareAccountId: undefined,
                  vercelMonthlyCredit: undefined,
                  modelCatalog: undefined,
                  supportedModelsText: "",
                  fetchedModelsText: "",
                  manualModelsText: "",
                }));
              }}
            >
              <option value="">{t("请选择 Provider", "Select provider")}</option>
              {providerOptions.map((provider) => (
                <option value={provider.id} key={provider.id}>
                  {provider.label}
                </option>
              ))}
            </Select>
          </Field>
        </div>

        {hasOauthModeToggle ? (
          <div className="nt-credential-auth-slot">
            <div className="nt-credential-inline-bar">
              <span className="nt-credential-inline-bar__prefix">{t("录入", "Method")}</span>
              <div
                className="nt-credential-auth-mode-bar"
                role="group"
                aria-label={t("录入方式切换", "Import method options")}
              >
                <button
                  type="button"
                  disabled={locked || authenticationActive}
                  aria-pressed={authenticationMode === "oauth"}
                  title={manual?.oauthLabel ?? t("ChatGPT 登录", "ChatGPT sign-in")}
                  onClick={() => switchAuthMode("oauth")}
                >
                  {buddy ? t("网页登录", "Browser") : "OAuth"}
                </button>
                <button
                  type="button"
                  disabled={locked || authenticationActive}
                  aria-pressed={authenticationMode === "token"}
                  title={manual?.manualLabel ?? t("现有 Access Token", "Existing access token")}
                  onClick={() => switchAuthMode("token")}
                >
                  {buddy ? "JSON" : "Token"}
                </button>
                <select
                  className="nt-visually-hidden"
                  tabIndex={-1}
                  aria-label={t("录入方式", "Import method")}
                  value={authenticationMode}
                  disabled={locked || authenticationActive}
                  onChange={(event) => switchAuthMode(event.target.value)}
                >
                  <option value="oauth">
                    {manual?.oauthLabel ?? t("ChatGPT 登录", "ChatGPT sign-in")}
                  </option>
                  <option value="token">
                    {manual?.manualLabel ?? t("现有 Access Token", "Existing access token")}
                  </option>
                </select>
              </div>
            </div>
            {authentication ? <div data-auth-slot="">{authentication}</div> : null}
          </div>
        ) : authentication && !reauthorizing ? (
          <div data-auth-slot="">{authentication}</div>
        ) : null}

        {reauthentication && (
          <div className="nt-stack" style={{ gap: 6 }}>
            <div className="nt-credential-inline-bar">
              <span className="nt-credential-inline-bar__prefix">{t("授权", "Auth")}</span>
              <div className="nt-credential-inline-bar__ctrl">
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
              <Notice tone="warning">
                {t(
                  "请先保存或放弃当前表单修改，再重新授权。",
                  "Save or discard local form changes before reauthorization.",
                )}
              </Notice>
            )}
            {reauthorizing ? authentication : null}
          </div>
        )}

        {!authentication && (
          <>
            {open && model.dots && (
              <DotsCredentialFields key={`dots:${mode}:${value.providerId}:${props.initialValue?.credentialId ?? ""}`} {...props} model={model} />
            )}
            <div className="nt-catalog-sheet-row nt-dlg-ctrl--mono">
              <Field label={t("账号名", "Account")}>
                <Input
                  compact
                  aria-label={t("账号 ID", "Account ID")}
                  placeholder={
                    value.providerId
                      ? nextAutoCredentialId(value.providerId, existingCredentialIds)
                      : undefined
                  }
                  value={value.credentialId}
                  disabled={locked || mode === "edit"}
                  onChange={(event) => {
                    const credentialId = event.currentTarget.value;
                    setValue((current) => ({ ...current, credentialId }));
                  }}
                  onBlur={() => {
                    if (mode === "add") {
                      ensureAutoCredentialId();
                    }
                  }}
                />
              </Field>
            </div>

            <CredentialProviderTopFields {...props} model={model} />

            <CredentialProviderEndpointFields {...props} model={model} />

            {open &&
              !props.reauthenticationOnly?.(value.providerId) &&
              !webSession &&
              !managedWeb &&
              !productSession &&
              !model.dots &&
              !bedrock && (
                <CredentialSecretField
                  key={`${value.providerId}:${value.credentialId}:${cloudflare ? cloudflareId : ""}`}
                  label={
                    buddy ? "WorkBuddy JSON" : cloudflare
                      ? "API Token"
                      : model.sap
                        ? "Service Key JSON"
                        : manual?.secretLabel
                  }
                  value={value.apiKeyValue}
                  existing={mode === "edit" && value.apiKeyOperation === "keep"}
                  disabled={locked || busy}
                  hasSecretAccess={hasSecretAccess}
                  onRequestSecretAccess={onRequestSecretAccess}
                  onReveal={onRevealKey}
                  onLoaded={(apiKeyValue) => setValue((current) => ({ ...current, apiKeyValue }))}
                  onChange={(apiKeyValue) =>
                    setValue((current) => {
                      const next = {
                        ...current,
                        apiKeyValue,
                        apiKeyOperation: apiKeyValue
                          ? ("replace" as const)
                          : mode === "edit"
                            ? ("clear" as const)
                            : ("keep" as const),
                        discovery: undefined,
                        modelCatalog: undefined,
                      };
                      return qwen ? clearQwenEvidence(next) : next;
                    })
                  }
                />
              )}

            {buddy && <small>{t(
              "粘贴本人个人会话 JSON（realm、uid、accessToken）或含 auth 和 account 的导出对象。仅保存这三个字段。留空模型时读取账号目录，不发起推理。",
              "Paste personal session JSON (realm, uid, accessToken) or an auth/account export. Only these three fields are saved. Leave models blank for a catalog-only lookup.",
            )}</small>}
            <CredentialProviderMaterialFields {...props} model={model} />

            <div className="nt-credential-meta-grid">
              <div className="nt-credential-inline-capsule">
                <span className="nt-credential-inline-capsule__prefix" aria-hidden="true">
                  {t("并发", "Conc.")}
                </span>
                <Input
                  compact
                  type="number"
                  min={1}
                  max={1000}
                  step={1}
                  className="nt-credential-inline-capsule__input"
                  placeholder={t("不限", "No limit")}
                  aria-label={t(
                    "上游账号并发上限（留空不限制）",
                    "Upstream account concurrency limit (blank: unlimited)",
                  )}
                  value={value.maxConcurrentRequestsText ?? ""}
                  onChange={(event) => {
                    const maxConcurrentRequestsText = event.currentTarget.value;
                    setValue((current) => ({ ...current, maxConcurrentRequestsText }));
                  }}
                />
              </div>

              {billingNode ? (
                billingNode
              ) : props.renderBillingRow ? (
                <div
                  className="nt-credential-inline-capsule"
                  title={t(
                    "默认 1.0，添加后可在编辑账号中单独修改计费倍率",
                    "Default 1.0; edit per-account billing multiplier after adding",
                  )}
                >
                  <span className="nt-credential-inline-capsule__prefix" aria-hidden="true">
                    {t("倍率", "Rate")}
                  </span>
                  <span
                    className="nt-credential-rate-btn"
                    style={{ opacity: 0.72, cursor: "default" }}
                  >
                    1.0
                  </span>
                </div>
              ) : null}

              {hasRoutingGroup && props.routingGroupOptions ? (
                <div className="nt-credential-inline-capsule">
                  <span className="nt-credential-inline-capsule__prefix" aria-hidden="true">
                    {t("分组", "Group")}
                  </span>
                  <div className="nt-credential-inline-capsule__select">
                    <AccountRoutingPoolSelect
                      groupId={props.routingGroupId ?? value.routingGroupId ?? ""}
                      options={props.routingGroupOptions}
                      label={t("路由分组", "Routing group")}
                      ungroupedLabel={t("默认", "Default")}
                      disabled={Boolean(locked || busy)}
                      onValueChange={(nextGroupId) => {
                        props.onRoutingGroupChange?.(nextGroupId);
                        setValue((current) => ({ ...current, routingGroupId: nextGroupId }));
                      }}
                    />
                  </div>
                </div>
              ) : null}
            </div>
          </>
        )}
      </div>

      {!authentication && !model.sap && (
        <CredentialModelEditors
          value={value}
          disabled={locked || busy}
          canFetch={canFetch && !model.dotsAuthReading && value.apiKeyOperation !== "clear"}
          manualOnly={Boolean(model.express || model.vertex || model.lumaAgents)}
          busy={catalog.busy || official.busy || customCatalog.busy}
          showProtocols={showProtocols}
          protocolBusy={discovery.busy}
          onFetch={fetchModels}
          onRefreshProtocols={refreshProtocols}
          onChange={setValue}
        />
      )}
    </fieldset>
  );
}
