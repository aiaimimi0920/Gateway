import { expect, it } from "vitest";
import { CHATGPT_POOL_CATEGORIES } from "./chatgptPool";
import { PROVIDER_CATALOG_TEMPLATES } from "./providerCatalog";
import { addCatalogProvider } from "./providerCatalogCreation";
import { buildRouteAccountCatalog } from "./routeAccountCatalog";

it("persists the six independent ChatGPT subscription categories without creating credentials", () => {
  const template = PROVIDER_CATALOG_TEMPLATES.find((entry) => entry.id === "chatgpt")!;
  const document = addCatalogProvider({ providers: [], model_routes: [], aliases: {} }, template, {
    templateId: template.id, providerId: "chatgpt", providerLabel: "ChatGPT",
    vendorKey: template.vendorKey, vendorName: template.vendorName, baseUrl: template.baseUrl,
    supportedModels: [...template.supportedModels], credentialId: "", accountName: "", apiKey: "",
  });
  expect(CHATGPT_POOL_CATEGORIES).toHaveLength(6);
  expect(document.providers[0]).toMatchObject({
    credential_identity_categories: CHATGPT_POOL_CATEGORIES,
    protocol_profile: "chatgpt_codex_backend",
    explicit_credentials_only: true,
    credentials: [],
  });
  expect(buildRouteAccountCatalog(document).accounts).toEqual([]);
});
