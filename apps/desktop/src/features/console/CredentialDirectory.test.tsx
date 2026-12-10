import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { pilotAccount, pilotSection, renderWorkspace, workspaceProps } from "./AccountsLedgerWorkspace.fixtures";
import type { AccountsLedgerPilotSection } from "./accountsLedgerTypes";
import { providerAccessKind, providerAccessLabel } from "./providerAccessKind";

it("renders the two-level tree table and keeps provider/account statistics independent", async () => {
  const user = userEvent.setup();
  renderWorkspace(
    workspaceProps({
      pilotSections: [
        pilotSection({
          directAccounts: [
            pilotAccount({ requestCount: 17, supportedModels: ["gpt-5.4"] }),
            pilotAccount({ accountId: "two", displayName: "Account 2", requestCount: 29, supportedModels: ["gpt-5.4-mini"] }),
          ],
        }),
      ],
    }),
  );

  const parentRow = document.querySelector('[data-provider-row="managed-provider"]') as HTMLElement;
  expect(parentRow).not.toBeNull();
  expect(within(parentRow).getByText("46")).toBeVisible();
  expect(parentRow.querySelector("[data-provider-icon]")).toHaveAttribute("data-provider-icon", "openai");

  await user.click(within(parentRow).getByRole("button", { name: /^Managed OpenAI/ }));
  const child1 = document.querySelector('[data-account-row="acct-1"]') as HTMLElement;
  const child2 = document.querySelector('[data-account-row="two"]') as HTMLElement;
  expect(within(child1).getByText("17")).toBeVisible();
  expect(within(child2).getByText("29")).toBeVisible();

  await user.click(within(child1).getByRole("button", { name: "查看 Account 1 模型调用" }));
  const modelsModal = screen.getByRole("dialog", { name: "模型调用" });
  expect(within(modelsModal).getByRole("group", { name: "模型筛选" })).toBeVisible();
  expect(within(modelsModal).getByRole("searchbox", { name: "搜索模型" })).toBeVisible();
  expect(within(modelsModal).getByRole("columnheader", { name: "近期可用" })).toBeVisible();
  expect(within(modelsModal).getByText("gpt-5.4")).toBeVisible();
  await user.click(within(modelsModal).getByRole("button", { name: "关闭" }));

  await user.click(within(child1).getByRole("button", { name: "Account 1" }));
  const trafficDialog = screen.getByRole("dialog", { name: "Account 1" });
  expect(within(trafficDialog).getByRole("tab", { name: "模型调用", selected: true })).toBeVisible();
  expect(within(trafficDialog).getByText("gpt-5.4")).toBeVisible();
  await user.click(within(trafficDialog).getByRole("button", { name: "关闭" }));
  expect(screen.queryByRole("dialog", { name: "Account 1" })).not.toBeInTheDocument();
});

it("preserves provider actions, status filters, and locked dispatch", async () => {
  const user = userEvent.setup();
  const props = workspaceProps({ editorLocked: true });
  renderWorkspace(props);

  const statusGroup = screen.getByRole("group", { name: "凭据状态筛选" });
  expect(within(statusGroup).getByRole("button", { name: "全部" })).toHaveTextContent(/^全部$/);
  expect(within(statusGroup).getByRole("button", { name: /^可用/ })).toBeVisible();
  expect(within(statusGroup).getByRole("button", { name: /^异常/ })).toBeVisible();
  expect(within(statusGroup).getByRole("button", { name: /^停用/ })).toBeVisible();

  expect(screen.getByRole("button", { name: /添加账号 · Managed OpenAI/ })).toBeDisabled();
  expect(screen.getByRole("checkbox", { name: /Managed OpenAI 服务商调度/ })).toBeDisabled();
  await user.click(screen.getByRole("button", { name: /服务商设置 · Managed OpenAI/ }));
  expect(screen.getByRole("dialog", { name: "服务商设置" })).toBeVisible();
});

it("preserves the full name, brand and two unobserved accounts in the provider directory", async () => {
  const user = userEvent.setup();
  const label = "NVIDIA 凭据池 " + "LongUnbrokenName".repeat(30);
  renderWorkspace(workspaceProps({ pilotSections: [pilotSection({
    providerId: "nvidia", providerIds: ["nvidia"], providerPreset: "nvidia-openai",
    providerLabel: label, poolTargetSize: 30,
    directAccounts: ["First credential", "Second credential"].map((displayName) => pilotAccount({
      providerId: "nvidia", accountId: displayName, displayName, statusLabel: "待观测", requestCount: 0,
    })),
  })] }));

  const expand = screen.getByRole("button", { name: (name) => name.startsWith(label) });
  expect(expand.querySelector('[data-provider-icon="nvidia"] svg')).not.toBeNull();
  const row = within(expand.closest("tr")!);
  expect(row.getByText("0/2 可用")).toBeVisible();
  const availability = row.getByRole("group", { name: `${label} 可用分格` });
  expect(within(availability).getAllByRole("img")).toEqual([within(availability).getByRole("img", { name: "暂无调用数据" })]);
  await user.click(expand);
  for (const displayName of ["First credential", "Second credential"]) {
    const account = screen.getByRole("button", { name: displayName });
    expect(within(account.closest("tr")!).getByText("待观测")).toBeVisible();
  }
});

it("mounts settings only for the provider selected by the user", async () => {
  const user = userEvent.setup();
  const renderProviderSettings = vi.fn((section: AccountsLedgerPilotSection) => <span>Settings for {section.providerLabel}</span>);
  renderWorkspace(workspaceProps({ renderProviderSettings, pilotSections: [
    pilotSection(),
    pilotSection({ providerId: "second", providerIds: ["second"], providerLabel: "Second provider" }),
  ] }));

  expect(renderProviderSettings).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "服务商设置 · Second provider" }));
  const dialog = screen.getByRole("dialog", { name: "服务商设置" });
  expect(within(dialog).getByText("Settings for Second provider")).toBeVisible();
  expect(renderProviderSettings.mock.calls).not.toHaveLength(0);
  expect(renderProviderSettings.mock.calls.every(([section]) => section.providerId === "second")).toBe(true);
});

it("classifies custom compatibility metadata without renaming legacy labels", () => {
  expect(providerAccessKind({ adapter: "openai_compatible" })).toBe("custom");
  expect(providerAccessKind({ adapter: "openai_compatible", providerPreset: "openai" })).toBe("api");
  expect(providerAccessLabel({ adapter: "openai_compatible", providerLabel: "relay-api" })).toBe("relay-api");
});
