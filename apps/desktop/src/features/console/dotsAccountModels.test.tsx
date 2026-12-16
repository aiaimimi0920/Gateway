import { act, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { NeuroProvider } from "@neuro/ui";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import { CredentialDialog, type CredentialDialogProps } from "./CredentialDialog";
import { useAccountDiscovery } from "./useAccountDiscovery";
import { DOTS_BASE_URL } from "./dotsCatalog";

beforeEach(() => localStorage.setItem("gateway-ui-locale", "zh-CN"));
function dialog(overrides: Partial<CredentialDialogProps> = {}) {
  const props: CredentialDialogProps = {
    open: true, mode: "edit", providerOptions: [{ id: "dots", label: "Dots", preset: "dots" }],
    existingCredentialIds: ["account"], locked: false, hasSecretAccess: true,
    initialValue: { providerId: "dots", credentialId: "account", accountName: "Fixture", enabled: true,
      baseUrl: "", supportedModelsText: "manual-model", fetchedModelsText: "", manualModelsText: "manual-model",
      apiKeyOperation: "keep", apiKeyValue: "", chatgptAccountId: "fixture-account" },
    onSubmit: vi.fn(), onOpenChange: vi.fn(), onRequestSecretAccess: vi.fn(),
    onDiscoverAccountModels: vi.fn().mockResolvedValue({ models: ["catalog-model"] }),
    onDiscover: vi.fn(), onRevealKey: vi.fn(), ...overrides,
  };
  const view = render(<NeuroProvider><UiLocaleProvider><CredentialDialog {...props} /></UiLocaleProvider></NeuroProvider>);
  return { props, view };
}

it("adds only a manual access token with an optional account ID and no automatic upstream request", () => {
  const { props } = dialog({ mode: "add", initialValue: null, existingCredentialIds: [] });
  expect(screen.queryByLabelText("录入方式")).not.toBeInTheDocument();
  expect(screen.queryByLabelText("订阅分组")).not.toBeInTheDocument();
  expect(screen.queryByLabelText("Codex 调用通道")).not.toBeInTheDocument();
  expect(screen.getByLabelText("Access Token")).toBeVisible();
  expect(screen.getByLabelText("ChatGPT Account ID")).toBeVisible();
  expect(screen.getByLabelText("ChatGPT Account ID")).toHaveAttribute("placeholder", "可选；与 Token 所属账号一致");
  expect(screen.getByRole("button", { name: "拉取模型" })).toBeDisabled();
  expect(screen.queryByRole("button", { name: "刷新协议" })).not.toBeInTheDocument();
  fireEvent.change(screen.getByLabelText("Access Token"), { target: { value: "fixture-token" } });
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).toHaveBeenCalledWith(expect.objectContaining({
    providerId: "dots", apiKeyOperation: "replace", apiKeyValue: "fixture-token", chatgptAccountId: undefined,
  }));
  expect(props.onDiscoverAccountModels).not.toHaveBeenCalled();
  expect(props.onDiscover).not.toHaveBeenCalled();
});

const authJson = '{"tokens":{"access_token":"imported-token","account_id":"imported-account","refresh_token":"never-save"}}';

it("extracts on Enter without submitting the enclosing account form", () => {
  const { props } = dialog({ mode: "add", initialValue: null, existingCredentialIds: [] });
  const input = screen.getByLabelText("Dots 认证 JSON");
  fireEvent.change(input, { target: { value: authJson } });
  expect(fireEvent.keyDown(input, { key: "Enter" })).toBe(false);
  expect(input).toHaveValue("");
  expect(screen.getByLabelText("Access Token")).toHaveValue("imported-token");
  expect(props.onSubmit).not.toHaveBeenCalled();
});

it.each(["paste", "file"])("adds a Dots account via %s and saves only on explicit submit", async (method) => {
  const { props } = dialog({ mode: "add", initialValue: null, existingCredentialIds: [] });
  if (method === "paste") {
    fireEvent.paste(screen.getByLabelText("Dots 认证 JSON"), { clipboardData: { getData: () => authJson } });
  } else {
    let finish!: (value: string) => void;
    const text = () => new Promise<string>((resolve) => { finish = resolve; });
    fireEvent.change(screen.getByLabelText("选择 Dots 认证文件"), { target: { files: [{ size: authJson.length, text }] } });
    expect(screen.getByRole("button", { name: "保存" })).toBeDisabled();
    await act(async () => { finish(authJson); });
  }
  expect(props.onSubmit).not.toHaveBeenCalled();
  expect(screen.getByLabelText("Dots 认证 JSON")).toHaveValue("");
  const save = screen.getByRole("button", { name: "保存" });
  expect(save).toBeEnabled();
  fireEvent.click(save);
  expect(props.onSubmit).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({
    providerId: "dots", credentialId: expect.stringMatching(/\S/), supportedModelsText: "",
    apiKeyOperation: "replace", apiKeyValue: "imported-token", chatgptAccountId: "imported-account",
  }));
  expect(JSON.stringify(vi.mocked(props.onSubmit).mock.calls)).not.toContain("never-save");
  expect(props.onDiscoverAccountModels).not.toHaveBeenCalled();
  expect(props.onDiscover).not.toHaveBeenCalled();
});

it("fetches only the saved Dots account catalog and preserves manual models", async () => {
  const { props } = dialog();
  fireEvent.click(screen.getByRole("button", { name: "拉取模型" }));
  await waitFor(() => expect(screen.getByLabelText("拉取模型列表")).toHaveValue("catalog-model"));
  expect(screen.getByLabelText("手动模型列表")).toHaveValue("manual-model");
  expect(props.onDiscoverAccountModels).toHaveBeenCalledWith({ credentialId: "account" }, expect.any(AbortSignal));
  expect(props.onDiscover).not.toHaveBeenCalled();
  expect(props.onRevealKey).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).toHaveBeenCalledWith(expect.objectContaining({
    apiKeyOperation: "keep", chatgptAccountId: "fixture-account", supportedModelsText: "manual-model\ncatalog-model",
  }));
  expect(props.onSubmit).toHaveBeenCalledWith(expect.not.objectContaining({ discovery: expect.anything(), modelCatalog: expect.anything() }));
});

it("requires saving identity or token changes before another catalog read and drops old fetched IDs", async () => {
  const { props } = dialog();
  fireEvent.click(screen.getByRole("button", { name: "拉取模型" }));
  await waitFor(() => expect(screen.getByLabelText("拉取模型列表")).toHaveValue("catalog-model"));
  fireEvent.change(screen.getByLabelText("ChatGPT Account ID"), { target: { value: "another-account" } });
  expect(screen.getByRole("button", { name: "拉取模型" })).toBeDisabled();
  expect(screen.getByLabelText("拉取模型列表")).toHaveValue("");
  expect(screen.getByLabelText("手动模型列表")).toHaveValue("manual-model");
  fireEvent.change(screen.getByLabelText("ChatGPT Account ID"), { target: { value: "fixture-account" } });
  expect(screen.getByRole("button", { name: "拉取模型" })).toBeEnabled();
  fireEvent.change(screen.getByLabelText("Access Token"), { target: { value: "replacement-token" } });
  expect(screen.getByRole("button", { name: "拉取模型" })).toBeDisabled();
  expect(props.onDiscoverAccountModels).toHaveBeenCalledTimes(1);
});

it("requires secret permission before reading a saved Dots model catalog", () => {
  const { props } = dialog({ hasSecretAccess: false });
  fireEvent.click(screen.getByRole("button", { name: "拉取模型" }));
  expect(props.onRequestSecretAccess).toHaveBeenCalledTimes(1);
  expect(props.onDiscoverAccountModels).not.toHaveBeenCalled();
});

it.each([undefined, "imported-account"])("imports explicit auth without inheriting an old account ID (#%#)", async (accountId) => {
  const { props } = dialog();
  fireEvent.click(screen.getByRole("button", { name: "拉取模型" }));
  await waitFor(() => expect(screen.getByLabelText("拉取模型列表")).toHaveValue("catalog-model"));
  fireEvent.change(screen.getByLabelText("Dots 认证 JSON"), {
    target: { value: JSON.stringify({ tokens: { access_token: "imported-token", account_id: accountId,
      refresh_token: "discard-refresh", id_token: "discard-id" } }) },
  });
  fireEvent.click(screen.getByRole("button", { name: "提取 Dots 凭据" }));
  expect(screen.getByLabelText("Access Token")).toHaveValue("imported-token");
  expect(screen.getByLabelText("ChatGPT Account ID")).toHaveValue(accountId ?? "");
  expect(screen.getByLabelText("Dots 认证 JSON")).toHaveValue("");
  expect(screen.getByLabelText("拉取模型列表")).toHaveValue("");
  expect(screen.getByLabelText("手动模型列表")).toHaveValue("manual-model");
  expect(screen.getByRole("button", { name: "拉取模型" })).toBeDisabled();
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).toHaveBeenCalledWith(expect.objectContaining({
    apiKeyOperation: "replace", apiKeyValue: "imported-token", chatgptAccountId: accountId ?? "",
    fetchedModelsText: "", manualModelsText: "manual-model",
  }));
  const saved = JSON.stringify(vi.mocked(props.onSubmit).mock.calls[0][0]);
  for (const secret of ["discard-refresh", "discard-id", "refresh_token", "id_token"]) expect(saved).not.toContain(secret);
  expect(props.onDiscoverAccountModels).toHaveBeenCalledTimes(1);
});

it("does not mutate a kept credential when auth extraction fails", () => {
  const { props } = dialog();
  fireEvent.change(screen.getByLabelText("Dots 认证 JSON"), { target: { value: '{"access_token":null}' } });
  fireEvent.click(screen.getByRole("button", { name: "提取 Dots 凭据" }));
  expect(screen.getByLabelText("ChatGPT Account ID")).toHaveValue("fixture-account");
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).toHaveBeenCalledWith(expect.objectContaining({
    apiKeyOperation: "keep", apiKeyValue: "", chatgptAccountId: "fixture-account",
  }));
});

it("keeps an imported token masked and ignores a late reveal of the previously saved token", async () => {
  let finish!: (value: string) => void;
  const onRevealKey = vi.fn(() => new Promise<string>((resolve) => { finish = resolve; }));
  const { props } = dialog({ onRevealKey });
  fireEvent.click(screen.getByRole("button", { name: "显示 Access Token" }));
  expect(onRevealKey).toHaveBeenCalledOnce();
  await act(async () => {
    fireEvent.paste(screen.getByLabelText("Dots 认证 JSON"), { clipboardData: { getData: () => authJson } });
    finish("previously-saved-token");
  });
  const token = screen.getByLabelText("Access Token");
  expect(token).toHaveAttribute("type", "password");
  expect(token).toHaveValue("imported-token");
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).toHaveBeenCalledWith(expect.objectContaining({
    apiKeyOperation: "replace", apiKeyValue: "imported-token", chatgptAccountId: "imported-account",
  }));
});

it.each([undefined, "replacement-account"])("restores the saved identity if an imported replacement loses its grant (#%#)", (accountId) => {
  const { props, view } = dialog();
  fireEvent.change(screen.getByLabelText("Dots 认证 JSON"), {
    target: { value: JSON.stringify({ access_token: "unsaved-token", account_id: accountId }) },
  });
  fireEvent.click(screen.getByRole("button", { name: "提取 Dots 凭据" }));
  view.rerender(<NeuroProvider><UiLocaleProvider><CredentialDialog {...props} hasSecretAccess={false} /></UiLocaleProvider></NeuroProvider>);
  expect(screen.getByLabelText("ChatGPT Account ID")).toHaveValue("fixture-account");
  expect(screen.queryByLabelText("Dots 认证 JSON")).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(props.onSubmit).toHaveBeenCalledWith(expect.objectContaining({
    apiKeyOperation: "keep", apiKeyValue: "", chatgptAccountId: "fixture-account",
    fetchedModelsText: "", manualModelsText: "manual-model",
  }));
  expect(JSON.stringify(vi.mocked(props.onSubmit).mock.calls)).not.toContain("unsaved-token");
});

function discoveryOptions() {
  return {
    client: { request: vi.fn().mockResolvedValue({ revision: "r1", catalog: { models: ["catalog-model"] } }) },
    managementToken: "fixture-manager", secretGrant: "fixture-grant", revision: "r1",
    editorText: JSON.stringify({ providers: [{ id: "dots", preset: "dots", base_url: DOTS_BASE_URL,
      credentials: [{ id: "account" }] }], model_routes: [], aliases: {} }),
    draftDirty: false, editorBusy: false, replaceEditorDocument: vi.fn(), requestSecretAccess: vi.fn(), setError: vi.fn(),
  };
}

it("sends catalogOnly for the stored Dots identity without putting tokens in the request", async () => {
  const options = discoveryOptions();
  const hook = renderHook(() => useAccountDiscovery(options));
  await act(async () => expect(await hook.result.current.discoverAccountModels({ credentialId: "account" })).toEqual({ models: ["catalog-model"] }));
  expect(options.client.request).toHaveBeenCalledWith("/v1/internal/gateway/console/account-discovery", expect.anything(),
    expect.objectContaining({ body: { credentialId: "account", catalogOnly: true },
      managementToken: "fixture-manager", secretGrant: "fixture-grant" }));
  expect(options.replaceEditorDocument).not.toHaveBeenCalled();
});

it.each(["draftDirty", "editorBusy"] as const)("rejects stored Dots catalog reads while %s is true", async (field) => {
  const options = { ...discoveryOptions(), [field]: true };
  const hook = renderHook(() => useAccountDiscovery(options));
  await expect(hook.result.current.discoverAccountModels({ credentialId: "account" })).rejects.toThrow("请先保存当前配置");
  expect(options.client.request).not.toHaveBeenCalled();
});

it.each([{ apiKey: "replacement-token" }, { baseUrl: "https://example.invalid" }])("rejects a stored Dots catalog override: %j", async (override) => {
  const options = discoveryOptions();
  const hook = renderHook(() => useAccountDiscovery(options));
  await expect(hook.result.current.discoverAccountModels({ credentialId: "account", ...override })).rejects.toThrow("请先保存当前配置");
  expect(options.client.request).not.toHaveBeenCalled();
});
