import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";

import { NeuroProvider } from "@neuro/ui";
import type { ModelPoolCard } from "./modelPoolViewModel";
import { isModelCardCallable, ModelPoolWorkspace, type ModelPoolWorkspaceProps } from "./ModelPoolWorkspace";

afterEach(cleanup);

function modelCard(
  model = "gemini-2.5-pro:free",
  overrides: Partial<ModelPoolCard> = {},
): ModelPoolCard {
  return {
    rowId: model,
    model,
    accountCount: 3,
    enabledAccountCount: 3,
    pinned: true,
    customOrder: true,
    enabled: true,
    routedPatterns: [model],
    metrics: null,
    chain: [
      {
        providerId: "first",
        providerLabel: "First provider",
        accountCount: 1,
        enabledAccountCount: 1,
        accountIds: ["account-a"],
        detached: false,
        metrics: null,
      },
      {
        providerId: "second",
        providerLabel: "Second provider",
        accountCount: 2,
        enabledAccountCount: 2,
        accountIds: ["account-b", "account-c"],
        detached: false,
        metrics: null,
      },
    ],
    ...overrides,
  };
}

function renderWorkspace(overrides: Partial<ModelPoolWorkspaceProps> = {}) {
  const props: ModelPoolWorkspaceProps = {
    t: (_zh, en) => en,
    models: [modelCard()],
    editorLocked: false,
    onMoveProvider: vi.fn(),
    onRemoveProvider: vi.fn(),
    onUpdateFallback: vi.fn(),
    onRenameModel: vi.fn(),
    onResetChain: vi.fn(),
    onToggleEnabled: vi.fn(),
    onEditModel: vi.fn(),
    onDeleteModel: vi.fn(),
    ...overrides,
  };
  return {
    ...render(<ModelPoolWorkspace {...props} />, { wrapper: NeuroProvider }),
    props,
    user: userEvent.setup(),
  };
}

it("filters callable models and unbacked routes with the same counts as their labels", async () => {
  const models = [
    modelCard("direct"),
    modelCard("via-backup", { enabledAccountCount: 0, fallbackModel: "direct" }),
    modelCard("stranded", { enabledAccountCount: 0 }),
    modelCard("off", { enabled: false }),
  ];
  const { user, rerender, props } = renderWorkspace({ models });
  const select = (name: string) => user.click(screen.getByRole("radio", { name }).closest("label")!);
  await select("Enabled 2");
  expect(screen.getByRole("button", { name: "direct" })).toBeVisible();
  expect(screen.getByRole("button", { name: "via-backup" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "stranded" })).toBeNull();
  await select("No account 1");
  expect(screen.getByRole("button", { name: "stranded" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "via-backup" })).toBeNull();
  rerender(<ModelPoolWorkspace {...props} models={models.filter(card => card.model !== "stranded")} />);
  expect(screen.getByRole("radio", { name: "No account 0" })).toBeChecked();
  await select("Disabled 1");
  expect(screen.getByRole("button", { name: "off" })).toBeVisible();
  expect(screen.queryByRole("radio", { name: "No account 0" })).toBeNull();
});

it("bounds fallback and alias walks, rejecting cycles, hidden and disabled intermediates", () => {
  const via = (id: string, fallbackModel: string) => modelCard(id, { enabledAccountCount: 0, fallbackModel });
  const cards = [via("start", "a"), via("a", "b"), via("b", "alias"), modelCard("end")];
  const byId = new Map(cards.map(card => [card.model, card]));
  const aliases = { alias: "end" };
  expect(isModelCardCallable(cards[0], byId, aliases)).toBe(true);
  expect(isModelCardCallable(via("extra", "start"), byId, aliases)).toBe(false);
  expect(isModelCardCallable(cards[0], byId, { alias: "a" })).toBe(false);
  for (const id of ["start", "b", "alias", "end"]) {
    expect(isModelCardCallable(cards[0], byId, aliases, { [id]: { hidden: true } })).toBe(false);
  }
  byId.set("b", modelCard("b", { enabled: false }));
  expect(isModelCardCallable(cards[0], byId, aliases)).toBe(false);
});

it("bounds directory rows to 48 per page and resets page on search, vendor, or status filter", async () => {
  const models = Array.from({ length: 105 }, (_, index) => modelCard(`gpt-5-${index}`));
  const { container, props, rerender, user } = renderWorkspace({ models });
  const rows = () => container.querySelectorAll(".nt-mp-parent-row");
  const pager = () => within(screen.getByRole("navigation", { name: "Model list pagination" }));
  expect(rows()).toHaveLength(48);
  expect(pager().getByRole("button", { name: "1" })).toHaveAttribute("aria-current", "page");
  await user.click(pager().getByRole("button", { name: "Next page" }));
  expect(rows()[0]).toHaveTextContent("gpt-5-48");
  rerender(<ModelPoolWorkspace {...props} poolView={{ query: "gpt-5-104", sort: "default" }} />);
  expect(rows()).toHaveLength(1);
  expect(rows()[0]).toHaveTextContent("gpt-5-104");
  rerender(<ModelPoolWorkspace {...props} poolView={{ query: "", sort: "default" }} />);
  expect(pager().getByRole("button", { name: "1" })).toHaveAttribute("aria-current", "page");
});

it("keeps vendor filters and pagination on a single stage bar row and searches overflow vendors via popover", async () => {
  const models = [
    modelCard("gpt-5"),
    modelCard("gpt-5-mini"),
    modelCard("claude-sonnet-4-6"),
    modelCard("gemini-2.5-pro"),
    modelCard("deepseek-r1"),
    modelCard("qwen3-max"),
    modelCard("grok-3"),
    modelCard("mistral-large"),
  ];
  const { user, container } = renderWorkspace({ models, onAddModel: vi.fn() });
  const toolbar = container.querySelector(".nt-mp-toolbar") as HTMLElement;
  const vendorGroup = within(toolbar).getByRole("group", { name: "Filter by vendor" });
  expect(vendorGroup).toBeVisible();
  expect(within(toolbar).getByRole("navigation", { name: "Model list pagination" })).toBeVisible();
  expect(within(toolbar).getByRole("button", { name: "Add model" })).toBeVisible();

  const moreBtn = within(toolbar).getByRole("button", { name: "More vendors" });
  await user.click(moreBtn);
  const searchInput = screen.getByRole("searchbox", { name: "Search vendors" });
  await user.type(searchInput, "mistral{Enter}");

  // Selected overflow vendor promotes into the inline pill bar and filters the table.
  expect(within(vendorGroup).getByRole("button", { name: /Mistral/i })).toHaveAttribute("aria-pressed", "true");
  expect(container.querySelectorAll(".nt-mp-parent-row")).toHaveLength(1);
  expect(container.querySelector(".nt-mp-parent-row")).toHaveTextContent("mistral-large");
});

it("renders borderless channel flow, fallback tail, and suppresses inline workspace notices", () => {
  const { props, rerender } = renderWorkspace({
    notice: "Inline notice should not render",
    models: [modelCard("gpt-6.1-sol", { fallbackModel: "gpt-5.4" }), modelCard("gpt-5.4")],
  });
  expect(screen.queryByText("Inline notice should not render")).not.toBeInTheDocument();
  const table = screen.getByRole("table", { name: "Model directory" });
  const firstRow = within(table).getAllByRole("row")[1];
  expect(within(firstRow).getByRole("button", { name: "gpt-6.1-sol" })).toBeVisible();
  expect(within(firstRow).getByTitle("First provider · Second provider")).toBeVisible();
  expect(within(firstRow).getByText("↪ gpt-5.4")).toBeVisible();
  expect(within(firstRow).getByRole("cell", { name: "3 / 3" })).toBeVisible();

  rerender(<ModelPoolWorkspace {...props} poolView={{ query: "missing-model", sort: "default" }} />);
  expect(screen.getByText("No matching models. Change or clear the search.")).toBeVisible();

  rerender(<ModelPoolWorkspace {...props} models={[]} />);
  expect(screen.getByText("No models yet").closest(".n-empty")).toBeVisible();
});

it("expands 2-level channel and fallback tree rows, prevents fallback cycles, and dispatches actions", async () => {
  const models = [
    modelCard("gpt-6.1-sol", { fallbackModel: "gpt-5.4" }),
    modelCard("gpt-5.4", { fallbackModel: null }),
    modelCard("gpt-5.3-codex", { fallbackModel: null }),
  ];
  const { user, props } = renderWorkspace({ models });

  // Expand gpt-5.4 and verify gpt-6.1-sol is disabled as a cycle option
  await user.click(screen.getByRole("button", { name: "gpt-5.4" }));
  const fbSelect = screen.getByRole("combobox", { name: "gpt-5.4 fallback model" });
  const blockedOption = within(fbSelect).getByRole("option", { name: /gpt-6\.1-sol.*blocked: cycle/ });
  expect(blockedOption).toBeDisabled();

  const validOption = within(fbSelect).getByRole("option", { name: "gpt-5.3-codex" });
  expect(validOption).not.toBeDisabled();
  await user.selectOptions(fbSelect, "gpt-5.3-codex");
  expect(props.onUpdateFallback).toHaveBeenCalledExactlyOnceWith("gpt-5.4", "gpt-5.3-codex");

  // Reorder via keyboard on grip, remove channel, edit channels, reset order, toggle, delete
  const grip = screen.getByRole("button", { name: "Drag Second provider to reorder" });
  grip.focus();
  await user.keyboard("{ArrowUp}");
  expect(props.onMoveProvider).toHaveBeenCalledExactlyOnceWith("gpt-5.4", "second", "up");

  await user.click(screen.getByRole("button", { name: "Remove Second provider from gpt-5.4" }));
  expect(props.onRemoveProvider).toHaveBeenCalledExactlyOnceWith("gpt-5.4", "second");

  const gpt54Row = screen.getByRole("button", { name: "gpt-5.4" }).closest("tr")!;
  await user.click(within(gpt54Row).getByRole("button", { name: "Edit model" }));
  expect(props.onEditModel).toHaveBeenCalledExactlyOnceWith("gpt-5.4");

  await user.click(screen.getByRole("button", { name: "Restore inherited order" }));
  expect(props.onResetChain).toHaveBeenCalledExactlyOnceWith("gpt-5.4");

  await user.click(screen.getByRole("switch", { name: "Enable gpt-5.4" }));
  expect(props.onToggleEnabled).toHaveBeenCalledExactlyOnceWith("gpt-5.4", false);
});

it("supports double-click inline model rename and honors editorLocked across all controls", async () => {
  const { user, props, rerender } = renderWorkspace();
  const model = props.models[0].model;
  const expandBtn = screen.getByRole("button", { name: model });
  fireEvent.doubleClick(expandBtn);
  const renameInput = screen.getByRole("textbox", { name: `Rename ${model}` });
  fireEvent.change(renameInput, { target: { value: "gemini-2.5-pro-renamed" } });
  fireEvent.keyDown(renameInput, { key: "Enter" });
  expect(props.onRenameModel).toHaveBeenCalledExactlyOnceWith(model, "gemini-2.5-pro-renamed");

  rerender(<ModelPoolWorkspace {...props} editorLocked />);
  expect(screen.getByRole("switch", { name: `Enable ${model}` })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Delete model" })).toBeDisabled();
  await user.click(screen.getByRole("button", { name: model }));
  expect(screen.getByRole("button", { name: "Edit model" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Restore inherited order" })).toBeDisabled();
  expect(screen.getByRole("combobox", { name: `${model} fallback model` })).toBeDisabled();
});

it("reorders channels via pointer drag on the front grip handle without HTML5 drag-drop blockade", async () => {
  const models = [
    modelCard("gpt-6.1-sol", {
      chain: [
        {
          providerId: "first",
          providerLabel: "First provider",
          accountCount: 1,
          enabledAccountCount: 1,
          accountIds: ["a1"],
          detached: false,
          metrics: null,
        },
        {
          providerId: "second",
          providerLabel: "Second provider",
          accountCount: 1,
          enabledAccountCount: 1,
          accountIds: ["a2"],
          detached: false,
          metrics: null,
        },
        {
          providerId: "third",
          providerLabel: "Third provider",
          accountCount: 1,
          enabledAccountCount: 1,
          accountIds: ["a3"],
          detached: false,
          metrics: null,
        },
      ],
    }),
  ];
  const { user, props, container } = renderWorkspace({ models });
  await user.click(screen.getByRole("button", { name: "gpt-6.1-sol" }));

  const firstGrip = screen.getByRole("button", { name: "Drag First provider to reorder" });
  const thirdRow = container.querySelector('tr[data-mp-provider="third"]') as HTMLElement;
  expect(thirdRow).toBeTruthy();
  expect(thirdRow).not.toHaveAttribute("draggable");

  const originalElementFromPoint = document.elementFromPoint;
  document.elementFromPoint = vi.fn(() => thirdRow);
  try {
    fireEvent.pointerDown(firstGrip, { button: 0, clientX: 24, clientY: 100, pointerId: 1 });
    fireEvent.pointerMove(firstGrip, { clientX: 24, clientY: 160, pointerId: 1 });
    expect(thirdRow).toHaveClass("is-drag-over", "is-drag-over-after");
    fireEvent.pointerUp(firstGrip, { clientX: 24, clientY: 160, pointerId: 1 });
  } finally {
    document.elementFromPoint = originalElementFromPoint;
  }

  expect(props.onMoveProvider).toHaveBeenCalledExactlyOnceWith("gpt-6.1-sol", "first", 2);
});
