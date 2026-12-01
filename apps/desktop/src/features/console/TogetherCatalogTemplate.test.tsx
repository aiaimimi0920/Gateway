import { expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { NeuroProvider } from "@neuro/ui";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import { CredentialDialog } from "./CredentialDialog";
import { ProviderCatalogDialog } from "./ProviderCatalogDialog";
import {
  PROVIDER_CATALOG_TEMPLATES,
  providerDefinitionFromCatalogDraft,
  type ProviderCatalogDraft,
} from "./providerCatalog";
import { addCatalogProvider } from "./providerCatalogCreation";
import { catalogFirstAccountSecret, supportsCatalogApiKey } from "./catalogFirstAccount";
import { applyOfficialCatalog, catalogProviderKind, officialCatalogBase, officialCatalogSchema, type OfficialModelCatalog } from "./officialModelCatalog";
import { defaultCatalogWorkflow } from "./providerCatalogWorkflow";
import { templateAdaptationComplete } from "./providerTemplateAdaptation";

it("selects Together AI in the directory with official v1 URL, together-status health, and catalog-only account sync", async () => {
  localStorage.setItem("gateway-ui-locale", "zh-CN");
  expect(templateAdaptationComplete("together-api")).toBe(false);
  const submit = vi.fn();
  const view = render(
    <UiLocaleProvider>
      <ProviderCatalogDialog
        open
        existingProviderIds={[]}
        existingCredentialIds={[]}
        locked={false}
        hasSecretAccess={false}
        onOpenChange={vi.fn()}
        onRequestSecretAccess={vi.fn()}
        onSubmit={submit}
      />
    </UiLocaleProvider>,
    { wrapper: NeuroProvider },
  );
  fireEvent.click(screen.getByRole("button", { name: "together-api" }));
  expect(screen.getByLabelText("Base URL")).toHaveValue("https://api.together.ai/v1");
  fireEvent.click(screen.getByRole("checkbox", { name: "同时添加首个账号" }));
  fireEvent.click(screen.getByRole("tab", { name: "站点健康" }));
  expect(screen.getByLabelText("适配器")).toHaveValue("together-status");
  expect(screen.getByLabelText("监控站地址")).toHaveValue("https://status.together.ai/");
  fireEvent.click(screen.getByRole("button", { name: "添加" }));
  expect(submit).toHaveBeenCalledWith(expect.objectContaining({ templateId: "together-api", supportedModels: [] }));
  view.unmount();

  const catalog: OfficialModelCatalog = {
    sourceUrl: "https://api.together.ai/v1/models",
    checkedAt: "2026-12-01T00:00:00Z",
    models: ["meta-llama/Llama-3.3-70B-Instruct-Turbo"],
    supportedEndpoints: {
      "meta-llama/Llama-3.3-70B-Instruct-Turbo": ["/chat/completions", "/completions", "/responses"],
    },
  };
  const discover = vi.fn().mockResolvedValue(catalog), generic = vi.fn(), save = vi.fn();
  render(
    <UiLocaleProvider>
      <CredentialDialog
        open
        mode="add"
        providerOptions={[{ id: "together-api", label: "Together AI" }]}
        existingCredentialIds={[]}
        locked={false}
        hasSecretAccess
        onOpenChange={vi.fn()}
        onRequestSecretAccess={vi.fn()}
        onSubmit={save}
        catalogProviderKind={() => catalogProviderKind({ preset: "together-openai" })}
        onDiscoverProviderModels={discover}
        onDiscover={generic}
      />
    </UiLocaleProvider>,
    { wrapper: NeuroProvider },
  );
  fireEvent.change(screen.getByLabelText("账号 ID"), { target: { value: "one" } });
  fireEvent.change(screen.getByLabelText("API Key"), { target: { value: "synthetic-only" } });
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  await waitFor(() => expect(save).toHaveBeenCalledWith(expect.objectContaining({ modelCatalog: catalog })));
  expect(discover).toHaveBeenCalledWith({ providerId: "together-api", apiKey: "synthetic-only" }, expect.any(AbortSignal));
  expect(generic).not.toHaveBeenCalled();
});

it("accepts both official Together v1 origins, rejects spoofed hosts, and routes synced catalog models", () => {
  const t = PROVIDER_CATALOG_TEMPLATES.find((entry) => entry.id === "together-api")!;
  const draft: ProviderCatalogDraft = {
    templateId: t.id,
    providerId: t.providerId,
    providerLabel: t.labelEn,
    vendorKey: t.vendorKey,
    vendorName: t.vendorName,
    baseUrl: t.baseUrl,
    supportedModels: [],
    workflow: defaultCatalogWorkflow(t),
  };
  const empty = { providers: [], model_routes: [], aliases: {} };
  expect(supportsCatalogApiKey(t)).toBe(true);
  expect(officialCatalogBase("together", "https://api.together.xyz/v1")).toBe(true);
  expect(officialCatalogBase("together", "https://api.together.ai/v1")).toBe(true);
  expect(officialCatalogBase("together", "https://api.together.xyz")).toBe(false);
  expect(() => providerDefinitionFromCatalogDraft(t, { ...draft, baseUrl: "https://api.together.xyz.evil.invalid/v1" })).toThrow();

  const first = { ...draft, credentialId: "one", apiKey: "synthetic-only" };
  const withAccount = addCatalogProvider(empty, t, first);
  expect(JSON.stringify(withAccount)).not.toContain(first.apiKey);
  expect(catalogFirstAccountSecret(first)).toMatchObject({ field: "api_key", value: first.apiKey });
  expect(catalogProviderKind({ preset: t.preset })).toBe("together");
  const catalog: OfficialModelCatalog = {
    sourceUrl: "https://api.together.ai/v1/models",
    checkedAt: "2026-12-01T00:00:00Z",
    models: ["meta-llama/Llama-3.3-70B-Instruct-Turbo"],
    supportedEndpoints: {
      "meta-llama/Llama-3.3-70B-Instruct-Turbo": ["/chat/completions", "/completions", "/responses"],
    },
  };
  const saved = applyOfficialCatalog(withAccount, t.providerId, "one", catalog);
  expect(saved.model_routes).toContainEqual(
    expect.objectContaining({ pattern: "meta-llama/Llama-3.3-70B-Instruct-Turbo", provider_ids: [t.providerId] }),
  );
  expect(officialCatalogSchema.safeParse({
    ...catalog,
    supportedEndpoints: { [catalog.models[0]]: ["/embeddings"] },
  }).success).toBe(false);
});

it("refreshes a legacy .xyz snapshot without retaining obsolete managed models as manual routes", () => {
  const legacy: OfficialModelCatalog = {
    sourceUrl: "https://api.together.xyz/v1/models",
    checkedAt: "2026-11-30T00:00:00Z",
    models: ["old-chat", "old-embedding"],
    supportedEndpoints: { "old-chat": ["/chat/completions", "/responses"], "old-embedding": ["/embeddings"] },
  };
  expect(officialCatalogSchema.safeParse(legacy).success).toBe(true);
  expect(officialCatalogSchema.safeParse({ ...legacy, supportedEndpoints: undefined }).success).toBe(true);
  const refreshed = applyOfficialCatalog({
    providers: [{ id: "together-api", preset: "together-openai", base_url: "https://api.together.xyz/v1",
      supported_models: ["manual", "old-chat", "old-embedding"], credentials: [{ id: "one",
        supported_models: ["manual", "old-chat", "old-embedding"], model_catalog: legacy }] }],
    model_routes: ["manual", "old-chat", "old-embedding"].map((pattern) => ({ pattern, provider_ids: ["together-api"] })),
    aliases: {},
  }, "together-api", "one", {
    ...legacy, sourceUrl: "https://api.together.ai/v1/models", models: ["new-chat"],
    supportedEndpoints: { "new-chat": ["/chat/completions", "/responses"] },
  });
  expect(refreshed.model_routes).toEqual([
    expect.objectContaining({ pattern: "manual" }),
    expect.objectContaining({ pattern: "new-chat" }),
  ]);
});
