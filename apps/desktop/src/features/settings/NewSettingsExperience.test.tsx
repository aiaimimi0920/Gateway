import { act, renderHook, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { beforeEach, expect, it, vi } from "vitest";
import { server } from "../../test/server";
import { UiThemeProvider } from "../../theme/UiThemeProvider";
import { renderWithProviders } from "../console/BrowserConsoleApp.render-fixture";
import { ConsoleSettingsWorkspace } from "./ConsoleSettingsWorkspace";
import { SettingsHeaderSlot, SettingsNavigationProvider } from "./SettingsNavigation";
import { SettingsSearch } from "./SettingsSearch";
import { initializeDisplayPreferences, useDisplayPreferences } from "./displayPreferences";
import { UnavailableSetting } from "./UnavailableSettings";
import { settingsCatalog } from "./settingsCatalog";

beforeEach(() => {
  localStorage.clear();
  document.documentElement.style.cssText = "";
});

function setup() {
  return renderWithProviders(
    <UiThemeProvider>
      <SettingsNavigationProvider>
        <SettingsSearch />
        <SettingsHeaderSlot />
        <ConsoleSettingsWorkspace />
      </SettingsNavigationProvider>
    </UiThemeProvider>,
  );
}

it("locates a static setting across categories by keyboard, handles no results and Escape", async () => {
  const user = userEvent.setup();
  const root = `${location.origin}/v1/internal/gateway/console`;
  server.use(
    http.get(`${root}/proxy/settings`, () =>
      HttpResponse.json({ mode: "auto", url: "", effectiveMode: "off", restartRequired: false })),
    http.get(`${root}/lan-sharing`, () => HttpResponse.json({ enabled: false })),
  );
  setup();
  const search = screen.getByRole("combobox", { name: "查找设置" });
  await user.type(search, "接入地址");
  expect(screen.getByRole("option", { name: "API 接入地址" })).toBeVisible();
  await user.keyboard("{Enter}");
  await waitFor(() => expect(document.querySelector('[data-setting-id="endpoint"]')).toHaveFocus());
  expect(screen.getByRole("tab", { name: "网络" })).toHaveAttribute("aria-selected", "true");
  await user.type(search, "demo-secret-never-index");
  expect(within(screen.getByRole("listbox")).getByRole("status")).toHaveTextContent("没有找到相关设置");
  await user.keyboard("{Escape}");
  expect(search).toHaveValue("");
  expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
});

it("prunes low-signal font, sleep, privacy, telemetry, and granular updater bloat from UI and catalog", async () => {
  const user = userEvent.setup();
  setup();
  expect(screen.queryByRole("tab", { name: "隐私" })).not.toBeInTheDocument();
  for (const id of [
    "text-size",
    "ui-font",
    "code-font",
    "provider-name",
    "awake",
    "management-keys",
    "update-button",
    "update-interval",
    "update-channel",
    "update-download",
    "update-restart",
    "update-source",
    "privacy-model",
    "redact-keys",
  ]) {
    expect(settingsCatalog.some((item) => item.id === id)).toBe(false);
    expect(document.querySelector(`[data-setting-id="${id}"]`)).toBeNull();
  }
  const search = screen.getByRole("combobox", { name: "查找设置" });
  for (const query of ["隐私", "脱敏", "界面字体", "防止休眠", "采集服务连接"]) {
    await user.clear(search);
    await user.type(search, query);
    expect(screen.getByRole("status")).toHaveTextContent("没有找到相关设置");
  }
});

it("uses linked standard tabs with keyboard navigation and Loom-aligned 2-char labels", async () => {
  const user = userEvent.setup();
  setup();
  const tabs = within(screen.getByRole("tablist", { name: "设置分类" })).getAllByRole("tab");
  expect(tabs.map((tab) => tab.textContent)).toEqual(["常规", "网络", "日志", "备份", "关于"]);
  for (const tab of tabs) expect(tab.querySelector("svg")).toBeNull();

  await user.click(screen.getByRole("tab", { name: "常规" }));
  await user.keyboard("{End}");
  await waitFor(() => expect(screen.getByRole("tab", { name: "关于" })).toHaveFocus());
  const about = screen.getByRole("tab", { name: "关于" });
  const panel = screen.getByRole("tabpanel", { name: "关于" });
  expect(about).toHaveAttribute("aria-controls", panel.id);
  expect(panel).toHaveAttribute("aria-labelledby", about.id);
  expect(about).toHaveClass("n-tab");
});

it("uses disabled dropdowns for numerous or long alternatives without inventing a selected setting", () => {
  renderWithProviders(
    <UnavailableSetting
      item={{
        id: "test-many-options",
        category: "about",
        title: ["测试设置", "Test setting"],
        choices: [
          ["一", "One"],
          ["二", "Two"],
          ["三", "Three"],
          ["四", "Four"],
          ["五", "Five"],
        ],
      }}
    />,
  );
  const select = screen.getByRole("combobox", { name: "测试设置" });
  expect(select).toHaveClass("n-select");
  expect(select).toBeDisabled();
  expect(select).toHaveValue("");
});

it("validates stored display preferences and ignores injected font strings", () => {
  localStorage.setItem(
    "gateway-ui-display",
    JSON.stringify({ size: 9999, uiFont: "url(https://example.com)", codeFont: "__proto__", uiWeight: "700" }),
  );
  initializeDisplayPreferences();
  expect(document.documentElement.style.fontSize).toBe("16px");
  expect(document.documentElement.style.getPropertyValue("--nt-ui-font")).not.toContain("url(");
  expect(document.documentElement.style.getPropertyValue("--nt-ui-weight")).toBe("400");
});

it("handles unavailable storage without an unstable snapshot or false save", () => {
  const read = vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw Error("blocked");
  });
  const write = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw Error("blocked");
  });
  const { result } = renderHook(useDisplayPreferences);
  act(() => expect(result.current.update({ size: 150 })).toBe(false));
  expect(result.current.value.size).toBe(100);
  read.mockRestore();
  write.mockRestore();
});
