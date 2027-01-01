import { NeuroProvider } from "@neuro/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import type { ConsoleAccessCatalog } from "../../api/contracts";
import { AccessBundlesSection } from "./AccessBundlesSection";
import { ACCESS_DEFAULT_BUNDLE_DRAFT } from "./accessKeysTypes";

it("exposes unavailable and paged grants, preserving filtered choices during save", async () => {
  const user = userEvent.setup();
  const save = vi.fn(async () => true);
  const data: ConsoleAccessCatalog = {
    bundles: [{ id: "plan", projectId: null, slug: "plan", displayName: "Plan", billingMode: "metered",
      status: "active", description: null, metadata: null, createdAt: "", updatedAt: "" }],
    bundleItems: ["missing", "row-0", "row-1"].map((platformAccessId) => ({
      bundleId: "plan", platformAccessId, createdAt: "",
    })),
    platformAccessRows: Array.from({ length: 121 }, (_, i) => ({
      id: `row-${i}`, providerCapabilityId: `cap-${i}`, providerAccountId: "provider",
      modelCode: `model-${i}`, endpointKind: "responses", status: i ? "active" : "disabled",
      enabledForSale: true, upstreamModel: null, platformTier: "", operatorWeight: 1,
      routingPriority: 1, notes: null, createdAt: "", updatedAt: "",
    })),
    providerCapabilities: [], accessKeys: [], keyBundleBindings: [], balances: [], aggregateMemberships: [],
  };
  const section = (saving: boolean) => (
    <NeuroProvider>
      <AccessBundlesSection t={(zh) => zh} editorLocked={false} open onToggle={vi.fn()}
        catalog={{ data, loading: false, error: null }} catalogEmpty={false} bundles={data.bundles}
        bundleDraft={ACCESS_DEFAULT_BUNDLE_DRAFT} bundleFormIncomplete creatingBundle={false}
        itemCountByBundle={new Map()} onCreateBundle={vi.fn()} onBundleDraftChange={vi.fn()}
        savingBundleItems={saving} onReplaceBundleItems={save} />
    </NeuroProvider>
  );
  const { rerender } = render(section(false));
  await user.click(screen.getByRole("button", { name: "配置" }));
  await user.click(screen.getByRole("button", { name: /显示更多/ }));
  expect(screen.getByText(/model-120 /)).toBeInTheDocument();
  await user.click(screen.getByText(/missing · 不可用/));
  await user.click(screen.getByText(/model-0 .*不可用/));
  await user.type(screen.getByPlaceholderText("服务商 / 模型 / 协议"), "120");
  await user.click(screen.getByText(/model-120 /));
  rerender(section(true));
  expect(screen.getByRole("checkbox", { name: /model-120/ })).toBeDisabled();
  rerender(section(false));
  await user.click(screen.getByRole("button", { name: "保存授权" }));
  expect(save).toHaveBeenCalledWith("plan", ["row-1", "row-120"]);
});
