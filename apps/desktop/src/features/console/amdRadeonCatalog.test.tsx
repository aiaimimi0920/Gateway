import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { NeuroProvider } from "@neuro/ui";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import { CredentialDialog } from "./CredentialDialog";
import { ProviderCatalogDialog } from "./ProviderCatalogDialog";
import { PROVIDER_CATALOG_TEMPLATES, type ProviderCatalogDraft } from "./providerCatalog";
import { addCatalogProvider } from "./providerCatalogCreation";
import { addCatalogFirstAccount, supportsCatalogApiKey } from "./catalogFirstAccount";
import { applyOfficialCatalog, catalogProviderKind, officialCatalogBase } from "./officialModelCatalog";
import { providerTargetEditable } from "./providerConnectionDraft";
import { defaultCatalogWorkflow } from "./providerCatalogWorkflow";

const base = "https://developer.amd.com.cn/radeon/api/v1";
const catalog = {
  sourceUrl: `${base}/models`,
  checkedAt: "2026-11-28T00:00:00Z",
  models: ["DeepSeek-V4-Flash", "Qwen3.8-27B"],
};
const provider = {
  id: "amd-radeon-api",
  preset: "amd-radeon-api",
  base_url: base,
  credentials: [{ id: "one", supported_models: [], model_selection: { fetched: [], manual: ["DeepSeek-V4-Flash"] } }],
};

beforeEach(() => localStorage.setItem("gateway-ui-locale", "zh-CN"));

it("creates an amd-radeon-api pool, validates rc- key on first account, and keeps target locked", async () => {
  const template = PROVIDER_CATALOG_TEMPLATES.find(({ id }) => id === "amd-radeon-api");
  expect(template).toBeDefined();
  expect(supportsCatalogApiKey(template!)).toBe(true);
  expect(providerTargetEditable(provider)).toBe(false);

  const user = userEvent.setup();
  const onSubmit = vi.fn();
  render(
    <UiLocaleProvider>
      <ProviderCatalogDialog
        open
        existingProviderIds={[]}
        existingCredentialIds={[]}
        locked={false}
        hasSecretAccess={false}
        onOpenChange={vi.fn()}
        onRequestSecretAccess={vi.fn()}
        onSubmit={onSubmit}
      />
    </UiLocaleProvider>,
    { wrapper: NeuroProvider },
  );
  await user.click(screen.getByRole("button", { name: "amd-radeon-api" }));
  expect(screen.getByLabelText("Base URL")).toHaveValue(base);
  await user.click(screen.getByRole("checkbox", { name: "同时添加首个账号" }));
  await user.click(screen.getByRole("button", { name: "添加" }));

  const draft = onSubmit.mock.calls[0][0] as ProviderCatalogDraft;
  const result = addCatalogProvider({ providers: [], model_routes: [], aliases: {} }, template!, draft);
  expect(result.providers[0]).toMatchObject({
    preset: "amd-radeon-api",
    base_url: base,
    explicit_credentials_only: true,
    test_policy: { automaticEnabled: false, models: [] },
  });

  expect(() =>
    addCatalogFirstAccount(result, template!, { ...draft, credentialId: "dev", apiKey: "sk-wrong-prefix" }),
  ).toThrow("rc-");
  const withKey = addCatalogFirstAccount(result, template!, {
    ...draft,
    credentialId: "dev",
    apiKey: "rc-synthetic-only",
  });
  expect(JSON.stringify(withKey)).not.toContain("rc-synthetic-only");
});

it("imports official AMD Radeon catalog models and rejects foreign origins", async () => {
  expect(catalogProviderKind(provider)).toBe("amd-radeon");
  expect(officialCatalogBase("amd-radeon", base)).toBe(true);
  expect(officialCatalogBase("amd-radeon", "https://developer.amd.com.cn.evil.invalid/radeon/api/v1")).toBe(false);

  const discover = vi.fn().mockResolvedValue(catalog);
  const save = vi.fn();
  const generic = vi.fn();
  render(
    <UiLocaleProvider>
      <CredentialDialog
        open
        mode="add"
        providerOptions={[{ id: "amd-radeon-api", label: "AMD Radeon Cloud" }]}
        existingCredentialIds={[]}
        locked={false}
        hasSecretAccess
        onOpenChange={vi.fn()}
        onRequestSecretAccess={vi.fn()}
        onSubmit={save}
        catalogProviderKind={() => catalogProviderKind(provider)}
        onDiscoverProviderModels={discover}
        onDiscover={generic}
      />
    </UiLocaleProvider>,
    { wrapper: NeuroProvider },
  );
  fireEvent.change(screen.getByLabelText("账号 ID"), { target: { value: "rc-one" } });
  fireEvent.change(screen.getByLabelText("API Key"), { target: { value: "rc-synthetic" } });
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  await waitFor(() => expect(save).toHaveBeenCalledWith(expect.objectContaining({ modelCatalog: catalog })));
  expect(discover).toHaveBeenCalledWith({ providerId: "amd-radeon-api", apiKey: "rc-synthetic" }, expect.any(AbortSignal));
  expect(generic).not.toHaveBeenCalled();

  const applied = applyOfficialCatalog({ providers: [provider], model_routes: [], aliases: {} }, "amd-radeon-api", "one", catalog);
  expect(applied.providers[0]).toMatchObject({
    credentials: [{ model_catalog: catalog, model_selection: { fetched: catalog.models, manual: ["DeepSeek-V4-Flash"] } }],
  });
  expect(defaultCatalogWorkflow(PROVIDER_CATALOG_TEMPLATES.find((t) => t.id === "amd-radeon-api")!).testPolicy.automaticEnabled).toBe(false);
});
