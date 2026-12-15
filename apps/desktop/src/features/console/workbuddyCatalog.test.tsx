import { expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { NeuroProvider } from "@neuro/ui";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import { CredentialDialog } from "./CredentialDialog";
import { PROVIDER_CATALOG_TEMPLATES } from "./providerCatalog";
import { addCatalogProvider } from "./providerCatalogCreation";
import { catalogMatchesProvider, catalogProviderKind } from "./officialModelCatalog";
import { defaultCatalogWorkflow } from "./providerCatalogWorkflow";
import { workBuddySession, workbuddy } from "./workbuddyCatalog";

const raw = JSON.stringify({
  auth: { realm: "cn", accessToken: "synthetic-access", refreshToken: "not-for-storage" },
  account: { uid: "fixture-user", nickname: "not-for-storage" },
});
const minimal = JSON.stringify({ realm: "cn", uid: "fixture-user", accessToken: "synthetic-access" });
const catalog = { sourceUrl: workbuddy["workbuddy-cn"].source, checkedAt: "2026-12-15T00:00:00Z", models: ["fixture-model"] };

it("creates isolated WorkBuddy pools without model claims or automatic inference", () => {
  for (const kind of ["workbuddy-cn", "workbuddy-global"] as const) {
    const t = PROVIDER_CATALOG_TEMPLATES.find(t => t.id === kind)!;
    const draft = { templateId: t.id, providerId: t.id, providerLabel: t.labelZh, vendorKey: t.vendorKey,
      vendorName: t.vendorName, baseUrl: t.baseUrl, supportedModels: [], workflow: defaultCatalogWorkflow(t) };
    const empty = { providers: [], model_routes: [], aliases: {} };
    const pool = addCatalogProvider(empty, t, draft);
    expect(pool.providers[0]).toMatchObject({ preset: kind, explicit_credentials_only: true, credentials: [],
      test_policy: { automaticEnabled: false, models: [] } });
    expect(pool.model_routes).toEqual([]);
    expect(catalogProviderKind({ preset: kind })).toBe(kind);
    expect(catalogMatchesProvider({ preset: kind }, draft.baseUrl, catalog)).toBe(kind === "workbuddy-cn");
    expect(() => addCatalogProvider(empty, t, { ...draft, baseUrl: "https://other.example/v2" })).toThrow();
  }
});

it("rejects cross-region and unscoped imports, keeping only the personal session", () => {
  expect(workBuddySession("workbuddy-cn", raw)).toBe(minimal);
  expect(workBuddySession("workbuddy-global", raw)).toBeNull();
  expect(workBuddySession("workbuddy-cn", '{"uid":"u","accessToken":"t"}')).toBeNull();
  expect(workBuddySession("workbuddy-cn", '{"uid":"u","realm":"cn","accessToken":"t","enterpriseId":"x"}')).toBeNull();
});

it("normalizes the WorkBuddy secret before directory fetch and save", async () => {
  localStorage.setItem("gateway-ui-locale", "zh-CN");
  const fetch = vi.fn().mockResolvedValue(catalog), generic = vi.fn(), save = vi.fn();
  render(<UiLocaleProvider><CredentialDialog open mode="add" providerOptions={[{ id: "workbuddy-cn", label: "WorkBuddy" }]}
    existingCredentialIds={[]} locked={false} hasSecretAccess onOpenChange={vi.fn()} onRequestSecretAccess={vi.fn()}
    onSubmit={save} catalogProviderKind={() => "workbuddy-cn"} onDiscoverProviderModels={fetch} onDiscover={generic}
  /></UiLocaleProvider>, { wrapper: NeuroProvider });
  fireEvent.change(screen.getByLabelText("账号 ID"), { target: { value: "one" } });
  fireEvent.change(screen.getByLabelText("WorkBuddy JSON"), { target: { value: raw } });
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  await waitFor(() => expect(save).toHaveBeenCalledWith(expect.objectContaining({ modelCatalog: catalog, apiKeyValue: minimal })));
  expect(fetch).toHaveBeenCalledWith({ providerId: "workbuddy-cn", apiKey: minimal }, expect.any(AbortSignal));
  expect(generic).not.toHaveBeenCalled();
  expect(JSON.stringify(save.mock.calls)).not.toContain("not-for-storage");
});
