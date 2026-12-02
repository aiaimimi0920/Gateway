import { Checkbox, Input } from "@neuro/ui";
import type { Dispatch, SetStateAction } from "react";
import type { ProviderCatalogDraft, ProviderCatalogTemplate } from "./providerCatalog";
import { CatalogField } from "./ProviderCatalogFields";
import { supportsCatalogApiKey } from "./catalogFirstAccount";

export function CatalogFirstAccountFields({
  template,
  draft,
  setDraft,
  locked,
  t,
}: {
  template: ProviderCatalogTemplate;
  draft: ProviderCatalogDraft;
  setDraft: Dispatch<SetStateAction<ProviderCatalogDraft>>;
  locked: boolean;
  t(zh: string, en: string): string;
}) {
  if (!supportsCatalogApiKey(template)) {
    return null;
  }
  return (
    <>
      <div className="nt-dlg-row">
        <span className="nt-dlg-label">{t("首个账号", "First account")}</span>
        <div className="nt-dlg-ctrl">
          <Checkbox
            label={t("同时添加首个账号", "Add first account")}
            checked={Boolean(draft.credentialId)}
            disabled={locked}
            onChange={(e) =>
              setDraft((current) => ({
                ...current,
                credentialId: e.target.checked ? crypto.randomUUID() : undefined,
                apiKey: undefined,
                accountName: undefined,
              }))
            }
          />
        </div>
      </div>
      {draft.credentialId && (
        <>
          <CatalogField name={t("账号名称", "Account name")} sub branch="├─">
            <Input
              compact
              disabled={locked}
              value={draft.accountName ?? ""}
              placeholder={`${draft.providerId}-1`}
              onChange={(e) => setDraft((current) => ({ ...current, accountName: e.target.value }))}
            />
          </CatalogField>
          <CatalogField name="API Key" sub branch="└─" mono>
            <Input
              compact
              disabled={locked}
              type="password"
              autoComplete="new-password"
              placeholder="sk-..."
              value={draft.apiKey ?? ""}
              onChange={(e) => setDraft((current) => ({ ...current, apiKey: e.target.value }))}
            />
          </CatalogField>
        </>
      )}
    </>
  );
}
