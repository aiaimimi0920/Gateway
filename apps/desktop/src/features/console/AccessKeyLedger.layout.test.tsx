import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { KEY_BASE_ROW_HEIGHT, KEY_TABLE_HEADER_HEIGHT } from "./AccessKeyLedger";
import { BrowserConsoleApp } from "./BrowserConsoleApp";
import { createConsoleApi } from "./BrowserConsoleApp.api-fixture";
import { fixture, Harness, key } from "./AccessKeysSection.fixtures";
import {
  openWorkspace,
  renderWithProviders,
  waitForConsoleReady,
} from "./BrowserConsoleApp.render-fixture";
import { formatRecentKeyUse } from "./accessWorkspaceFormatting";

it("renders single-line rows with progressive hover disclosure, selection column, and top-right pagination", async () => {
  const user = userEvent.setup();
  const { api, catalog } = fixture([
    key("codex", {
      ownerId: "hidden-owner",
      lastUsedAt: "2026-10-24T00:14:49",
    }),
  ]);
  catalog.cashQuotaSupported = true;
  renderWithProviders(<Harness api={api} />);
  const name = await screen.findByText("codex");
  const row = within(name.closest("tr")!);
  expect(
    screen.getAllByRole("columnheader").map((node) => node.textContent?.trim()),
  ).toEqual(["", "密钥", "权益组", "剩余额度", "最近使用", "状态", "操作"]);

  const address = screen.getByText(window.location.origin, { exact: true });
  expect(address).toBeVisible();
  const addressCapsule = within(address.parentElement!);
  await user.click(addressCapsule.getByRole("button", { name: "复制" }));
  expect(await navigator.clipboard.readText()).toBe(window.location.origin);
  expect(
    screen.getByRole("navigation", { name: "密钥分页" }),
  ).toBeVisible();

  const cells = row.getAllByRole("cell");
  expect(cells[1]).toHaveTextContent("codex");
  expect(screen.queryByText("hidden-owner")).not.toBeInTheDocument();
  expect(within(cells[1]).getByRole("button", { name: "复制 Key" })).toBeVisible();
  expect(cells[4]).toHaveTextContent("10/24 00:14");
  expect(cells[4]).not.toHaveTextContent("有效期：");

  await user.hover(name);
  const keyTip = await screen.findByRole("tooltip");
  expect(keyTip).toHaveTextContent("sk-gw••••••");
  await user.keyboard("{Escape}");

  expect(within(cells[6]).getByRole("button", { name: "编辑" })).toBeVisible();
  expect(within(cells[6]).getByRole("button", { name: "停用" })).toBeVisible();
  expect(row.queryByRole("button", { name: "删除" })).not.toBeInTheDocument();
  await user.click(row.getByRole("button", { name: "更多操作" }));
  for (const label of ["轮转", "账单", "删除"]) {
    expect(screen.getByRole("menuitem", { name: label })).toBeVisible();
  }
  await user.keyboard("{Escape}");
  expect(row.getByRole("button", { name: "更多操作" })).toHaveFocus();
});

it("remeasures the ledger when clearing a search that hid the table", async () => {
  let visibleRows = 8;
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(
    function (this: HTMLElement) {
      return this.classList.contains("nt-key-ledger-scroll")
        ? KEY_TABLE_HEADER_HEIGHT + visibleRows * KEY_BASE_ROW_HEIGHT
        : 0;
    },
  );
  const { api } = fixture(Array.from({ length: 25 }, (_, i) => key(`key-${i}`)));
  const user = userEvent.setup();
  renderWithProviders(<Harness api={api} />);
  const table = await screen.findByRole("table", { name: "API Key 列表" });
  expect(within(table).getAllByRole("row")).toHaveLength(1 + visibleRows);

  const search = screen.getByRole("searchbox", { name: "搜索密钥" });
  await user.type(search, "no-matching-key");
  expect(screen.queryByRole("table", { name: "API Key 列表" })).not.toBeInTheDocument();

  visibleRows = 11;
  await user.clear(search);
  const restoredTable = screen.getByRole("table", { name: "API Key 列表" });
  expect(restoredTable).not.toBe(table);
  expect(within(restoredTable).getAllByRole("row")).toHaveLength(1 + visibleRows);
});

it("hides local attribution inputs while retaining local creation defaults", async () => {
  const { api } = fixture();
  const user = userEvent.setup();
  renderWithProviders(<Harness api={api} />);
  await screen.findByText("暂无 API Key");
  await user.click(screen.getByRole("button", { name: "新建密钥" }));
  const dialog = within(screen.getByRole("dialog"));
  for (const name of ["归属类型", "归属 ID", "项目 ID", "租户 ID", "密钥前缀"]) {
    expect(dialog.queryByRole("textbox", { name })).not.toBeInTheDocument();
  }
  expect(dialog.queryByText("高级设置")).not.toBeInTheDocument();
});

it("formats activity in local month/day hour:minute and handles invalid dates", () => {
  expect(formatRecentKeyUse("2026-01-02T03:04:59")).toBe("01/02 03:04");
  expect(formatRecentKeyUse("invalid")).toBe("—");
});

it("renders status and search in the unified 44px titlebar and stage bar below without nested scrollbars", async () => {
  window.localStorage.clear();
  const api = createConsoleApi();
  const user = userEvent.setup();
  renderWithProviders(<BrowserConsoleApp consoleApi={api} />);
  await waitForConsoleReady();
  await openWorkspace(user, /密钥/i);

  const search = await screen.findByRole("searchbox", { name: "搜索密钥" });
  const statusGroup = screen.getByRole("radiogroup", { name: "密钥状态" });
  const sortSelect = screen.getByRole("combobox", { name: "密钥排序" });
  const createButton = screen.getByRole("button", { name: "新建密钥" });
  expect(screen.queryByRole("button", { name: "接入地址" })).not.toBeInTheDocument();
  expect(document.querySelector(".nt-key-pool-header")).toBeNull();

  for (const control of [search, statusGroup]) {
    expect(control.closest(".nt-titlebar")).not.toBeNull();
  }
  for (const control of [sortSelect, createButton]) {
    expect(control.closest(".nt-titlebar")).toBeNull();
    expect(control).toHaveClass("n-compact");
  }

  const keyStyles = readFileSync(
    resolve(process.cwd(), "src/styles/access-keys.css"),
    "utf8",
  );
  expect(keyStyles).toMatch(/\.nt-key-ledger-scroll\s*\{[^}]*overflow: hidden;/);
  expect(keyStyles).toMatch(
    /\.nt-stage--console:has\(> \.nt-access-workspace\):not\(:has\(\.nt-access-advanced\[open\]\)\)\s*\{[^}]*overflow: hidden;/,
  );
});
