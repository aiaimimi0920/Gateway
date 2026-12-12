import { act, renderHook } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { ConsoleGeminiAuthSession } from "../../api/contracts";
import { GatewayApiError } from "../../api/errors";
import { createConsoleApi } from "./BrowserConsoleApp.api-fixture";
import { useGeminiManualAddSession } from "./useGeminiManualAddSession";

const waiting: ConsoleGeminiAuthSession = {
  id: "system-session", providerId: "selected", targetFamily: "gemini-web", browserMode: "system",
  status: "waiting_user", message: "close browser window", createdAt: "now", updatedAt: "now", generatedDrafts: [],
};
const success: ConsoleGeminiAuthSession = { ...waiting, status: "succeeded", generatedDrafts: [
  { providerId: "selected", credential: { id: "new-account" }, secretEdits: [] },
] };
function setup(grant: string | null = "grant") {
  const api = createConsoleApi(), apply = vi.fn(), error = vi.fn();
  vi.mocked(api.createGeminiAuthSession).mockResolvedValue({ session: waiting });
  vi.mocked(api.getGeminiAuthSession).mockResolvedValue({ session: waiting });
  const appliedGrants: (string | null)[] = [];
  const hook = renderHook(({ revision, secretGrant, draftDirty }) => useGeminiManualAddSession({
    api, managementToken: "token", applyGeminiManualAddSessionResult: session => {
      appliedGrants.push(secretGrant); apply(session);
    }, setError: error,
    t: (_zh, en) => en, jsonImportContext: { revision, secretGrant, draftDirty },
  }), { initialProps: { revision: "r1", secretGrant: grant, draftDirty: false } });
  return { api, apply, appliedGrants, error, ...hook };
}
it("uses explicit system mode and authorized polling, without JSON or manual completion", async () => {
  const h = setup();
  vi.mocked(h.api.getGeminiAuthSession).mockResolvedValue({ session: success });
  await act(() => h.result.current.openGeminiManualAddDialog("gemini-web", "selected", "my account"));
  expect(h.api.createGeminiAuthSession).toHaveBeenCalledExactlyOnceWith("token", {
    targetFamily: "gemini-web", providerId: "selected", accountLabel: "my account", browserMode: "system", expectedRevision: "r1",
  }, "grant");
  expect(h.api.getGeminiAuthSession).toHaveBeenCalledExactlyOnceWith("token", "system-session", "grant", "grant");
  expect(h.apply).toHaveBeenCalledExactlyOnceWith(success);
  await act(() => h.result.current.requestGeminiManualAddCompletion());
  expect(h.api.completeGeminiAuthSession).not.toHaveBeenCalled();
});
it("does not launch a system browser without secret access", async () => {
  const h = setup(null);
  await act(() => h.result.current.openGeminiManualAddDialog("gemini-web", "selected"));
  expect(h.api.createGeminiAuthSession).not.toHaveBeenCalled();
  expect(h.error).toHaveBeenCalledWith(expect.stringContaining("Confirm secret access"));
});
it.each(["id", "pool", "family", "mode", "draft", "empty"] as const)("rejects a mismatched system poll %s", async change => {
  const h = setup(), bad = structuredClone(success);
  if (change === "id") bad.id = "foreign";
  if (change === "pool") bad.providerId = "foreign";
  if (change === "family") bad.targetFamily = "gemini-canvas";
  if (change === "mode") delete bad.browserMode;
  if (change === "draft") bad.generatedDrafts[0].providerId = "foreign";
  if (change === "empty") bad.generatedDrafts = [];
  vi.mocked(h.api.getGeminiAuthSession).mockResolvedValue({ session: bad });
  await act(() => h.result.current.openGeminiManualAddDialog("gemini-web", "selected"));
  expect(h.apply).not.toHaveBeenCalled();
  expect(h.result.current.geminiManualAddDialogState).toBeNull();
});
it.each(["close", "revision", "grant", "draft"] as const)("ignores late system completion after %s", async change => {
  const h = setup();
  let resolve!: (value: { session: ConsoleGeminiAuthSession }) => void;
  vi.mocked(h.api.getGeminiAuthSession).mockReturnValue(new Promise(yes => { resolve = yes; }));
  await act(() => h.result.current.openGeminiManualAddDialog("gemini-web", "selected"));
  if (change === "close") act(() => h.result.current.closeGeminiManualAddDialog());
  else h.rerender({ revision: change === "revision" ? "r2" : "r1", secretGrant: change === "grant" ? null : "grant", draftDirty: change === "draft" });
  await act(async () => { resolve({ session: success }); });
  expect(h.apply).not.toHaveBeenCalled();
  expect(h.result.current.geminiManualAddDialogState).toBeNull();
});
it.each([401, 403])("stops polling when the server rejects an unchanged grant with %s", async status => {
  const h = setup();
  vi.mocked(h.api.getGeminiAuthSession).mockRejectedValue(new GatewayApiError("denied", status));
  await act(() => h.result.current.openGeminiManualAddDialog("gemini-web", "selected"));
  expect(h.result.current.geminiManualAddDialogState).toBeNull();
  expect(h.error).toHaveBeenCalledWith(expect.stringContaining("authorization expired"));
  expect(h.apply).not.toHaveBeenCalled();
});
it("does not start an import over unsaved configuration edits", async () => {
  const h = setup();
  h.rerender({ revision: "r1", secretGrant: "grant", draftDirty: true });
  await act(() => h.result.current.openGeminiManualAddDialog("gemini-web", "selected"));
  expect(h.api.createGeminiAuthSession).not.toHaveBeenCalled();
});

it.each(["create", "poll"] as const)("keeps a system import alive across grant renewal during %s", async stage => {
  const h = setup();
  let resolve!: (value: { session: ConsoleGeminiAuthSession }) => void;
  const pending = new Promise<{ session: ConsoleGeminiAuthSession }>(yes => { resolve = yes; });
  if (stage === "create") vi.mocked(h.api.createGeminiAuthSession).mockReturnValue(pending);
  else vi.mocked(h.api.getGeminiAuthSession).mockReturnValue(pending);
  let opening!: Promise<void>;
  await act(async () => { opening = h.result.current.openGeminiManualAddDialog("gemini-web", "selected"); });
  h.rerender({ revision: "r1", secretGrant: "renewed-grant", draftDirty: false });
  vi.mocked(h.api.getGeminiAuthSession).mockResolvedValue({ session: success });
  await act(async () => { resolve({ session: stage === "create" ? waiting : success }); await opening; });
  expect(h.apply).toHaveBeenCalledExactlyOnceWith(success);
  expect(h.appliedGrants).toEqual(["renewed-grant"]);
  expect(h.error).not.toHaveBeenCalledWith(expect.any(String));
  if (stage === "create") expect(h.api.getGeminiAuthSession)
    .toHaveBeenCalledWith("token", "system-session", "renewed-grant", "grant");
});

it("reports a create failure even when access was normally renewed in flight", async () => {
  const h = setup();
  let reject!: (error: Error) => void;
  vi.mocked(h.api.createGeminiAuthSession).mockReturnValue(new Promise((_yes, no) => { reject = no; }));
  let opening!: Promise<void>;
  await act(async () => { opening = h.result.current.openGeminiManualAddDialog("gemini-web", "selected"); });
  h.rerender({ revision: "r1", secretGrant: "renewed-grant", draftDirty: false });
  await act(async () => { reject(new Error("startup failed")); await opening; });
  expect(h.error).toHaveBeenLastCalledWith("startup failed");
  expect(h.result.current.geminiManualAddDialogState).toBeNull();
});

it.each([404, 405])("stops polling a missing session or incompatible server on %s", async status => {
  const h = setup();
  vi.mocked(h.api.getGeminiAuthSession).mockRejectedValue(new GatewayApiError("unavailable", status));
  await act(() => h.result.current.openGeminiManualAddDialog("gemini-web", "selected"));
  expect(h.error).toHaveBeenCalledWith(expect.stringContaining("matching versions"));
  expect(h.result.current.geminiManualAddDialogState).toBeNull();
  expect(h.apply).not.toHaveBeenCalled();
});

it("does not revive a pending result after access was lost and granted again", async () => {
  const h = setup();
  let resolve!: (value: { session: ConsoleGeminiAuthSession }) => void;
  vi.mocked(h.api.getGeminiAuthSession).mockReturnValue(new Promise(yes => { resolve = yes; }));
  await act(() => h.result.current.openGeminiManualAddDialog("gemini-web", "selected"));
  h.rerender({ revision: "r1", secretGrant: null, draftDirty: false });
  h.rerender({ revision: "r1", secretGrant: "renewed-grant", draftDirty: false });
  await act(async () => { resolve({ session: success }); });
  expect(h.apply).not.toHaveBeenCalled();
});

it("retries an expired in-flight poll only after a valid grant renewal", async () => {
  vi.useFakeTimers();
  try {
    const h = setup();
    let reject!: (error: Error) => void;
    vi.mocked(h.api.getGeminiAuthSession).mockReturnValueOnce(new Promise((_yes, no) => { reject = no; }));
    await act(() => h.result.current.openGeminiManualAddDialog("gemini-web", "selected"));
    h.rerender({ revision: "r1", secretGrant: "renewed-grant", draftDirty: false });
    vi.mocked(h.api.getGeminiAuthSession).mockResolvedValue({ session: success });
    await act(async () => { reject(new GatewayApiError("expired", 403, "console_secret_access_required")); });
    await act(() => vi.advanceTimersByTimeAsync(1500));
    expect(h.api.getGeminiAuthSession).toHaveBeenLastCalledWith("token", "system-session", "renewed-grant", "grant");
    expect(h.apply).toHaveBeenCalledExactlyOnceWith(success);
    h.unmount();
  } finally { vi.useRealTimers(); }
});
