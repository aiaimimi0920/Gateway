import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { BrowserConsoleApp } from "./BrowserConsoleApp";
import { createConsoleApi } from "./BrowserConsoleApp.api-fixture";
import { deferred, renderWithProviders, waitForConsoleReady } from "./BrowserConsoleApp.render-fixture";

describe("BrowserConsoleApp toast-only feedback", () => {
  beforeEach(() => window.localStorage.clear());

  it("positions the toast stack in the top-right corner below the titlebar", () => {
    const css = readFileSync(resolve(process.cwd(), "src/styles/compact-shell.css"), "utf8");
    expect(css).toMatch(/\.neuro-root\s+\.n-toast-stack\s*\{[^}]*top:\s*54px;[^}]*right:\s*16px;[^}]*bottom:\s*auto;/);
  });

  it("emits independent warning failures as temporary top-right toasts without inline stage banners", async () => {
    const api = createConsoleApi();
    api.getProviderCredentialInventory = vi.fn().mockRejectedValue(new Error("inventory unavailable"));
    api.getRuntimePressure = vi.fn().mockRejectedValue(new Error("pressure unavailable"));
    const { container } = renderWithProviders(<BrowserConsoleApp consoleApi={api} />);
    await waitForConsoleReady();
    const toasts = within(screen.getByLabelText("Gateway notifications"));
    for (const text of [
      "inventory unavailable",
      "automation unavailable",
      "refill unavailable",
      "pressure unavailable",
      "summary unavailable",
    ]) {
      expect(toasts.getByText(new RegExp(text))).toBeInTheDocument();
    }
    expect(container.querySelector(".nt-stage .n-notice, .nt-shell-feedback")).toBeNull();
    expect(api.commitRouteConfig).not.toHaveBeenCalled();
    expect(api.validateRouteConfig).not.toHaveBeenCalled();
  });

  it("surfaces read-only restrictions via temporary toast instead of an inline workspace banner", async () => {
    const api = createConsoleApi();
    const response = await api.getRouteConfig("management-secret");
    vi.mocked(api.getRouteConfig).mockResolvedValue({
      routeConfig: { ...response.routeConfig, mutationSupported: false },
    });
    const { container } = renderWithProviders(<BrowserConsoleApp consoleApi={api} />);
    await waitForConsoleReady();
    const toasts = within(screen.getByLabelText("Gateway notifications"));
    expect(toasts.getByText(/当前实例是只读模式/)).toBeInTheDocument();
    expect(container.querySelector(".nt-stage .n-notice")).toBeNull();
    expect(screen.getByRole("button", { name: "添加服务商" })).toBeDisabled();
    expect(api.commitRouteConfig).not.toHaveBeenCalled();
  });

  it("uses the standard empty state without redundant usage instructions", async () => {
    const api = createConsoleApi();
    const response = await api.getRouteConfig("management-secret");
    vi.mocked(api.getRouteConfig).mockResolvedValue({
      routeConfig: {
        ...response.routeConfig,
        document: { providers: [], model_routes: [], aliases: {}, account_groups: [] },
      },
    });
    renderWithProviders(<BrowserConsoleApp consoleApi={api} />);
    await waitForConsoleReady();
    expect(screen.getByText("暂无账号").closest(".n-empty")).not.toBeNull();
    expect(screen.queryByText(/请使用上方的“添加账号”/)).toBeNull();
    expect(api.commitRouteConfig).not.toHaveBeenCalled();
  });

  it("surfaces route diagnostics and refresh errors via toast notifications and preserves refresh focus", async () => {
    const api = createConsoleApi();
    const clean = await api.getRouteConfig("management-secret");
    vi.mocked(api.getRouteConfig).mockResolvedValue({
      routeConfig: {
        ...clean.routeConfig,
        requiresRepair: true,
        diagnostics: {
          diagnostics: [
            {
              code: "identity_invalid",
              severity: "error",
              path: "/providers/0/id",
              message: "identity needs repair",
            },
          ],
        },
      },
    });
    const user = userEvent.setup();
    const { container } = renderWithProviders(<BrowserConsoleApp consoleApi={api} />);
    await waitForConsoleReady();
    const toasts = within(screen.getByLabelText("Gateway notifications"));
    expect(toasts.getByText(/identity needs repair/)).toBeInTheDocument();
    expect(container.querySelector(".nt-stage .n-notice, .nt-shell-feedback")).toBeNull();

    const refresh = screen.getByRole("button", { name: "刷新" });
    const pending = deferred<Awaited<ReturnType<typeof api.getRouteConfig>>>();
    vi.mocked(api.getRouteConfig).mockReturnValueOnce(pending.promise);
    await user.click(refresh);
    expect(refresh).toBeDisabled();
    await act(async () => pending.reject(new Error("route retry failed")));
    expect(await toasts.findByText("route retry failed")).toBeInTheDocument();
    await waitFor(() => expect(refresh).toBeEnabled());
    expect(refresh).toHaveFocus();
    expect(api.commitRouteConfig).not.toHaveBeenCalled();
  });
});
