import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { DesktopWindowChrome } from "../shell/DesktopWindowChrome";
import { BrowserConsoleApp } from "./BrowserConsoleApp";
import { createConsoleApi } from "./BrowserConsoleApp.api-fixture";
import { openWorkspace, renderWithProviders, waitForConsoleReady } from "./BrowserConsoleApp.render-fixture";

beforeEach(() => window.localStorage.clear());
afterEach(() => {
  delete window.__GATEWAY_WINDOW_CHROME__;
});

it("portals pool tabs, status segments, and 180px search into the unified 44px titlebar without saving routes on filter changes", async () => {
  const send = vi.fn();
  window.__GATEWAY_WINDOW_CHROME__ = { send };
  const api = createConsoleApi();
  const user = userEvent.setup();
  renderWithProviders(
    <>
      <DesktopWindowChrome />
      <BrowserConsoleApp consoleApi={api} />
    </>,
  );
  await waitForConsoleReady();
  send.mockClear();
  await openWorkspace(user, /权益池/i);
  expect(document.querySelector(".nt-credential-pool-header")).toBeNull();
  expect(screen.queryByRole("combobox", { name: "权益池排序" })).not.toBeInTheDocument();
  const poolTabs = screen.getByRole("tablist", { name: "权益池列表" });
  expect(poolTabs.closest(".nt-titlebar")).not.toBeNull();
  const poolSearch = screen.getByRole("searchbox", { name: "搜索凭据" });
  expect(poolSearch.closest(".nt-titlebar")).not.toBeNull();
  await user.type(poolSearch, "premium");
  expect(poolSearch).toHaveValue("premium");
  await user.click(screen.getByRole("button", { name: "清除搜索" }));
  expect(poolSearch).toHaveValue("");

  await openWorkspace(user, /模型池/i);
  expect(screen.getByRole("heading", { name: "模型池", level: 1 })).toBeVisible();
  expect(document.querySelector(".nt-credential-pool-header")).toBeNull();
  const modelSearch = screen.getByRole("searchbox", { name: "搜索模型" });
  expect(modelSearch.closest(".nt-titlebar")).not.toBeNull();
  const statusGroup = screen.getByRole("radiogroup", { name: "模型状态筛选" });
  expect(statusGroup.closest(".nt-titlebar")).not.toBeNull();
  expect(statusGroup.closest("[data-tauri-drag-region]")).toBeNull();
  const enabledRadio = screen.getByRole("radio", { name: /^启用\s+\d+$/ });
  await user.click(enabledRadio.closest("label")!);
  expect(enabledRadio).toBeChecked();
  expect(send).not.toHaveBeenCalledWith("drag");
  expect(screen.getByRole("button", { name: "添加模型" }).closest(".nt-mp-toolbar")).not.toBeNull();
  expect(modelSearch).toHaveValue("");
  await user.type(modelSearch, "gemini");
  await user.click(screen.getByRole("button", { name: "全部厂商" }));
  expect(api.commitRouteConfig).not.toHaveBeenCalled();
});
