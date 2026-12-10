import { Field, Input, Notice, Select } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { BedrockMaterialField } from "./BedrockMaterialField";
import { ChatgptWebSessionImport } from "./ChatgptWebSessionImport";
import { ProviderSessionMaterialField } from "./ProviderSessionMaterialField";
import { QwenCredentialEndpoint } from "./QwenCredentialEndpoint";
import { CHATGPT_POOL_CATEGORIES } from "./chatgptPool";
import { cloudflareEndpoint } from "./cloudflareWorkersAi";
import type { CredentialDialogProps } from "./credentialDialogTypes";
import { editModelSources } from "./credentialModelSelection";
import { sapEndpoint } from "./sapAiCore";
import type { CredentialDialogState } from "./useCredentialDialog";
import { VERCEL_PRESET, vercelModels } from "./vercelFreeCatalog";

type SpecificFieldsProps = CredentialDialogProps & { model: CredentialDialogState };

export function CredentialProviderTopFields({ model, ...props }: SpecificFieldsProps) {
  const { t } = useUiLocale();
  const { providerOptions, supportsBasispoints } = props;
  const { value, setValue, manualCodex } = model;
  const vercel = providerOptions.some(
    (option) => option.id === value.providerId && option.preset === VERCEL_PRESET,
  );

  return (
    <>
      {props.catalogProviderKind?.(value.providerId) === "commandcode" && (
        <div className="nt-catalog-sheet-row">
          <Field label={t("零数据保留（ZDR）", "Zero data retention (ZDR)")}>
            <Select
              compact
              value={value.commandcodeZdr ?? "inherit"}
              onChange={(event) =>
                setValue((current) => ({
                  ...current,
                  commandcodeZdr: event.target.value === "required" ? "required" : "inherit",
                }))
              }
            >
              <option value="inherit">{t("继承服务商设置", "Inherit provider setting")}</option>
              <option value="required">{t("强制开启", "Required")}</option>
            </Select>
          </Field>
        </div>
      )}

      {vercel && (
        <>
          <div className="nt-catalog-sheet-row">
            <Field label={t("Vercel 额度模式", "Vercel credit mode")}>
              <Select
                compact
                value={value.vercelMonthlyCredit ? "monthly" : "zero"}
                onChange={(event) => {
                  const vercelMonthlyCredit = event.currentTarget.value === "monthly";
                  const zero = new Set(vercelModels(false));
                  const onlyZero = (models?: string) =>
                    (models ?? "")
                      .split("\n")
                      .filter((id) => zero.has(id.trim()))
                      .join("\n");
                  setValue((current) =>
                    vercelMonthlyCredit
                      ? { ...current, vercelMonthlyCredit }
                      : editModelSources(
                          { ...current, vercelMonthlyCredit },
                          onlyZero(current.fetchedModelsText),
                          onlyZero(current.manualModelsText),
                        ),
                  );
                }}
              >
                <option value="zero">{t("只用零价模型", "Zero-price models only")}</option>
                <option value="monthly">
                  {t(
                    "确认团队只用月赠额（未购买额度、未启用自动充值或 BYOK）",
                    "Team uses monthly free credit only (no purchases, auto top-up, or BYOK)",
                  )}
                </option>
              </Select>
            </Field>
          </div>
          <div className="nt-credential-inline-bar">
            <span className="nt-credential-inline-bar__prefix">Vercel</span>
            <div className="nt-credential-inline-bar__ctrl">
              <button
                type="button"
                className="nt-mp-quiet-btn"
                onClick={() =>
                  setValue((current) =>
                    editModelSources(
                      current,
                      current.fetchedModelsText ?? "",
                      [
                        ...new Set([
                          ...(current.manualModelsText ?? "").split("\n").filter(Boolean),
                          ...vercelModels(Boolean(current.vercelMonthlyCredit)),
                        ]),
                      ].join("\n"),
                    ),
                  )
                }
              >
                {t("添加推荐的 Vercel 模型", "Add recommended Vercel models")}
              </button>
            </div>
          </div>
        </>
      )}

      {supportsBasispoints?.(value.providerId) && (
        <div className="nt-catalog-sheet-row">
          <Field label={t("订阅分组", "Subscription group")}>
            <Select
              compact
              value={value.chatgptGroup ?? "free"}
              onChange={(event) =>
                setValue((current) => ({ ...current, chatgptGroup: event.target.value }))
              }
            >
              {CHATGPT_POOL_CATEGORIES.map((category) => (
                <option key={category.id} value={category.id}>
                  {category.label}
                </option>
              ))}
            </Select>
          </Field>
        </div>
      )}

      {manualCodex && (
        <div className="nt-catalog-sheet-row">
          <Field label="ChatGPT Account ID">
            <Input
              compact
              autoComplete="off"
              value={value.chatgptAccountId ?? ""}
              onChange={(event) => {
                const chatgptAccountId = event.currentTarget.value;
                setValue((current) => ({ ...current, chatgptAccountId }));
              }}
            />
          </Field>
        </div>
      )}

      {supportsBasispoints?.(value.providerId) && (
        <div className="nt-catalog-sheet-row">
          <Field label={t("Codex 调用通道", "Codex channel")}>
            <Select
              compact
              value={
                value.codexBasispointsEnabled === undefined
                  ? "inherit"
                  : value.codexBasispointsEnabled
                    ? "basispoints"
                    : "native"
              }
              onChange={(event) =>
                setValue((current) => ({
                  ...current,
                  codexBasispointsEnabled:
                    event.target.value === "inherit"
                      ? undefined
                      : event.target.value === "basispoints",
                }))
              }
            >
              <option value="inherit">{t("继承服务商设置", "Inherit provider setting")}</option>
              <option value="native">{t("原生 Codex", "Native Codex")}</option>
              <option value="basispoints">Basispoints</option>
            </Select>
          </Field>
        </div>
      )}
    </>
  );
}

export function CredentialProviderEndpointFields({ model, ...props }: SpecificFieldsProps) {
  const { t } = useUiLocale();
  const { locked } = props;
  const { value, setValue, qwen, busy } = model;
  const cloudflare = props.catalogProviderKind?.(value.providerId) === "cloudflare-workers-ai";
  const cloudflareId =
    value.cloudflareAccountId ?? cloudflareEndpoint(value.baseUrl)?.accountId ?? "";

  return (
    <>
      {qwen && (
        <QwenCredentialEndpoint
          provider={qwen}
          value={value}
          onChange={setValue}
          disabled={locked || busy}
          t={t}
        />
      )}

      {cloudflare && (
        <div className="nt-catalog-sheet-row nt-dlg-ctrl--mono">
          <Field label="Cloudflare Account ID">
            <Input
              compact
              autoComplete="off"
              spellCheck={false}
              value={cloudflareId}
              onChange={(event) => {
                const cloudflareAccountId = event.currentTarget.value;
                setValue((current) =>
                  editModelSources(
                    {
                      ...current,
                      cloudflareAccountId,
                      baseUrl: "",
                      apiKeyValue: current.apiKeyOperation === "keep" ? "" : current.apiKeyValue,
                      apiKeyOperation: "replace",
                      modelCatalog: undefined,
                      discovery: undefined,
                    },
                    "",
                    current.manualModelsText ?? "",
                  ),
                );
              }}
            />
          </Field>
        </div>
      )}

      {model.sap && (
        <div className="nt-catalog-sheet-row nt-dlg-ctrl--mono">
          <Field label={t("部署 ID", "Deployment ID")}>
            <Input
              compact
              readOnly
              value={sapEndpoint(String(model.sap.base_url ?? ""))?.deployment ?? ""}
            />
          </Field>
        </div>
      )}
    </>
  );
}

export function CredentialProviderMaterialFields({ model, ...props }: SpecificFieldsProps) {
  const { t } = useUiLocale();
  const { open, mode, locked, initialValue, hasSecretAccess, onCaptureWebBrowser } = props;
  const {
    value,
    setValue,
    busy,
    webSession,
    managedWeb,
    productSession,
    bedrock,
    bedrockMaterial,
  } = model;

  return (
    <>
      {open && webSession && (
        <ChatgptWebSessionImport
          key={`web:${value.providerId}:${initialValue?.credentialId ?? ""}`}
          capture={onCaptureWebBrowser}
          providerId={value.providerId}
          disabled={locked || busy || !hasSecretAccess}
          loaded={Boolean(value.webSessionMaterial)}
          onClear={() =>
            setValue((current) => ({
              ...current,
              webSessionMaterial: undefined,
              apiKeyValue: "",
              apiKeyOperation: mode === "edit" ? "keep" : "replace",
            }))
          }
          onMaterial={(webSessionMaterial, accountName) =>
            setValue((current) => {
              const imported = {
                ...current,
                webSessionMaterial,
                accountName: current.accountName || accountName || "",
                apiKeyOperation: "replace" as const,
                apiKeyValue: webSessionMaterial.accessToken,
              };
              return webSessionMaterial.modelSlugs?.length
                ? editModelSources(
                    imported,
                    webSessionMaterial.modelSlugs.join("\n"),
                    current.manualModelsText ?? "",
                  )
                : imported;
            })
          }
        />
      )}
      {open && managedWeb && (
        <Notice tone="success">{t("网页登录凭据已保存", "Web sign-in credentials saved")}</Notice>
      )}
      {open && productSession && (
        <ProviderSessionMaterialField
          key={`session:${mode}:${value.providerId}:${initialValue?.credentialId ?? ""}`}
          product={productSession}
          resetKey={initialValue}
          loaded={Boolean(value.sessionMaterial)}
          disabled={locked || busy || !hasSecretAccess}
          onClear={() =>
            setValue((current) => ({
              ...current,
              sessionMaterial: undefined,
              apiKeyValue: "",
              apiKeyOperation: mode === "edit" ? "keep" : "replace",
            }))
          }
          onMaterial={(sessionMaterial) =>
            setValue((current) => ({
              ...current,
              sessionMaterial,
              apiKeyValue: "",
              apiKeyOperation: "replace",
            }))
          }
        />
      )}
      {open && bedrock && bedrockMaterial && (
        <BedrockMaterialField
          value={bedrockMaterial}
          keeping={value.apiKeyOperation === "keep"}
          disabled={locked || busy || !hasSecretAccess}
          onReplace={() => setValue((current) => ({ ...current, apiKeyOperation: "replace" }))}
          onChange={(material) =>
            setValue((current) => ({
              ...current,
              bedrockMaterial: material,
              apiKeyOperation: "replace",
            }))
          }
        />
      )}
    </>
  );
}
