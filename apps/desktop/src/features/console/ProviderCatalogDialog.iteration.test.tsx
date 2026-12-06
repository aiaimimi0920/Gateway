import "@testing-library/jest-dom/vitest";
import { NeuroProvider } from "@neuro/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import { ProviderCatalogDialog } from "./ProviderCatalogDialog";

it("keeps draft when switching to a matching category and auto-selects first template when unmatched", async () => {
  localStorage.setItem("gateway-ui-locale", "zh-CN");
  const user = userEvent.setup();
  const onSubmit = vi.fn();
  render(
    <UiLocaleProvider>
      <ProviderCatalogDialog
        open
        existingProviderIds={[]}
        existingCredentialIds={[]}
        locked={false}
        hasSecretAccess={false}
        onOpenChange={vi.fn()}
        onRequestSecretAccess={vi.fn()}
        onSubmit={onSubmit}
      />
    </UiLocaleProvider>,
    { wrapper: NeuroProvider },
  );
  expect(screen.getByRole("heading", { name: "添加服务商" })).toBeInTheDocument();
  expect(screen.queryByLabelText("API Key")).not.toBeInTheDocument();
  expect(screen.getAllByRole("tab")).toHaveLength(6);
  expect(screen.getByLabelText("调用适配器")).toBeInTheDocument();
  expect(screen.getByLabelText("指纹适配器")).toBeInTheDocument();
  expect(screen.getByLabelText("专用适配器")).toBeInTheDocument();

  await user.clear(screen.getByLabelText("Provider ID"));
  await user.type(screen.getByLabelText("Provider ID"), "my-provider");
  await user.click(screen.getByRole("tab", { name: "模型映射" }));

  // Current default template (bedrock-api) belongs to API; switching to API keeps the draft.
  await user.click(screen.getByRole("button", { name: "API" }));
  expect(screen.getByLabelText("Provider ID")).toHaveValue("my-provider");
  expect(screen.getByRole("tab", { name: "模型映射" })).toHaveAttribute("aria-selected", "true");

  await user.click(screen.getByRole("button", { name: "添加" }));
  expect(onSubmit).toHaveBeenCalledWith(expect.objectContaining({ providerId: "my-provider" }));
  expect(onSubmit.mock.calls[0][0].apiKey).toBeUndefined();
});

it("auto-selects the first template of a category when current selection is not in that category", async () => {
  localStorage.setItem("gateway-ui-locale", "zh-CN");
  const user = userEvent.setup();
  render(
    <UiLocaleProvider>
      <ProviderCatalogDialog
        open
        existingProviderIds={[]}
        existingCredentialIds={[]}
        locked={false}
        hasSecretAccess={false}
        onOpenChange={vi.fn()}
        onRequestSecretAccess={vi.fn()}
        onSubmit={vi.fn()}
      />
    </UiLocaleProvider>,
    { wrapper: NeuroProvider },
  );
  expect(screen.getByLabelText("Provider ID")).toHaveValue("bedrock-api");
  await user.click(screen.getByRole("button", { name: "OAuth" }));
  expect(screen.getByLabelText("Provider ID")).toHaveValue("kiro-oauth");
  expect(screen.getByRole("button", { name: /^kiro-oauth/ })).toHaveAttribute("aria-pressed", "true");
});

it("treats prototype-like model names as ordinary mapping keys", async () => {
  localStorage.setItem("gateway-ui-locale", "zh-CN");
  const user = userEvent.setup();
  const onSubmit = vi.fn();
  render(
    <UiLocaleProvider>
      <ProviderCatalogDialog
        open
        existingProviderIds={[]}
        existingCredentialIds={[]}
        locked={false}
        hasSecretAccess={false}
        onOpenChange={vi.fn()}
        onRequestSecretAccess={vi.fn()}
        onSubmit={onSubmit}
      />
    </UiLocaleProvider>,
    { wrapper: NeuroProvider },
  );
  await user.click(screen.getByRole("button", { name: "自定义" }));
  await user.click(screen.getByRole("button", { name: "custom-api" }));
  await user.click(screen.getByRole("checkbox", { name: "同时添加首个账号" }));
  await user.type(screen.getByLabelText("Base URL"), "https://fixture.test");
  await user.click(screen.getByRole("tab", { name: "模型映射" }));
  await user.type(screen.getByLabelText("请求模型"), "__proto__{Enter}");
  await user.click(screen.getByRole("button", { name: "选择映射目标 · __proto__" }));
  await user.type(screen.getByLabelText("自定义映射模型"), "constructor");
  await user.click(screen.getByRole("button", { name: "添加映射模型" }));
  await user.click(screen.getByRole("button", { name: "添加" }));
  expect(Object.entries(onSubmit.mock.calls[0][0].workflow.mappings)).toEqual([
    ["__proto__", ["constructor"]],
  ]);
});

it("blocks provider creation while a mapping source draft is invalid, even from another tab", async () => {
  localStorage.setItem("gateway-ui-locale", "zh-CN");
  const user = userEvent.setup();
  const onSubmit = vi.fn();
  const onOpenChange = vi.fn();
  render(
    <UiLocaleProvider>
      <ProviderCatalogDialog open existingProviderIds={[]} existingCredentialIds={[]} locked={false}
        hasSecretAccess={false} onOpenChange={onOpenChange} onRequestSecretAccess={vi.fn()} onSubmit={onSubmit} />
    </UiLocaleProvider>,
    { wrapper: NeuroProvider },
  );
  const mappingTab = screen.getByRole("tab", { name: "模型映射" });
  await user.click(mappingTab);
  const source = screen.getByRole("textbox", { name: "请求模型" });
  await user.type(source, "alias{Enter}");
  await user.clear(source);
  await user.type(source, "broken*");
  await user.click(screen.getByRole("tab", { name: "基础与账号" }));
  await user.click(screen.getByRole("button", { name: "添加" }));
  expect(onSubmit).not.toHaveBeenCalled();
  expect(onOpenChange).not.toHaveBeenCalled();
  expect(mappingTab).toHaveAttribute("aria-selected", "true");
  expect(source).toHaveValue("broken*");

  await user.clear(source);
  await user.type(source, "repaired");
  await user.click(screen.getByRole("button", { name: "添加" }));
  expect(onSubmit).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({
    workflow: expect.objectContaining({ mappings: { repaired: [] } }),
  }));

  await user.click(screen.getByRole("button", { name: /^bedrock-api/ }));
  await user.click(screen.getByRole("tab", { name: "模型映射" }));
  expect(screen.getByRole("textbox", { name: "请求模型" })).toHaveValue("");
}, 15_000);
