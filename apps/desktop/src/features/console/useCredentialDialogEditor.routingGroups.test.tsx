import { act, renderHook } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { ConsoleRouteDocument } from "../../api/contracts";
import { credentialDialogValueFromDocument } from "./providerCredentialDraft";
import { useCredentialDialogEditor } from "./useCredentialDialogEditor";

const groups = [
  { id: "original", name: "Original", provider_credential_ids: ["account"] },
  { id: "second", name: "Second", provider_credential_ids: ["account"], billing_multiplier: 0 },
  { id: "inherited", name: "Inherited", provider_ids: ["provider"] },
  { id: "target", name: "Target", provider_credential_ids: ["other"], excluded_credential_ids: ["account", "other"] },
];

function setup() {
  const document: ConsoleRouteDocument = {
    providers: [{ id: "provider", credentials: [{ id: "account", account_name: "Old" }] }],
    model_routes: [],
    aliases: {},
    account_groups: groups,
  };
  const initialValue = credentialDialogValueFromDocument(document, "provider", "account")!;
  const replaceEditorDocument = vi.fn<(next: ConsoleRouteDocument, sync?: boolean) => void>();
  const setError = vi.fn();
  const { result } = renderHook(() => useCredentialDialogEditor({
    editorText: JSON.stringify(document),
    credentialDialogState: { mode: "edit", initialValue },
    replaceEditorDocument,
    setCredentialDialogState: vi.fn(),
    setCredentialSecretEdits: vi.fn(),
    setError,
    t: (_, english) => english,
  }));
  return { initialValue, result, replaceEditorDocument, setError };
}

it("preserves every explicit and inherited group when only account metadata changes", () => {
  const { initialValue, result, replaceEditorDocument } = setup();
  expect(initialValue.routingGroupId).toBe("original");
  act(() => result.current.applyCredentialDialogValue({ ...initialValue, accountName: "Renamed" }));
  const [submitted] = replaceEditorDocument.mock.lastCall!;
  expect(submitted.providers[0]).toMatchObject({ credentials: [{ id: "account", account_name: "Renamed" }] });
  expect(submitted.account_groups).toEqual(groups);
});

it("updates only the explicitly changed assignment and refuses a vanished target", () => {
  const { initialValue, result, replaceEditorDocument, setError } = setup();
  act(() => result.current.applyCredentialDialogValue({ ...initialValue, routingGroupId: "vanished" }));
  expect(setError).toHaveBeenLastCalledWith("The selected routing group no longer exists.");
  expect(replaceEditorDocument).not.toHaveBeenCalled();
  act(() => result.current.applyCredentialDialogValue({ ...initialValue, routingGroupId: "target" }));
  expect(replaceEditorDocument.mock.lastCall?.[0].account_groups).toEqual([
    { ...groups[0], provider_credential_ids: [] },
    groups[1],
    groups[2],
    { ...groups[3], provider_credential_ids: ["other", "account"], excluded_credential_ids: ["other"] },
  ]);
});
