import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import {
  ConsoleTitlebarProvider,
  ConsoleTitlebarSlot,
} from "./ConsoleTitlebarSlots";
import { compareAccessKeys } from "./accessKeyPresentation";
import { fixture, Harness, key } from "./AccessKeysSection.fixtures";
import { renderWithProviders } from "./BrowserConsoleApp.render-fixture";

it("places key status and search in titlebar slots, omits redundant API address button, and restores create focus", async () => {
  const { api } = fixture([key("alpha"), key("beta")]);
  const user = userEvent.setup();
  renderWithProviders(
    <ConsoleTitlebarProvider>
      <header aria-label="Key page header">
        <ConsoleTitlebarSlot slot="leading" />
        <ConsoleTitlebarSlot slot="search" />
      </header>
      <Harness api={api} />
    </ConsoleTitlebarProvider>,
  );
  await screen.findByText("alpha");
  const header = within(screen.getByRole("banner", { name: "Key page header" }));
  expect(screen.queryByText("生效密钥")).not.toBeInTheDocument();
  expect(screen.queryByText("Base URL")).not.toBeInTheDocument();
  expect(
    header.queryByRole("button", { name: "接入地址" }),
  ).not.toBeInTheDocument();
  expect(
    header.getByRole("radiogroup", { name: "密钥状态" }),
  ).toBeVisible();
  expect(screen.getByRole("combobox", { name: "密钥排序" })).toBeVisible();
  await user.type(header.getByRole("searchbox", { name: "搜索密钥" }), "beta");
  expect(screen.queryByText("alpha")).not.toBeInTheDocument();
  expect(screen.getByText("beta")).toBeVisible();
  await user.click(header.getByRole("button", { name: "清除密钥搜索" }));
  expect(screen.getByText("alpha")).toBeVisible();
  const create = screen.getByRole("button", { name: "新建密钥" });
  await user.click(create);
  expect(screen.getByRole("dialog")).toBeVisible();
  await user.keyboard("{Escape}");
  expect(create).toHaveFocus();
});

it("sorts active keys first by default and supports creation time or name ordering without mutating source", () => {
  const keys = [
    key("revoked-new", {
      revokedAt: "2026-03-01T00:00:00Z",
      createdAt: "2026-03-01T00:00:00Z",
    }),
    key("beta", { createdAt: "2026-01-01T00:00:00Z" }),
    key("alpha", { createdAt: "2026-02-01T00:00:00Z" }),
  ];
  expect(
    [...keys].sort((a, b) => compareAccessKeys(a, b, "active-first")).map((k) => k.displayName),
  ).toEqual(["alpha", "beta", "revoked-new"]);
  expect(
    [...keys].sort((a, b) => compareAccessKeys(a, b, "newest"))[0].displayName,
  ).toBe("revoked-new");
  expect(
    [...keys].sort((a, b) => compareAccessKeys(a, b, "oldest"))[0].displayName,
  ).toBe("beta");
  expect(
    [...keys].sort((a, b) => compareAccessKeys(a, b, "name"))[0].displayName,
  ).toBe("alpha");
  expect(
    [...keys].sort((a, b) => compareAccessKeys(a, b, "name-desc"))[0].displayName,
  ).toBe("revoked-new");
  expect(keys[0].displayName).toBe("revoked-new");
});

it("filters derived key status via segmented pills without changing key lifecycle", async () => {
  const { api } = fixture([
    key("enabled"),
    key("disabled", { status: "disabled" }),
    key("expired", { expiresAt: "2020-01-01T00:00:00Z" }),
  ]);
  const user = userEvent.setup();
  renderWithProviders(<Harness api={api} />);
  await screen.findByText("enabled");
  await user.click(screen.getByRole("radio", { name: /^已过期/ }));
  expect(screen.getByText("expired")).toBeVisible();
  expect(screen.queryByText("enabled")).not.toBeInTheDocument();
  expect(screen.queryByText("disabled")).not.toBeInTheDocument();
  expect(api.setAccessKeyEnabled).not.toHaveBeenCalled();
});
