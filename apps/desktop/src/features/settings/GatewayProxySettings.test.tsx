import { act, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { deferred, renderWithProviders } from "../console/BrowserConsoleApp.render-fixture";
import { GatewayProxySettings } from "./GatewayProxySettings";

const api = vi.hoisted(() => ({ load: vi.fn(), save: vi.fn(), test: vi.fn() }));
vi.mock("./gatewayProxyApi", () => ({ gatewayProxyApi: () => api }));
vi.mock("../../session/useManagementSession", () => ({
  useManagementSession: () => ({ phase: "authenticated", managementToken: "test-management" }),
}));
const initial = { mode: "auto", url: "", effectiveMode: "auto", restartRequired: false };

beforeEach(() => {
  vi.resetAllMocks();
  localStorage.clear();
  api.load.mockResolvedValue(initial);
});

it("tests the unsaved custom capsule draft, then saves with explicit restart feedback", async () => {
  api.test.mockResolvedValue({ ok: true, latencyMs: 12 });
  api.save.mockResolvedValue({ ...initial, mode: "custom", url: "http://127.0.0.1:7890/", restartRequired: true });
  renderWithProviders(<GatewayProxySettings />);
  const user = userEvent.setup();
  const modeSelect = screen.getByRole("combobox", { name: "代理模式" });
  await waitFor(() => expect(modeSelect).toBeEnabled());
  await user.selectOptions(modeSelect, "custom");
  await user.type(screen.getByRole("textbox", { name: "代理主机" }), "127.0.0.1");
  await user.type(screen.getByRole("textbox", { name: "代理端口" }), "7890");
  await user.click(screen.getByRole("button", { name: "测试" }));
  expect(await screen.findByText("HTTPS 测试通过 · 12 ms")).toBeInTheDocument();
  expect(api.test).toHaveBeenCalledWith(
    "test-management",
    { mode: "custom", url: "http://127.0.0.1:7890" },
    expect.any(AbortSignal),
  );
  expect(api.save).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "保存" }));
  expect(await screen.findByText("代理设置已保存，重启当前网关后生效。")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "保存" })).toBeDisabled();
});

it("does not pretend unavailable backend settings were loaded", async () => {
  api.load.mockRejectedValue(new Error("private-server-details"));
  renderWithProviders(<GatewayProxySettings />);
  expect(await screen.findByRole("alert")).not.toHaveTextContent("private-server-details");
  expect(screen.getByRole("combobox", { name: "代理模式" })).toBeDisabled();
});

it("round-trips an existing bracketed HTTPS IPv6 proxy", async () => {
  api.load.mockResolvedValue({ ...initial, mode: "custom", url: "https://[::1]:7890/" });
  api.test.mockResolvedValue({ ok: true, latencyMs: 12 });
  renderWithProviders(<GatewayProxySettings />);
  const protocol = await screen.findByRole("combobox", { name: "代理协议" });
  expect(protocol).toHaveValue("https");
  expect(screen.queryByRole("option", { name: "socks5://" })).not.toBeInTheDocument();
  expect(screen.getByRole("textbox", { name: "代理主机" })).toHaveValue("[::1]");
  expect(screen.getByRole("textbox", { name: "代理端口" })).toHaveValue("7890");
  await userEvent.click(screen.getByRole("button", { name: "测试" }));
  expect(api.test).toHaveBeenCalledWith(
    "test-management", { mode: "custom", url: "https://[::1]:7890" }, expect.any(AbortSignal),
  );
});

it("auto-saves non-custom proxy mode changes and cancels a pending request on unmount", async () => {
  const pending = deferred<typeof initial>();
  api.save.mockReturnValue(pending.promise);
  const { unmount } = renderWithProviders(<GatewayProxySettings />);
  const modeSelect = screen.getByRole("combobox", { name: "代理模式" });
  await waitFor(() => expect(modeSelect).toBeEnabled());
  const user = userEvent.setup();
  await user.selectOptions(modeSelect, "off");
  const signal = api.save.mock.calls[0][2] as AbortSignal;
  expect(api.save).toHaveBeenCalledWith("test-management", { mode: "off", url: "" }, expect.any(AbortSignal));
  unmount();
  expect(signal.aborted).toBe(true);
  await act(async () => pending.resolve({ ...initial, mode: "off" }));
});
