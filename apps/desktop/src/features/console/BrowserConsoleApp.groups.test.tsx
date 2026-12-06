import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { BrowserConsoleApp } from "./BrowserConsoleApp";
import { createConsoleApi, preserveCommittedRouteDocument } from "./BrowserConsoleApp.api-fixture";
import {
  renderWithProviders,
  waitForConsoleReady,
  openWorkspace,
  waitForCommittedRouteDraft,
} from "./BrowserConsoleApp.render-fixture";

describe("BrowserConsoleApp entitlement pools", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });
  afterEach(() => vi.useRealTimers());

  it("renames a pool by double-clicking its tab and confirms multiplier changes via Enter dialog", async () => {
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
              id: "managed-provider",
              label: "Managed OpenAI",
              preset: "openai",
              base_url: "https://api.example.com/v1",
              credentials: [
                {
                  id: "acc-prod-1",
                  account_name: "生产账号 A",
                  api_key: "sk-prod-a",
                  supported_models: ["gpt-5.4"],
                },
                {
                  id: "acc-prod-2",
                  account_name: "生产账号 B",
                  api_key: "sk-prod-b",
                  supported_models: ["gpt-5.4-mini"],
                },
              ],
            },
          ],
          model_routes: [{ pattern: "gpt-5.4", provider_ids: ["managed-provider"] }],
          aliases: { answer: "gpt-5.4" },
          account_groups: [
            {
              id: "group-vip",
              name: "VIP 分组",
              billing_multiplier: 1.5,
              provider_credential_ids: ["acc-prod-1"],
            },
          ],
        },
        secrets: [{ path: "/providers/0/api_key", configured: true, preview: "sk-***" }],
        mutationSupported: true,
      },
    });
    await preserveCommittedRouteDocument(consoleApi);

    renderWithProviders(<BrowserConsoleApp consoleApi={consoleApi} />);

    await waitForConsoleReady();
    await openWorkspace(user, /权益池/i);

    const tabs = within(screen.getByRole("tablist", { name: "权益池列表" }));
    const vipTab = tabs.getByRole("tab", { name: /VIP 分组/ });
    expect(vipTab).toHaveAttribute("aria-selected", "true");

    await user.dblClick(vipTab);
    const renameInput = screen.getByRole("textbox", { name: "编辑权益池名称" });
    await user.clear(renameInput);
    await user.type(renameInput, "Updated VIP{Enter}");

    let draft = await waitForCommittedRouteDraft(consoleApi);
    expect(draft.account_groups).toEqual([
      expect.objectContaining({
        id: "group-vip",
        name: "Updated VIP",
        billing_multiplier: 1.5,
        provider_credential_ids: ["acc-prod-1"],
      }),
      {
        id: "default",
        name: "default",
        billing_multiplier: 1,
        enabled: true,
        provider_credential_ids: ["acc-prod-2"],
      },
    ]);

    const commitCountBeforeMult = vi.mocked(consoleApi.commitRouteConfig).mock.calls.length;
    await user.click(screen.getByRole("button", { name: "计费倍率 1.5×" }));
    const multInput = screen.getByRole("textbox", { name: "计费倍率" });
    fireEvent.change(multInput, { target: { value: "2.2" } });
    fireEvent.keyDown(multInput, { key: "Enter" });

    const confirmDialog = await screen.findByRole("alertdialog", { name: "修改倍率" });
    expect(confirmDialog).toHaveTextContent("Updated VIP");
    expect(confirmDialog).toHaveTextContent("1.5× → 2.2×");
    await user.click(within(confirmDialog).getByRole("button", { name: "保存" }));

    draft = await waitForCommittedRouteDraft(consoleApi, commitCountBeforeMult);
    expect(draft.account_groups).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          id: "group-vip",
          name: "Updated VIP",
          billing_multiplier: 2.2,
        }),
      ]),
    );
  }, 12_000);

  it("moves an individual credential between entitlement pools and autosaves membership", async () => {
    const consoleApi = createConsoleApi();
    const user = userEvent.setup();
    const initialResponse = await consoleApi.getRouteConfig("management-secret");
    vi.mocked(consoleApi.getRouteConfig).mockResolvedValue({
      routeConfig: {
        ...initialResponse.routeConfig,
        document: {
          providers: [
            {
              id: "managed-provider",
              label: "Managed OpenAI",
              preset: "openai",
              base_url: "https://api.example.test/v1",
              credentials: [
                { id: "acc-prod-1", account_name: "生产账号 A", enabled: true },
              ],
            },
          ],
          model_routes: [],
          aliases: {},
          account_groups: [
            {
              id: "group-a",
              name: "青铜级别服务",
              billing_multiplier: 1,
              enabled: true,
              provider_credential_ids: ["acc-prod-1"],
            },
            {
              id: "group-b",
              name: "白银级别服务",
              billing_multiplier: 1,
              enabled: true,
              provider_credential_ids: [],
            },
          ],
        },
      },
    });
    await preserveCommittedRouteDocument(consoleApi);

    renderWithProviders(<BrowserConsoleApp consoleApi={consoleApi} />);
    await waitForConsoleReady();
    await openWorkspace(user, /权益池/i);
    const tabs = within(screen.getByRole("tablist", { name: "权益池列表" }));
    const toggleMembership = async (pool: string, alreadySelected: boolean) => {
      await user.click(tabs.getByRole("tab", { name: new RegExp(pool) }));
      await user.click(screen.getByRole("button", { name: "添加凭据" }));
      const dialog = within(screen.getByRole("dialog", { name: "添加凭据" }));
      const provider = dialog.getByRole("button", { name: /^Managed OpenAI/ });
      if (provider.getAttribute("aria-expanded") === "false") await user.click(provider);
      const account = dialog.getByRole("checkbox", { name: /^生产账号 A/ });
      if (alreadySelected) expect(account).toBeChecked();
      else expect(account).not.toBeChecked();
      await user.click(account);
      await user.click(dialog.getByRole("button", { name: "完成" }));
    };
    await toggleMembership("白银级别服务", false);
    await toggleMembership("青铜级别服务", true);

    await waitFor(() => expect(consoleApi.commitRouteConfig).toHaveBeenLastCalledWith(
      "management-secret",
      expect.objectContaining({ document: expect.objectContaining({
        account_groups: expect.arrayContaining([
          expect.objectContaining({ id: "group-a", provider_credential_ids: [] }),
          expect.objectContaining({ id: "group-b", provider_credential_ids: ["acc-prod-1"] }),
        ]),
      }) }),
    ), { timeout: 5000 });
  }, 12_000);

  it("creates a pool inline, adds a whole credential pool, configures model switches and advanced rules, and autosaves", async () => {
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
              id: "managed-provider",
              label: "Managed OpenAI",
              preset: "openai",
              base_url: "https://api.example.com/v1",
              credentials: [
                {
                  id: "acc-prod-1",
                  account_name: "生产账号 A",
                  api_key: "sk-prod-a",
                  supported_models: ["claude-opus-4-1", "gpt-5.4"],
                },
                {
                  id: "acc-prod-2",
                  account_name: "生产账号 B",
                  api_key: "sk-prod-b",
                  supported_models: ["claude-opus-4-1", "gpt-5.4-mini"],
                },
              ],
            },
          ],
          model_routes: [{ pattern: "claude-opus-4-1", provider_ids: ["managed-provider"] }],
          aliases: {},
          account_groups: [],
        },
        secrets: [{ path: "/providers/0/api_key", configured: true, preview: "sk-***" }],
        mutationSupported: true,
      },
    });
    await preserveCommittedRouteDocument(consoleApi);

    renderWithProviders(<BrowserConsoleApp consoleApi={consoleApi} />);
    await waitForConsoleReady();
    await openWorkspace(user, /权益池/i);

    await user.click(screen.getByRole("button", { name: "新建池" }));
    const renameInput = screen.getByRole("textbox", { name: "编辑权益池名称" });
    await user.clear(renameInput);
    await user.type(renameInput, "Team Pool{Enter}");

    await user.click(screen.getByRole("button", { name: "添加凭据" }));
    const addDialog = screen.getByRole("dialog", { name: "添加凭据" });
    await user.click(within(addDialog).getByRole("button", { name: "整池" }));
    await user.click(within(addDialog).getByRole("button", { name: "完成" }));

    await user.click(
      within(screen.getByRole("group", { name: "视图切换" })).getByRole("button", { name: /^模型/ }),
    );
    const modelsTable = within(screen.getByRole("table", { name: "可用模型" }));
    await user.click(modelsTable.getByRole("switch", { name: "gpt-5.4-mini 启用" }));

    await user.click(modelsTable.getByRole("button", { name: "claude-opus-4-1 过滤" }));
    const advDialog = screen.getByRole("dialog", { name: /claude-opus-4-1/ });
    await user.click(within(advDialog).getByRole("switch", { name: "生产账号 B 模型状态" }));
    await user.click(within(advDialog).getByRole("button", { name: "完成" }));

    await waitFor(
      () =>
        expect(consoleApi.commitRouteConfig).toHaveBeenCalledWith(
          "management-secret",
          expect.objectContaining({
            document: expect.objectContaining({
              account_groups: expect.arrayContaining([
                expect.objectContaining({
                  id: "pool-1",
                  name: "Team Pool",
                  provider_ids: ["managed-provider"],
                  provider_credential_ids: [],
                  disabled_models: ["gpt-5.4-mini"],
                  model_rules: {
                    "claude-opus-4-1": {
                      disabled_credential_ids: ["acc-prod-2"],
                    },
                  },
                }),
              ]),
            }),
          }),
        ),
      { timeout: 4000 },
    );
  }, 15_000);

  it("cancels inline pool creation on Escape without saving", async () => {
    const consoleApi = createConsoleApi();
    const user = userEvent.setup();
    renderWithProviders(<BrowserConsoleApp consoleApi={consoleApi} />);
    await waitForConsoleReady();
    await openWorkspace(user, /权益池/i);

    vi.useFakeTimers();
    fireEvent.click(screen.getByRole("button", { name: "新建池" }));
    const name = screen.getByRole("textbox", { name: "编辑权益池名称" });
    expect(name).toHaveFocus();
    fireEvent.keyDown(name, { key: "Escape" });
    expect(within(screen.getByRole("tablist", { name: "权益池列表" })).getAllByRole("tab")).toHaveLength(1);
    await act(() => vi.advanceTimersByTimeAsync(1300));
    expect(consoleApi.commitRouteConfig).not.toHaveBeenCalled();
  });
});
