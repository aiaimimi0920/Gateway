import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { BrowserConsoleApp } from "./BrowserConsoleApp";
import { createConsoleApi } from "./BrowserConsoleApp.api-fixture";
import { renderWithProviders, waitForConsoleReady, openWorkspace, waitForCommittedRouteDraft } from "./BrowserConsoleApp.render-fixture";
import { defaultTestPolicy } from "./credentialTestPolicyDocument";

it("opens the V2 connectivity test modal and saves a pool policy without rewriting an account policy or calling a model", async () => {
  window.localStorage.clear();
  const api = createConsoleApi();
  const initial = await api.getRouteConfig("management-secret");
  vi.mocked(api.getRouteConfig).mockResolvedValue({ routeConfig: { ...initial.routeConfig, document: {
    providers: [{ id: "pool", preset: "openai", label: "Plan Pool", supported_models: ["a"],
      credentials: [{ id: "one", account_name: "One", test_policy: defaultTestPolicy() }] }],
    model_routes: [], account_groups: [], aliases: {},
  }, mutationSupported: true } });
  const user = userEvent.setup();
  renderWithProviders(<BrowserConsoleApp consoleApi={api} />, {
    session: { secretAccessGranted: true }, secretGrant: { grant: "grant-1", expiresAt: "2099-01-01T00:00:00Z" },
  });
  await waitForConsoleReady(); await openWorkspace(user, /凭据池/i);
  await user.click(screen.getByRole("button", { name: /测试 · Plan Pool/ }));
  expect(screen.getByRole("dialog", { name: "连通与防降智测试" })).toBeInTheDocument();
  expect(screen.getByRole("tab", { name: "测试计划" })).toHaveAttribute("aria-selected", "true");
  expect(screen.getByRole("tab", { name: "IQ 看板" })).toHaveAttribute("aria-selected", "false");
  const interval = screen.getByRole("spinbutton", { name: "执行间隔（分钟）" });
  await user.clear(interval);
  await user.type(interval, "15");
  await user.click(screen.getByRole("button", { name: "保存" }));
  const draft = await waitForCommittedRouteDraft(api);
  expect(draft.providers[0]).toMatchObject({
    test_policy: expect.objectContaining({ automaticEnabled: false, intervalMinutes: 15 }),
    credentials: [{ id: "one", account_name: "One", test_policy: defaultTestPolicy() }],
  });
  expect(api.probeProvider).not.toHaveBeenCalled();
  expect(api.probeCredential).not.toHaveBeenCalled();
});
