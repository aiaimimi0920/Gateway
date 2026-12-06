import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import {
  pilotAccount,
  pilotSection,
  renderWorkspace,
  workspaceProps,
} from "./AccountsLedgerWorkspace.fixtures";

describe("AccountsLedgerWorkspace account library", () => {
  it("expands child accounts inline and opens per-account model traffic / settings dialog", async () => {
    const user = userEvent.setup();
    renderWorkspace(
      workspaceProps({
        pilotSections: [
          pilotSection({
            directAccounts: [
              pilotAccount({
                accountId: "acct-1",
                concurrencyUsed: 2,
                concurrencyTotal: 4,
                upstreamCost: 1.25,
                userCost: 2.5,
                successWindows: [{ label: "10:00", success: 3, requests: 4 }],
              }),
              pilotAccount({
                accountId: "acct-2",
                displayName: "Account 2",
                statusLabel: "限流等待恢复",
              }),
            ],
          }),
        ],
      }),
    );

    const providerBtn = screen.getByRole("button", { name: /^Managed OpenAI/ });
    await user.click(providerBtn);
    expect(within(screen.getByRole("table", { name: "凭据池列表" })).getAllByRole("row")).toHaveLength(4);
    expect(document.querySelector('[data-account-row="acct-1"]')).toHaveTextContent("75%");
    expect(document.querySelector('[data-account-row="acct-2"]')).toHaveTextContent("限流等待恢复");

    await user.click(screen.getByRole("button", { name: "Account 1" }));
    const dialog = screen.getByRole("dialog", { name: "Account 1" });
    expect(within(dialog).getByRole("tab", { name: "模型调用", selected: true })).toBeVisible();
    await user.click(within(dialog).getByRole("button", { name: "关闭" }));
    expect(providerBtn).toHaveAttribute("aria-expanded", "true");
  });

  it("separates source-path account libraries from independently assigned routing pools", async () => {
    const user = userEvent.setup();
    renderWorkspace(
      workspaceProps({
        pilotSections: [
          pilotSection({
            directAccounts: [
              pilotAccount({
                accountId: "free-1",
                displayName: "free@example.com",
                libraryName: "free",
                logicalLabels: ["青铜级别服务"],
                logicalGroupIds: ["bronze-service"],
              }),
              pilotAccount({
                accountId: "plus-1",
                displayName: "plus@example.com",
                libraryName: "plus",
                logicalLabels: ["青铜级别服务"],
                logicalGroupIds: ["bronze-service"],
              }),
            ],
          }),
        ],
        groupOptions: [{ value: "bronze-service", label: "青铜级别服务" }],
      }),
    );

    await user.click(screen.getByRole("button", { name: /^Managed OpenAI/ }));
    expect(within(screen.getByRole("table", { name: "凭据池列表" })).getByText("free@example.com")).toBeInTheDocument();
    expect(within(screen.getByRole("table", { name: "凭据池列表" })).getByText("plus@example.com")).toBeInTheDocument();
    const freeRow = document.querySelector('[data-account-row="free-1"]') as HTMLElement;
    expect(freeRow.querySelectorAll(".nt-cp-pill")).toHaveLength(2);
    await user.click(screen.getByRole("button", { name: "plus@example.com" }));
    await user.click(screen.getByRole("tab", { name: "账号配置" }));
    expect(screen.getByRole("combobox", { name: "调整 plus@example.com 分组池" })).toHaveTextContent("青铜级别服务");
    expect(screen.queryByRole("combobox", { name: "调整 free@example.com 分组池" })).not.toBeInTheDocument();
  });

  it("deduplicates default library/group pills and aligns child status columns across varying text lengths", async () => {
    const user = userEvent.setup();
    renderWorkspace(
      workspaceProps({
        pilotSections: [
          pilotSection({
            directAccounts: [
              pilotAccount({
                accountId: "acc-short",
                displayName: "百倍 API 1",
                enabled: false,
                libraryName: "default",
                logicalLabels: ["default"],
              }),
              pilotAccount({
                accountId: "acc-long",
                displayName: "百倍 API 3 备用长名称账号",
                enabled: true,
                statusLabel: "待观测",
                libraryName: "default",
                logicalLabels: ["default"],
              }),
            ],
          }),
        ],
      }),
    );

    await user.click(screen.getByRole("button", { name: /^Managed OpenAI/ }));
    const shortRow = document.querySelector('[data-account-row="acc-short"]') as HTMLElement;
    const longRow = document.querySelector('[data-account-row="acc-long"]') as HTMLElement;
    expect(within(shortRow).getAllByText("default")).toHaveLength(1);
    expect(within(longRow).getAllByText("default")).toHaveLength(1);
    expect(shortRow.querySelector(".nt-cp-status-main--child")).not.toBeNull();
    expect(longRow.querySelector(".nt-cp-status-main--child")).not.toBeNull();
    expect(within(shortRow).getByText("停用")).toBeInTheDocument();
    expect(within(longRow).getByText("待观测")).toBeInTheDocument();
  });

  it("paginates >10 accounts per expanded provider and filters via search", async () => {
    const user = userEvent.setup();
    const accounts = Array.from({ length: 21 }, (_, index) =>
      pilotAccount({
        accountId: `acct-${index + 1}`,
        displayName: `account-${index + 1}@example.com`,
        libraryName: "free",
      }),
    );
    renderWorkspace(workspaceProps({ pilotSections: [pilotSection({ directAccounts: accounts })] }));
    await user.click(screen.getByRole("button", { name: /^Managed OpenAI/ }));
    expect(screen.getByRole("button", { name: "account-10@example.com" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "account-21@example.com" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "3" }));
    expect(screen.getByRole("button", { name: "account-21@example.com" })).toBeInTheDocument();
    await user.type(screen.getByRole("searchbox", { name: "搜索凭据" }), "account-1@");
    expect(screen.getByRole("button", { name: "account-1@example.com" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "account-21@example.com" })).not.toBeInTheDocument();
  });

  it("shows account quota, provider aggregate quota, and hides the strip when quota is missing", async () => {
    const user = userEvent.setup();
    renderWorkspace(
      workspaceProps({
        pilotSections: [
          pilotSection({
            directAccounts: [
              pilotAccount({
                accountId: "quota-1",
                displayName: "quota@example.com",
                quotaRemainingUsd: 3.5,
                quota: {
                  providerAccountId: "managed-provider",
                  providerCredentialId: "quota-1",
                  providerType: "openai",
                  source: "cache",
                  status: "ready",
                  ready: true,
                  checkedAt: "2026-08-19T04:00:00Z",
                  nextCheckAt: "2026-08-19T04:05:00Z",
                  nextResetAt: "2026-08-20T00:00:00Z",
                  planType: "free",
                  representativeClaim: null,
                  windows: [
                    {
                      key: "daily",
                      label: "Daily",
                      usedPercent: 25,
                      remainingRatio: 0.75,
                      limitWindowSeconds: 86_400,
                      resetAt: "2026-08-20T00:00:00Z",
                      resetAfterSeconds: 3600,
                    },
                  ],
                  error: null,
                  rawData: {},
                },
              }),
              pilotAccount({ accountId: "quota-none", displayName: "empty@example.com" }),
            ],
          }),
        ],
      }),
    );

    const parentRow = document.querySelector('[data-provider-row="managed-provider"]') as HTMLElement;
    const providerQuota = parentRow.querySelector('[data-quota-scope="provider"]');
    expect(providerQuota).toHaveTextContent("75%");
    expect(providerQuota).toHaveTextContent("≈$3.50");

    await user.click(within(parentRow).getByRole("button", { name: /^Managed OpenAI/ }));
    const quotaRow = document.querySelector('[data-account-row="quota-1"]') as HTMLElement;
    expect(quotaRow.querySelector('[data-quota-scope="account"]')).toHaveTextContent("75%");
    expect(quotaRow.querySelector('[data-quota-scope="account"]')).toHaveTextContent("≈$3.50");
    expect(quotaRow.querySelectorAll("[data-quota-window]")).toHaveLength(1);

    const emptyRow = document.querySelector('[data-account-row="quota-none"]') as HTMLElement;
    expect(emptyRow.querySelector('[data-quota-scope="account"]')).toBeNull();
  });

  it("renders a categorized account only once when category data overlaps", async () => {
    const user = userEvent.setup();
    const sharedAccount = pilotAccount({ accountId: "shared-account" });
    renderWorkspace(
      workspaceProps({
        pilotSections: [
          pilotSection({
            supportsIdentityCategories: true,
            directAccounts: [],
            identityCategories: [
              {
                id: "free",
                label: "Free",
                count: 1,
                poolTargetSize: 5,
                autoRefillEnabled: false,
                autoPruneEnabled: false,
                accounts: [sharedAccount],
              },
              {
                id: "plus",
                label: "Plus",
                count: 1,
                poolTargetSize: 5,
                autoRefillEnabled: false,
                autoPruneEnabled: false,
                accounts: [sharedAccount],
              },
            ],
          }),
        ],
      }),
    );

    await user.click(screen.getByRole("button", { name: /^Managed OpenAI/ }));
    expect(screen.getAllByRole("button", { name: "Account 1" })).toHaveLength(1);
  });

  it("routes inline account row and detail actions through the existing account callbacks", async () => {
    const user = userEvent.setup();
    const onToggleDispatch = vi.fn();
    const onEdit = vi.fn();
    const onRemove = vi.fn();
    const onOpenProbe = vi.fn();
    const onSetAccountGroup = vi.fn();
    renderWorkspace(
      workspaceProps({
        onToggleDispatch,
        onEdit,
        onRemove,
        onOpenProbe,
        onSetAccountGroup,
        groupOptions: [
          { value: "all", label: "全部分组" },
          { value: "bronze", label: "青铜级别服务" },
        ],
      }),
    );

    await user.click(screen.getByRole("button", { name: /^Managed OpenAI/ }));
    const childRow = document.querySelector('[data-account-row="acct-1"]') as HTMLElement;

    await user.click(within(childRow).getByRole("button", { name: "编辑账号 Account 1" }));
    expect(onEdit).toHaveBeenCalledWith("managed-provider", "acct-1");

    await user.click(within(childRow).getByRole("button", { name: "测试账号 Account 1" }));
    expect(onOpenProbe).toHaveBeenCalledWith("managed-provider", expect.objectContaining({ accountId: "acct-1" }));

    await user.click(within(childRow).getByRole("switch", { name: "调度 Account 1" }));
    expect(onToggleDispatch).toHaveBeenCalledWith("managed-provider", "acct-1", false);

    await user.click(within(childRow).getByRole("button", { name: "Account 1" }));
    await user.click(screen.getByRole("tab", { name: "账号配置" }));
    const library = document.querySelector(".nt-credential-account-settings") as HTMLElement;
    await user.click(within(library).getByRole("combobox", { name: "调整 Account 1 分组池" }));
    await user.click(screen.getByRole("option", { name: "青铜级别服务" }));
    expect(onSetAccountGroup).toHaveBeenCalledWith("acct-1", "bronze");
    await user.click(screen.getByRole("button", { name: "关闭" }));

    await user.click(within(childRow).getByRole("button", { name: "删除账号 Account 1" }));
    await user.click(screen.getByRole("button", { name: "删除" }));
    expect(onRemove).toHaveBeenCalledWith("managed-provider", "acct-1", "Account 1");
  });

  it("offers account creation for an empty provider directory", async () => {
    const user = userEvent.setup();
    const onAddExplicit = vi.fn();
    renderWorkspace(
      workspaceProps({
        onAddExplicit,
        pilotSections: [pilotSection({ hasExplicitAccounts: false, directAccounts: [] })],
      }),
    );

    await user.click(screen.getByRole("button", { name: /^Managed OpenAI/ }));
    expect(screen.getByText("尚未添加账号")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "添加账号" }));
    expect(onAddExplicit).toHaveBeenCalledWith("managed-provider");
  });
});
