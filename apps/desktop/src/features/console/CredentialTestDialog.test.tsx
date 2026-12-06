import { render as renderBase, screen } from "@testing-library/react";
import { NeuroProvider } from "@neuro/ui";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import type { ConsoleRouteDocument } from "../../api/contracts";
import { CredentialTestDialog } from "./CredentialTestDialog";
import { defaultTestPolicy, testScopeKey } from "./credentialTestPolicyDocument";
import { pilotAccount, pilotSection } from "./AccountsLedgerWorkspace.fixtures";
const render = (ui: Parameters<typeof renderBase>[0]) => renderBase(ui, { wrapper: NeuroProvider });

const document: ConsoleRouteDocument = {
  providers: [{
    id: "managed-provider", supported_models: ["a", "b"],
    test_policy: { ...defaultTestPolicy(), intervalMinutes: 30 },
    credentials: [{ id: "one", test_policy: { ...defaultTestPolicy(), intervalMinutes: 15, modelSelection: "selected", models: ["a"] } }, { id: "two" }],
  }], model_routes: [], aliases: {}, account_groups: []
};
function props() {
  const t = (zh: string) => zh;
  const section = pilotSection({ directAccounts: [pilotAccount({ accountId: "one" }), pilotAccount({ accountId: "two" })] });
  return {
    document, initialTab: "auto" as const, onProbe: vi.fn().mockResolvedValue(undefined), onSave: vi.fn().mockReturnValue(true),
    probe: {
      t, section, closePilotActionDialog: vi.fn(), providerProbeBusy: false, providerProbeError: null,
      providerProbeResponse: null, draftDirty: false, draftMatchesActiveRevision: true
    },
    schedule: {
      t, section, closePilotActionDialog: vi.fn(), editorLocked: false, pilotScheduleEnabled: false,
      setPilotScheduleEnabled: vi.fn(), pilotScheduleIntervalMinutes: "60", setPilotScheduleIntervalMinutes: vi.fn(), applyProviderProbeSchedule: vi.fn()
    }
  };
}

it("keeps the same form, partial models/cases and temporary input across modes and telemetry", async () => {
  const user = userEvent.setup(); const p = props(); const view = render(<CredentialTestDialog {...p} />);
  const form = screen.getByRole("group", { name: "测试计划配置" });
  await user.click(screen.getByRole("button", { name: "测试模型选择" }));
  await user.click(screen.getByRole("checkbox", { name: "b" }));
  await user.click(screen.getByRole("checkbox", { name: /计算能力/ }));
  await user.click(screen.getByRole("button", { name: "+ 用例" }));
  await user.type(screen.getByRole("textbox", { name: "临时提示词" }), "unsent temporary prompt");
  view.rerender(<CredentialTestDialog {...p} probe={{ ...p.probe, section: { ...p.probe.section } }} />);
  expect(screen.getByRole("group", { name: "测试计划配置" })).toBe(form);
  expect(screen.getByRole("checkbox", { name: "a" })).toBeChecked();
  expect(screen.getByRole("checkbox", { name: "b" })).not.toBeChecked();
  expect(screen.getByRole("checkbox", { name: /计算能力/ })).toBeChecked();
  expect(screen.getByRole("textbox", { name: "临时提示词" })).toHaveValue("unsent temporary prompt");
  expect(p.onProbe).not.toHaveBeenCalled();
});

it("restores independent drafts after inheritance toggles and scope roundtrips", async () => {
  const user = userEvent.setup(); const p = props(); render(<CredentialTestDialog {...p} />);
  const scopeKind = screen.getByRole("combobox", { name: "策略配置对象" });
  await user.selectOptions(scopeKind, "account");
  const scope = screen.getByRole("combobox", { name: "选择账户" });
  const accountKey = testScopeKey({ kind: "account", providerId: "managed-provider", id: "one" });
  await user.selectOptions(scope, accountKey);
  const interval = screen.getByRole("spinbutton", { name: "执行间隔（分钟）" });
  await user.clear(interval); await user.type(interval, "17");
  await user.click(screen.getByRole("checkbox", { name: "继承" }));
  expect(interval).toHaveValue(30); expect(interval).toBeDisabled();
  await user.click(screen.getByRole("checkbox", { name: "继承" }));
  expect(interval).toHaveValue(17);
  await user.click(screen.getByRole("button", { name: "测试模型选择" }));
  expect(screen.getByRole("checkbox", { name: "a" })).toBeChecked();
  await user.selectOptions(scopeKind, "pool");
  await user.selectOptions(scopeKind, "account");
  expect(interval).toHaveValue(17);
  expect(screen.queryByRole("button", { name: "清空账户" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "保存" }));
  expect(p.onSave).toHaveBeenCalledWith({ kind: "account", providerId: "managed-provider", id: "one" }, expect.objectContaining({ intervalMinutes: 17, models: ["a"] }));
});

it("preserves a pasted multiline prompt in the saved test policy", async () => {
  const user = userEvent.setup();
  const p = props();
  render(<CredentialTestDialog {...p} />);
  const prompt = "Return the following code verbatim:\nif (ready) {\n  run();\n}";
  await user.click(screen.getByRole("button", { name: "+ 用例" }));
  await user.click(screen.getByRole("textbox", { name: "临时提示词" }));
  await user.paste(prompt);
  await user.click(screen.getByRole("button", { name: "加入测试集" }));
  await user.click(screen.getByRole("button", { name: "保存" }));
  expect(p.onSave).toHaveBeenCalledWith({ kind: "pool", providerId: "managed-provider" },
    expect.objectContaining({ cases: expect.arrayContaining([expect.objectContaining({ prompt })]) }));
});

it("does not load results or send calls inside the configuration editor until switching to IQ board", async () => {
  const user = userEvent.setup();
  const p = props(); const first = vi.fn().mockResolvedValue(undefined); const authorized = vi.fn().mockResolvedValue(undefined);
  const view = render(<CredentialTestDialog {...p} onLoadResults={first} />);
  expect(first).not.toHaveBeenCalled();
  view.rerender(<CredentialTestDialog {...p} onLoadResults={authorized} />);
  expect(authorized).not.toHaveBeenCalled();
  expect(p.onProbe).not.toHaveBeenCalled();
  await user.click(screen.getByRole("tab", { name: "IQ 看板" }));
  expect(authorized).toHaveBeenCalledWith("managed-provider", undefined, { includePlans: true });
});

it("reads IQ history only for the locked account when opened from its account row", async () => {
  const user = userEvent.setup();
  const onLoadResults = vi.fn().mockResolvedValue(undefined);
  render(<CredentialTestDialog {...props()} scopeLocked
    initialScope={{ kind: "account", providerId: "managed-provider", id: "two" }}
    onLoadResults={onLoadResults} />);
  expect(onLoadResults).not.toHaveBeenCalled();
  await user.click(screen.getByRole("tab", { name: "IQ 看板" }));
  expect(onLoadResults).toHaveBeenCalledExactlyOnceWith(
    "managed-provider", { kind: "account", id: "two" }, { includePlans: true },
  );
});

it("keeps the feedback slot, preserves error priority and omits empty notices", async () => {
  const p = props();
  const view = render(<CredentialTestDialog {...p} />);
  const slot = view.container.ownerDocument.querySelector(".nt-test-footer-status");
  expect(slot).toBeInTheDocument();
  expect(screen.queryByRole("status")).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(screen.getByRole("status")).toHaveTextContent("已更新");
  expect(screen.getByRole("status")).toHaveClass("n-notice", "n-tone-success");
  view.rerender(<CredentialTestDialog {...p} probe={{ ...p.probe, providerProbeError: "probe failed" }} />);
  expect(screen.getByRole("alert")).toHaveTextContent("probe failed");
  expect(view.container.ownerDocument.querySelector(".nt-test-footer-status")).toBe(slot);
  view.rerender(<CredentialTestDialog {...p} embedded probe={{ ...p.probe, providerProbeError: "probe failed" }} />);
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  expect(p.onProbe).not.toHaveBeenCalled();
});
