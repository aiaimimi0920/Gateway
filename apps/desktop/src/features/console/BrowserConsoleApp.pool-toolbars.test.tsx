import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";
import { BrowserConsoleApp } from "./BrowserConsoleApp";
import { createConsoleApi } from "./BrowserConsoleApp.api-fixture";
import { openWorkspace, renderWithProviders, waitForConsoleReady } from "./BrowserConsoleApp.render-fixture";

beforeEach(() => window.localStorage.clear());

it("uses compact inline toolbars on entitlement pools and model pools without saving routes on filter changes", async () => {
  const api = createConsoleApi();
  const user = userEvent.setup();
  renderWithProviders(<BrowserConsoleApp consoleApi={api} />);
  await waitForConsoleReady();
  await openWorkspace(user, /权益池/i);
  expect(document.querySelector(".nt-credential-pool-header")).toBeNull();
  expect(screen.queryByRole("combobox", { name: "权益池排序" })).not.toBeInTheDocument();
  expect(screen.getByRole("tablist", { name: "权益池列表" })).toBeVisible();
  const poolSearch = screen.getByRole("searchbox", { name: "搜索凭据" });
  await user.type(poolSearch, "premium");
  expect(poolSearch).toHaveValue("premium");
  await user.click(screen.getByRole("button", { name: "清除搜索" }));
  expect(poolSearch).toHaveValue("");

  await openWorkspace(user, /模型池/i);
  expect(screen.getByRole("heading", { name: "模型池", level: 1 })).toBeVisible();
  expect(document.querySelector(".nt-credential-pool-header")).toBeNull();
  const modelSearch = screen.getByRole("searchbox", { name: "搜索模型" });
  expect(modelSearch.closest(".nt-titlebar")).toBeNull();
  expect(modelSearch.closest(".nt-mp-toolbar")).not.toBeNull();
  expect(screen.getByRole("button", { name: "添加模型" }).closest(".nt-mp-toolbar")).not.toBeNull();
  expect(modelSearch).toHaveValue("");
  await user.type(modelSearch, "gemini");
  await user.selectOptions(screen.getByRole("combobox", { name: "厂商筛选" }), "all");
  expect(api.commitRouteConfig).not.toHaveBeenCalled();
});
