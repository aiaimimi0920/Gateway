import { fireEvent, render as renderUi, screen, within } from "@testing-library/react";
import { NeuroProvider } from "@neuro/ui";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { AccessKeyConfirmDialog } from "./AccessKeyDialogs";
import { renderWithProviders } from "./BrowserConsoleApp.render-fixture";
import { fixture, Harness, key } from "./AccessKeysSection.fixtures";

describe("streamlined key editor", () => {
  it("maps confirm titles cleanly per locale without mixed-language Rotate密钥", () => {
    const en = (_zh: string, english: string) => english;
    const sample = key("cursor-dev");
    const view = renderUi(
      <NeuroProvider>
        <AccessKeyConfirmDialog
          pending={{ kind: "rotate", key: sample }}
          busy={false}
          error={null}
          onClose={vi.fn()}
          onConfirm={vi.fn()}
          t={en}
        />
      </NeuroProvider>,
    );
    const dialog = screen.getByRole("alertdialog", {
      name: "Rotate access key",
    });
    expect(dialog).not.toHaveTextContent("Rotate密钥");
    expect(within(dialog).getByText("sk-gw…")).toBeInTheDocument();
    expect(
      within(dialog).getByRole("button", { name: "Rotate" }),
    ).toBeEnabled();
    view.unmount();
  });

  it("uses V2 modal widths (440/420/360), 26x24 more button, and 4-button u-btn-52 batch bar", async () => {
    const { api } = fixture([
      key("alpha", { metadata: { accountGroupIds: ["group-a"] } }),
      key("beta", { status: "disabled", metadata: { accountGroupIds: ["group-a"] } }),
    ]);
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    await screen.findByText("alpha");

    const moreBtn = screen.getAllByRole("button", { name: "更多操作" })[0];
    expect(moreBtn).toHaveClass("nt-key-more-btn");
    expect(moreBtn).not.toHaveClass("n-icon-button");

    await user.click(screen.getByRole("checkbox", { name: "选择密钥 alpha" }));
    const batchBar = within(
      screen.getByRole("region", { name: "批量密钥操作" }),
    );
    expect(batchBar.queryByRole("button", { name: /^全选/ })).toBeNull();
    for (const label of ["编辑", "停用", "启用", "删除"]) {
      expect(batchBar.getByRole("button", { name: label })).toHaveClass(
        "u-btn-52",
      );
    }
    expect(batchBar.getByRole("button", { name: "删除" })).toHaveClass(
      "u-row-btn--danger",
    );

    await user.click(batchBar.getByRole("button", { name: "删除" }));
    expect(
      screen.getByRole("dialog", { name: "批量删除 API Key（1 个）" }),
    ).toHaveClass("u-modal--360");
    await user.click(screen.getByRole("button", { name: "取消" }));

    await user.click(batchBar.getByRole("button", { name: "编辑" }));
    expect(
      screen.getByRole("dialog", { name: "批量编辑密钥（1 个）" }),
    ).toHaveClass("u-modal--440");
    await user.click(screen.getByRole("button", { name: "取消" }));

    await user.click(screen.getByRole("button", { name: "新建密钥" }));
    const createDlg = screen.getByRole("dialog", { name: "新建密钥" });
    expect(createDlg).toHaveClass("u-modal--440");
    await user.type(
      within(createDlg).getByRole("textbox", { name: "名称" }),
      "created",
    );
    await user.click(
      within(createDlg).getByRole("checkbox", { name: /基础组/ }),
    );
    await user.click(within(createDlg).getByRole("button", { name: "创建" }));
    const secretDlg = await screen.findByRole("dialog", {
      name: "API Key 已生成",
    });
    expect(secretDlg).toHaveClass("u-modal--420");
  });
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
