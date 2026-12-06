import { describe, expect, it } from "vitest";
import { PROVIDER_CATALOG_TEMPLATES, type ProviderCatalogTemplate } from "./providerCatalog";
import { addCatalogProvider } from "./providerCatalogCreation";
import { defaultCatalogWorkflow } from "./providerCatalogWorkflow";
import { vertexTargetBase } from "./vertexOAuth";
import { sapBase } from "./sapAiCoreTestFixtures";

// Template IDs are intentionally independent of the runtime's preset-to-reader mapping.
const expectedAdapters = {
  chatgpt: "openai-status", anthropic: "anthropic-status", "gemini-api": "gemini-status",
  "azure-api": "azure-status", "cohere-chat": "cohere-status", "groq-openai": "groq-status",
  "nvidia-openai": "nvidia-status", "together-api": "together-status", "deepseek-api": "deepseek-status",
  "mistral-studio-api": "mistral-status", "mistral-vibe-api": "mistral-status", "xai-api": "xai-status",
  "perplexity-api": "perplexity-status", "openrouter-openai": "openrouter-status", "poe-openai": "poe-status",
  linkup: "linkup-status", tavily: "tavily-status", "perplexity-search": "perplexity-status",
  you: "you-status", exa: "exa-status", jina: "jina-status", "custom-api-provider": "auto",
};

function registeredTemplate(id: string) {
  const template = PROVIDER_CATALOG_TEMPLATES.find((entry) => entry.id === id);
  if (!template) throw new Error(`Missing monitoring template: ${id}`);
  return template;
}

function create(template: ProviderCatalogTemplate, enabled?: boolean) {
  const workflow = defaultCatalogWorkflow(template);
  const kiroProfileArn = template.id === "kiro-oauth" ? "arn:aws:codewhisperer:us-east-1:123456789012:profile/synthetic" : undefined;
  const sapTarget = template.id === "sap-aicore-chat" ? { resourceGroup: "group-a", apiVersion: "2024-10-21" } : undefined;
  const vertexTarget = template.id === "vertex-oauth" ? { project: "synthetic-project", location: "global" } : undefined;
  const baseUrl = template.id === "cloudflare-workers-ai" ? "https://api.cloudflare.com/client/v4/accounts/0123456789abcdef0123456789abcdef/ai/v1" : kiroProfileArn ? "https://runtime.us-east-1.kiro.dev" : sapTarget ? sapBase : vertexTarget ? vertexTargetBase(vertexTarget)! : template.preset === "qwen-official-api"
    ? "https://synthetic-workspace.cn-beijing.maas.aliyuncs.com/compatible-mode/v1" : template.baseUrl;
  if (enabled !== undefined) workflow.health.enabled = enabled;
  return addCatalogProvider({ providers: [], model_routes: [], aliases: {} }, template, {
    templateId: template.id, providerId: template.providerId, providerLabel: template.labelEn,
    vendorKey: template.vendorKey, vendorName: template.vendorName, baseUrl, vertexTarget, kiroProfileArn, sapTarget,
    supportedModels: [...template.supportedModels], workflow,
  }).providers[0];
}

describe("provider template site-health defaults", () => {
  it.each(Object.entries(expectedAdapters))("enables %s monitoring without account tests or secrets", (id, adapter) => {
    const template = registeredTemplate(id);
    const workflow = defaultCatalogWorkflow(template);
    expect(workflow.health).toMatchObject({ enabled: true, adapter,
      mode: "advisory", unknown_policy: "allow", refresh_interval_secs: 300, max_age_secs: 900,
      allow_private_network: false, auth: { kind: "none" } });
    expect(workflow.testPolicy.automaticEnabled).toBe(false);
    expect(create(template)).toMatchObject({ site_health: workflow.health,
      explicit_credentials_only: true, credentials: [], test_policy: { automaticEnabled: false } });
  });
  it.each(Object.keys(expectedAdapters))("honors explicitly disabling %s monitoring", (id) => {
    const template = registeredTemplate(id);
    expect(create(template, false)).not.toHaveProperty("site_health");
    expect(defaultCatalogWorkflow(template).health.enabled).toBe(true);
  });
  it("does not invent official health support for unmatched products", () => {
    const unsupported = PROVIDER_CATALOG_TEMPLATES.filter((template) => !Object.hasOwn(expectedAdapters, template.id));
    expect(unsupported.map((template) => template.id)).toContain("websearchapi");
    for (const template of unsupported) {
      expect(defaultCatalogWorkflow(template).health.enabled).toBe(false);
      expect(create(template)).not.toHaveProperty("site_health");
    }
  });
});
