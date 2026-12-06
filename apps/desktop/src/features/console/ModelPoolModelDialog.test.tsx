import { NeuroProvider } from "@neuro/ui";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, expect, it, vi } from "vitest";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import { ModelPoolModelDialog, type ModelPoolModelDialogProps } from "./ModelPoolModelDialog";

beforeEach(() => localStorage.setItem("gateway-ui-locale", "en-US"));
const options = [
  { id: "a", label: "Alpha", accountSummary: "5/5" },
  { id: "b", label: "Beta", accountSummary: "3/3" },
];
function setup(overrides: Partial<ModelPoolModelDialogProps> = {}) {
  const props: ModelPoolModelDialogProps = {
    open: true,
    mode: "add",
    providerOptions: options,
    existingModels: ["existing"],
    locked: false,
    onOpenChange: vi.fn(),
    onSubmit: vi.fn(),
    ...overrides,
  };
  const wrapper = ({ children }: { children: React.ReactNode }) => (
    <NeuroProvider>
      <UiLocaleProvider>{children}</UiLocaleProvider>
    </NeuroProvider>
  );
  return { ...render(<ModelPoolModelDialog {...props} />, { wrapper }), props, user: userEvent.setup() };
}

it("validates required, wildcard, collision and provider requirements before submitting the exact ordered value", async () => {
  const { user, props } = setup();
  const name = screen.getByRole("textbox", { name: "Model name" });
  await waitFor(() => expect(name).toHaveFocus());
  const submit = screen.getByRole("button", { name: "Add" });
  await user.click(submit);
  expect(screen.getByRole("alert")).toHaveTextContent("Model name is required.");
  fireEvent.change(name, { target: { value: "bad*" } });
  await user.click(submit);
  expect(screen.getByRole("alert")).toHaveTextContent("cannot contain *");
  fireEvent.change(name, { target: { value: "existing" } });
  await user.click(submit);
  expect(screen.getByRole("alert")).toHaveTextContent("already exists");
  fireEvent.change(name, { target: { value: " new-model " } });
  await user.click(submit);
  expect(screen.getByRole("alert")).toHaveTextContent("Select at least one provider");
  expect(props.onSubmit).not.toHaveBeenCalled();

  await user.click(screen.getByRole("button", { name: "Add Beta" }));
  await user.click(screen.getByRole("button", { name: "Add Alpha" }));
  await user.click(submit);
  expect(props.onSubmit).toHaveBeenCalledExactlyOnceWith({ model: "new-model", providerIds: ["b", "a"] });
  expect(props.onOpenChange).toHaveBeenCalledWith(false);
});

it("adds unselected providers, preserves ordered row nodes on reorder, and supports clear-all", async () => {
  const { user, container } = setup({ mode: "edit", initialValue: { model: "existing", providerIds: ["a"] } });
  const row = container.ownerDocument.querySelector(".nt-model-dialog__chain-row");

  // Edit mode with existing providers starts collapsed; expand to add Beta.
  await user.click(screen.getByRole("button", { name: "Expand ▾" }));
  expect(screen.queryByRole("button", { name: "Add Alpha" })).toBeNull();
  await user.click(screen.getByRole("button", { name: "Add Beta" }));

  await user.click(screen.getByRole("button", { name: "Move Beta up one slot" }));
  expect(screen.getAllByRole("listitem")[1]).toBe(row);
  expect(screen.getByRole("button", { name: "Move Beta up one slot" })).toBeDisabled();

  await user.click(screen.getByRole("button", { name: "Remove Alpha" }));
  expect(screen.getByRole("button", { name: "Add Alpha" })).toBeVisible();

  await user.click(screen.getByRole("button", { name: "Add Alpha" }));
  await user.click(screen.getByRole("button", { name: "Clear" }));
  expect(screen.queryByRole("listitem")).toBeNull();
});

it("filters 40+ unselected candidates in the collapsible combobox, retains missing candidates and handles search Escape", async () => {
  const many = Array.from({ length: 42 }, (_, index) => ({
    id: `p${index}`,
    label: `Provider ${index}`,
    accountSummary: "2/2",
  }));
  const initialValue = { model: "existing", providerIds: ["missing", "p2"] };
  const { user, props, rerender } = setup({ mode: "edit", providerOptions: many, initialValue });
  expect(screen.getByRole("dialog")).toHaveClass("u-modal--460");

  // Remove "missing" so it enters the unselected candidate pool, then re-add via search.
  await user.click(screen.getByRole("button", { name: "Remove missing" }));
  const search = screen.getByRole("searchbox", { name: "Search providers" });
  await user.type(search, "missing");
  await user.click(screen.getByRole("button", { name: "Add missing" }));

  search.focus();
  await user.keyboard("{Escape}");
  expect(screen.getByRole("dialog")).toBeVisible();
  expect(search).toHaveValue("");

  rerender(<ModelPoolModelDialog {...props} providerOptions={[...many].reverse()} />);
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect(props.onSubmit).toHaveBeenCalledExactlyOnceWith({
    model: "existing",
    providerIds: ["p2", "missing"],
  });
});

it("reorders the priority chain via grip pointer drag and ArrowUp/ArrowDown keys", async () => {
  const three = [
    { id: "a", label: "Alpha" },
    { id: "b", label: "Beta" },
    { id: "c", label: "Gamma" },
  ];
  const { user, props } = setup({
    mode: "edit",
    providerOptions: three,
    initialValue: { model: "existing", providerIds: ["a", "b", "c"] },
  });
  const firstGrip = screen.getByRole("button", { name: "Drag Alpha to reorder" });
  const thirdRow = document.querySelector('li[data-mp-dlg-provider="c"]') as HTMLElement;
  const originalElementFromPoint = document.elementFromPoint;
  document.elementFromPoint = vi.fn(() => thirdRow);
  try {
    fireEvent.pointerDown(firstGrip, { button: 0, clientX: 20, clientY: 80, pointerId: 1 });
    fireEvent.pointerMove(firstGrip, { clientX: 20, clientY: 140, pointerId: 1 });
    expect(thirdRow).toHaveClass("is-drag-over", "is-drag-over-after");
    fireEvent.pointerUp(firstGrip, { clientX: 20, clientY: 140, pointerId: 1 });
  } finally {
    document.elementFromPoint = originalElementFromPoint;
  }
  const alphaGrip = screen.getByRole("button", { name: "Drag Alpha to reorder" });
  alphaGrip.focus();
  await user.keyboard("{ArrowUp}");
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect(props.onSubmit).toHaveBeenCalledExactlyOnceWith({
    model: "existing",
    providerIds: ["b", "a", "c"],
  });
});

it("disables edits after permission revocation but allows cancel and restores the external trigger", async () => {
  const submitted = vi.fn();
  function Harness() {
    const [open, setOpen] = useState(false);
    return (
      <NeuroProvider>
        <UiLocaleProvider>
          <button onClick={() => setOpen(true)}>Open</button>
          <ModelPoolModelDialog
            open={open}
            mode="add"
            providerOptions={options}
            existingModels={[]}
            locked
            onOpenChange={setOpen}
            onSubmit={submitted}
          />
        </UiLocaleProvider>
      </NeuroProvider>
    );
  }
  const user = userEvent.setup();
  render(<Harness />);
  const trigger = screen.getByRole("button", { name: "Open" });
  await user.click(trigger);
  expect(screen.getByRole("textbox", { name: "Model name" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Add Alpha" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Add" })).toBeDisabled();
  await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(trigger).toHaveFocus());
  expect(submitted).not.toHaveBeenCalled();
});

it("allows fallback-only virtual models and disables candidate targets that would create a fallback cycle", async () => {
  const { user, props } = setup({
    existingModels: ["gpt-6.1-sol", "gpt-5.4"],
    fallbackCandidates: [
      { model: "gpt-6.1-sol", enabled: true, fallbackModel: "gpt-5.4" },
      { model: "gpt-5.4", enabled: true, fallbackModel: null },
      { model: "gpt-5.3-codex", enabled: true, fallbackModel: null },
    ],
    mode: "edit",
    initialValue: { model: "gpt-5.4", providerIds: [] },
  });
  const fbSelect = screen.getByRole("combobox", { name: "Fallback model" });
  expect(within(fbSelect).getByRole("option", { name: /gpt-6\.1-sol.*blocked: cycle/ })).toBeDisabled();
  await user.selectOptions(fbSelect, "gpt-5.3-codex");
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect(props.onSubmit).toHaveBeenCalledExactlyOnceWith({
    model: "gpt-5.4",
    providerIds: [],
    fallbackModel: "gpt-5.3-codex",
  });
});
