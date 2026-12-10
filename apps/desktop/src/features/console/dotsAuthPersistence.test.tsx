import { fireEvent, render, renderHook, screen } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { NeuroProvider } from "@neuro/ui";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import type { ConsoleRouteDocument } from "../../api/contracts";
import { CredentialDialog } from "./CredentialDialog";
import { DOTS_BASE_URL } from "./dotsCatalog";
import { credentialDialogValueFromDocument } from "./providerCredentialDraft";
import { useCredentialDialogEditor } from "./useCredentialDialogEditor";

beforeEach(() => localStorage.setItem("gateway-ui-locale", "zh-CN"));

it.each([undefined, "replacement-account"])("saves imported auth through the existing secret patch and header lifecycle (#%#)", (accountId) => {
  const document: ConsoleRouteDocument = {
    providers: [{ id: "dots", preset: "dots", base_url: DOTS_BASE_URL, explicit_credentials_only: true, credentials: [{
      id: "account", account_name: "Fixture", enabled: true, headers: { "ChatGPT-Account-ID": "old-account" },
      supported_models: ["manual-model", "fetched-model"],
      model_selection: { fetched: ["fetched-model"], manual: ["manual-model"] },
    }] }], model_routes: [], aliases: {},
  };
  const initialValue = credentialDialogValueFromDocument(document, "dots", "account")!;
  const replaceEditorDocument = vi.fn(), setCredentialSecretEdits = vi.fn(), setError = vi.fn();
  const editor = renderHook(() => useCredentialDialogEditor({
    editorText: JSON.stringify(document), credentialDialogState: { mode: "edit", initialValue },
    setCredentialDialogState: vi.fn(), setCredentialSecretEdits, setError, replaceEditorDocument, t: (zh) => zh,
  }));
  render(<NeuroProvider><UiLocaleProvider><CredentialDialog
    open mode="edit" providerOptions={[{ id: "dots", label: "Dots", preset: "dots" }]}
    existingCredentialIds={["account"]} initialValue={initialValue}
    locked={false} hasSecretAccess onOpenChange={vi.fn()} onRequestSecretAccess={vi.fn()}
    onSubmit={editor.result.current.applyCredentialDialogValue}
  /></UiLocaleProvider></NeuroProvider>);
  fireEvent.change(screen.getByLabelText("Dots 认证 JSON"), { target: { value: JSON.stringify({
    tokens: { access_token: "fixture-imported-token", account_id: accountId, refresh_token: "discard-refresh", id_token: "discard-id" },
  }) } });
  fireEvent.click(screen.getByRole("button", { name: "提取 Dots 凭据" }));
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(setError).toHaveBeenLastCalledWith(null);
  const saved = replaceEditorDocument.mock.calls[0][0] as ConsoleRouteDocument;
  expect(saved.providers[0]).toMatchObject({
    credentials: [{ id: "account", headers: accountId ? { "ChatGPT-Account-ID": accountId } : {},
      model_selection: { fetched: [], manual: ["manual-model"] } }],
  });
  const json = JSON.stringify(saved);
  for (const value of ["fixture-imported-token", "discard-refresh", "discard-id", "refresh_token", "id_token", "old-account"]) {
    expect(json).not.toContain(value);
  }
  expect(setCredentialSecretEdits.mock.calls[0][0]([])).toEqual([{
    providerId: "dots", credentialId: "account", field: "api_key", operation: "replace", value: "fixture-imported-token",
  }]);
});

it("keeps the saved account catalog and routes when revocation rolls back an imported replacement", () => {
  const existingRoute = { pattern: "fetched-model", provider_ids: ["dots"], priority: 7, enabled: true };
  const document: ConsoleRouteDocument = {
    providers: [{ id: "dots", preset: "dots", base_url: DOTS_BASE_URL,
      supported_models: ["manual-model", "fetched-model"], explicit_credentials_only: true, credentials: [{
        id: "account", enabled: true, headers: { "ChatGPT-Account-ID": "saved-account" },
        supported_models: ["manual-model", "fetched-model"],
        model_selection: { fetched: ["fetched-model"], manual: ["manual-model"] },
      }] }], model_routes: [existingRoute], aliases: {},
  };
  const initialValue = credentialDialogValueFromDocument(document, "dots", "account")!;
  const replaceEditorDocument = vi.fn(), setCredentialSecretEdits = vi.fn(), setError = vi.fn();
  const editor = renderHook(() => useCredentialDialogEditor({
    editorText: JSON.stringify(document), credentialDialogState: { mode: "edit", initialValue },
    setCredentialDialogState: vi.fn(), setCredentialSecretEdits, setError, replaceEditorDocument, t: (zh) => zh,
  }));
  const element = (hasSecretAccess: boolean) => <NeuroProvider><UiLocaleProvider><CredentialDialog
    open mode="edit" providerOptions={[{ id: "dots", label: "Dots", preset: "dots" }]}
    existingCredentialIds={["account"]} initialValue={initialValue}
    locked={false} hasSecretAccess={hasSecretAccess} onOpenChange={vi.fn()} onRequestSecretAccess={vi.fn()}
    onSubmit={editor.result.current.applyCredentialDialogValue}
  /></UiLocaleProvider></NeuroProvider>;
  const view = render(element(true));
  fireEvent.change(screen.getByLabelText("Dots 认证 JSON"), { target: { value: JSON.stringify({
    access_token: "unsaved-token", account_id: "unsaved-account",
  }) } });
  fireEvent.click(screen.getByRole("button", { name: "提取 Dots 凭据" }));
  fireEvent.change(screen.getByLabelText("手动模型列表"), { target: { value: "manual-model\nadded-manual" } });
  expect(screen.getByLabelText("拉取模型列表")).toHaveValue("");
  view.rerender(element(false));
  expect(screen.getByLabelText("拉取模型列表")).toHaveValue("fetched-model");
  expect(screen.getByLabelText("手动模型列表")).toHaveValue("manual-model\nadded-manual");
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(setError).toHaveBeenLastCalledWith(null);
  const saved = replaceEditorDocument.mock.calls[0][0] as ConsoleRouteDocument;
  expect(saved.providers[0]).toMatchObject({
    supported_models: ["manual-model", "added-manual", "fetched-model"],
    credentials: [{ id: "account", headers: { "ChatGPT-Account-ID": "saved-account" },
      model_selection: { fetched: ["fetched-model"], manual: ["manual-model", "added-manual"] } }],
  });
  expect(saved.model_routes).toContainEqual(existingRoute);
  expect(saved.model_routes).toContainEqual({ pattern: "added-manual", provider_ids: ["dots"], priority: 10, enabled: true });
  expect(JSON.stringify(saved)).not.toContain("unsaved-");
  const previous: unknown[] = [];
  expect(setCredentialSecretEdits.mock.calls[0][0](previous)).toBe(previous);
});
