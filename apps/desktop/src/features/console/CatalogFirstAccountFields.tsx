import { Checkbox, Input } from "@neuro/ui";
import type { Dispatch, SetStateAction } from "react";
import type { ProviderCatalogDraft, ProviderCatalogTemplate } from "./providerCatalog";
import { CatalogField } from "./ProviderCatalogFields";
import { supportsCatalogApiKey } from "./catalogFirstAccount";
import { KILO_FREE_ID } from "./kiloFreeCatalog";
import { OPENCODE_FREE_ID } from "./opencodeFreeCatalog";

export function CatalogFirstAccountFields({ template, draft, setDraft, locked, t }: {
  template: ProviderCatalogTemplate; draft: ProviderCatalogDraft; setDraft: Dispatch<SetStateAction<ProviderCatalogDraft>>;
  locked: boolean; t(zh: string, en: string): string;
}) {
  if (template.id === KILO_FREE_ID) return <p className="n-muted">{t("添加后即可匿名调用 kilo-auto/free；无需账号或 API Key。", "Use kilo-auto/free anonymously after adding the provider. No account or API key is required.")}</p>;
  if (template.id === OPENCODE_FREE_ID) return <p className="n-muted">{t("无需账号或 API Key；默认模型 big-pickle，仅支持流式请求（stream: true）。", "No account or API key is required. The default model is big-pickle; streaming requests only (stream: true).")}</p>;
  if (!supportsCatalogApiKey(template)) return <p className="n-muted">{t("添加服务商后，在账号列表中完成授权或导入。", "After adding the provider, authorize or import from its account list.")}</p>;
  return <div className="nt-stack">
    <Checkbox label={t("同时添加首个账号", "Add first account")} checked={Boolean(draft.credentialId)} disabled={locked}
      onChange={e => setDraft(current => ({ ...current, credentialId: e.target.checked ? crypto.randomUUID() : undefined, apiKey: undefined, accountName: undefined }))} />
    {draft.credentialId && <>
      <CatalogField name={t("账号名称", "Account name")}><Input disabled={locked} value={draft.accountName ?? ""} onChange={e => setDraft(current => ({ ...current, accountName: e.target.value }))} /></CatalogField>
      <CatalogField name="API Key"><Input disabled={locked} type="password" autoComplete="new-password" value={draft.apiKey ?? ""} onChange={e => setDraft(current => ({ ...current, apiKey: e.target.value }))} /></CatalogField>
    </>}
  </div>;
}
