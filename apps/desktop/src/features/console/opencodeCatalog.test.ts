import { expect, it } from "vitest";
import { PROVIDER_CATALOG_TEMPLATES } from "./providerCatalog";
import { addCatalogProvider } from "./providerCatalogCreation";
import { catalogFirstAccountSecret } from "./catalogFirstAccount";
import { defaultCatalogWorkflow } from "./providerCatalogWorkflow";
import { applyOfficialCatalog, catalogProviderKind, officialCatalogBase, type OfficialModelCatalog } from "./officialModelCatalog";
import { providerTargetEditable } from "./providerConnectionDraft";

it.each([
  [
    "opencode-api",
    "opencode" as const,
    "https://opencode.ai/inference/openai/v1",
    "https://opencode.ai/inference/v1/models",
    "https://opencode.ai/inference/go/openai/v1",
    "oc_sk_metered_synthetic",
  ],
  [
    "opencode-go-api",
    "opencode-go" as const,
    "https://opencode.ai/inference/go/openai/v1",
    "https://opencode.ai/inference/go/v1/models",
    "https://opencode.ai/inference/openai/v1",
    "sk-legacy-go-synthetic",
  ],
])("creates isolated %s pool, locks target origin, and applies official model catalog", (id, kind, baseUrl, sourceUrl, otherUrl, apiKey) => {
  const template = PROVIDER_CATALOG_TEMPLATES.find((entry) => entry.id === id)!;
  expect([template.preset, template.providerId, template.baseUrl, template.supportedModels]).toEqual([id, id, baseUrl, []]);
  expect(template.providerId).toMatch(/-api$/);

  const workflow = defaultCatalogWorkflow(template);
  expect(workflow.testPolicy.automaticEnabled).toBe(false);
  expect(workflow.testPolicy.models).toEqual([]);

  const draft = {
    templateId: id,
    providerId: id,
    providerLabel: template.labelZh,
    vendorKey: template.vendorKey,
    vendorName: template.vendorName,
    baseUrl,
    supportedModels: ["kimi-k3"],
    workflow,
    credentialId: "acc-1",
    apiKey,
  };
  const empty = { providers: [], model_routes: [], aliases: {} };
  const created = addCatalogProvider(empty, template, draft);
  const provider = created.providers[0] as Record<string, unknown>;
  expect(provider).toMatchObject({
    id,
    preset: id,
    base_url: baseUrl,
    explicit_credentials_only: true,
    credentials: [{ id: "acc-1" }],
    test_policy: { automaticEnabled: false },
  });
  expect(providerTargetEditable(provider)).toBe(false);
  expect(created.model_routes).toEqual([{ pattern: "kimi-k3", provider_ids: [id] }]);
  expect(JSON.stringify(created)).not.toContain(apiKey);
  expect(catalogFirstAccountSecret(draft)).toMatchObject({ providerId: id, credentialId: "acc-1", value: apiKey });

  expect(() => addCatalogProvider(empty, template, { ...draft, baseUrl: otherUrl })).toThrow(/OpenCode/);
  expect(() => addCatalogProvider(empty, template, { ...draft, apiKey: "public" })).toThrow(/OpenCode/);
  expect(() => addCatalogProvider(empty, template, { ...draft, apiKey: "oc_sk_..." })).toThrow(/OpenCode/);

  expect(catalogProviderKind(provider)).toBe(kind);
  expect(officialCatalogBase(kind, baseUrl)).toBe(true);
  expect(officialCatalogBase(kind, otherUrl)).toBe(false);
  expect(officialCatalogBase(kind, "https://opencode.ai.evil.invalid/inference/openai/v1")).toBe(false);

  const catalog: OfficialModelCatalog = {
    sourceUrl,
    checkedAt: "2026-11-29T04:00:00Z",
    models: ["gpt-6.1-sol", "claude-sonnet-5-5"],
  };
  const updated = applyOfficialCatalog(created, id, "acc-1", catalog);
  expect((updated.providers[0] as Record<string, unknown>).supported_models).toEqual([
    "kimi-k3",
    "gpt-6.1-sol",
    "claude-sonnet-5-5",
  ]);
});
