import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "../console/BrowserConsoleApp.render-fixture";
import { ConsoleShellBoundary } from "./ConsoleShellBoundary";

describe("ConsoleShellBoundary", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  afterEach(() => {
    delete window.__GATEWAY_WINDOW_CHROME__;
  });

  it("opens native network settings without management sign-in", async () => {
    const user = userEvent.setup();
    const send = vi.fn();
    const showSettings = vi.fn();
    window.__GATEWAY_WINDOW_CHROME__ = { send, showSettings };
    const bounds = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({
      x: 210,
      y: 160,
      left: 210,
      top: 160,
      right: 710,
      bottom: 660,
      width: 500,
      height: 500,
      toJSON: () => ({}),
    });

    renderWithProviders(
      <ConsoleShellBoundary renderAuthenticated={() => <div>Authenticated workspace</div>} />,
      { phase: "unauthenticated", session: null, managementToken: null },
    );

    const nav = screen.getByRole("navigation", { name: /Gateway console navigation/i });
    expect(within(nav).getByRole("button", { name: /凭据池/ })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("heading", { name: "登录" })).toBeVisible();
    expect(screen.queryByText("Authenticated workspace")).not.toBeInTheDocument();

    const utility = screen.getByRole("navigation", { name: "辅助导航" });
    await user.click(within(utility).getByRole("button", { name: "设置" }));
    expect(screen.getByRole("tab", { name: "常规" })).toHaveAttribute("aria-selected", "true");

    await user.click(screen.getByRole("tab", { name: "网络" }));
    await waitFor(() =>
      expect(showSettings).toHaveBeenLastCalledWith(
        expect.objectContaining({ category: "backend", theme: "dark", locale: "zh-CN" }),
      ),
    );
    expect(screen.getByText(/登录后可管理此 Gateway 的代理与局域网共享/)).toBeVisible();

    bounds.mockRestore();
  });

  it("responds to gateway:open-settings events and jumps from session error to network settings", async () => {
    const user = userEvent.setup();
    renderWithProviders(
      <ConsoleShellBoundary renderAuthenticated={() => <div>Authenticated workspace</div>} />,
      { phase: "error", session: null, managementToken: null, error: "Backend unreachable" },
    );

    expect(screen.getByRole("heading", { name: "连接不可用" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "网络设置" }));
    expect(screen.getByRole("tab", { name: "网络" })).toHaveAttribute("aria-selected", "true");

    await user.click(screen.getByRole("button", { name: "凭据池" }));
    expect(screen.getByRole("heading", { name: "连接不可用" })).toBeVisible();

    act(() => {
      window.dispatchEvent(new CustomEvent("gateway:open-settings", { detail: "network" }));
    });
    expect(screen.getByRole("tab", { name: "网络" })).toHaveAttribute("aria-selected", "true");
  });

  it("consumes Settings requested before the rebuilt console mounted", () => {
    window.__gatewayPendingSettings = "network";
    renderWithProviders(
      <ConsoleShellBoundary renderAuthenticated={() => null} />,
      { phase: "error", session: null, managementToken: null, error: "Backend unavailable" },
    );
    expect(screen.getByRole("tab", { name: "网络" })).toHaveAttribute("aria-selected", "true");
    expect(window.__gatewayPendingSettings).toBeUndefined();
  });

  it("localizes the real sign-in surface when switching the shell language", async () => {
    const user = userEvent.setup();
    renderWithProviders(
      <ConsoleShellBoundary renderAuthenticated={() => null} />,
      { phase: "unauthenticated", session: null, managementToken: null },
    );

    expect(screen.getByRole("heading", { name: "登录" })).toBeVisible();
    expect(screen.getByLabelText("管理密钥")).toBeVisible();
    expect(screen.getByRole("button", { name: "登录" })).toBeEnabled();

    await user.click(screen.getByRole("button", { name: "设置" }));
    const languages = screen.getByRole("radiogroup", { name: "语言" });
    expect(within(languages).getByRole("radio", { name: "简体中文" })).toBeChecked();
    await user.click(within(languages).getByRole("radio", { name: "English" }));
    expect(screen.getByRole("radio", { name: "English" })).toBeChecked();
    await user.click(screen.getByRole("button", { name: "Credential pool" }));

    expect(screen.getByRole("heading", { name: "Sign in" })).toBeVisible();
    expect(screen.getByLabelText("Management token")).toBeVisible();
    expect(screen.getByRole("button", { name: "Sign in" })).toBeEnabled();
  });

  it("shows administrator setup checks without accepting sign-in", () => {
    const renderAuthenticated = vi.fn();
    renderWithProviders(
      <ConsoleShellBoundary renderAuthenticated={renderAuthenticated} />,
      { phase: "checking", session: null, managementToken: null },
    );

    expect(screen.getByRole("heading", { name: "正在检查状态" })).toBeVisible();
    expect(screen.getByText("正在检查 Gateway 管理员初始化状态...")).toBeVisible();
    expect(screen.queryByLabelText("管理密钥")).not.toBeInTheDocument();
    expect(renderAuthenticated).not.toHaveBeenCalled();
  });

  it("hands the selected workspace and collapsed sidebar to the authenticated console", async () => {
    const user = userEvent.setup();
    const login = vi.fn().mockResolvedValue(undefined);
    const view = renderWithProviders(
      <ConsoleShellBoundary
        renderAuthenticated={({ initialWorkspace, initialRailCollapsed }) => (
          <div data-testid="authed-workspace" data-collapsed={initialRailCollapsed}>{initialWorkspace}</div>
        )}
      />,
      { phase: "unauthenticated", session: null, managementToken: null, login },
    );

    await user.click(screen.getByRole("button", { name: "模型池" }));
    await user.click(screen.getByRole("button", { name: "收起侧栏" }));
    await user.type(screen.getByLabelText("管理密钥"), "secret-123");
    await user.click(screen.getByRole("button", { name: "登录" }));
    expect(login).toHaveBeenCalledWith("secret-123");

    view.rerenderWithProviders({ phase: "authenticated" });
    expect(screen.getByTestId("authed-workspace")).toHaveTextContent("models");
    expect(screen.getByTestId("authed-workspace")).toHaveAttribute("data-collapsed", "true");
  });
});
