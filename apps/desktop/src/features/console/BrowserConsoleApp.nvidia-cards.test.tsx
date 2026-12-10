import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { BrowserConsoleApp } from "./BrowserConsoleApp";
import type { ConsoleApi } from "../../api/console";
import type { ConsoleCostOverview } from "../../api/contracts";
import { createConsoleApi, preserveCommittedRouteDocument } from "./BrowserConsoleApp.api-fixture";
import { openWorkspace, renderWithProviders, waitForCommittedRouteDraft, waitForConsoleReady } from "./BrowserConsoleApp.render-fixture";

const model = "nvidia/nemotron-3-super-120b-a12b";

async function setup(configure?: (api: ConsoleApi) => void) {
  const api = createConsoleApi();
  configure?.(api);
  const initial = await api.getRouteConfig("management-secret");
  vi.mocked(api.getRouteConfig).mockResolvedValue({
    routeConfig: {
      ...initial.routeConfig,
      document: {
        providers: [
          {
            id: "nvidia",
            label: "NVIDIA",
            preset: "nvidia-openai",
            supported_models: [model],
            credentials: [
              { id: "nv-a", account_name: "NVIDIA A", enabled: true },
              {
                id: "nv-b",
                account_name: "NVIDIA B",
                enabled: true,
                supported_models: [model, "deepseek-ai/deepseek-v3.2"],
              },
            ],
          },
        ],
        model_routes: [],
        aliases: {},
        account_groups: [],
      },
      secrets: [],
    },
  });
  await preserveCommittedRouteDocument(api);
  renderWithProviders(<BrowserConsoleApp consoleApi={api} />);
  const user = userEvent.setup();
  await waitForConsoleReady();
  await openWorkspace(user, /凭据池/i);
  return { api, user };
}

describe("NVIDIA card dispatch and models", () => {
  beforeEach(() => window.localStorage.clear());

  it("persists stopping and resuming every credential in one pool click", async () => {
    const { api, user } = await setup();
    const toggle = () => screen.getByRole("checkbox", { name: /NVIDIA 服务商调度/ });
    expect(toggle()).toBeChecked();
    await user.click(toggle());
    const stopped = await waitForCommittedRouteDraft(api);
    expect(stopped.providers[0]).toMatchObject({
      credentials: [
        { id: "nv-a", enabled: false },
        { id: "nv-b", enabled: false },
      ],
    });
    await waitFor(() => expect(toggle()).not.toBeChecked());
    await waitFor(() => expect(toggle()).toBeEnabled());
    const previous = vi.mocked(api.commitRouteConfig).mock.calls.length;
    await user.click(toggle());
    const resumed = await waitForCommittedRouteDraft(api, previous);
    expect(resumed.providers[0]).toMatchObject({
      credentials: [
        { id: "nv-a", enabled: true },
        { id: "nv-b", enabled: true },
      ],
    });
    await waitFor(() => expect(toggle()).toBeChecked());
    expect(vi.mocked(api.commitRouteConfig).mock.calls).toHaveLength(2);
  }, 10000);

  it("shows a mixed pool after disabling just one credential and still enables all in one click", async () => {
    const { api, user } = await setup();
    const poolDispatch = () => screen.getByLabelText("NVIDIA 服务商调度");
    const first = () => screen.getByRole("switch", { name: "调度 NVIDIA A" });
    const second = () => screen.getByRole("switch", { name: "调度 NVIDIA B" });
    await user.click(screen.getByRole("button", { name: /^NVIDIA/ }));
    await user.click(first());
    const partial = await waitForCommittedRouteDraft(api);
    expect(partial.providers[0]).toMatchObject({
      credentials: [
        { id: "nv-a", enabled: false },
        { id: "nv-b", enabled: true },
      ],
    });
    await waitFor(() => expect(poolDispatch()).toBePartiallyChecked());
    expect(first()).not.toBeChecked();
    expect(second()).toBeChecked();
    await waitFor(() => expect(poolDispatch()).toBeEnabled());

    await user.click(poolDispatch());
    const resumed = await waitForCommittedRouteDraft(api, 1);
    expect(resumed.providers[0]).toMatchObject({
      credentials: [
        { id: "nv-a", enabled: true },
        { id: "nv-b", enabled: true },
      ],
    });
    await waitFor(() => expect(poolDispatch()).toBeChecked());
    expect(vi.mocked(api.commitRouteConfig).mock.calls).toHaveLength(2);
  }, 10000);

  it("shows inherited and credential-specific models in provider and account traffic views", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "查看 NVIDIA 模型调用" }));
    const providerModal = screen.getByRole("dialog", { name: "模型调用" });
    expect(within(providerModal).getByText("nemotron-3-super-120b-a12b")).toBeVisible();
    expect(within(providerModal).getByText("deepseek-v3.2")).toBeVisible();
    await user.click(within(providerModal).getByRole("button", { name: "关闭" }));

    await user.click(screen.getByRole("button", { name: /^NVIDIA/ }));
    await user.click(screen.getByRole("button", { name: "NVIDIA A" }));
    const accAModal = screen.getByRole("dialog", { name: "编辑账号" });
    expect(within(accAModal).getByText("nemotron-3-super-120b-a12b")).toBeVisible();
    expect(within(accAModal).queryByText("deepseek-v3.2")).not.toBeInTheDocument();
    await user.click(within(accAModal).getByRole("button", { name: "关闭" }));

    await user.click(screen.getByRole("button", { name: "NVIDIA B" }));
    const accBModal = screen.getByRole("dialog", { name: "编辑账号" });
    expect(within(accBModal).getByText("nemotron-3-super-120b-a12b")).toBeVisible();
    expect(within(accBModal).getByText("deepseek-v3.2")).toBeVisible();
  });

  it("renders observed pool request counts and updates on refresh", async () => {
    const { api, user } = await setup((api) => {
      api.getCostOverview = vi.fn().mockResolvedValue({ overview: costOverview() });
    });
    const parentRow = () => document.querySelector('[data-provider-row="nvidia"]') as HTMLElement;
    expect(within(parentRow()).getByText("47")).toBeVisible();

    await user.click(screen.getByRole("button", { name: "查看 NVIDIA 模型调用" }));
    const modal = screen.getByRole("dialog", { name: "模型调用" });
    expect(within(modal).getByText("47")).toBeVisible();
    await user.click(within(modal).getByRole("button", { name: "关闭" }));

    vi.mocked(api.getCostOverview!).mockResolvedValue({ overview: costOverview(48, 100) });
    await user.click(screen.getByRole("button", { name: /^刷新$/ }));
    await waitFor(() => expect(within(parentRow()).getByText("48")).toBeVisible());
  });
});

function costOverview(requestCount = 47, costMicros = 1250000): ConsoleCostOverview {
  return {
    pricingEditors: [],
    providerBuckets: [
      {
        providerAccountId: "nvidia",
        label: "NVIDIA",
        adapter: "openai",
        protocolFamily: "openai",
        requestCount,
        promptTokens: 1000,
        completionTokens: 2000,
        totalTokens: 3000,
        estimatedMarketCostMicros: costMicros,
        pricedModelCount: 1,
        unpricedModelCount: 0,
        lastRequestAt: "2026-09-27T15:00:00Z",
        models: [
          {
            model,
            requestCount,
            promptTokens: 1000,
            completionTokens: 2000,
            totalTokens: 3000,
            marketRate: {
              promptMicrosPer1kTokens: 250000,
              completionMicrosPer1kTokens: 500000,
              currency: "USD",
              configured: true,
              source: "operator",
            },
            estimatedMarketCostMicros: costMicros,
            lastRequestAt: "2026-09-27T15:00:00Z",
          },
        ],
      },
    ],
  };
}
