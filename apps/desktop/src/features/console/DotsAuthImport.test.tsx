import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { NeuroProvider } from "@neuro/ui";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import { DotsAuthImport } from "./DotsAuthImport";
import { DOTS_AUTH_MAX_BYTES } from "./dotsAuthMaterial";

beforeEach(() => localStorage.setItem("gateway-ui-locale", "zh-CN"));
const source = '{"tokens":{"access_token":"fixture-token","account_id":"fixture-account","refresh_token":"never-save"}}';
function setup(overrides: Partial<Parameters<typeof DotsAuthImport>[0]> = {}) {
  const props = { disabled: false, hasSecretAccess: true, resetKey: "account-a",
    onRequestSecretAccess: vi.fn(), onMaterial: vi.fn(), ...overrides };
  const element = (next = props) => <NeuroProvider><UiLocaleProvider><DotsAuthImport {...next} /></UiLocaleProvider></NeuroProvider>;
  const view = render(element());
  return { props, view, rerender: (update: Partial<typeof props>) => view.rerender(element({ ...props, ...update })) };
}

it("requires a secret grant and never reads a file automatically", () => {
  const { props } = setup({ hasSecretAccess: false });
  expect(screen.queryByLabelText("Dots 认证 JSON")).not.toBeInTheDocument();
  expect(screen.queryByLabelText("选择 Dots 认证文件")).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "授权导入 ChatGPT 账号" }));
  expect(props.onRequestSecretAccess).toHaveBeenCalledOnce();
  expect(props.onMaterial).not.toHaveBeenCalled();
});

it("projects pasted auth directly without inserting it into the single-line input", () => {
  const { props } = setup();
  const input = screen.getByLabelText("Dots 认证 JSON");
  expect(input).toHaveAttribute("type", "text");
  expect(screen.getByLabelText("认证 JSON")).toBe(input);
  expect(screen.queryByRole("button", { name: "提取 Dots 凭据" })).not.toBeInTheDocument();
  expect(fireEvent.paste(input, { clipboardData: { getData: () => source } })).toBe(false);
  expect(props.onMaterial).toHaveBeenCalledOnce();
  expect(props.onMaterial).toHaveBeenCalledWith({ accessToken: "fixture-token", accountId: "fixture-account" });
  expect(input).toHaveValue("");
  expect(screen.getByRole("status")).toHaveTextContent("尚未验证上游");
});

it("clears malformed raw material without changing the existing credential or echoing private input", () => {
  const { props } = setup();
  fireEvent.change(screen.getByLabelText("Dots 认证 JSON"), { target: { value: "private-broken-json" } });
  fireEvent.click(screen.getByRole("button", { name: "提取 Dots 凭据" }));
  expect(props.onMaterial).not.toHaveBeenCalled();
  expect(screen.getByLabelText("Dots 认证 JSON")).toHaveValue("");
  expect(screen.getByText(/原凭据未改变/)).toBeInTheDocument();
  expect(document.body.textContent).not.toContain("private-broken-json");
});

it("bounds pasted UTF-8 data and refuses oversized files before reading them", () => {
  const { props } = setup();
  fireEvent.change(screen.getByLabelText("Dots 认证 JSON"), { target: { value: "中".repeat(50_000) } });
  expect(screen.getByLabelText("Dots 认证 JSON")).toHaveValue("");
  const text = vi.fn();
  fireEvent.change(screen.getByLabelText("选择 Dots 认证文件"), { target: { files: [{ size: DOTS_AUTH_MAX_BYTES + 1, text }] } });
  expect(text).not.toHaveBeenCalled();
  expect(props.onMaterial).not.toHaveBeenCalled();
  expect(screen.getByText("Dots 认证材料不能超过 128 KiB。")).toBeInTheDocument();
});

it("reads only a user-selected file and drops all non-projected fields", async () => {
  const { props } = setup();
  const text = vi.fn().mockResolvedValue(source);
  await act(async () => fireEvent.change(screen.getByLabelText("选择 Dots 认证文件"), { target: { files: [{ size: source.length, text }] } }));
  expect(text).toHaveBeenCalledOnce();
  expect(props.onMaterial).toHaveBeenCalledWith({ accessToken: "fixture-token", accountId: "fixture-account" });
  expect(screen.getByLabelText("Dots 认证 JSON")).toHaveValue("");
});

it.each(["grant", "account", "disabled", "unmount"])("fences late file reads after %s changes", async (change) => {
  const onReadingChange = vi.fn();
  const state = setup({ onReadingChange });
  let finish!: (value: string) => void;
  const text = vi.fn(() => new Promise<string>((resolve) => { finish = resolve; }));
  fireEvent.change(screen.getByLabelText("选择 Dots 认证文件"), { target: { files: [{ size: source.length, text }] } });
  expect(onReadingChange).toHaveBeenLastCalledWith(true);
  expect(screen.getByLabelText("Dots 认证 JSON")).toBeDisabled();
  if (change === "grant") state.rerender({ hasSecretAccess: false });
  else if (change === "account") state.rerender({ resetKey: "account-b" });
  else if (change === "disabled") state.rerender({ disabled: true });
  else state.view.unmount();
  await act(async () => { finish(source); });
  expect(onReadingChange).toHaveBeenLastCalledWith(false);
  expect(state.props.onMaterial).not.toHaveBeenCalled();
  if (change === "grant") state.rerender({ hasSecretAccess: true });
  if (change !== "unmount") expect(screen.getByLabelText("Dots 认证 JSON")).toHaveValue("");
});

it("clears pending paste when secret access is revoked", () => {
  const state = setup();
  fireEvent.change(screen.getByLabelText("Dots 认证 JSON"), { target: { value: source } });
  state.rerender({ hasSecretAccess: false });
  state.rerender({ hasSecretAccess: true });
  expect(screen.getByLabelText("Dots 认证 JSON")).toHaveValue("");
  expect(state.props.onMaterial).not.toHaveBeenCalled();
});

it("reports file read errors without filename, exception detail or credential mutation", async () => {
  const { props } = setup();
  const text = vi.fn().mockRejectedValue(new Error("private-path-or-token"));
  await act(async () => fireEvent.change(screen.getByLabelText("选择 Dots 认证文件"), { target: { files: [{ size: 1, text }] } }));
  expect(screen.getByText("Dots 认证文件读取失败。原凭据未改变。")).toBeInTheDocument();
  expect(document.body.textContent).not.toContain("private-path-or-token");
  expect(props.onMaterial).not.toHaveBeenCalled();
});
