import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { NeuroProvider } from "@neuro/ui";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import { ProviderCatalogDialog } from "./ProviderCatalogDialog";
import { PROVIDER_CATALOG_TEMPLATES, type ProviderCatalogDraft } from "./providerCatalog";
import { addCatalogProvider } from "./providerCatalogCreation";
import { catalogFirstAccountSecret, supportsCatalogApiKey } from "./catalogFirstAccount";
import { defaultCatalogWorkflow } from "./providerCatalogWorkflow";
import { providerTargetEditable } from "./providerConnectionDraft";
import { catalogProviderKind } from "./officialModelCatalog";
import { OPENCODE_FREE_BASE, OPENCODE_FREE_ID, OPENCODE_FREE_MODEL, OPENCODE_FREE_PRESET, OPENCODE_FREE_TEMPLATE } from "./opencodeFreeCatalog";

it("creates an anonymous OpenCode route from the catalog without account or secret access", async () => {
  localStorage.setItem("gateway-ui-locale", "zh-CN");
  const user = userEvent.setup();
  const onSubmit = vi.fn();
  const onRequestSecretAccess = vi.fn();
  render(<UiLocaleProvider><ProviderCatalogDialog open existingProviderIds={[]} existingCredentialIds={[]}
    locked={false} hasSecretAccess={false} onOpenChange={vi.fn()} onRequestSecretAccess={onRequestSecretAccess} onSubmit={onSubmit} />
  </UiLocaleProvider>, { wrapper: NeuroProvider });
  await user.click(screen.getByRole("button", { name: OPENCODE_FREE_ID }));
  expect(screen.getByLabelText("Base URL")).toHaveValue(OPENCODE_FREE_BASE);
  expect(screen.getByLabelText("Base URL")).toHaveAttribute("readonly");
  expect(screen.getByText(/无需账号或 API Key；默认模型 big-pickle/)).toBeInTheDocument();
  expect(screen.queryByRole("checkbox", { name: "同时添加首个账号" })).not.toBeInTheDocument();
  expect(screen.queryByRole("tab", { name: "账号池" })).not.toBeInTheDocument();
  expect(screen.queryByLabelText("API Key")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "添加" }));
  expect(onSubmit).toHaveBeenCalledOnce();
  expect(onRequestSecretAccess).not.toHaveBeenCalled();
  const draft = onSubmit.mock.calls[0][0] as ProviderCatalogDraft;
  expect(draft.credentialId).toBeUndefined();
  expect(catalogFirstAccountSecret(draft)).toBeNull();
  const result = addCatalogProvider({ providers: [], model_routes: [], aliases: {} }, OPENCODE_FREE_TEMPLATE, draft);
  const provider = result.providers[0] as Record<string, unknown>;
  expect(provider).toMatchObject({
    id: OPENCODE_FREE_ID, preset: OPENCODE_FREE_PRESET, base_url: OPENCODE_FREE_BASE,
    explicit_credentials_only: false, credentials: [], supported_models: [OPENCODE_FREE_MODEL],
    pool_min_size: 0, test_policy: { automaticEnabled: false },
  });
  for (const field of ["api_key", "auth_token", "call_flow", "request_client_profile"]) expect(provider).not.toHaveProperty(field);
  expect(providerTargetEditable(provider)).toBe(false);
  expect(catalogProviderKind(provider)).toBeUndefined();
  expect(result.model_routes).toEqual([{ pattern: OPENCODE_FREE_MODEL, provider_ids: [OPENCODE_FREE_ID] }]);
});

it("keeps the anonymous template distinct from OpenCode Key pools and rejects target overrides", () => {
  expect(PROVIDER_CATALOG_TEMPLATES.find(template => template.id === OPENCODE_FREE_ID)).toBe(OPENCODE_FREE_TEMPLATE);
  expect(supportsCatalogApiKey(OPENCODE_FREE_TEMPLATE)).toBe(false);
  const draft: ProviderCatalogDraft = {
    templateId: OPENCODE_FREE_ID, providerId: OPENCODE_FREE_ID, providerLabel: OPENCODE_FREE_ID,
    vendorKey: "opencode", vendorName: "OpenCode Free", baseUrl: OPENCODE_FREE_BASE,
    supportedModels: [OPENCODE_FREE_MODEL], workflow: defaultCatalogWorkflow(OPENCODE_FREE_TEMPLATE),
  };
  const empty = { providers: [], model_routes: [], aliases: {} };
  expect(() => addCatalogProvider(empty, OPENCODE_FREE_TEMPLATE, { ...draft, baseUrl: "https://example.invalid/v1" })).toThrow(/OpenCode Free/);
  expect(() => addCatalogProvider(empty, OPENCODE_FREE_TEMPLATE, { ...draft, credentialId: "paid-account", apiKey: "oc_sk_synthetic" })).toThrow();
  expect(empty.providers).toEqual([]);
});
