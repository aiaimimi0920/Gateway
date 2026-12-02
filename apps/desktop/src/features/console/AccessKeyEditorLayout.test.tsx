import { fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { renderWithProviders } from "./BrowserConsoleApp.render-fixture";
import { fixture, Harness, key } from "./AccessKeysSection.fixtures";

describe("streamlined key editor", () => {
  it("hides allowance input when unlimited and mounts typed allowance input with presets when limited", async () => {
    const { api, catalog } = fixture([
      key("codex", { metadata: { accountGroupIds: ["group-a"] } }),
    ]);
    catalog.cashQuotaSupported = true;
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    await screen.findByText("codex");
    await user.click(screen.getByRole("button", { name: "编辑" }));
    const dialog = screen.getByRole("dialog", { name: "编辑 API Key" });
    const view = within(dialog);
    expect(view.getByRole("textbox", { name: "名称" })).toHaveValue("codex");
    expect(view.queryByRole("spinbutton")).not.toBeInTheDocument();

    const save = view.getByRole("button", { name: "保存" });
    for (const [radioLabel, inputLabel] of [
      ["请求次数", "总请求次数"],
      ["Token 总量", "总 Token 额度"],
      ["金额上限", "总花费（USD）"],
    ] as const) {
      await user.click(view.getByRole("radio", { name: radioLabel }));
      const input = view.getByRole("spinbutton", { name: inputLabel });
      expect(input).toBeEnabled();
      expect(save).toBeDisabled();
      expect(input).toHaveAttribute("aria-invalid", "true");
      fireEvent.submit(dialog.querySelector("form")!);
      expect(api.updateAccessKey).not.toHaveBeenCalled();
      await user.type(input, "12");
      expect(save).toBeEnabled();
      expect(input).toHaveAttribute("aria-invalid", "false");
    }

    await user.click(view.getByRole("radio", { name: "不限额" }));
    expect(view.queryByRole("spinbutton")).not.toBeInTheDocument();
    expect(save).toBeEnabled();
  });

  it("validates inline group chips and surfaces server save errors cleanly", async () => {
    const { api } = fixture([
      key("codex", { metadata: { accountGroupIds: ["group-a"] } }),
    ]);
    vi.mocked(api.updateAccessKey!).mockRejectedValue(
      new Error("save rejected"),
    );
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    await screen.findByText("codex");
    await user.click(screen.getByRole("button", { name: "编辑" }));
    const view = within(screen.getByRole("dialog"));
    const save = view.getByRole("button", { name: "保存" });

    await user.click(view.getByRole("checkbox", { name: /基础组/ }));
    expect(save).toBeDisabled();
    await user.click(view.getByRole("checkbox", { name: /高级组/ }));
    expect(save).toBeEnabled();
    await user.click(save);
    expect(await view.findByRole("alert")).toHaveTextContent("save rejected");
    expect(view.getByRole("checkbox", { name: /高级组/ })).toBeChecked();
  });
});
