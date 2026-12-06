import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { NeuroProvider } from "@neuro/ui";
import { createAccountGroupDraftRow, type AccountGroupDraftRow } from "./accountGroupDraft";
import type { RouteAccountCatalog } from "./accountCatalogTypes";
import { CredentialGroupsWorkspace, type CredentialGroupsWorkspaceProps } from "./CredentialGroupsWorkspace";

function catalogFixture(): RouteAccountCatalog {
  return {
    groups: [],
    ungroupedCount: 0,
    providerBuckets: [],
    accounts: [
      {
        id: "acct-1",
        displayName: "Account One",
        vendorKey: "openai",
        vendorName: "OpenAI",
        providerId: "managed-openai",
        providerLabel: "Managed OpenAI",
        providerPreset: "openai",
        baseUrl: null,
        hostLabel: null,
        mode: "credential",
        enabled: true,
        supportedModels: ["gpt-5", "claude-opus-4-1"],
        groupIds: ["premium"],
        groupNames: ["Premium"],
      },
      {
        id: "acct-2",
        displayName: "Account Two",
        vendorKey: "openai",
        vendorName: "OpenAI",
        providerId: "managed-openai",
        providerLabel: "Managed OpenAI",
        providerPreset: "openai",
        baseUrl: null,
        hostLabel: null,
        mode: "credential",
        enabled: true,
        supportedModels: ["claude-opus-4-1"],
        groupIds: [],
        groupNames: [],
      },
    ],
  };
}

function buildProps(overrides: Partial<CredentialGroupsWorkspaceProps> = {}): CredentialGroupsWorkspaceProps {
  const draft: AccountGroupDraftRow = {
    ...createAccountGroupDraftRow({
      groupId: "premium",
      name: "Premium",
      billingMultiplier: "1.5",
      enabled: true,
      providerCredentialIds: ["acct-1"],
    }),
    id: "row-premium",
  };
  return {
    t: (_zh, en) => en,
    editorLocked: false,
    groups: [],
    selectedGroupRowId: "row-premium",
    selectedGroup: draft,
    selectedGroupIdInvalid: false,
    selectedGroupBillingInvalid: false,
    selectedGroupMembers: [],
    memberCandidates: [],
    memberQuery: "",
    memberMode: "all",
    draftRows: [draft],
    accountCatalog: catalogFixture(),
    onSelectGroup: vi.fn(),
    onAddGroup: vi.fn(),
    onCreatePoolInline: vi.fn(),
    onUpdateField: vi.fn(),
    onToggleEnabled: vi.fn(),
    onRemoveGroup: vi.fn(),
    onMemberQueryChange: vi.fn(),
    onMemberModeChange: vi.fn(),
    onToggleMember: vi.fn(),
    onToggleWholePool: vi.fn(),
    onToggleSingleAccount: vi.fn(),
    onTogglePoolEnabledInGroup: vi.fn(),
    onRemovePoolFromGroup: vi.fn(),
    onToggleAccountEnabledInGroup: vi.fn(),
    onRemoveAccountFromGroup: vi.fn(),
    onToggleModelEnabledInGroup: vi.fn(),
    onUpdateModelRuleInGroup: vi.fn(),
    onUpdatePreModelMappingInGroup: vi.fn(),
    ...overrides,
  };
}

describe("CredentialGroupsWorkspace V10 actions", () => {
  it("supports double-click tab rename and inline new-pool Escape/Enter lifecycle", async () => {
    const user = userEvent.setup();
    const onCreatePoolInline = vi.fn(() => "row-new");
    const props = buildProps({ onCreatePoolInline });
    render(<NeuroProvider><CredentialGroupsWorkspace {...props} /></NeuroProvider>);

    const tab = screen.getByRole("tab", { name: /Premium/ });
    await user.dblClick(tab);
    const renameInput = screen.getByRole("textbox", { name: "Edit entitlement pool name" });
    expect(renameInput).toHaveFocus();
    await user.clear(renameInput);
    await user.type(renameInput, "VIP Pool{Enter}");
    expect(props.onUpdateField).toHaveBeenCalledWith("row-premium", "name", "VIP Pool");

    await user.click(screen.getByRole("button", { name: "New" }));
    expect(onCreatePoolInline).not.toHaveBeenCalled();
    const cancelInput = screen.getByRole("textbox", { name: "Edit entitlement pool name" });
    await user.keyboard("{Escape}");
    expect(cancelInput).not.toBeInTheDocument();
    expect(onCreatePoolInline).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "New" }));
    const confirmInput = screen.getByRole("textbox", { name: "Edit entitlement pool name" });
    await user.clear(confirmInput);
    await user.type(confirmInput, "Team Pool{Enter}");
    expect(onCreatePoolInline).toHaveBeenCalledWith("Team Pool");
  });

  it("requires Enter + secondary dialog confirmation before changing billing multiplier", async () => {
    const user = userEvent.setup();
    const props = buildProps();
    render(<NeuroProvider><CredentialGroupsWorkspace {...props} /></NeuroProvider>);

    await user.click(screen.getByRole("button", { name: "Billing multiplier 1.5x" }));
    const input = screen.getByRole("textbox", { name: "Billing multiplier" });
    await user.clear(input);
    await user.type(input, "2.4{Escape}");
    expect(props.onUpdateField).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Billing multiplier 1.5x" }));
    const input2 = screen.getByRole("textbox", { name: "Billing multiplier" });
    fireEvent.change(input2, { target: { value: "2.4" } });
    fireEvent.keyDown(input2, { key: "Enter" });

    const confirm = await screen.findByRole("alertdialog", { name: "Change multiplier" });
    expect(confirm).toHaveTextContent("1.5× → 2.4×");
    expect(props.onUpdateField).not.toHaveBeenCalled();
    const saveBtn = within(confirm).getByRole("button", { name: "Save" });
    expect(saveBtn).toHaveClass("n-button--primary");
    expect(saveBtn).not.toHaveClass("n-button--danger");
    await user.click(saveBtn);
    expect(props.onUpdateField).toHaveBeenCalledTimes(1);
    expect(props.onUpdateField).toHaveBeenCalledWith("row-premium", "billingMultiplier", "2.4");
  });

  it("wires dual-granularity add dialog and 2-level pool/account switches and removals", async () => {
    const user = userEvent.setup();
    const props = buildProps();
    render(<NeuroProvider><CredentialGroupsWorkspace {...props} /></NeuroProvider>);

    await user.click(screen.getByRole("button", { name: "Add" }));
    const dialog = screen.getByRole("dialog", { name: "Add credentials" });
    await user.click(within(dialog).getByRole("button", { name: "Pool" }));
    expect(props.onToggleWholePool).toHaveBeenCalledWith(
      "row-premium",
      ["managed-openai"],
      ["acct-1", "acct-2"],
    );
    await user.click(within(dialog).getByRole("button", { name: /Managed OpenAI/ }));
    const checkboxes = within(dialog).getAllByRole("checkbox");
    await user.click(checkboxes[1]!);
    expect(props.onToggleSingleAccount).toHaveBeenCalledWith(
      "row-premium",
      ["managed-openai"],
      ["acct-1", "acct-2"],
      "acct-2",
    );
    await user.click(within(dialog).getByRole("button", { name: "Done" }));

    const table = within(screen.getByRole("table", { name: "Credentials" }));
    await user.click(table.getByRole("switch", { name: "Managed OpenAI enabled" }));
    expect(props.onTogglePoolEnabledInGroup).toHaveBeenCalledWith(
      "row-premium",
      ["managed-openai"],
      false,
    );
    await user.click(table.getByRole("button", { name: "Remove Managed OpenAI" }));
    expect(props.onRemovePoolFromGroup).toHaveBeenCalledWith(
      "row-premium",
      ["managed-openai"],
      ["acct-1", "acct-2"],
    );

    await user.click(table.getByRole("switch", { name: "Account One enabled" }));
    expect(props.onToggleAccountEnabledInGroup).toHaveBeenCalledWith("row-premium", "acct-1", false);
    await user.click(table.getByRole("button", { name: "Remove Account One" }));
    expect(props.onRemoveAccountFromGroup).toHaveBeenCalledWith(
      "row-premium",
      ["managed-openai"],
      ["acct-1", "acct-2"],
      "acct-1",
    );
  });

  it("wires model-level switch and per-model advanced pool/account rules", async () => {
    const user = userEvent.setup();
    const draftWithOverride: AccountGroupDraftRow = {
      ...createAccountGroupDraftRow({
        groupId: "premium",
        name: "Premium",
        billingMultiplier: "1.5",
        enabled: true,
        providerIds: ["managed-openai"],
        modelRules: {
          "claude-opus-4-1": {
            disabledProviderIds: [],
            disabledCredentialIds: ["acct-2"],
          },
        },
      }),
      id: "row-premium",
    };
    const props = buildProps({ draftRows: [draftWithOverride] });
    render(<NeuroProvider><CredentialGroupsWorkspace {...props} /></NeuroProvider>);

    await user.click(screen.getByRole("button", { name: /^Models/ }));
    const table = within(screen.getByRole("table", { name: "Available models" }));
    await user.click(table.getByRole("switch", { name: "claude-opus-4-1 enabled" }));
    expect(props.onToggleModelEnabledInGroup).toHaveBeenCalledWith(
      "row-premium",
      "claude-opus-4-1",
      false,
    );

    await user.click(table.getByRole("button", { name: "claude-opus-4-1 filter" }));
    const advDialog = screen.getByRole("dialog", { name: /claude-opus-4-1/ });
    await user.click(within(advDialog).getByRole("switch", { name: "Managed OpenAI model enabled" }));
    expect(props.onUpdateModelRuleInGroup).toHaveBeenCalledWith("row-premium", "claude-opus-4-1", {
      toggleProviderIds: ["managed-openai"],
    });
    await user.click(within(advDialog).getByRole("switch", { name: "Account One model enabled" }));
    expect(props.onUpdateModelRuleInGroup).toHaveBeenCalledWith("row-premium", "claude-opus-4-1", {
      toggleAccountId: "acct-1",
    });
    await user.click(within(advDialog).getByRole("button", { name: "Reset" }));
    expect(props.onUpdateModelRuleInGroup).toHaveBeenCalledWith("row-premium", "claude-opus-4-1", {
      reset: true,
    });
  });

  it("opens floating pre-model mapping dialog in Models view and separates Save from Enable", async () => {
    const user = userEvent.setup();
    const props = buildProps({ modelPoolOptions: ["gpt-6.1-sol"] });
    render(<NeuroProvider><CredentialGroupsWorkspace {...props} /></NeuroProvider>);

    expect(screen.queryByRole("button", { name: /Pre-model mapping/i })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /^Models/ }));
    expect(screen.getByRole("table", { name: "Available models" })).toBeVisible();

    await user.click(screen.getByRole("button", { name: /Pre-model mapping/i }));
    const dialog = screen.getByRole("dialog", { name: /^Pre-model mapping$/i });
    expect(screen.getByRole("table", { name: "Available models", hidden: true })).toBeInTheDocument();

    await user.type(within(dialog).getByRole("textbox", { name: "Source model 1" }), "gpt-4o-mini");
    fireEvent.mouseDown(within(dialog).getByRole("button", { name: "Expand target models 1" }));
    const portalListbox = screen.getByRole("listbox", { name: "Expand target models 1" });
    expect(portalListbox.parentElement).toBe(dialog);

    // Must remain inside Radix Dialog's RemoveScroll shard so wheel + scrollbar drag work natively.
    const wheelEvent = new WheelEvent("wheel", { bubbles: true, cancelable: true, deltaY: 120 });
    portalListbox.dispatchEvent(wheelEvent);
    expect(wheelEvent.defaultPrevented).toBe(false);

    // Dragging the listbox scrollbar thumb (pointerDown on listbox + input blur) must not close it.
    fireEvent.pointerDown(portalListbox);
    fireEvent.blur(within(dialog).getByRole("textbox", { name: "Target model 1" }));
    expect(screen.getByRole("listbox", { name: "Expand target models 1" })).toBeVisible();

    await user.click(within(portalListbox).getByRole("option", { name: "gpt-6.1-sol" }));

    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(props.onUpdatePreModelMappingInGroup).toHaveBeenCalledWith("row-premium", {
      mappings: { "gpt-4o-mini": "gpt-6.1-sol" },
    });

    await user.click(within(dialog).getByRole("switch", { name: "Enable pre-model mapping" }));
    expect(props.onUpdatePreModelMappingInGroup).toHaveBeenCalledWith("row-premium", {
      mappings: { "gpt-4o-mini": "gpt-6.1-sol" },
      enabled: true,
    });

    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    expect(screen.getByRole("table", { name: "Available models" })).toBeVisible();
  });

  it("promotes inline new-pool input into slot 4 when 4+ pools exist so total pills never exceed 4", async () => {
    const user = userEvent.setup();
    const draftRows = Array.from({ length: 5 }, (_, i) => ({
      ...createAccountGroupDraftRow({
        groupId: i === 0 ? "default" : `pool-${i}`,
        name: i === 0 ? "default" : `Pool ${i}`,
        billingMultiplier: "1",
        enabled: true,
      }),
      id: `row-${i}`,
    }));
    const props = buildProps({ draftRows, selectedGroupRowId: "row-0" });
    const { container } = render(<NeuroProvider><CredentialGroupsWorkspace {...props} /></NeuroProvider>);

    expect(container.querySelectorAll(".nt-ep-slot-pill")).toHaveLength(4);
    await user.click(screen.getByRole("button", { name: "New" }));
    expect(screen.getByRole("textbox", { name: "Edit entitlement pool name" })).toHaveFocus();
    expect(container.querySelectorAll(".nt-ep-slot-pill")).toHaveLength(4);
    expect(within(screen.getByRole("tablist", { name: "Entitlement pools" })).getAllByRole("tab")).toHaveLength(3);
  });
});
