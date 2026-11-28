import { expect, it } from "vitest";
import { CLINE_TEMPLATE as t } from "./clineCatalog";
import { PROVIDER_CATALOG_TEMPLATES } from "./providerCatalog";
import { addCatalogProvider } from "./providerCatalogCreation";
import { catalogFirstAccountSecret } from "./catalogFirstAccount";
import { defaultCatalogWorkflow } from "./providerCatalogWorkflow";

it("creates a Cline Chat-only upstream without invented free models or a default paid route", () => {
  const draft = { templateId: t.id, providerId: t.providerId, providerLabel: t.labelZh,
    vendorKey: t.vendorKey, vendorName: t.vendorName, baseUrl: t.baseUrl, supportedModels: [],
    workflow: defaultCatalogWorkflow(t) };
  const empty = { providers: [], aliases: {}, model_routes: [] };
  expect(PROVIDER_CATALOG_TEMPLATES).toContain(t);
  const doc = addCatalogProvider(empty, t, draft);
  expect(doc.providers[0]).toMatchObject({ id: "cline-api", base_url: t.baseUrl,
    chat_completions_path: "/chat/completions", headers: { "X-Response-Format": "openai" },
    explicit_credentials_only: true, credentials: [], test_policy: { automaticEnabled: false } });
  expect(doc.providers[0]).not.toHaveProperty("responses_path");
  expect(doc.model_routes).toEqual([]);
  const account = { ...draft, credentialId: "first", apiKey: "test-only-placeholder", supportedModels: ["fixture-model"] };
  const withKey = addCatalogProvider(empty, t, account);
  expect(withKey.providers[0]).toMatchObject({ credentials: [{ id: "first", supported_models: ["fixture-model"] }] });
  expect(JSON.stringify(withKey)).not.toContain(account.apiKey);
  expect(catalogFirstAccountSecret(account)).toMatchObject({ operation: "replace", value: account.apiKey });
  expect(() => addCatalogProvider(empty, t, { ...draft, baseUrl: "https://example.invalid" })).toThrow();
});
