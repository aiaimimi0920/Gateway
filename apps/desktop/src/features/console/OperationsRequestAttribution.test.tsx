import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { NeuroProvider } from "@neuro/ui";
import { OperationsWorkspace } from "./OperationsWorkspace";
import { operationsWorkspaceFixture } from "./OperationsWorkspace.adoption-fixtures";
import {
  compactFailureSummary,
  OperationsRequestTable,
  requestOrigin,
} from "./OperationsRequestTable";
import { OperationsStatusStrip } from "./OperationsStatusStrip";
import { operationsRequestFixture } from "./OperationsWorkspace.fixtures";

it("shows only providers and concise gateway failure inline, revealing skipped accounts and full error on hover", async () => {
  const user = userEvent.setup();
  const row = {
    ...operationsRequestFixture(),
    providerAccountId: null,
    upstreamStatus: null,
    errorSummary:
      "Authorized upstream accounts are disabled or temporarily unavailable",
    routeTrace: {
      routeAttemptCount: 0,
      errorCode: "authorized_candidates_unavailable",
      rejectedCandidates: [
        {
          providerAccountId: "a",
          providerLabel: "Provider A",
          realCredentialRef: "account-a",
          reason: "account_disabled",
        },
        {
          providerAccountId: "b",
          providerLabel: "Provider B",
          realCredentialRef: "account-b",
          reason: "model_not_supported",
        },
      ],
    },
  };
  render(
    <NeuroProvider>
      <OperationsRequestTable rows={[row]} t={(_, en) => en} />
    </NeuroProvider>,
  );

  // Inline row stays compact: provider only, concise failure only, no multi-line account badges.
  const providerText = screen.getByText("Provider A / Provider B");
  expect(providerText).toBeVisible();
  expect(screen.queryByText(/Account: account-a/)).not.toBeInTheDocument();
  const statusText = screen.getByText("× Not sent · No available account");
  expect(statusText).toBeVisible();
  expect(
    screen.queryByText(
      "Authorized upstream accounts are disabled or temporarily unavailable",
    ),
  ).not.toBeInTheDocument();

  // Hovering provider reveals dense account & skipped-candidate details.
  await user.hover(providerText);
  const providerTooltip = await screen.findByRole("tooltip");
  expect(providerTooltip).toHaveTextContent("Not sent upstream");
  expect(providerTooltip).toHaveTextContent(
    "Provider A · Account: account-a · Account disabled",
  );
  expect(providerTooltip).toHaveTextContent(
    "Provider B · Account: account-b · Model not configured for account",
  );
  await user.keyboard("{Escape}");

  // Hovering concise failure reveals full gateway error & code without claiming upstream delivery.
  await user.hover(statusText);
  await waitFor(() =>
    expect(screen.getByRole("tooltip")).toHaveTextContent("Gateway error"),
  );
  const statusTooltip = screen.getByRole("tooltip");
  expect(statusTooltip).toHaveTextContent("authorized_candidates_unavailable");
  expect(statusTooltip).toHaveTextContent(
    "Authorized upstream accounts are disabled or temporarily unavailable",
  );
  expect(statusTooltip).not.toHaveTextContent("Upstream response");
  await user.keyboard("{Escape}");

  // Clicking row still expands the inline detail drawer.
  await user.click(
    screen.getByRole("button", { name: `Request details: ${row.id}` }),
  );
  const details = within(screen.getByRole("region", { name: "Request details" }));
  expect(details.getByText("Gateway error")).toBeVisible();
  expect(details.queryByText("Upstream response")).not.toBeInTheDocument();
  expect(details.queryByText("Attempted providers")).not.toBeInTheDocument();
});

it("retains the actual failed account ahead of rejected alternatives and summarizes failures concisely", () => {
  const row = {
    ...operationsRequestFixture(),
    providerAccountId: "actual",
    routeTrace: {
      routeAttemptCount: 1,
      realCredentialRef: "failed-account",
      failureClass: "rate_limited",
      selectedCandidate: { providerLabel: "Actual provider" },
      rejectedCandidates: [
        {
          providerLabel: "Skipped",
          realCredentialRef: "other",
          reason: "account_disabled",
        },
        null,
        { providerLabel: "invalid" },
      ],
    },
  };
  const origin = requestOrigin(row);
  expect(origin).toMatchObject({
    provider: "Actual provider",
    account: "failed-account",
    noSend: false,
  });
  expect(origin.rejected).toHaveLength(1);
  expect(compactFailureSummary(row, origin, (_, en) => en)).toBe(
    "429 Rate limited",
  );
  expect(requestOrigin({ ...row, routeTrace: null })).toMatchObject({
    provider: "actual",
    account: null,
    rejected: [],
  });
  expect(
    requestOrigin({
      ...row,
      providerAccountId: null,
      routeTrace: { routeAttemptCount: 0 },
    }),
  ).toMatchObject({
    provider: null,
    account: null,
    rejected: [],
    noSend: true,
  });
});

it("keeps the request table fluid at default desktop widths so no horizontal scrollbar is forced", () => {
  const css = readFileSync(
    resolve(process.cwd(), "src/features/console/OperationsWorkspace.css"),
    "utf8",
  );
  expect(css).not.toContain("--operations-table-width: 1080px");
  expect(css).not.toContain("--operations-table-width: 850px");
  expect(css).toMatch(
    /\.nt-operations \.nt-operations-table--requests \.n-table\s*\{[^}]*min-width: 0;[^}]*width: 100%;/,
  );
  expect(css).not.toMatch(/\.nt-operations-table--requests[^{]*th\s*\{[^}]*background:\s*transparent/);
  expect(css).toMatch(
    /\.nt-operations \.nt-operations-table--requests thead th\s*\{[^}]*background:\s*var\(--u-head\);/,
  );
  expect(css).not.toContain("--operations-table-width: 800px");
});

it("paginates request tables at 25 rows per page, supports direct page jump, and resets when filtered rows change", async () => {
  const user = userEvent.setup();
  const rows = Array.from({ length: 120 }, (_, i) =>
    operationsRequestFixture(`req-${i + 1}`),
  );
  const view = render(
    <NeuroProvider>
      <OperationsRequestTable rows={rows} t={(_, en) => en} />
    </NeuroProvider>,
  );
  expect(screen.getAllByRole("button", { name: /Request details:/ })).toHaveLength(
    25,
  );
  expect(screen.getByText("Page 1 of 5")).toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "Next page" }));
  expect(screen.getByText("Page 2 of 5")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Request details: req-26" })).toBeVisible();

  const jumpInput = screen.getByRole("textbox", { name: "Jump to page" });
  await user.clear(jumpInput);
  await user.type(jumpInput, "5{Enter}");
  expect(screen.getByText("Page 5 of 5")).toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: /Request details:/ })).toHaveLength(
    20,
  );

  view.rerender(
    <NeuroProvider>
      <OperationsRequestTable rows={rows.slice(0, 60)} t={(_, en) => en} />
    </NeuroProvider>,
  );
  expect(screen.getByText("Page 1 of 3")).toBeInTheDocument();

  view.rerender(
    <NeuroProvider>
      <OperationsRequestTable rows={rows.slice(0, 10)} t={(_, en) => en} />
    </NeuroProvider>,
  );
  expect(
    screen.queryByRole("navigation", { name: "Requests pagination" }),
  ).not.toBeInTheDocument();
});

it("places loaded-record summary and pagination on the same row and fetches unloaded server pages on demand", async () => {
  const user = userEvent.setup();
  const pageOneRows = Array.from({ length: 25 }, (_, i) => ({
    ...operationsRequestFixture(`srv-${i + 1}`),
    createdAt: new Date(Date.UTC(2026, 11, 2, 4, 0, 60 - i)).toISOString(),
  }));
  const pageTwoRows = Array.from({ length: 5 }, (_, i) => ({
    ...operationsRequestFixture(`srv-${26 + i}`),
    createdAt: new Date(Date.UTC(2026, 11, 2, 4, 0, 20 - i)).toISOString(),
  }));
  const onLoadRequestRange = vi.fn().mockResolvedValue(pageTwoRows);
  const props = operationsWorkspaceFixture({
    requests: { data: pageOneRows, loading: false, error: null },
    requestsTotalCount: 30,
    onLoadRequestRange,
  });

  render(
    <NeuroProvider>
      <OperationsWorkspace {...props} />
    </NeuroProvider>,
  );

  const summary = screen.getByText("Loaded records: 25 / 30");
  const pager = screen.getByRole("navigation", { name: "Requests pagination" });
  expect(summary.closest(".nt-operations-ledger-bar")).toBe(
    pager.closest(".nt-operations-ledger-bar"),
  );
  expect(pager).not.toHaveTextContent("25 / page");

  await user.click(within(pager).getByRole("button", { name: "Next page" }));
  await waitFor(() =>
    expect(onLoadRequestRange).toHaveBeenCalledWith(25, 25),
  );
  expect(
    await screen.findByRole("button", { name: "Request details: srv-26" }),
  ).toBeVisible();
});

it("keeps jumped pages addressable without filling the intervening gap", async () => {
  const rows = Array.from({length:100}, (_, i) => operationsRequestFixture(`offset-${i}`));
  const load = vi.fn(async (offset: number, limit: number) => rows.slice(offset, offset + limit));
  const props = operationsWorkspaceFixture({
    requests: {data: rows.slice(0,25), loading:false, error:null}, requestsTotalCount:100, onLoadRequestRange:load,
  });
  render(<NeuroProvider><OperationsWorkspace {...props} /></NeuroProvider>);
  const user = userEvent.setup();
  const input = screen.getByRole("textbox", {name:"Jump to page"});
  for (const [page, first] of [[4,75],[2,25],[4,75]]) {
    await user.clear(input);
    await user.type(input, `${page}{Enter}`);
    expect(await screen.findByRole("button", {name:`Request details: offset-${first}`})).toBeVisible();
  }
  expect(load.mock.calls).toEqual([[75,25],[25,25]]);
});

it("does not re-request a failed remote page when head data is unchanged", async () => {
  const data = Array.from({ length: 25 }, (_, i) => operationsRequestFixture(`head-${i}`));
  const load = vi.fn().mockResolvedValue(null);
  const props = operationsWorkspaceFixture({
    requests: { data, loading: false, error: null },
    requestsTotalCount: 100,
    onLoadRequestRange: load,
  });
  const workspace = (requests: typeof props.requests) => (
    <NeuroProvider><OperationsWorkspace {...props} requests={requests} /></NeuroProvider>
  );
  const view = render(workspace(props.requests));
  await userEvent.click(screen.getByRole("button", { name: "Next page" }));
  await waitFor(() => expect(load).toHaveBeenCalledTimes(1));
  view.rerender(workspace({ data, loading: false, error: "Remote page unavailable" }));
  view.rerender(workspace({ data, loading: true, error: null }));
  expect(load).toHaveBeenCalledTimes(1);
  view.rerender(workspace({ data: [...data], loading: false, error: null }));
  await waitFor(() => expect(load).toHaveBeenCalledTimes(2));
});

it("locks the outer console stage at default desktop resolutions so only the inner request table scrolls", () => {
  const css = readFileSync(
    resolve(process.cwd(), "src/features/console/OperationsWorkspace.css"),
    "utf8",
  );
  expect(css).toMatch(
    /@media \(min-height: 660px\) and \(min-width: 960px\)[\s\S]*\.nt-stage--console:has\(> \.nt-operations\)\s*\{[^}]*overflow: hidden;/,
  );
  expect(css).toMatch(
    /\.nt-stage--console > \.nt-operations \.nt-operations-table--requests > \.n-table-scroll\s*\{[^}]*min-height: 0;[^}]*max-height: none;/,
  );
});

it("displays HH:mm:ss time inline with full date on hover, flags mismatched models in red with model hover card, and renders Cache, Speed, Cost, and right-aligned Status", async () => {
  const user = userEvent.setup();
  const createdLocal = new Date(2026, 11, 2, 12, 38, 5);
  const mismatchedRow = {
    ...operationsRequestFixture("mismatch-1"),
    status: "completed",
    upstreamStatus: 200,
    errorSummary: null,
    createdAt: createdLocal.toISOString(),
    requestedModel: "gpt-6.2-astra",
    resolvedModel: "gpt-6.2-sol",
    providerAccountId: "chatgpt",
    promptTokens: 100000,
    completionTokens: 988,
    totalTokens: 100988,
    cacheReadInputTokens: 64200,
    cacheCreationInputTokens: 0,
    durationMs: 20000,
    costMicros: 14200,
  };
  const matchedRow = {
    ...operationsRequestFixture("match-1"),
    status: "completed",
    upstreamStatus: 200,
    errorSummary: null,
    createdAt: new Date(2026, 11, 2, 12, 37, 4).toISOString(),
    requestedModel: "gpt-6.2-sol",
    resolvedModel: "gpt-6.2-sol",
    providerAccountId: "chatgpt",
    promptTokens: 50000,
    completionTokens: null,
    totalTokens: null,
    cacheReadInputTokens: null,
    durationMs: 5000,
  };

  render(
    <NeuroProvider>
      <OperationsStatusStrip rows={[mismatchedRow, matchedRow]} t={(_, en) => en} />
      <OperationsRequestTable rows={[mismatchedRow, matchedRow]} t={(_, en) => en} />
    </NeuroProvider>,
  );

  const headerCells = within(
    screen.getByRole("table", { name: "Requests" }),
  ).getAllByRole("columnheader");
  expect(headerCells.map((cell) => cell.textContent)).toEqual([
    "Time",
    "Requested model",
    "Provider",
    "Input",
    "Output",
    "Cache",
    "Speed (t/s)",
    "Cost",
    "Duration",
    "Status",
  ]);
  expect(headerCells.at(-1)).toHaveClass("nt-request-cell-status");

  // Time column shows strictly HH:mm:ss inline and full YYYY-MM-DD HH:mm:ss on hover.
  const timeBtn = screen.getByRole("button", { name: "Request details: mismatch-1" });
  expect(timeBtn).toHaveTextContent("12:38:05");
  expect(timeBtn.textContent).not.toContain("2026");
  await user.hover(timeBtn);
  const timeTip = await screen.findByRole("tooltip");
  expect(timeTip).toHaveTextContent("2026-12-02 12:38:05");
  await user.keyboard("{Escape}");

  // Mismatched requestedModel renders with data-mismatch="true" and reveals both models on hover.
  const mismatchModelEl = screen.getByText("gpt-6.2-astra");
  expect(mismatchModelEl).toHaveAttribute("data-mismatch", "true");
  const matchedModelEl = screen.getByText("gpt-6.2-sol");
  expect(matchedModelEl).not.toHaveAttribute("data-mismatch");

  await user.hover(mismatchModelEl);
  await waitFor(() =>
    expect(screen.getByRole("tooltip")).toHaveTextContent(
      "Resolved model differs from requested model",
    ),
  );
  const modelTip = screen.getByRole("tooltip");
  expect(modelTip).toHaveTextContent("Mismatch");
  expect(modelTip).toHaveTextContent("gpt-6.2-astra");
  expect(modelTip).toHaveTextContent("gpt-6.2-sol");
  await user.keyboard("{Escape}");

  // Completed status cell and top KPI strip cells also expose V2 diagnostic hover micro-cards.
  const completedStatus = screen.getAllByText("✓ Completed")[0];
  await user.hover(completedStatus);
  await waitFor(() =>
    expect(screen.getByRole("tooltip")).toHaveTextContent("HTTP 200"),
  );
  await user.keyboard("{Escape}");

  await user.hover(screen.getByText("1 model mismatch"));
  await waitFor(() =>
    expect(screen.getByRole("tooltip")).toHaveTextContent("Request breakdown"),
  );
  await user.keyboard("{Escape}");

  // Cache, Speed (988 / 20s = 49.4 t/s), and Cost ($0.0142) render accurately.
  expect(screen.getByText("64,200")).toBeVisible();
  expect(screen.getByText("49.4")).toBeVisible();
  expect(screen.getAllByText("$0.0142").length).toBeGreaterThanOrEqual(1);
  expect(screen.getByText("1 model mismatch")).toBeVisible();
});
