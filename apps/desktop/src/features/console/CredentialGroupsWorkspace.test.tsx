import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { NeuroProvider } from "@neuro/ui";
import { CredentialGroupsWorkspace } from "./CredentialGroupsWorkspace";
import { emptyWorkspaceProps, populatedWorkspaceProps, renderWorkspace } from "./CredentialGroupsWorkspace.fixtures";
import { createAccountGroupDraftRow } from "./accountGroupDraft";
import type { RouteAccountCatalog } from "./accountCatalogTypes";

function richCatalog(): RouteAccountCatalog {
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
        supportedModels: ["gpt-5", "gpt-5-mini"],
        groupIds: ["premium"],
        groupNames: ["Premium"],
      },
      {
        id: "acct-2",
        displayName: "Account Two",
        vendorKey: "anthropic",
        vendorName: "Anthropic",
        providerId: "alt-anthropic",
        providerLabel: "Alt Anthropic",
        providerPreset: "anthropic",
        baseUrl: null,
        hostLabel: null,
        mode: "credential",
        enabled: true,
        supportedModels: ["gpt-5", "claude-4.5"],
        groupIds: ["premium"],
        groupNames: ["Premium"],
      },
    ],
  };
}

describe("CredentialGroupsWorkspace V10 directory", () => {
  it("offers inline creation when the workspace is empty", async () => {
    const user = userEvent.setup();
    const onAddGroup = vi.fn();
    renderWorkspace(emptyWorkspaceProps({ onAddGroup }));
    expect(screen.getByText("No entitlement pools")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "+ New" }));
    expect(onAddGroup).toHaveBeenCalledOnce();
  });

  it("disables empty-state creation while locked", () => {
    renderWorkspace(emptyWorkspaceProps({ editorLocked: true }));
    expect(screen.getByRole("button", { name: "+ New" })).toBeDisabled();
  });

  it("renders horizontal pool tabs, concise counts, bare switch and no warning banner when disabled", async () => {
    const user = userEvent.setup();
    renderWorkspace(populatedWorkspaceProps({ notice: <div role="status">Draft notice</div> }));
    const tabs = within(screen.getByRole("tablist", { name: "Entitlement pools" }));
    expect(tabs.getByRole("tab", { name: /Premium/ })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("button", { name: "Billing multiplier 1.5x" })).toBeVisible();
    expect(screen.getByRole("switch", { name: "Premium enabled" })).toBeChecked();
    expect(screen.getByRole("button", { name: "Credentials 1P·1A" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("status")).toHaveTextContent("Draft notice");

    const table = within(screen.getByRole("table", { name: "Credentials" }));
    expect(table.getByText("Managed OpenAI")).toBeVisible();
    await user.click(table.getByRole("button", { name: "Managed OpenAI" }));
    expect(table.getByText("Account One")).toBeVisible();
    expect(table.queryByText("Account Two")).not.toBeInTheDocument();
  });

  it("hides the delete-pool icon button for the default pool and omits warning banners when off", () => {
    const defaultDraft = {
      ...createAccountGroupDraftRow({
        groupId: "default",
        name: "default",
        billingMultiplier: "1",
        enabled: false,
      }),
      id: "row-default",
    };
    renderWorkspace(
      populatedWorkspaceProps({
        draftRows: [defaultDraft],
        selectedGroupRowId: "row-default",
        accountCatalog: richCatalog(),
      }),
    );
    expect(screen.queryByRole("button", { name: /Delete default/i })).not.toBeInTheDocument();
    expect(screen.queryByText(/整体停用|disabled/i)).not.toBeInTheDocument();
  });

  it("locks mutating controls while allowing read-only navigation and inspection", async () => {
    const user = userEvent.setup();
    const props = populatedWorkspaceProps({ editorLocked: true });
    renderWorkspace(props);

    expect(screen.getByRole("button", { name: "New" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Billing multiplier 1.5x" })).toBeDisabled();
    expect(screen.getByRole("switch", { name: "Premium enabled" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Add" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Delete Premium" })).toBeDisabled();

    await user.click(screen.getByRole("button", { name: /^Models/ }));
    expect(screen.getByRole("table", { name: "Available models" })).toBeVisible();
    expect(screen.getByRole("switch", { name: "gpt-5 enabled" })).toBeDisabled();
  });

  it("filters credentials and models via the unified search input and clears cleanly", async () => {
    const user = userEvent.setup();
    const draft = {
      ...createAccountGroupDraftRow({
        groupId: "premium",
        name: "Premium",
        billingMultiplier: "1.5",
        enabled: true,
        providerIds: ["managed-openai", "alt-anthropic"],
      }),
      id: "row-premium",
    };
    renderWorkspace(
      populatedWorkspaceProps({
        draftRows: [draft],
        selectedGroupRowId: "row-premium",
        accountCatalog: richCatalog(),
      }),
    );

    const search = screen.getByRole("searchbox", { name: "Search credentials" });
    await user.type(search, "missing");
    expect(screen.getByText("No matches")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Clear search" }));
    expect(screen.getByText("Managed OpenAI")).toBeVisible();

    await user.click(screen.getByRole("button", { name: /^Models/ }));
    const table = within(screen.getByRole("table", { name: "Available models" }));
    const gptRow = table.getByRole("row", { name: /gpt-5 / });
    expect(gptRow).toHaveTextContent("Managed OpenAI");
    expect(gptRow).toHaveTextContent("Alt Anthropic");
    await user.type(screen.getByRole("searchbox", { name: "Search models" }), "claude");
    expect(table.getByText("claude-4.5")).toBeVisible();
    expect(table.queryByText("gpt-5")).not.toBeInTheDocument();
  });

  it("keeps the top tabs bar overflow-visible so WebView2 never renders a vertical scrollbar beside + New", () => {
    const css = readFileSync(resolve(process.cwd(), "src/features/console/EntitlementPoolWorkspace.css"), "utf8");
    expect(css).toMatch(/\.nt-ep-tabs-bar\s*\{[^}]*overflow:\s*visible;/);
    expect(css).toMatch(/\.nt-ep-tabs-list\s*\{[^}]*overflow-y:\s*hidden;[^}]*scrollbar-width:\s*none;/);
    expect(css).not.toMatch(/\.nt-ep-tab\[aria-selected="true"\]\s*\{[^}]*margin-bottom:\s*-1px;/);
  });

  it("caps visible pool slots at 4, promotes back-ranked pool into slot 4, and searches via +N popover", async () => {
    const user = userEvent.setup();
    const onSelectGroup = vi.fn();
    const draftRows = Array.from({ length: 6 }, (_, i) => ({
      ...createAccountGroupDraftRow({
        groupId: i === 0 ? "default" : `pool-${i}`,
        name: i === 0 ? "default" : `Pool ${i}`,
        billingMultiplier: "1",
        enabled: true,
      }),
      id: `row-${i}`,
    }));
    const view = renderWorkspace(
      populatedWorkspaceProps({
        draftRows,
        selectedGroupRowId: "row-0",
        onSelectGroup,
      }),
    );
    const tabs = within(screen.getByRole("tablist", { name: "Entitlement pools" }));
    expect(tabs.getAllByRole("tab")).toHaveLength(4);
    const moreBtn = screen.getByRole("button", { name: "More pools (+2)" });
    await user.click(moreBtn);
    const popover = screen.getByRole("dialog", { name: "All entitlement pools" });
    await user.type(within(popover).getByRole("searchbox", { name: "Search pools" }), "Pool 5");
    await user.click(within(popover).getByRole("button", { name: /Pool 5/ }));
    expect(onSelectGroup).toHaveBeenCalledWith("row-5");

    view.rerender(
      <NeuroProvider>
        <CredentialGroupsWorkspace
          {...populatedWorkspaceProps({
            draftRows,
            selectedGroupRowId: "row-5",
            onSelectGroup,
          })}
        />
      </NeuroProvider>,
    );
    const updatedTabs = within(screen.getByRole("tablist", { name: "Entitlement pools" }));
    expect(updatedTabs.getAllByRole("tab")).toHaveLength(4);
    expect(updatedTabs.getByRole("tab", { name: /Pool 5/ })).toHaveAttribute("aria-selected", "true");
  });
});
