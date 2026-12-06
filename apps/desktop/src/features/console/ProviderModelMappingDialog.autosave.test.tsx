import { NeuroProvider } from "@neuro/ui";
import { render as renderBase, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import { ProviderModelMappingDialog } from "./ProviderModelMappingDialog";

const render = (ui: Parameters<typeof renderBase>[0]) =>
  renderBase(ui, { wrapper: NeuroProvider });

it("renders V2 500px single-row mapping with footer actions and no mount-time writes", async () => {
  const user = userEvent.setup();
  const onSubmit = vi.fn();
  const onOpenChange = vi.fn();
  render(
    <UiLocaleProvider>
      <ProviderModelMappingDialog
        open
        providerId="p"
        providerLabel="Pool"
        locked={false}
        modelOptions={["a"]}
        upstreamModelOptions={["b"]}
        initialEntries={[]}
        onOpenChange={onOpenChange}
        onSubmit={onSubmit}
      />
    </UiLocaleProvider>,
  );
  expect(onSubmit).not.toHaveBeenCalled();
  const dialog = screen.getByRole("dialog", { name: "模型映射 · Pool" });
  expect(dialog).toHaveClass("u-modal--500");
  expect(screen.getByRole("button", { name: "添加" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "取消" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "保存" })).toBeInTheDocument();

  const source = screen.getByLabelText("请求模型");
  await user.type(source, "custom-source{Enter}");
  await user.click(screen.getByRole("button", { name: "选择映射目标 · custom-source" }));
  await user.type(screen.getByRole("textbox", { name: "自定义映射模型" }), "custom-target");
  await user.click(screen.getByRole("button", { name: "添加映射模型" }));
  expect(onSubmit).toHaveBeenLastCalledWith([
    { model: "custom-source", upstreamModel: "custom-target" },
  ]);
  expect(dialog).toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "移除映射目标 custom-target" }));
  expect(onSubmit).toHaveBeenLastCalledWith([]);
  await user.click(screen.getByRole("button", { name: "删除映射 custom-source" }));
  expect(screen.getByLabelText("请求模型")).toHaveValue("");
  expect(onSubmit).toHaveBeenCalledTimes(2);
});

it("deletes only the selected row's mappings and preserves another source's targets", async () => {
  const user = userEvent.setup();
  const onSubmit = vi.fn();
  render(
    <UiLocaleProvider>
      <ProviderModelMappingDialog
        open
        providerId="p"
        providerLabel="Pool"
        locked={false}
        modelOptions={["a", "other"]}
        upstreamModelOptions={["b"]}
        initialEntries={[
          { model: "a", upstreamModel: "b" },
          { model: "other", upstreamModel: "b" },
        ]}
        onOpenChange={vi.fn()}
        onSubmit={onSubmit}
      />
    </UiLocaleProvider>,
  );
  await user.click(screen.getByRole("button", { name: "删除映射 a" }));
  expect(onSubmit).toHaveBeenLastCalledWith([{ model: "other", upstreamModel: "b" }]);
  expect(screen.getByLabelText("请求模型 other")).toHaveValue("other");
});

it("does not dismiss or save the previous mapping when the source draft is invalid", async () => {
  const user = userEvent.setup();
  const onSubmit = vi.fn();
  const onOpenChange = vi.fn();
  render(
    <UiLocaleProvider>
      <ProviderModelMappingDialog open providerId="p" providerLabel="Pool" locked={false}
        modelOptions={["a"]} upstreamModelOptions={["b"]} initialEntries={[{ model: "a", upstreamModel: "b" }]}
        onOpenChange={onOpenChange} onSubmit={onSubmit} />
    </UiLocaleProvider>,
  );
  const source = screen.getByRole("textbox", { name: "请求模型 a" });
  await user.clear(source);
  await user.type(source, "bad*");
  await user.click(screen.getByRole("button", { name: "保存" }));
  expect(source).toHaveValue("bad*");
  expect(screen.getByRole("alert")).toHaveTextContent("不含通配符");
  expect(onSubmit).not.toHaveBeenCalled();
  expect(onOpenChange).not.toHaveBeenCalled();
  await user.clear(source);
  await user.type(source, "valid");
  await user.click(screen.getByRole("button", { name: "保存" }));
  expect(onSubmit).toHaveBeenCalledExactlyOnceWith([{ model: "valid", upstreamModel: "b" }]);
  expect(onOpenChange).toHaveBeenCalledWith(false);
});

it("rejects invalid or over-limit edits without autosaving and exposes persistence errors", async () => {
  const user = userEvent.setup();
  const onSubmit = vi.fn();
  render(
    <UiLocaleProvider>
      <ProviderModelMappingDialog
        open
        providerId="p"
        providerLabel="Pool"
        locked={false}
        modelOptions={["a"]}
        upstreamModelOptions={["extra"]}
        initialEntries={Array.from({ length: 32 }, (_, i) => ({
          model: "a",
          upstreamModel: `target-${i}`,
        }))}
        saveError="Persistence failed"
        onOpenChange={vi.fn()}
        onSubmit={onSubmit}
      />
    </UiLocaleProvider>,
  );
  expect(screen.getByRole("alert")).toHaveTextContent("Persistence failed");
  await user.click(screen.getByRole("button", { name: "选择映射目标 · a" }));
  await user.click(screen.getByRole("checkbox", { name: "extra" }));
  expect(screen.getByRole("alert")).toHaveTextContent("最多关联 32");
  expect(screen.getByRole("checkbox", { name: "extra" })).not.toBeChecked();

  await user.type(screen.getByRole("textbox", { name: "自定义映射模型" }), "bad*");
  await user.click(screen.getByRole("button", { name: "添加映射模型" }));
  expect(screen.getByRole("alert")).toHaveTextContent("不含通配符");
  expect(onSubmit).not.toHaveBeenCalled();
});
