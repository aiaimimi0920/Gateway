import { NeuroProvider } from "@neuro/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { createAccountGroupDraftRow } from "./accountGroupDraft";
import { EntitlementAddCredentialsDialog } from "./EntitlementAddCredentialsDialog";
import { buildAllEntitlementPoolDetails } from "./entitlementPoolViewModel";
import { reduceSingleAccountSelectionToggle } from "./entitlementPoolMutations";

it("removing A from a merged visual pool never assigns sibling provider B", async () => {
  const row = createAccountGroupDraftRow({groupId:"premium", providerIds:["A"]});
  const pool = {poolId:"gemini", label:"Gemini", providerIds:["A","B"],
    accounts:["A","B"].map(providerId => ({providerId, accountId:providerId+"1", displayName:providerId,
      globalEnabled:true, supportedModels:["m"]}))};
  const rows = buildAllEntitlementPoolDetails([row, createAccountGroupDraftRow({groupId:"default"})], [pool]);
  expect(rows.map(group => group.bindings[0].rows.map(acc => acc.accountId))).toEqual([["A1"],["B1"]]);
  const onToggle = vi.fn((pids: readonly string[], ids: readonly string[], id: string) =>
    reduceSingleAccountSelectionToggle(row,pids,ids,id));
  render(<NeuroProvider><EntitlementAddCredentialsDialog open locked={false} t={(_, en) => en}
    groupDraft={row} credentialPools={[pool]} totalPools={1} totalAccounts={2} onClose={vi.fn()}
    onToggleWholePool={vi.fn()} onToggleSingleAccount={onToggle} /></NeuroProvider>);
  const user = userEvent.setup();
  await user.click(screen.getByRole("button",{name:/Gemini/}));
  const [a,b] = screen.getAllByRole("checkbox");
  expect(a).toBeChecked();
  expect(b).not.toBeChecked();
  await user.click(a);
  expect(onToggle.mock.results[0].value).toMatchObject({providerIds:[], providerCredentialIds:[]});
});
