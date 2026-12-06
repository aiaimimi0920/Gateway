import { render, screen } from "@testing-library/react";
import { NeuroProvider } from "@neuro/ui";
import { expect, it, vi } from "vitest";
import { EntitlementGroupScopeBoard } from "./EntitlementGroupScopeBoard";
import { ModelPoolChainBoard } from "./ModelPoolChainBoard";

const t = (_zh: string, en: string) => en;

it.each([false, true])("keeps provider/model empty scope compact (provider present: %s)", (present) => {
  const change = vi.fn();
  const { container } = render(<EntitlementGroupScopeBoard t={t} cardKey="empty" label="Group"
    providerScopes={present ? [{ providerId: "p", providerLabel: "Provider", accountCount: 0, providerAccountCount: 0, modelCount: 0 }] : []}
    modelScopes={[]} deselectedProviderIds={[]} onDeselectedProviderIdsChange={change} />, { wrapper: NeuroProvider });
  expect(screen.getByText(present ? "Selected providers expose no models" : "Select providers to list models").closest(".n-empty")).toHaveClass("n-empty--compact");
  expect(container.querySelectorAll(".n-empty--compact")).toHaveLength(present ? 1 : 2);
  if (!present) expect(screen.getByText("No providers yet, attach accounts first")).toBeInTheDocument();
  expect(change).not.toHaveBeenCalled();
});

it("uses a compact empty chain without inventing a provider or triggering an action", () => {
  const change = vi.fn(), move = vi.fn();
  const { container } = render(<ModelPoolChainBoard t={t} cardKey="empty" model="model" chain={[]}
    editorLocked={false} deselectedProviderIds={[]} onDeselectedProviderIdsChange={change} onMoveProvider={move} />, { wrapper: NeuroProvider });
  expect(container.querySelector(".n-empty")).toHaveClass("n-empty--compact");
  expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
  expect(change).not.toHaveBeenCalled();
  expect(move).not.toHaveBeenCalled();
});
