import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { BrowserConsoleApp } from "./BrowserConsoleApp";
import { createConsoleApi, preserveCommittedRouteDocument } from "./BrowserConsoleApp.api-fixture";
import { renderWithProviders, waitForCommittedRouteDraft, waitForConsoleReady } from "./BrowserConsoleApp.render-fixture";

beforeEach(() => window.localStorage.clear());

async function removeLastCanvasAccount(failSave = false) {
  const api = createConsoleApi();
  const initial = await api.getRouteConfig("management-secret");
  initial.routeConfig.document = {
    providers: [{
      id: "gemini-canvas", preset: "gemini-canvas-browser-relay", base_url: "https://gemini.google.com",
      explicit_credentials_only: true, credentials: [{ id: "old-canvas", account_name: "Old Canvas" }],
    }],
    account_groups: [{ id: "group", provider_credential_ids: ["old-canvas"] }],
    model_routes: [], aliases: {},
  };
  initial.routeConfig.secrets = [];
  vi.mocked(api.getRouteConfig).mockResolvedValue(initial);
  await preserveCommittedRouteDocument(api);
  if (failSave) vi.mocked(api.commitRouteConfig).mockRejectedValueOnce(new Error("Fixture save failed"));
  vi.mocked(api.createGeminiAuthSession).mockResolvedValue({ session: {
    id: "canvas-login", targetFamily: "gemini-canvas", providerId: "gemini-canvas", browserMode: "system",
    status: "waiting_user", message: "Sign in", generatedDrafts: [],
    createdAt: "2026-11-01T00:00:00Z", updatedAt: "2026-11-01T00:00:00Z",
  } });
  const user = userEvent.setup();
  renderWithProviders(<BrowserConsoleApp consoleApi={api} />, {
    session: { secretAccessGranted: true }, secretGrant: { grant: "browser-grant", expiresAt: "2099-01-01T00:00:00Z" },
  });
  await waitForConsoleReady();
  await user.click(screen.getByRole("button", { name: /^gemini-canvas/ }));
  await user.click(screen.getByRole("button", { name: /^删除账号 / }));
  await user.click(screen.getByRole("button", { name: "删除" }));
  const document = await waitForCommittedRouteDraft(api);
  return { api, user, document };
}

async function openImport(user: ReturnType<typeof userEvent.setup>) {
  const add = screen.getByRole("button", { name: "添加账号 · gemini-canvas" });
  await waitFor(() => expect(add).toBeEnabled());
  await user.click(add);
  return within(screen.getByRole("dialog", { name: "添加账号" }));
}

it("reopens sign-in on the saved empty Canvas pool after removing its last grouped account", async () => {
  const { api, user, document } = await removeLastCanvasAccount();
  expect(document.account_groups).toEqual([{ id: "group", provider_credential_ids: [] }]);
  expect(document.providers[0]).toMatchObject({ explicit_credentials_only: true, credentials: [] });
  const dialog = await openImport(user);
  expect(dialog.getByLabelText("账号名称")).toBeEnabled();
  expect(dialog.getByLabelText("录入方式")).toBeEnabled();
  expect(api.createGeminiAuthSession).not.toHaveBeenCalled();
  await user.click(dialog.getByRole("button", { name: "Gemini Canvas 网页登录并导入" }));
  expect(api.createGeminiAuthSession).toHaveBeenCalledExactlyOnceWith("management-secret", {
    targetFamily: "gemini-canvas", providerId: "gemini-canvas", browserMode: "system", expectedRevision: "fixture-r2",
  }, "browser-grant");
});

it("explains a failed save and retries the same draft without starting Canvas login", async () => {
  const { api, user, document } = await removeLastCanvasAccount(true);
  const dialog = await openImport(user);
  expect(dialog.getByRole("button", { name: "Gemini Canvas 网页登录并导入" })).toBeDisabled();
  expect(dialog.getByText(/Fixture save failed/)).toBeVisible();
  await user.click(dialog.getByRole("button", { name: "重试保存当前配置" }));
  await waitFor(() => expect(api.commitRouteConfig).toHaveBeenCalledTimes(2));
  expect(vi.mocked(api.commitRouteConfig).mock.calls[1][1].document).toEqual(document);
  expect(api.createGeminiAuthSession).not.toHaveBeenCalled();
  const reopened = await openImport(user);
  expect(reopened.getByRole("button", { name: "Gemini Canvas 网页登录并导入" })).toBeEnabled();
});
