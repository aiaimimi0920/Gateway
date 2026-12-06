import { act, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from "vitest";
import { BrowserConsoleApp } from "./BrowserConsoleApp";
import { createConsoleApi } from "./BrowserConsoleApp.api-fixture";
import { renderWithProviders, waitForConsoleReady, openWorkspace } from "./BrowserConsoleApp.render-fixture";

describe("BrowserConsoleApp", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });
  afterEach(() => vi.useRealTimers());

  it("shows configured LongCat accounts and unavailable telemetry without demo metrics", async () => {
    const consoleApi = createConsoleApi();
    const user = userEvent.setup();

    vi.mocked(consoleApi.getRouteConfig).mockResolvedValue({
      routeConfig: {
        revision: { id: "r1-longcat-preview", sequence: 1, message: "LongCat preview" },
        source: "redis",
        diagnostics: { diagnostics: [] },
        requiresRepair: false,
        document: {
          providers: [
            {
              id: "longcat",
              label: "LongCat",
              vendor_name: "LongCat",
              preset: "longcat-openai",
              base_url: "https://api.longcat.chat/openai",
              supported_models: ["LongCat-2.0"],
              credentials: [
                {
                  id: "longcat-live",
                  account_name: "LongCat Current",
                  api_key: "fake-longcat-key",
                },
              ],
            },
          ],
          model_routes: [{ pattern: "LongCat-*", provider_ids: ["longcat"] }],
          aliases: { longcat: "LongCat-2.0" },
        },
        secrets: [{ path: "/providers/0/credentials/0/api_key", configured: true, preview: "ak-***" }],
        mutationSupported: true,
      },
    });

    renderWithProviders(<BrowserConsoleApp consoleApi={consoleApi} />);

    await waitForConsoleReady();
    await openWorkspace(user, /凭据池/i);

    const parentRow = document.querySelector('[data-provider-row="longcat"]') as HTMLElement;
    expect(parentRow).not.toBeNull();
    expect(within(parentRow).getAllByText("—").length).toBeGreaterThanOrEqual(2);
    await user.click(within(parentRow).getByRole("button", { name: /^LongCat/ }));
    expect(screen.getByRole("button", { name: "LongCat Current" })).toBeVisible();
    expect(screen.queryByText(/demo/i)).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "LongCat Current" }));
    expect(screen.getByRole("dialog", { name: /编辑账号/ })).toBeVisible();
    expect(screen.getByRole("tab", { name: "模型调用", selected: true })).toBeVisible();
  });

  it("creates and autosaves a custom provider card with an explicitly empty pool", async () => {
    const consoleApi = createConsoleApi();
    const user = userEvent.setup();

    renderWithProviders(<BrowserConsoleApp consoleApi={consoleApi} />, {
      session: { secretAccessGranted: true },
      secretGrant: {
        grant: "test-secret-grant",
        expiresAt: "2099-01-01T00:00:00Z",
      },
    });

    await waitForConsoleReady();
    await openWorkspace(user, /凭据池/i);
    await user.click(screen.getByRole("button", { name: /添加服务商/i }));
    const dialog = screen.getByRole("dialog", { name: "添加服务商" });
    await user.click(within(dialog).getByRole("button", { name: "自定义" }));
    await user.click(within(dialog).getByRole("button", { name: "custom-api" }));
    fireEvent.change(within(dialog).getByLabelText("Provider ID"), { target: { value: "partner-openai" } });
    fireEvent.change(within(dialog).getByLabelText("名称"), { target: { value: "Partner" } });
    await user.click(within(dialog).getByRole("checkbox", { name: "同时添加首个账号" }));
    fireEvent.change(within(dialog).getByLabelText("Base URL"), { target: { value: "https://partner.example.test/v1" } });
    expect(within(dialog).queryByLabelText("支持模型与聚合路由")).not.toBeInTheDocument();
    expect(within(dialog).queryByLabelText("API Key")).not.toBeInTheDocument();
    const add = within(dialog).getByRole("button", { name: "添加" });
    expect(add).toBeEnabled();
    vi.useFakeTimers();
    fireEvent.click(add);

    expect(screen.queryByRole("dialog", { name: "添加服务商" })).not.toBeInTheDocument();
    expect(consoleApi.commitRouteConfig).not.toHaveBeenCalled();
    await act(() => vi.advanceTimersByTimeAsync(1_300));
    expect(consoleApi.commitRouteConfig).toHaveBeenCalledTimes(1);
    const commitRequest = vi.mocked(consoleApi.commitRouteConfig).mock.calls[0]?.[1];
    expect(commitRequest?.document.providers).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          id: "partner-openai",
          adapter: "openai_compatible",
          protocol_profile: "openai_compatible_generic",
          base_url: "https://partner.example.test/v1",
          explicit_credentials_only: true,
          credentials: [],
        }),
      ]),
    );
    expect(commitRequest?.secretPatches.some((patch) => patch.operation === "replace")).toBe(false);
  }, 15_000);

  it("groups internal Gemini providers into three operator-visible channels", async () => {
    const consoleApi = createConsoleApi();
    const user = userEvent.setup();

    vi.mocked(consoleApi.getRouteConfig).mockResolvedValue({
      routeConfig: {
        revision: { id: "r1-gemini-channels", sequence: 1, message: "Gemini channels" },
        source: "redis",
        diagnostics: { diagnostics: [] },
        requiresRepair: false,
        document: {
          providers: [
            {
              id: "gemini-web-secondary",
              label: "Gemini Web /u/1/",
              preset: "gemini-web-chat-modular",
              credentials: [{ id: "gemini-web-account", account_name: "Gemini Web Account" }],
            },
            {
              id: "gemini-business",
              preset: "gemini-business",
              credentials: [{ id: "gemini-business-account", account_name: "Business Account" }],
            },
            {
              id: "gemini-canvas",
              preset: "gemini-canvas-program-relay",
              credentials: [{ id: "gemini-canvas-account", account_name: "Canvas Account" }],
            },
            {
              id: "gemini-canvas-chat",
              preset: "gemini-canvas-chat",
              credentials: [{ id: "gemini-chat-account", account_name: "Gemini Chat Account" }],
            },
          ],
          model_routes: [],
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

    const table = within(screen.getByRole("table", { name: "凭据池列表" }));
    expect(table.getByRole("button", { name: /^Gemini Business/ })).toBeVisible();
    expect(table.getByRole("button", { name: /^gemini-canvas/ })).toBeVisible();
    expect(table.queryByRole("button", { name: /Gemini Web \/u\/1\// })).not.toBeInTheDocument();
    await user.click(table.getByRole("button", { name: /^gemini-web/ }));
    expect(screen.getByRole("button", { name: "Gemini Web Account" })).toBeVisible();
    expect(screen.getByRole("button", { name: "Gemini Chat Account" })).toBeVisible();
    expect(screen.queryByRole("button", { name: "Canvas Account" })).not.toBeInTheDocument();
    await user.click(table.getByRole("button", { name: /^gemini-web/ }));
    await user.click(table.getByRole("button", { name: /^gemini-canvas/ }));
    expect(screen.getByRole("button", { name: "Canvas Account" })).toBeVisible();
    expect(screen.queryByRole("button", { name: "Gemini Web Account" })).not.toBeInTheDocument();
  });
});
