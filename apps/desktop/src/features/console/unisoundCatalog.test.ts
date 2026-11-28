import { expect, it } from "vitest";
import { PROVIDER_CATALOG_TEMPLATES } from "./providerCatalog";
import { addCatalogProvider } from "./providerCatalogCreation";
import { catalogFirstAccountSecret } from "./catalogFirstAccount";
import { UNISOUND_TEMPLATE as t } from "./unisoundCatalog";

const empty = { providers: [], model_routes: [], aliases: {} };
const draft = { templateId: t.id, providerId: t.providerId, providerLabel: t.labelZh, baseUrl: t.baseUrl,
  vendorKey: t.vendorKey, vendorName: t.vendorName, supportedModels: [...t.supportedModels],
  credentialId: "first", accountName: "Free 01", apiKey: "tp-synthetic-test-only" };

it("creates the U Plan pool with a protected first key and requests native account discovery", () => {
  expect(PROVIDER_CATALOG_TEMPLATES).toContain(t);
  const doc = addCatalogProvider(empty, t, draft);
  expect(doc.providers[0]).toMatchObject({ id: t.providerId, protocol_profile: "openai_responses",
    adapter: "openai_compatible", explicit_credentials_only: true,
    credentials: [{ id: "first", discovery_job: { status: "pending" } }] });
  expect(doc.model_routes).toEqual([{ pattern: "u2-flash", provider_ids: [t.providerId] }]);
  expect(JSON.stringify(doc)).not.toContain(draft.apiKey);
  expect(catalogFirstAccountSecret(draft)).toMatchObject({ operation: "replace", value: draft.apiKey });
  expect(() => addCatalogProvider(empty, t, { ...draft, apiKey: "sk-paid" })).toThrow();
  expect(() => addCatalogProvider(empty, t, { ...draft, baseUrl: "https://example.invalid" })).toThrow();
});
