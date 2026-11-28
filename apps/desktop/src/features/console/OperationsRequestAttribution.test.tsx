import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import { NeuroProvider } from "@neuro/ui";
import { OperationsRequestTable, requestOrigin } from "./OperationsRequestTable";
import { operationsRequestFixture } from "./OperationsWorkspace.fixtures";

it("shows exact rejected accounts without claiming that a gateway rejection reached upstream", async () => {
  const row = { ...operationsRequestFixture(), providerAccountId: null, upstreamStatus: null,
    errorSummary: "Authorized upstream accounts are disabled or temporarily unavailable",
    routeTrace: { routeAttemptCount: 0, errorCode: "authorized_candidates_unavailable", rejectedCandidates: [
      { providerAccountId: "a", providerLabel: "Provider A", realCredentialRef: "account-a", reason: "account_disabled" },
      { providerAccountId: "b", providerLabel: "Provider B", realCredentialRef: "account-b", reason: "model_not_supported" },
    ] } };
  render(<NeuroProvider><OperationsRequestTable rows={[row]} t={(_, en) => en} /></NeuroProvider>);
  expect(screen.getByText("Provider A")).toBeVisible();
  expect(screen.getByText("Account: account-a · Account disabled")).toBeVisible();
  expect(screen.getByText("Account: account-b · Model not configured for account")).toBeVisible();
  expect(screen.getByText("Not sent upstream")).toBeVisible();
  await userEvent.setup().click(screen.getByRole("button", { name: `Request details: ${row.id}` }));
  const details = within(screen.getByRole("region", { name: "Request details" }));
  expect(details.getByText("Gateway error")).toBeVisible();
  expect(details.queryByText("Upstream response")).not.toBeInTheDocument();
  expect(details.queryByText("Attempted providers")).not.toBeInTheDocument();
});

it("retains the actual failed account ahead of rejected alternatives and tolerates historical records", () => {
  const row = { ...operationsRequestFixture(), providerAccountId: "actual", routeTrace: {
    routeAttemptCount: 1, realCredentialRef: "failed-account", selectedCandidate: { providerLabel: "Actual provider" },
    rejectedCandidates: [{ providerLabel: "Skipped", realCredentialRef: "other", reason: "account_disabled" }, null, { providerLabel: "invalid" }],
  } };
  expect(requestOrigin(row)).toMatchObject({ provider: "Actual provider", account: "failed-account", noSend: false });
  expect(requestOrigin(row).rejected).toHaveLength(1);
  expect(requestOrigin({ ...row, routeTrace: null })).toMatchObject({ provider: "actual", account: null, rejected: [] });
  expect(requestOrigin({ ...row, providerAccountId: null, routeTrace: { routeAttemptCount: 0 } })).toMatchObject({ provider: null, account: null, rejected: [], noSend: true });
});

it("paginates request tables above 50 rows and resets to page 1 when filtered rows change", async () => {
  const user = userEvent.setup();
  const rows = Array.from({ length: 120 }, (_, i) => operationsRequestFixture(`req-${i + 1}`));
  const view = render(<NeuroProvider><OperationsRequestTable rows={rows} t={(_, en) => en} /></NeuroProvider>);
  expect(screen.getAllByRole("button", { name: /Request details:/ })).toHaveLength(50);
  expect(screen.getByText("Page 1 of 3")).toBeVisible();

  await user.click(screen.getByRole("button", { name: "Next page" }));
  expect(screen.getByText("Page 2 of 3")).toBeVisible();
  expect(screen.getByRole("button", { name: "Request details: req-51" })).toBeVisible();

  await user.click(screen.getByRole("button", { name: "Next page" }));
  expect(screen.getByText("Page 3 of 3")).toBeVisible();
  expect(screen.getAllByRole("button", { name: /Request details:/ })).toHaveLength(20);

  view.rerender(<NeuroProvider><OperationsRequestTable rows={rows.slice(0, 60)} t={(_, en) => en} /></NeuroProvider>);
  expect(screen.getByText("Page 1 of 2")).toBeVisible();

  view.rerender(<NeuroProvider><OperationsRequestTable rows={rows.slice(0, 10)} t={(_, en) => en} /></NeuroProvider>);
  expect(screen.queryByRole("navigation", { name: "Requests pagination" })).not.toBeInTheDocument();
});
