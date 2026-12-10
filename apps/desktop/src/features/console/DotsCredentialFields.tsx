import { Field, Input, Notice } from "@neuro/ui";
import { useState } from "react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { CredentialSecretField } from "./CredentialSecretField";
import { DotsAuthImport } from "./DotsAuthImport";
import type { CredentialDialogProps } from "./credentialDialogTypes";
import { editModelSources } from "./credentialModelSelection";
import type { CredentialDialogState } from "./useCredentialDialog";

/** Dots imports credentials into the normal draft; only the regular Save persists them. */
export function DotsCredentialFields({
  model, mode, initialValue, locked, hasSecretAccess, onRequestSecretAccess, onRevealKey,
}: CredentialDialogProps & { model: CredentialDialogState }) {
  const { t } = useUiLocale();
  const { value, setValue, busy, setDotsAuthReading, canFetch } = model;
  const [importRevision, setImportRevision] = useState(0);
  return (
    <div className="nt-stack">
      <div data-auth-slot="">
        <DotsAuthImport
          disabled={locked || busy}
          hasSecretAccess={hasSecretAccess}
          resetKey={initialValue}
          onRequestSecretAccess={onRequestSecretAccess}
          onReadingChange={setDotsAuthReading}
          onMaterial={({ accessToken, accountId }) => {
            // Remount the manual field to mask the new token and abort any old reveal request.
            setImportRevision((revision) => revision + 1);
            setValue((current) => editModelSources({
              ...current, apiKeyOperation: "replace", apiKeyValue: accessToken,
              chatgptAccountId: accountId ?? "",
            }, "", current.manualModelsText ?? ""));
          }}
        />
      </div>
      <details className="nt-dots-manual-auth" open={mode === "edit" || undefined}>
        <summary>{t("手动填写 Access Token", "Enter an access token manually")}</summary>
        <div className="nt-stack">
          <CredentialSecretField
            key={importRevision}
            label="Access Token"
            value={value.apiKeyValue}
            existing={mode === "edit" && value.apiKeyOperation === "keep"}
            disabled={locked || busy || model.dotsAuthReading}
            hasSecretAccess={hasSecretAccess}
            onRequestSecretAccess={onRequestSecretAccess}
            onReveal={onRevealKey}
            onLoaded={(apiKeyValue) => setValue((current) =>
              current.apiKeyOperation === "keep" ? { ...current, apiKeyValue } : current)}
            onChange={(apiKeyValue) => setValue((current) => editModelSources({
              ...current, apiKeyValue,
              apiKeyOperation: apiKeyValue ? "replace" : mode === "edit" ? "clear" : "keep",
              discovery: undefined, modelCatalog: undefined,
            }, "", current.manualModelsText ?? ""))}
          />
          <Field label="ChatGPT Account ID">
            <Input
              compact
              autoComplete="off"
              disabled={locked || busy || model.dotsAuthReading}
              placeholder={t("可选；与 Token 所属账号一致", "Optional; match the token account")}
              value={value.chatgptAccountId ?? ""}
              onChange={(event) => {
                const chatgptAccountId = event.currentTarget.value;
                setValue((current) => editModelSources({ ...current, chatgptAccountId },
                  "", current.manualModelsText ?? ""));
              }}
            />
          </Field>
        </div>
      </details>
      {!canFetch && <Notice tone="info">{t(
        "模型可以留空。保存后重新打开该账号，点击「拉取模型」并保存模型列表；目录可见不代表真实调用通过。",
        "Models can be left blank. After saving, reopen this account, choose Fetch models, and save the list. A catalog result is not proof of callability.",
      )}</Notice>}
    </div>
  );
}
