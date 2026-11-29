import { expect, it } from "vitest";
import { PROVIDER_CATALOG_TEMPLATES } from "./providerCatalog";
import { addCatalogProvider } from "./providerCatalogCreation";
import { catalogFirstAccountSecret } from "./catalogFirstAccount";
import { defaultCatalogWorkflow } from "./providerCatalogWorkflow";

it.each([
  ["mimo-api", "https://api.xiaomimimo.com/v1", "https://token-plan-cn.xiaomimimo.com/v1"],
  ["mimo-token-plan", "https://token-plan-cn.xiaomimimo.com/v1", "https://api.xiaomimimo.com/v1"],
])("creates an isolated account and model route for %s", (id, baseUrl, other) => {
  const t = PROVIDER_CATALOG_TEMPLATES.find(x => x.id === id)!;
  expect([t.preset, t.providerId, t.baseUrl, t.supportedModels]).toEqual([id,id,baseUrl,[]]);
  const draft = { templateId:id, providerId:id, providerLabel:t.labelEn, vendorKey:t.vendorKey,
    vendorName:t.vendorName, baseUrl, supportedModels:["fixture-model"], workflow:defaultCatalogWorkflow(t),
    credentialId:"one", apiKey:id === "mimo-api" ? "sk-synthetic" : "ttp-synthetic" };
  const empty = {providers:[],model_routes:[],aliases:{}};
  const doc = addCatalogProvider(empty,t,draft);
  expect(doc.providers[0]).toMatchObject({preset:id,base_url:baseUrl,credentials:[{id:"one"}],
    explicit_credentials_only:true,test_policy:{automaticEnabled:false}});
  expect(doc.model_routes).toEqual([{pattern:"fixture-model",provider_ids:[id]}]);
  expect(JSON.stringify(doc)).not.toContain(draft.apiKey);
  expect(catalogFirstAccountSecret(draft)).toMatchObject({providerId:id,credentialId:"one",value:draft.apiKey});
  expect(() => addCatalogProvider(empty,t,{...draft,baseUrl:other})).toThrow(/MiMo/);
  expect(() => addCatalogProvider(empty,t,{...draft,apiKey:id === "mimo-api" ? "tp-synthetic" : "sk-synthetic"})).toThrow(/MiMo/);
  expect(addCatalogProvider(empty,t,{...draft,baseUrl:new URL("/anthropic",baseUrl).href}).providers).toHaveLength(1);
});
