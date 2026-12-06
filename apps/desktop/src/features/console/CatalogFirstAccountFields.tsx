import { Checkbox, IconButton, Input } from "@neuro/ui";
import { Eye, EyeOff } from "lucide-react";
import { useState, type Dispatch, SetStateAction } from "react";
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
  const [showKey, setShowKey] = useState(false);

  if (!supportsCatalogApiKey(template)) {
    return null;
  }

  const enabled = Boolean(draft.credentialId);

  return (
    <>
      <div className={enabled ? "nt-catalog-grid-2" : undefined}>
        <div className="nt-catalog-inline-bar">
          <span className="nt-catalog-inline-bar__prefix">{t("首号", "1st Acc")}</span>
          <div className="nt-catalog-inline-bar__ctrl">
            <Checkbox
              label={t("同时添加首个账号", "Add first account")}
              checked={enabled}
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
        {enabled ? (
          <CatalogField name={t("账号名", "Name")} mono>
            <Input
              compact
              aria-label={t("账号名称", "Account name")}
              disabled={locked}
              value={draft.accountName ?? ""}
              placeholder={`${draft.providerId}-1`}
              onChange={(e) =>
                setDraft((current) => ({ ...current, accountName: e.target.value }))
              }
            />
          </CatalogField>
        ) : null}
      </div>

      {enabled && (
        <div className="nt-catalog-secret-capsule">
          <span className="nt-catalog-secret-capsule__prefix">Key</span>
          <Input
            compact
            aria-label="API Key"
            disabled={locked}
            type={showKey ? "text" : "password"}
            autoComplete="new-password"
            spellCheck={false}
            placeholder={t("粘贴密钥，同步创建首号…", "Paste key to create first account…")}
            value={draft.apiKey ?? ""}
            onChange={(e) => setDraft((current) => ({ ...current, apiKey: e.target.value }))}
          />
          <IconButton
            compact
            variant="quiet"
            className="nt-catalog-secret-capsule__reveal"
            disabled={locked}
            aria-pressed={showKey}
            label={showKey ? t("隐藏 API Key", "Hide API key") : t("显示 API Key", "Show API key")}
            onClick={() => setShowKey((prev) => !prev)}
          >
            {showKey ? <EyeOff size={13} /> : <Eye size={13} />}
          </IconButton>
        </div>
      )}
    </>
  );
}
