import { NeuroProvider } from "@neuro/ui";
import "@testing-library/jest-dom/vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import { CredentialDialog, type CredentialDialogProps } from "./CredentialDialog";
import type { AccountDiscovery } from "./accountDiscovery";

const discovery: AccountDiscovery = {
  source_url: "https://fixture.test", api_base: "https://fixture.test/v1", protocol: "chat_completions",
  models: ["chat-only", "messages-only", "unverified"], verified_models: ["chat-only"], checked_at: "now", binding: "fixture",
  protocols: [
    { protocol: "chat_completions", api_base: "https://fixture.test/v1", verified_models: ["chat-only"], failed_models: [] },
    { protocol: "messages", api_base: "https://fixture.test/claude/v1", verified_models: ["messages-only"], failed_models: [] },
  ],
};
beforeEach(() => localStorage.setItem("gateway-ui-locale", "zh-CN"));
function setup(overrides: Partial<CredentialDialogProps> = {}) {
  const props: CredentialDialogProps = {
    open: true, mode: "edit", providerOptions: [{ id: "pool", label: "Pool" }], existingCredentialIds: ["account"],
    initialValue: {
      providerId: "pool", credentialId: "account", accountName: "Account", enabled: false,
      baseUrl: "", supportedModelsText: "", apiKeyOperation: "keep", apiKeyValue: "", discovery
    },
    locked: false, hasSecretAccess: true, onOpenChange: vi.fn(), onRequestSecretAccess: vi.fn(), onSubmit: vi.fn(),
    discoveryProvider: () => ({ baseUrl: discovery.source_url }), onDiscover: vi.fn().mockResolvedValue(discovery),
    onRevealKey: vi.fn().mockResolvedValue("fixture-secret"), ...overrides,
  };
  const view = render(<NeuroProvider><UiLocaleProvider><CredentialDialog {...props} /></UiLocaleProvider></NeuroProvider>);
  return { props, view };
}

it("uses only the OAuth save flow for OAuth account creation", () => {
  const { props } = setup({
    mode: "add", initialValue: null,
    renderAuthentication: () => <button type="button">保存到凭证池</button>
  });
  expect(screen.getByRole("button", { name: "保存到凭证池" })).toBeEnabled();
  expect(screen.queryByRole("button", { name: /^保存$/ })).not.toBeInTheDocument();
  expect(screen.queryByLabelText("API Key")).not.toBeInTheDocument();
  expect(screen.queryByLabelText("账号 ID")).not.toBeInTheDocument();
  fireEvent.submit(screen.getByLabelText("Provider").closest("form")!);
  expect(props.onSubmit).not.toHaveBeenCalled();
});

it("imports an existing Codex token only with explicit account identity and secret access", async () => {
  const { props } = setup({
    mode: "add", initialValue: null, supportsBasispoints: () => true,
    discoveryProvider: () => null, renderAuthentication: () => <button type="button">保存到凭证池</button>,
    onDiscoverChatgptModels: vi.fn().mockResolvedValue({
      clientVersion: "0.155.1", checkedAt: "now",
      models: [{ slug: "fixture-model", visibility: "list", supported_in_api: true }]
    })
  });
  fireEvent.change(screen.getByLabelText("录入方式"), { target: { value: "token" } });
  expect(screen.queryByRole("button", { name: "保存到凭证池" })).not.toBeInTheDocument();
  fireEvent.change(screen.getByLabelText("账号 ID"), { target: { value: "codex-import" } });
  fireEvent.change(screen.getByLabelText("API Key"), { target: { value: "fixture-access-token" } });
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).not.toHaveBeenCalled();
  expect(screen.getByRole("alert")).toHaveTextContent("ChatGPT Account ID");
  fireEvent.change(screen.getByLabelText("ChatGPT Account ID"), { target: { value: "fixture-account" } });
  fireEvent.change(screen.getByLabelText("订阅分组"), { target: { value: "pro20x" } });
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  await waitFor(() => expect(props.onSubmit).toHaveBeenCalledWith(expect.objectContaining({
    chatgptAccountId: "fixture-account", chatgptGroup: "pro20x", apiKeyOperation: "replace", apiKeyValue: "fixture-access-token",
  })));
});

it("clears imported token material when switching back to OAuth", () => {
  setup({
    mode: "add", initialValue: null, supportsBasispoints: () => true,
    renderAuthentication: () => <button type="button">保存到凭证池</button>
  });
  fireEvent.change(screen.getByLabelText("录入方式"), { target: { value: "token" } });
  fireEvent.change(screen.getByLabelText("API Key"), { target: { value: "fixture-access-token" } });
  fireEvent.change(screen.getByLabelText("录入方式"), { target: { value: "oauth" } });
  fireEvent.change(screen.getByLabelText("录入方式"), { target: { value: "token" } });
  expect(screen.getByLabelText("API Key")).toHaveValue("");
  expect(screen.getByLabelText("ChatGPT Account ID")).toHaveValue("");
});

it("rejects a cleared imported token and never carries it to another provider", () => {
  const { props } = setup({
    mode: "add", initialValue: null, existingCredentialIds: [],
    providerOptions: [{ id: "pool", label: "Pool" }, { id: "other", label: "Other" }],
    supportsBasispoints: (id) => id === "pool", discoveryProvider: () => null,
    renderAuthentication: (id) => id === "pool" ? <span>OAuth</span> : null
  });
  fireEvent.change(screen.getByLabelText("Provider"), { target: { value: "pool" } });
  fireEvent.change(screen.getByLabelText("录入方式"), { target: { value: "token" } });
  fireEvent.change(screen.getByLabelText("ChatGPT Account ID"), { target: { value: "fixture-account" } });
  fireEvent.change(screen.getByLabelText("账号 ID"), { target: { value: "imported" } });
  fireEvent.change(screen.getByLabelText("API Key"), { target: { value: "fixture-token" } });
  fireEvent.change(screen.getByLabelText("API Key"), { target: { value: "" } });
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).not.toHaveBeenCalled();
  expect(screen.getByRole("alert")).toHaveTextContent("Access Token");
  fireEvent.change(screen.getByLabelText("API Key"), { target: { value: "fixture-token" } });
  fireEvent.change(screen.getByLabelText("Provider"), { target: { value: "other" } });
  expect(screen.getByLabelText("API Key")).toHaveValue("");
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).not.toHaveBeenCalled();
});

it("does not submit an imported token without secret access", () => {
  const { props } = setup({
    mode: "add", initialValue: null, hasSecretAccess: false,
    supportsBasispoints: () => true, renderAuthentication: () => <span>OAuth</span>
  });
  fireEvent.change(screen.getByLabelText("录入方式"), { target: { value: "token" } });
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onRequestSecretAccess).toHaveBeenCalled();
  expect(props.onSubmit).not.toHaveBeenCalled();
});

it.each(["basispoints", "native", "inherit"])("saves optional Codex channel %s without replacing secrets", (channel) => {
  const { props } = setup({ supportsBasispoints: () => true });
  fireEvent.change(screen.getByLabelText("Codex 调用通道"), { target: { value: channel } });
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).toHaveBeenCalledWith(expect.objectContaining({
    apiKeyOperation: "keep", codexBasispointsEnabled: channel === "inherit" ? undefined : channel === "basispoints",
  }));
});

it("uses compact fields and keeps enabled state without an extra toggle", () => {
  const { props } = setup();
  expect(screen.queryByLabelText("API Key 操作")).not.toBeInTheDocument();
  expect(screen.queryByLabelText("账号启用状态")).not.toBeInTheDocument();
  expect(screen.queryByText(/写入草稿/)).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).toHaveBeenCalledWith(expect.objectContaining({ enabled: false, apiKeyOperation: "keep" }));
});

it("shows only each protocol's verified models in independent disclosures", () => {
  setup();
  const chat = screen.getByText("Chat Completions").closest("details")!;
  const messages = screen.getByText("Anthropic Messages").closest("details")!;
  expect(chat).not.toHaveAttribute("open");
  fireEvent.click(within(chat).getByText("Chat Completions"));
  expect(chat).toHaveAttribute("open");
  expect(messages).not.toHaveAttribute("open");
  expect(within(chat).getByText("chat-only")).toBeInTheDocument();
  expect(within(chat).queryByText("messages-only")).not.toBeInTheDocument();
  expect(screen.queryByText("unverified")).not.toBeInTheDocument();
});

it("reveals the real key without replacing it just by viewing", async () => {
  const { props } = setup();
  fireEvent.click(screen.getByRole("button", { name: "显示 API Key" }));
  await waitFor(() => expect(screen.getByLabelText("API Key")).toHaveValue("fixture-secret"));
  expect(screen.getByLabelText("API Key")).toHaveAttribute("type", "text");
  fireEvent.click(screen.getByRole("button", { name: "隐藏 API Key" }));
  expect(screen.getByLabelText("API Key")).toHaveAttribute("type", "password");
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).toHaveBeenCalledWith(expect.objectContaining({ apiKeyOperation: "keep" }));
  expect(props.onDiscover).not.toHaveBeenCalled();
});

it("edits directly, refreshes once, and saves the matching discovery", async () => {
  const { props } = setup();
  fireEvent.change(screen.getByLabelText("API Key"), { target: { value: "replacement" } });
  fireEvent.click(screen.getByRole("button", { name: "刷新协议" }));
  await waitFor(() => expect(screen.getByRole("button", { name: "刷新协议" })).toBeEnabled());
  expect(props.onDiscover).toHaveBeenCalledWith({ baseUrl: discovery.source_url, apiKey: "replacement" }, expect.any(AbortSignal));
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onDiscover).toHaveBeenCalledTimes(1);
  expect(props.onSubmit).toHaveBeenCalledWith(expect.objectContaining({ apiKeyOperation: "replace", discovery }));
});

it("refreshes stored credentials without revealing secrets and preserves results on failure", async () => {
  const { props } = setup({ onDiscover: vi.fn().mockRejectedValue(new Error("fixture failure")) });
  fireEvent.click(screen.getByRole("button", { name: "刷新协议" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("fixture failure");
  expect(props.onDiscover).toHaveBeenCalledWith({ credentialId: "account" }, expect.any(AbortSignal));
  expect(screen.getByText("Chat Completions")).toBeInTheDocument();
  expect(props.onRevealKey).not.toHaveBeenCalled();
});

it("passes configured models to stored-account protocol discovery", async () => {
  const { props } = setup({ initialValue: {
    providerId: "pool", credentialId: "account", accountName: "Account", enabled: true,
    baseUrl: "", supportedModelsText: "known-text-model", apiKeyOperation: "keep", apiKeyValue: "", discovery,
  } });
  fireEvent.click(screen.getByRole("button", { name: "刷新协议" }));
  await waitFor(() => expect(props.onDiscover).toHaveBeenCalledWith(
    { credentialId: "account", models: ["known-text-model"] }, expect.any(AbortSignal),
  ));
  expect(props.onRevealKey).not.toHaveBeenCalled();
});

it("requires secret access and discards reveals after close", async () => {
  const denied = setup({ hasSecretAccess: false });
  fireEvent.click(screen.getByRole("button", { name: "显示 API Key" }));
  expect(denied.props.onRequestSecretAccess).toHaveBeenCalled();
  expect(denied.props.onRevealKey).not.toHaveBeenCalled();
  denied.view.unmount();
  let resolve!: (key: string) => void;
  const { view, props } = setup({ onRevealKey: vi.fn(() => new Promise<string>((done) => { resolve = done; })) });
  fireEvent.click(screen.getByRole("button", { name: "显示 API Key" }));
  view.rerender(<NeuroProvider><UiLocaleProvider><CredentialDialog {...props} open={false} /></UiLocaleProvider></NeuroProvider>);
  await act(async () => resolve("late-secret"));
  view.rerender(<NeuroProvider><UiLocaleProvider><CredentialDialog {...props} /></UiLocaleProvider></NeuroProvider>);
  expect(screen.getByLabelText("API Key")).toHaveValue("");
});

it("switches [OAuth | Token] via V2 segmented capsules and supports routing group capsule", async () => {
  const onRoutingGroupChange = vi.fn();
  const { props } = setup({
    mode: "add",
    initialValue: null,
    supportsBasispoints: () => true,
    renderAuthentication: () => <button type="button">保存到凭证池</button>,
    routingGroupOptions: [
      { value: "all", label: "全部" },
      { value: "pro", label: "Pro组" },
    ],
    routingGroupId: "pro",
    onRoutingGroupChange,
  });
  expect(screen.getByRole("dialog")).toHaveClass("u-modal--420");
  fireEvent.click(screen.getByRole("button", { name: "Token" }));
  expect(screen.queryByRole("button", { name: "保存到凭证池" })).not.toBeInTheDocument();
  expect(screen.getByRole("combobox", { name: "路由分组" })).toHaveTextContent("Pro组");
  fireEvent.click(screen.getByRole("button", { name: "OAuth" }));
  expect(screen.getByRole("button", { name: "保存到凭证池" })).toBeInTheDocument();
  expect(props.onSubmit).not.toHaveBeenCalled();
});
