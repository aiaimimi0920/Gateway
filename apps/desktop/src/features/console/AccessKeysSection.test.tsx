import {
  act,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ConsoleAccessKey } from "../../api/contracts";
import { consoleAccessCatalogSchema } from "../../api/schemas/access";
import { accessKeyStatus, newAccessKeyDraft } from "./accessKeyPresentation";
import {
  deferred,
  renderWithProviders,
} from "./BrowserConsoleApp.render-fixture";
import {
  fixture,
  Harness,
  key,
  openCreate,
} from "./AccessKeysSection.fixtures";

describe("API Key manager", () => {
  beforeEach(() => window.localStorage.clear());

  it("requires a group, supports multiple inline groups and disables unavailable groups", async () => {
    const { api } = fixture();
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    await screen.findByText("暂无 API Key");
    await user.click(screen.getByRole("button", { name: "新建密钥" }));
    const dialog = screen.getByRole("dialog");
    await user.type(
      within(dialog).getByRole("textbox", { name: "名称" }),
      "multi-group",
    );
    const create = within(dialog).getByRole("button", { name: "创建" });
    expect(create).toBeDisabled();
    expect(
      within(dialog).getByRole("checkbox", { name: /停用组/ }),
    ).toBeDisabled();
    await user.click(within(dialog).getByRole("checkbox", { name: /基础组/ }));
    await user.click(within(dialog).getByRole("checkbox", { name: /高级组/ }));
    await user.click(create);
    await screen.findByRole("dialog", { name: "API Key 已生成" });
    expect(api.createAccessKey).toHaveBeenCalledWith(
      "management-fixture",
      expect.objectContaining({
        metadata: { accountGroupIds: ["group-a", "group-b"] },
      }),
    );
    await user.click(screen.getByRole("button", { name: "完成" }));
    expect(screen.getByText("基础组 · 高级组")).toBeInTheDocument();
  });

  it("edits a legacy key without losing other restrictions and restores focus", async () => {
    const { api } = fixture([
      key("old", { metadata: { models: ["model-a"], scope: ["relay"] } }),
    ]);
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    await screen.findByText("未绑定");
    const trigger = screen.getByRole("button", { name: "编辑" });
    await user.click(trigger);
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByRole("button", { name: "保存" })).toBeDisabled();
    await user.click(within(dialog).getByRole("checkbox", { name: /高级组/ }));
    vi.mocked(api.updateAccessKey!).mockRejectedValueOnce(
      new Error("save rejected"),
    );
    await user.click(within(dialog).getByRole("button", { name: "保存" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent(
      "save rejected",
    );
    expect(
      within(dialog).getByRole("checkbox", { name: /高级组/ }),
    ).toBeChecked();
    await user.click(within(dialog).getByRole("button", { name: "保存" }));
    await waitFor(() =>
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument(),
    );
    expect(api.updateAccessKey).toHaveBeenLastCalledWith(
      "management-fixture",
      "old",
      expect.objectContaining({
        metadata: {
          models: ["model-a"],
          scope: ["relay"],
          accountGroupIds: ["group-b"],
        },
      }),
    );
    expect(trigger).toHaveFocus();
    expect(screen.getByText("高级组")).toBeInTheDocument();
  });

  it("creates with local defaults, copies the key and does not persist plaintext in the browser", async () => {
    const { api } = fixture();
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    expect(await screen.findByText("暂无 API Key")).toBeInTheDocument();
    expect(screen.queryByText(/运营侧签发/)).not.toBeInTheDocument();
    const dialog = await openCreate(user);
    await user.type(
      within(dialog).getByRole("textbox", { name: "名称" }),
      "我的客户端",
    );
    await user.click(
      within(dialog).getByRole("button", { name: "创建" }),
    );
    const result = await screen.findByRole("dialog", {
      name: "API Key 已生成",
    });
    expect(api.createAccessKey).toHaveBeenCalledWith(
      "management-fixture",
      expect.objectContaining({
        displayName: "我的客户端",
        ownerId: "local",
        resolvedProjectId: "local",
        resolvedTenantId: "local",
        keyKind: "normal",
        expiresAt: null,
        publicKeyPrefix: "sk-gw",
      }),
    );
    expect(
      within(result).getByRole("textbox", { name: "API Key" }),
    ).toHaveValue("sk-gw-fixture-secret");
    expect(
      within(result).getByRole("textbox", { name: "API Key" }),
    ).toHaveFocus();
    expect(
      within(result).getByRole("textbox", { name: "API Base URL" }),
    ).toHaveValue("https://gateway.test");
    await user.click(
      within(result).getByRole("button", { name: "复制 API 地址" }),
    );
    expect(await navigator.clipboard.readText()).toBe("https://gateway.test");
    await user.click(
      within(result).getByRole("button", { name: "复制 API Key" }),
    );
    expect(await navigator.clipboard.readText()).toBe("sk-gw-fixture-secret");
    await user.keyboard("{Escape}");
    await waitFor(() =>
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument(),
    );
    expect(
      screen.queryByDisplayValue("sk-gw-fixture-secret"),
    ).not.toBeInTheDocument();
    expect(JSON.stringify(window.localStorage)).not.toContain(
      "sk-gw-fixture-secret",
    );
    expect(screen.getByText("我的客户端")).toBeInTheDocument();
  });

  it("keeps server identity fields explicit and retains form input after failure", async () => {
    const { api } = fixture([], "server");
    vi.mocked(api.createAccessKey!).mockRejectedValue(
      new Error("creation rejected"),
    );
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    const dialog = await openCreate(user);
    expect(
      within(dialog).queryByRole("textbox", { name: "密钥前缀" }),
    ).not.toBeInTheDocument();
    expect(
      within(dialog).queryByText("归属与高级设置"),
    ).not.toBeInTheDocument();
    await user.type(
      within(dialog).getByRole("textbox", { name: "名称" }),
      "server-key",
    );
    expect(
      within(dialog).getByRole("button", { name: "创建" }),
    ).toBeDisabled();
    for (const label of ["归属 ID", "项目 ID", "租户 ID"])
      await user.type(
        within(dialog).getByRole("textbox", { name: label }),
        "real-id",
      );
    await user.click(within(dialog).getByRole("radio", { name: "30 天" }));
    await user.click(
      within(dialog).getByRole("button", { name: "创建" }),
    );
    expect(await within(dialog).findByRole("alert")).toHaveTextContent(
      "creation rejected",
    );
    expect(within(dialog).getByRole("textbox", { name: "名称" })).toHaveValue(
      "server-key",
    );
    const input = vi.mocked(api.createAccessKey!).mock.calls[0][1];
    expect(Date.parse(input.expiresAt!)).toBeGreaterThan(Date.now());
    await user.keyboard("{Escape}");
    await waitFor(() =>
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument(),
    );
    expect(screen.getByRole("button", { name: "新建密钥" })).toHaveFocus();
  });

  it("keeps all key states visible and requires confirmation before disabling", async () => {
    const { api } = fixture([
      key("active-key"),
      key("expired-key", { expiresAt: "2000-01-01T00:00:00Z" }),
      key("revoked-key", { revokedAt: "2026-01-01T00:00:00Z" }),
    ]);
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    await screen.findByText("active-key");
    const activeRow = within(screen.getByText("active-key").closest("tr")!);
    const expiredRow = within(screen.getByText("expired-key").closest("tr")!);
    const revokedRow = within(screen.getByText("revoked-key").closest("tr")!);
    expect(expiredRow.getByRole("button", { name: "启用" })).toBeDisabled();
    expect(revokedRow.getByRole("button", { name: "删除" })).toBeVisible();
    expect(revokedRow.getByRole("button", { name: "编辑" })).toBeDisabled();

    await user.click(activeRow.getByRole("button", { name: "停用" }));
    expect(api.setAccessKeyEnabled).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "取消" }));
    await user.click(activeRow.getByRole("button", { name: "停用" }));
    await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "停用" }));
    await waitFor(() =>
      expect(api.setAccessKeyEnabled).toHaveBeenCalledWith(
        "management-fixture",
        "active-key",
        false,
      ),
    );
    expect(await activeRow.findByText("停用")).toBeInTheDocument();
    expect(activeRow.getByRole("button", { name: "启用" })).toBeEnabled();
  });

  it("paginates with top-right page-jump bar and searches across all pages", async () => {
    const { api } = fixture(
      Array.from({ length: 25 }, (_, index) => key(`key-${index}`)),
    );
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    await screen.findByText("key-0");
    expect(screen.getAllByRole("row")).toHaveLength(16);
    await user.click(screen.getByRole("button", { name: "下一页" }));
    expect(screen.getAllByRole("row")).toHaveLength(11);
    await user.type(
      screen.getByRole("searchbox", { name: "搜索密钥" }),
      "key-0",
    );
    expect(screen.getByText("key-0")).toBeInTheDocument();
    expect(screen.getAllByRole("row")).toHaveLength(2);
  });

  it("supports one-click invalid selection, batch delete with active-key guard, and batch editing", async () => {
    const { api } = fixture([
      key("live-1", { metadata: { accountGroupIds: ["group-a"], models: ["m1"] } }),
      key("live-2", { metadata: null }),
      key("exp-1", { expiresAt: "2020-01-01T00:00:00Z" }),
      key("rev-1", { revokedAt: "2026-01-01T00:00:00Z" }),
    ]);
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    await screen.findByText("live-1");

    // One-click select all invalid (expired + revoked), plus accidentally check live-1.
    await user.click(
      screen.getByRole("button", { name: "选中失效 · 2" }),
    );
    await user.click(
      screen.getByRole("checkbox", { name: "选择密钥 live-1" }),
    );
    const batchBar = within(screen.getByRole("region", { name: "批量密钥操作" }));
    await user.click(
      batchBar.getByRole("button", { name: "删除" }),
    );
    const deleteDialog = screen.getByRole("dialog", {
      name: "批量删除 API Key（3 个）",
    });
    expect(deleteDialog).toHaveTextContent("包含 1 个正在生效中的密钥");
    await user.click(
      within(deleteDialog).getByRole("button", {
        name: "剔除生效与停用项，仅保留 2 个已失效密钥",
      }),
    );
    await user.click(
      within(screen.getByRole("dialog", { name: "批量删除 API Key（2 个）" })).getByRole("button", { name: "删除" }),
    );
    await waitFor(() =>
      expect(screen.queryByText("exp-1")).not.toBeInTheDocument(),
    );
    expect(screen.queryByText("rev-1")).not.toBeInTheDocument();
    expect(screen.getByText("live-1")).toBeVisible();

    // Batch edit remaining two active keys while preserving live-1's model restriction.
    await user.click(
      screen.getByRole("checkbox", { name: "全选本页密钥" }),
    );
    await user.click(
      within(screen.getByRole("region", { name: "批量密钥操作" })).getByRole("button", { name: "编辑" }),
    );
    const editDialog = screen.getByRole("dialog", {
      name: "批量编辑密钥（2 个）",
    });
    await user.click(
      within(editDialog).getByRole("radio", { name: "统一替换" }),
    );
    await user.click(
      within(editDialog).getByRole("checkbox", { name: /高级组/ }),
    );
    vi.mocked(api.patchAccessKey!).mockResolvedValueOnce({ success: true })
      .mockRejectedValueOnce(new Error("fixture write failed"));
    await user.click(
      within(editDialog).getByRole("button", { name: "保存" }),
    );
    await waitFor(() =>
      expect(api.patchAccessKey).toHaveBeenCalledTimes(2),
    );
    expect(api.patchAccessKey).toHaveBeenCalledWith(
      "management-fixture",
      "live-1",
      { groups: { mode: "replace", ids: ["group-b"] } },
    );
    expect(await within(editDialog).findByText(/已完成 1\/2，失败项 .*fixture write failed/)).toBeVisible();
  });

  it("adds only filtered keys to the selection, including matches beyond the current page", async () => {
    const { api } = fixture([key("outside"), ...Array.from({ length: 20 }, (_, i) => key(`matched-${i}`))]);
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    const search = await screen.findByRole("searchbox", { name: "搜索密钥" });
    await user.type(search, "matched");
    expect(screen.getAllByRole("row")).toHaveLength(16);
    await user.click(screen.getByRole("checkbox", { name: "全选本页密钥" }));
    await user.click(screen.getByRole("button", { name: "选中筛选结果 · 20" }));
    expect(screen.getByRole("region", { name: "批量密钥操作" })).toHaveTextContent("已选 20 项");
  });

  it("blocks duplicate submissions and discards a late secret after leaving the workspace", async () => {
    const { api } = fixture();
    const pending = deferred<ConsoleAccessKey>();
    vi.mocked(api.createAccessKey!).mockReturnValue(pending.promise);
    const user = userEvent.setup();
    const view = renderWithProviders(<Harness api={api} />);
    const dialog = await openCreate(user);
    await user.type(
      within(dialog).getByRole("textbox", { name: "名称" }),
      "pending",
    );
    fireEvent.submit(dialog.querySelector("form")!);
    fireEvent.submit(dialog.querySelector("form")!);
    expect(api.createAccessKey).toHaveBeenCalledTimes(1);
    view.unmount();
    await act(async () =>
      pending.resolve(key("late", { token: "must-not-render" })),
    );
    expect(
      screen.queryByDisplayValue("must-not-render"),
    ).not.toBeInTheDocument();
  });

  it("leaves read-only users unable to create keys", async () => {
    const { api } = fixture();
    renderWithProviders(<Harness api={api} locked />);
    await screen.findByText("暂无 API Key");
    expect(screen.getByRole("button", { name: "新建密钥" })).toBeDisabled();
  });

  it("reveals a replacement only after confirmed rotation and preserves keyboard focus", async () => {
    const { api } = fixture([key("rotate-me")]);
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    await screen.findByText("rotate-me");
    await user.click(screen.getByRole("button", { name: "更多操作" }));
    await user.click(screen.getByRole("menuitem", { name: "轮转" }));
    expect(api.rotateAccessKey).not.toHaveBeenCalled();
    await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "轮转" }));
    const result = await screen.findByRole("dialog", {
      name: "API Key 已生成",
    });
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    expect(api.rotateAccessKey).toHaveBeenCalledWith(
      "management-fixture",
      "rotate-me",
    );
    await waitFor(() =>
      expect(
        within(result).getByRole("textbox", { name: "API Key" }),
      ).toHaveFocus(),
    );
    await user.click(within(result).getByRole("button", { name: "完成" }));
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "新建密钥" }),
      ).toHaveFocus(),
    );
  });

  it("does not invent a key when a create response omits plaintext", async () => {
    const { api } = fixture();
    vi.mocked(api.createAccessKey!).mockResolvedValue(key("missing-token"));
    const user = userEvent.setup();
    renderWithProviders(<Harness api={api} />);
    const dialog = await openCreate(user);
    await user.type(
      within(dialog).getByRole("textbox", { name: "名称" }),
      "missing",
    );
    await user.click(
      within(dialog).getByRole("button", { name: "创建" }),
    );
    expect(await within(dialog).findByRole("alert")).toHaveTextContent(
      "未返回明文",
    );
    expect(
      screen.queryByRole("dialog", { name: "API Key 已生成" }),
    ).not.toBeInTheDocument();
  });

  it("accepts legacy catalogs without granting inferred local defaults and preselects default group", () => {
    const parsed = consoleAccessCatalogSchema.parse({});
    expect(parsed.storageMode).toBeUndefined();
    expect(newAccessKeyDraft(parsed).resolvedTenantId).toBe("");
    const withDefault = consoleAccessCatalogSchema.parse({
      storageMode: "local",
      accountGroups: [{ id: "g-def", name: "default", enabled: true, memberCount: 5 }],
    });
    expect(newAccessKeyDraft(withDefault).accountGroupIds).toEqual(["g-def"]);
    expect(
      accessKeyStatus(key("expired", { expiresAt: "2000-01-01T00:00:00Z" })),
    ).toBe("expired");
  });
});
