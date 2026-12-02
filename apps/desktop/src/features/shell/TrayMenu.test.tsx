import { invoke } from "@tauri-apps/api/core";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import TrayMenu from "./TrayMenu";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("shows only the five ordered actions and drives the real command contracts", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd, args) =>
    cmd === "tray_appearance" ? [false, false] : cmd === "tray_startup" ? Boolean(args && "enabled" in args && args.enabled) : undefined);
  const user = userEvent.setup();
  render(<TrayMenu />);
  const rows = Array.from(screen.getByRole("menu").querySelectorAll("button"));
  expect(rows.map(row => row.textContent)).toEqual(["打开", "语言", "设置", "自启动", "退出"]);
  await waitFor(() => expect(rows[3]).toBeEnabled());
  await user.click(rows[3]);
  expect(rows[3]).toHaveAttribute("aria-checked", "true");
  await user.click(rows[1]);
  expect(screen.getByRole("menuitemradio", { name: "简体中文" })).toHaveFocus();
  await user.keyboard("{ArrowDown}{Enter}");
  expect(invoke).toHaveBeenLastCalledWith("tray_action", { action: "english" });
  await user.keyboard("{Escape}");
  for (const [label, action] of [["打开", "open"], ["设置", "settings"], ["退出", "exit"]]) {
    await user.click(screen.getByRole("menuitem", { name: label }));
    expect(invoke).toHaveBeenLastCalledWith("tray_action", { action });
  }
});
