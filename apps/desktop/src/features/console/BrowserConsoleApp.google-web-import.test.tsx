import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import type { ConsoleGeminiAuthFamily, ConsoleGeminiAuthSession } from "../../api/contracts";
import { BrowserConsoleApp } from "./BrowserConsoleApp";
import { createConsoleApi } from "./BrowserConsoleApp.api-fixture";
import { openWorkspace, renderWithProviders, waitForConsoleReady } from "./BrowserConsoleApp.render-fixture";

beforeEach(() => window.localStorage.clear());
function setup(preset: string, family: ConsoleGeminiAuthFamily, succeeded = false) {
  const api = createConsoleApi();
  const baseUrl = family === "stitch-web" ? "https://stitch.withgoogle.com" : family === "flow-web" ? "https://flow.google.com" : family === "aistudio-web" ? "https://aistudio.google.com" : "https://gemini.google.com";
  const existing = { id: "existing", runtime_state_object_key: "keep-existing-object", supported_models: ["existing-model"] };
  let config = { revision: { id: "r1-import", sequence: 1 }, source: "redis" as const,
    diagnostics: { diagnostics: [] }, requiresRepair: false, mutationSupported: true, secrets: [],
    document: { providers: [{ id: "custom-pool", preset, base_url: baseUrl, credentials: [existing] }],
      model_routes: [], aliases: {}, account_groups: [] } };
  vi.mocked(api.getRouteConfig).mockImplementation(async () => ({ routeConfig: config }));
  vi.mocked(api.commitRouteConfig).mockImplementation(async (_token, request) => {
    config = { ...config, revision: { id: "r2-import", sequence: 2 }, document: request.document as typeof config.document };
    return { committed: true, routeConfig: config };
  });
  const system = family === "gemini-web" || family === "gemini-canvas";
  const session: ConsoleGeminiAuthSession = { id: "selected-session", targetFamily: family, providerId: "custom-pool",
    ...(system ? { browserMode: "system" as const } : {}),
    status: "waiting_user" as const, message: "Complete normal sign-in.", createdAt: "2026-11-01T00:00:00Z",
    updatedAt: "2026-11-01T00:00:00Z", generatedDrafts: [] };
  vi.mocked(api.createGeminiAuthSession).mockResolvedValue({ session });
  vi.mocked(api.getGeminiAuthSession).mockResolvedValue({ session: succeeded ? { ...session, status: "succeeded",
    message: system ? "浏览器已确认登录，账号草稿已准备好。联网检测：连接失败（gemini_import_http_network_failed）。" : "Ready",
    generatedDrafts: [{ providerId: "custom-pool", credential: { id: "new-ai-account", account_name: "My AI Studio",
      runtime_state_object_key: "credential-runtime/aistudio/fixture/http-cookies.json",
      supported_models: ["gemini-3.5-flash-lite"], model_selection: { fetched: ["gemini-3.5-flash-lite"], manual: [] } },
      secretEdits: family === "gemini-web" ? [{ field: "api_key", operation: "replace", value: "synthetic-web-cookie" }] : [] }] } : session });
  renderWithProviders(<BrowserConsoleApp consoleApi={api} />, { session: { secretAccessGranted: true },
    secretGrant: { grant: "browser-grant", expiresAt: "2099-01-01T00:00:00Z" } });
  return api;
}

it.each([
  ["aistudio-web-reverse", "aistudio-web", "AI Studio"],
  ["gemini-web-chat", "gemini-web", "Gemini Web"],
  ["gemini-canvas-browser-relay", "gemini-canvas", "Gemini Canvas"],
  ["flow-web", "flow-web", "Google Flow"],
  ["stitch-web", "stitch-web", "Google Stitch"],
] as const)("shows the dedicated %s import in the actual add-account dialog", async (preset, family, name) => {
  const api = setup(preset, family); const user = userEvent.setup();
  await waitForConsoleReady();
  await user.click(screen.getByRole("button", { name: /^添加账号$/ }));
  const dialog = screen.getByRole("dialog", { name: "添加账号" });
  await user.selectOptions(within(dialog).getByLabelText("Provider"), "custom-pool");
  expect(within(dialog).queryByLabelText("API Key")).not.toBeInTheDocument();
  if (family === "gemini-web" || family === "gemini-canvas") {
    expect(within(dialog).getByLabelText("录入方式")).toHaveValue("browser");
    expect(api.createGeminiAuthSession).not.toHaveBeenCalled();
  }
  await user.type(within(dialog).getByLabelText("账号名称"), "My account");
  await user.click(within(dialog).getByRole("button", { name: `${name} 网页登录并导入` }));
  const system = family === "gemini-web" || family === "gemini-canvas";
  const request = { providerId: "custom-pool", targetFamily: family, accountLabel: "My account" };
  await waitFor(() => expect(api.createGeminiAuthSession).toHaveBeenCalledWith("management-secret",
    ...(system ? [{ ...request, browserMode: "system", expectedRevision: "r1-import" }, "browser-grant"] : [request])));
  expect(screen.queryByRole("dialog", { name: "添加账号" })).not.toBeInTheDocument();
  expect(api.probeProvider).not.toHaveBeenCalled();
});

it("starts normal Gemini Web login only after the user confirms the selected credential pool", async () => {
  const api = setup("gemini-web-chat", "gemini-web"), user = userEvent.setup();
  await waitForConsoleReady();
  await openWorkspace(user, /凭据池/i);
  await user.click(screen.getByRole("button", { name: /^添加账号 · / }));
  const dialog = screen.getByRole("dialog", { name: "添加账号" });
  expect(within(dialog).getByLabelText("Provider")).toHaveValue("custom-pool");
  expect(within(dialog).getByLabelText("录入方式")).toHaveValue("browser");
  expect(api.createGeminiAuthSession).not.toHaveBeenCalled();
  await user.selectOptions(within(dialog).getByLabelText("录入方式"), "browser");
  await user.click(within(dialog).getByRole("button", { name: "Gemini Web 网页登录并导入" }));
  await waitFor(() => expect(api.createGeminiAuthSession).toHaveBeenCalledWith("management-secret", {
    providerId: "custom-pool", targetFamily: "gemini-web", browserMode: "system", expectedRevision: "r1-import",
  }, "browser-grant"));
  expect(api.createGeminiAuthSession).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("dialog", { name: "添加账号" })).not.toBeInTheDocument();
  expect(screen.queryByText(/原样发送「法国的首都在哪里」/)).not.toBeInTheDocument();
  expect(api.completeGeminiAuthSession).not.toHaveBeenCalled();
});

it("persists an AI Studio session into its selected pool and synchronizes models without losing an existing account", async () => {
  const api = setup("aistudio-web-reverse", "aistudio-web", true); const user = userEvent.setup();
  await waitForConsoleReady();
  await user.click(screen.getByRole("button", { name: /^添加账号$/ }));
  await user.selectOptions(screen.getByLabelText("Provider"), "custom-pool");
  await user.click(screen.getByRole("button", { name: "AI Studio 网页登录并导入" }));
  await waitFor(() => expect(api.commitRouteConfig).toHaveBeenCalled());
  const document = vi.mocked(api.commitRouteConfig).mock.calls[0][1].document;
  const provider = document.providers[0] as Record<string, unknown>;
  expect(provider.credentials).toEqual(expect.arrayContaining([
    expect.objectContaining({ id: "existing", runtime_state_object_key: "keep-existing-object" }),
    expect.objectContaining({ id: "new-ai-account", runtime_state_object_key: "credential-runtime/aistudio/fixture/http-cookies.json" }),
  ]));
  expect(document.model_routes).toContainEqual(expect.objectContaining({ pattern: "gemini-3.5-flash-lite", provider_ids: ["custom-pool"] }));
  expect(api.completeGeminiAuthSession).not.toHaveBeenCalled();
});

it.each([
  ["gemini-web-chat", "gemini-web", "Gemini Web"],
  ["gemini-canvas-browser-relay", "gemini-canvas", "Gemini Canvas"],
] as const)("saves %s once and keeps the separate network warning visible after commit", async (preset, family, name) => {
  const api = setup(preset, family, true), user = userEvent.setup();
  await waitForConsoleReady();
  await user.click(screen.getByRole("button", { name: /^添加账号$/ }));
  await user.selectOptions(screen.getByLabelText("Provider"), "custom-pool");
  await user.click(screen.getByRole("button", { name: `${name} 网页登录并导入` }));
  await waitFor(() => expect(api.commitRouteConfig).toHaveBeenCalledTimes(1));
  const [token, request, grant] = vi.mocked(api.commitRouteConfig).mock.calls[0];
  expect(token).toBe("management-secret");
  expect(grant).toBe("browser-grant");
  expect(JSON.stringify(request.document)).not.toContain("synthetic-web-cookie");
  if (family === "gemini-web") {
    expect(request.secretPatches).toContainEqual(expect.objectContaining({
      path: "/providers/0/credentials/1/api_key", operation: "replace", value: "synthetic-web-cookie",
    }));
  }
  expect((request.document.providers[0] as Record<string, unknown>).credentials).toEqual(expect.arrayContaining([
    expect.objectContaining({ id: "existing" }), expect.objectContaining({ id: "new-ai-account" }),
  ]));
  await waitFor(() => expect(screen.getByText(new RegExp(`${family} 凭证已导入并保存为激活修订`))).toBeInTheDocument());
  const dialog = screen.getByRole("dialog", { name: "Gemini 手动添加" });
  expect(within(dialog).getByText(/联网检测：连接失败（gemini_import_http_network_failed）/)).toBeInTheDocument();
  expect(JSON.stringify(request.document)).not.toContain("gemini_import_http_network_failed");
  expect(api.probeProvider).not.toHaveBeenCalled();
  expect(api.commitRouteConfig).toHaveBeenCalledTimes(1);
  expect(api.completeGeminiAuthSession).not.toHaveBeenCalled();
});
