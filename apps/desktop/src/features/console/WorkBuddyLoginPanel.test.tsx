import { act, fireEvent, render, screen } from "@testing-library/react";
import { NeuroProvider } from "@neuro/ui";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { GatewayApiClient } from "../../api/client";
import { WorkBuddyLoginPanel, approvedLogin } from "./WorkBuddyLoginPanel";
import { CredentialDialog } from "./CredentialDialog";

vi.mock("../../i18n/UiLocaleProvider", () => ({ useUiLocale: () => ({ t: (zh: string) => zh }) }));
const url = "https://www.workbuddy.cn/login?platform=workbuddy&state=test%2Fid";
const base = { id: "login", providerId: "personal", expectedRevision: "rev", targetCredentialId: null,
  credentialId: null, savedRevision: null };
const waiting = { ...base, status: "waiting_user" };
const ready = { ...base, status: "ready", accountName: "示例账号", modelCount: 3 };
const request = vi.fn();
const props = () => ({
  client: { request } as unknown as GatewayApiClient, managementToken: "owner", secretGrant: "grant",
  providerId: "personal", expectedRevision: "rev", kind: "workbuddy-cn" as const,
  operations: new Map(), disabled: false, onRequestSecretAccess: vi.fn(), onSaved: vi.fn(), onActivityChange: vi.fn(),
});
beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(window, "open").mockReturnValue(null);
  request.mockReset().mockResolvedValueOnce({ session: { ...waiting, authorizationUrl: url } });
});
afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks(); });
const click = async (name: string) => act(async () => { fireEvent.click(screen.getByRole("button", { name })); });
const tick = () => act(async () => { await vi.advanceTimersByTimeAsync(1500); });

it("allows only the exact regional browser approval page", () => {
  expect(approvedLogin("workbuddy-cn", url)).toBe(url);
  expect(approvedLogin("workbuddy-global", url)).toBeNull();
  const global = url.replace(".cn/", ".ai/").replace("workbuddy&", "workbuddy-ai&");
  expect(approvedLogin("workbuddy-global", global)).toBe(global);
  for (const bad of [url + "#", url + "&next=x", url + "&state=x", url.replace("www.", "a@www."),
    url.replace(".cn/", ".cn.evil/"), url.replace("login?", "other?"), url.replace(".cn/", ".cn:444/")]) {
    expect(approvedLogin("workbuddy-cn", bad)).toBeNull();
  }
});

it("opens the browser once and keeps the retry link through polling, saving only on confirmation", async () => {
  const p = props();
  render(<WorkBuddyLoginPanel {...p} />, { wrapper: NeuroProvider });
  request.mockResolvedValueOnce({ session: waiting }).mockResolvedValueOnce({ session: ready })
    .mockResolvedValueOnce({ session: { ...base, status: "importing" } })
    .mockResolvedValueOnce({ session: { ...base, credentialId: "added", savedRevision: "new", status: "succeeded" } });
  await click("通过 WorkBuddy 网页登录");
  expect(window.open).toHaveBeenCalledWith(url, "_blank", "noopener,noreferrer");
  expect(request.mock.calls[0][2]).toMatchObject({ method: "POST", secretGrant: "grant", body: { providerId: "personal", expectedRevision: "rev" } });
  await tick();
  expect(screen.getByRole("link")).toHaveAttribute("href", url);
  expect(window.open).toHaveBeenCalledTimes(1);
  await tick();
  expect(screen.queryByRole("link")).toBeNull();
  expect(screen.getByText(/示例账号.*3 个模型/)).toBeInTheDocument();
  expect(p.onSaved).not.toHaveBeenCalled();
  await click("保存账号");
  expect(request.mock.calls[3][0]).toMatch(/workbuddy-auth-sessions\/login\/import$/);
  await tick();
  expect(p.onSaved).toHaveBeenCalledOnce();
});

it("defaults to browser authorization but still offers manual JSON", async () => {
  const p = props();
  render(<CredentialDialog open mode="add" providerOptions={[{ id: "personal", label: "WorkBuddy" }]}
    existingCredentialIds={[]} locked={false} hasSecretAccess onOpenChange={vi.fn()} onRequestSecretAccess={vi.fn()}
    onSubmit={vi.fn()} catalogProviderKind={() => "workbuddy-cn"}
    manualAuthentication={() => ({ oauthLabel: "网页登录", manualLabel: "JSON", secretLabel: "WorkBuddy JSON", note: "" })}
    renderAuthentication={(_, onActivityChange) => <WorkBuddyLoginPanel {...p} onActivityChange={onActivityChange} />}
  />, { wrapper: NeuroProvider });
  expect(screen.getByRole("button", { name: "通过 WorkBuddy 网页登录" })).toBeEnabled();
  expect(screen.queryByLabelText("WorkBuddy JSON")).toBeNull();
  await click("JSON");
  expect(screen.getByLabelText("WorkBuddy JSON")).toBeInTheDocument();
  expect(request).not.toHaveBeenCalled();
});

it("does not open an authorization URL for a different region and cancels on close", async () => {
  const p = props();
  const view = render(<WorkBuddyLoginPanel {...p} kind="workbuddy-global" />, { wrapper: NeuroProvider });
  request.mockResolvedValueOnce({ session: { ...base, status: "cancelled" } });
  await click("通过 WorkBuddy 网页登录");
  expect(window.open).not.toHaveBeenCalled();
  view.unmount();
  expect(request.mock.calls.at(-1)?.[0]).toMatch(/login\/cancel$/);
});
