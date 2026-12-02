import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { BrowserConsoleApp } from "./BrowserConsoleApp";
import { createConsoleApi } from "./BrowserConsoleApp.api-fixture";
import { renderWithProviders, waitForConsoleReady, openWorkspace } from "./BrowserConsoleApp.render-fixture";

describe("BrowserConsoleApp", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("shows an empty Codex library when the provider has no credential accounts", async () => {
    const consoleApi = createConsoleApi();
    const user = userEvent.setup();
    const initialResponse = await consoleApi.getRouteConfig("management-secret");
    vi.mocked(consoleApi.getRouteConfig).mockResolvedValue({
      routeConfig: {
        ...initialResponse.routeConfig,
        document: {
          providers: [
            {
              id: "codex",
              label: "codex",
              vendor_key: "openai",
              vendor_name: "OpenAI",
              base_url: "https://chatgpt.com/backend-api",
              enabled: true,
            },
          ],
          model_routes: [],
          aliases: {},
          account_groups: [],
        },
        mutationSupported: true,
      },
    });

    renderWithProviders(<BrowserConsoleApp consoleApi={consoleApi} />);

    await waitForConsoleReady();
    await openWorkspace(user, /凭据池/i);
    await user.click(screen.getByRole("button", { name: /^codex/i }));
    expect(screen.getByText("尚未添加账号")).toBeVisible();
    expect(consoleApi.commitRouteConfig).not.toHaveBeenCalled();
  });

  it("renders configured Codex categories together in the expanded provider tree", async () => {
    const consoleApi = createConsoleApi();
    const user = userEvent.setup();
    const initialResponse = await consoleApi.getRouteConfig("management-secret");
    vi.mocked(consoleApi.getRouteConfig).mockResolvedValue({
      routeConfig: {
        ...initialResponse.routeConfig,
        document: {
          providers: [
            {
              id: "codex",
              label: "codex",
              vendor_key: "openai",
              vendor_name: "OpenAI",
              base_url: "https://chatgpt.com/backend-api",
              enabled: true,
              credentials: [
                { id: "codex-card-a", account_name: "Card A", credential_identity_category_id: "free" },
                { id: "codex-card-b", account_name: "Card B", credential_identity_category_id: "plus" },
                { id: "codex-card-c", account_name: "Card C", credential_identity_category_id: "plus" },
              ],
            },
          ],
          model_routes: [],
          aliases: {},
          account_groups: [],
        },
        mutationSupported: true,
      },
    });

    renderWithProviders(<BrowserConsoleApp consoleApi={consoleApi} />);

    await waitForConsoleReady();
    await openWorkspace(user, /凭据池/i);
    await user.click(screen.getByRole("button", { name: /^codex/i }));
    const table = screen.getByRole("table", { name: "凭据池列表" });
    expect(within(table).getAllByRole("row")).toHaveLength(5);
    for (const name of ["Card A", "Card B", "Card C"]) {
      expect(within(table).getByRole("button", { name })).toBeVisible();
    }
  });

  it("does not expose legacy codex identity-category pool rows or add-category prompt", async () => {
    const consoleApi = createConsoleApi();
    const user = userEvent.setup();
    const initialResponse = await consoleApi.getRouteConfig("management-secret");
    vi.mocked(consoleApi.getRouteConfig).mockResolvedValue({
      routeConfig: {
        ...initialResponse.routeConfig,
        document: {
          providers: [
            {
              id: "codex",
              label: "codex",
              vendor_key: "openai",
              vendor_name: "OpenAI",
              base_url: "https://chatgpt.com/backend-api",
              enabled: true,
            },
          ],
          model_routes: [],
          aliases: {},
          account_groups: [],
        },
        mutationSupported: true,
      },
    });
    const prompt = vi.spyOn(window, "prompt").mockReturnValue("Enterprise");

    renderWithProviders(<BrowserConsoleApp consoleApi={consoleApi} />);

    await waitForConsoleReady();
    await openWorkspace(user, /凭据池/i);
    await user.click(screen.getByRole("button", { name: /^codex/i }));

    expect(screen.getByRole("table", { name: "凭据池列表" })).toBeVisible();
    expect(screen.queryByRole("spinbutton", { name: /Plus 目标号池容量/i })).not.toBeInTheDocument();
    expect(document.querySelector(".nt-provider-subtab-row")).toBeNull();
    expect(screen.queryByRole("button", { name: /添加账号类别/i })).not.toBeInTheDocument();
    expect(prompt).not.toHaveBeenCalled();
  });

  it("renders only configured Codex credentials without synthetic demo accounts", async () => {
    const consoleApi = createConsoleApi();
    const user = userEvent.setup();
    const initialResponse = await consoleApi.getRouteConfig("management-secret");
    vi.mocked(consoleApi.getRouteConfig).mockResolvedValue({
      routeConfig: {
        ...initialResponse.routeConfig,
        document: {
          providers: [
            {
              id: "codex",
              label: "codex",
              vendor_key: "openai",
              vendor_name: "OpenAI",
              base_url: "https://chatgpt.com/backend-api",
              enabled: true,
              credentials: [
                {
                  id: "codex-configured-1",
                  account_name: "Configured Codex account",
                  enabled: true,
                  credential_identity_category_id: "free",
                },
              ],
            },
          ],
          model_routes: [],
          aliases: {},
          account_groups: [],
        },
        mutationSupported: true,
      },
    });

    renderWithProviders(<BrowserConsoleApp consoleApi={consoleApi} />);

    await waitForConsoleReady();
    await openWorkspace(user, /凭据池/i);
    await user.click(screen.getByRole("button", { name: /^codex/i }));
    const table = screen.getByRole("table", { name: "凭据池列表" });
    expect(within(table).getByRole("button", { name: "Configured Codex account" })).toBeVisible();
    expect(within(table).getByRole("switch", { name: "调度 Configured Codex account" })).toBeEnabled();
    expect(within(table).queryByText(/demo/i)).not.toBeInTheDocument();
  });

  it("filters pool status locally without changing the route draft", async () => {
    const consoleApi = createConsoleApi();
    const user = userEvent.setup();

    vi.mocked(consoleApi.getRouteConfig).mockResolvedValue({
      routeConfig: {
        revision: { id: "r1-deadbeefcafe", sequence: 1, message: "initial import" },
        source: "redis",
        diagnostics: { diagnostics: [] },
        requiresRepair: false,
        document: {
          providers: [
            {
              id: "active-provider",
              label: "Active OpenAI",
              preset: "openai",
              base_url: "https://api.example.com/v1",
              credentials: [
                {
                  id: "acc-prod-1",
                  account_name: "生产账号 A",
                  enabled: true,
                  api_key: "sk-prod-a",
                  supported_models: ["gpt-5.4"],
                },
              ],
            },
            {
              id: "disabled-provider",
              label: "Disabled OpenAI",
              preset: "openai",
              base_url: "https://api.example.com/v1",
              credentials: [
                {
                  id: "acc-prod-2",
                  account_name: "生产账号 B",
                  enabled: false,
                  api_key: "sk-prod-b",
                  supported_models: ["gpt-5.4-mini"],
                },
              ],
            },
          ],
          model_routes: [{ pattern: "gpt-5.4", provider_ids: ["active-provider"] }],
          aliases: {},
          account_groups: [],
        },
        secrets: [],
        mutationSupported: true,
      },
    });

    renderWithProviders(<BrowserConsoleApp consoleApi={consoleApi} />);

    await waitForConsoleReady();
    await openWorkspace(user, /凭据池/i);

    const statusBar = within(screen.getByRole("group", { name: "凭据状态筛选" }));
    await user.click(statusBar.getByRole("button", { name: /^可用/ }));
    expect(screen.getByRole("button", { name: /^Active OpenAI/ })).toBeVisible();
    expect(screen.queryByRole("button", { name: /^Disabled OpenAI/ })).not.toBeInTheDocument();

    await user.click(statusBar.getByRole("button", { name: /^停用/ }));
    expect(screen.getByRole("button", { name: /^Disabled OpenAI/ })).toBeVisible();
    expect(screen.queryByRole("button", { name: /^Active OpenAI/ })).not.toBeInTheDocument();
    expect(consoleApi.commitRouteConfig).not.toHaveBeenCalled();
  });
});
