import { act, fireEvent, render, renderHook, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { NeuroProvider } from "@neuro/ui";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import type { ConsoleRouteDocument } from "../../api/contracts";
import { ProviderCatalogDialog } from "./ProviderCatalogDialog";
import { PROVIDER_CATALOG_TEMPLATES, type ProviderCatalogDraft } from "./providerCatalog";
import { addCatalogProvider } from "./providerCatalogCreation";
import { supportsAccountDiscovery } from "./accountDiscovery";
import { dotsAccountFields, DOTS_BASE_URL, normalizeDotsCredential } from "./dotsCatalog";
import { credentialDialogValueFromDocument, duplicateCredentialDialogValue } from "./providerCredentialDraft";
import type { CredentialDialogValue } from "./credentialDialogTypes";
import { useCredentialDialogEditor } from "./useCredentialDialogEditor";

const template = PROVIDER_CATALOG_TEMPLATES.find((entry) => entry.id === "dots")!;
const value: CredentialDialogValue = {
  providerId: "dots", credentialId: "account", accountName: "Fixture", enabled: true,
  baseUrl: "", supportedModelsText: "fixture-model", fetchedModelsText: "", manualModelsText: "fixture-model",
  apiKeyOperation: "replace", apiKeyValue: "fixture-access-token",
};
function editor(credentials: Record<string, unknown>[], mode: "add" | "edit") {
  const document: ConsoleRouteDocument = {
    providers: [{ id: "dots", preset: "dots", base_url: DOTS_BASE_URL, explicit_credentials_only: true, credentials }],
    model_routes: [], aliases: {},
  };
  const replaceEditorDocument = vi.fn(), setCredentialSecretEdits = vi.fn(), setError = vi.fn();
  const hook = renderHook(() => useCredentialDialogEditor({
    editorText: JSON.stringify(document), credentialDialogState: { mode, initialValue: null },
    setCredentialDialogState: vi.fn(), setCredentialSecretEdits, setError, replaceEditorDocument, t: (zh) => zh,
  }));
  return { hook, document, replaceEditorDocument, setCredentialSecretEdits, setError };
}

it("creates Dots as an empty fixed ASB pool without models or acceptance claims", () => {
  localStorage.setItem("gateway-ui-locale", "zh-CN");
  const onSubmit = vi.fn();
  render(<UiLocaleProvider><ProviderCatalogDialog open existingProviderIds={[]} existingCredentialIds={[]}
    locked={false} hasSecretAccess={false} onOpenChange={vi.fn()} onRequestSecretAccess={vi.fn()} onSubmit={onSubmit} />
  </UiLocaleProvider>, { wrapper: NeuroProvider });
  const dots = screen.getByRole("button", { name: /^dots$/ });
  expect(dots).toHaveAttribute("data-adaptation", "pending");
  expect(dots).toHaveAttribute("data-kind-label", "特殊");
  fireEvent.click(dots);
  expect(screen.getByLabelText("Base URL")).toHaveValue(DOTS_BASE_URL);
  for (const label of ["Base URL", "调用适配器", "指纹适配器", "专用适配器"]) {
    expect(screen.getByLabelText(label)).toHaveAttribute("readonly");
  }
  expect(screen.getByLabelText("专用适配器")).toHaveValue("Dots ASB");
  fireEvent.click(screen.getByRole("button", { name: "添加" }));
  expect(onSubmit).toHaveBeenCalledTimes(1);
  const result = addCatalogProvider({ providers: [], model_routes: [], aliases: {} }, template, onSubmit.mock.calls[0][0] as ProviderCatalogDraft);
  expect(result.providers[0]).toMatchObject({
    id: "dots", preset: "dots", base_url: DOTS_BASE_URL, protocol_profile: "dots", auth_mode: "dots_access_token",
    explicit_credentials_only: true, credentials: [], supported_models: [],
    call_flow: { call_adapter: "auto", fingerprint_adapter: "session", special_adapter: "dots" },
    test_policy: { automaticEnabled: false, models: [] },
  });
  expect(result.model_routes).toEqual([]);
  for (const field of ["api_key", "default_model", "request_client_profile", "codex_basispoints_enabled"]) {
    expect(result.providers[0]).not.toHaveProperty(field);
  }
  expect(supportsAccountDiscovery(result.providers[0] as Record<string, unknown>)).toBe(false);
});

it("normalizes explicit identity without treating an omitted account header as removal", () => {
  expect(normalizeDotsCredential({ ...value, apiKeyValue: " fixture-token ", chatgptAccountId: " fixture-account " }))
    .toMatchObject({ apiKeyValue: "fixture-token", chatgptAccountId: "fixture-account" });
  expect(dotsAccountFields(value)).toEqual({ auth_mode: "dots_access_token" });
  expect(dotsAccountFields({ ...value, chatgptAccountId: "" })).toEqual({ auth_mode: "dots_access_token", headers: {} });
  expect(dotsAccountFields({ ...value, chatgptAccountId: "fixture-account" }))
    .toEqual({ auth_mode: "dots_access_token", headers: { "ChatGPT-Account-ID": "fixture-account" } });
});

it.each([
  { baseUrl: "https://example.invalid" },
  { chatgptAccountId: "unsafe\r\nheader" },
  { chatgptAccountId: "account.with.dot" },
  { apiKeyValue: "" },
  { apiKeyValue: "unsafe token" },
  { apiKeyValue: '{"access_token":"fixture"}' },
  { apiKeyValue: "x".repeat(32_769) },
  { codexBasispointsEnabled: true },
])("rejects foreign audiences and invalid manual token material: %j", (change) => {
  expect(() => normalizeDotsCredential({ ...value, ...change })).toThrow();
});

it("stages the token only through SecretPatch and registers explicit models without protocol discovery", () => {
  const state = editor([], "add");
  act(() => state.hook.result.current.applyCredentialDialogValue({ ...value, chatgptAccountId: "fixture-account" }));
  expect(state.setError).toHaveBeenLastCalledWith(null);
  const saved = state.replaceEditorDocument.mock.calls[0][0] as ConsoleRouteDocument;
  expect(saved.providers[0]).toMatchObject({
    supported_models: ["fixture-model"],
    credentials: [{ id: "account", auth_mode: "dots_access_token", headers: { "ChatGPT-Account-ID": "fixture-account" },
      supported_models: ["fixture-model"], model_selection: { fetched: [], manual: ["fixture-model"] } }],
  });
  expect(saved.model_routes).toEqual([{ pattern: "fixture-model", provider_ids: ["dots"], priority: 10, enabled: true }]);
  expect(JSON.stringify(saved)).not.toContain("fixture-access-token");
  expect(JSON.stringify(saved)).not.toContain("refresh_token");
  expect(JSON.stringify(saved)).not.toContain("discovery_job");
  expect(state.setCredentialSecretEdits.mock.calls[0][0]([])).toEqual([{
    providerId: "dots", credentialId: "account", field: "api_key", operation: "replace", value: "fixture-access-token",
  }]);
});

it("round-trips an existing account header and keeps omitted metadata and secret patches", () => {
  const state = editor([{ id: "account", headers: { "Chatgpt-Account-Id": "original-account" } }], "edit");
  const draft = credentialDialogValueFromDocument(state.document, "dots", "account")!;
  expect(draft.chatgptAccountId).toBe("original-account");
  act(() => state.hook.result.current.applyCredentialDialogValue({
    ...value, apiKeyOperation: "keep", apiKeyValue: "", chatgptAccountId: undefined, accountName: "Renamed",
  }));
  expect(state.replaceEditorDocument.mock.calls[0][0].providers[0].credentials[0]).toMatchObject({
    account_name: "Renamed", headers: { "Chatgpt-Account-Id": "original-account" },
  });
  const previous = [{ providerId: "dots", credentialId: "account", field: "api_key", operation: "replace", value: "pending-fixture" }];
  expect(state.setCredentialSecretEdits.mock.calls[0][0](previous)).toBe(previous);
});

it("allows explicit optional account-header removal without clearing the kept token", () => {
  const state = editor([{ id: "account", headers: { "ChatGPT-Account-ID": "original-account" } }], "edit");
  act(() => state.hook.result.current.applyCredentialDialogValue({
    ...value, apiKeyOperation: "keep", apiKeyValue: "", chatgptAccountId: "",
  }));
  expect(state.replaceEditorDocument.mock.calls[0][0].providers[0].credentials[0].headers).toEqual({});
});

it("reports invalid Dots form state without committing a partial document or secret edit", () => {
  const state = editor([], "add");
  act(() => state.hook.result.current.applyCredentialDialogValue({ ...value, chatgptAccountId: "bad\nheader" }));
  expect(state.setError).toHaveBeenCalledWith("ChatGPT Account ID 格式无效。");
  expect(state.replaceEditorDocument).not.toHaveBeenCalled();
  expect(state.setCredentialSecretEdits).not.toHaveBeenCalled();
});

it("duplicates only Dots manual model choices, not the previous identity or fetched directory", () => {
  const document: ConsoleRouteDocument = {
    providers: [{ id: "dots", preset: "dots", base_url: DOTS_BASE_URL, credentials: [{
      id: "account", api_key: "fixture-not-to-copy", headers: { "ChatGPT-Account-ID": "original-account" },
      supported_models: ["manual-model", "fetched-model"],
      model_selection: { manual: ["manual-model"], fetched: ["fetched-model"] },
    }] }], model_routes: [], aliases: {},
  };
  const copy = duplicateCredentialDialogValue(document, "dots", {
    accountId: "account", enabled: true,
  } as Parameters<typeof duplicateCredentialDialogValue>[2]);
  expect(copy).toMatchObject({
    apiKeyOperation: "replace", apiKeyValue: "", supportedModelsText: "manual-model",
    manualModelsText: "manual-model", fetchedModelsText: "",
  });
  expect(copy.chatgptAccountId).toBeUndefined();
  for (const old of ["fixture-not-to-copy", "original-account", "fetched-model"]) {
    expect(JSON.stringify(copy)).not.toContain(old);
  }
});

it("keeps explicit Dots secret clearing compatible with the account metadata lifecycle", () => {
  const state = editor([{ id: "account", headers: { "ChatGPT-Account-ID": "original-account" } }], "edit");
  act(() => state.hook.result.current.applyCredentialDialogValue({
    ...value, apiKeyOperation: "clear", apiKeyValue: "",
  }));
  expect(state.setError).toHaveBeenLastCalledWith(null);
  expect(state.replaceEditorDocument.mock.calls[0][0].providers[0].credentials[0]).toMatchObject({
    id: "account", headers: { "ChatGPT-Account-ID": "original-account" },
  });
  expect(state.setCredentialSecretEdits.mock.calls[0][0]([])).toEqual([{
    providerId: "dots", credentialId: "account", field: "api_key", operation: "clear",
  }]);
});
