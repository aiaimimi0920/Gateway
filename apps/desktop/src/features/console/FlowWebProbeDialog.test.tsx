import { fireEvent, render as renderBase, screen } from "@testing-library/react";
import { NeuroProvider } from "@neuro/ui";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ComponentProps } from "react";
import { consoleProviderProbeResponseSchema } from "../../api/schemas/credentials";
import { FlowWebProbeDialog, isFlowWebPool } from "./FlowWebProbeDialog";

const render = (ui: Parameters<typeof renderBase>[0]) => renderBase(ui, { wrapper: NeuroProvider });
const providerId = "video-pool";
const route = {
  providers: [
    { id: providerId, preset: "flow-web", supported_models: [], credentials: [
      { id: "one", account_name: "Primary" }, { id: "two", account_name: "Second" },
      { id: "paused", enabled: false },
    ] },
    { id: "flowmusic-web", preset: "producer", call_flow: { special_adapter: "flowmusic_web" } },
  ],
  model_routes: [], aliases: {},
};

function response(flowWeb: unknown, credentialId = "one") {
  const checkedAt = "2026-12-12T08:51:29Z";
  return consoleProviderProbeResponseSchema.parse({ result: {
    providerId, status: "passed", checkedAt, message: "done", passedCount: 1, totalCount: 1,
    failedCount: 0, unsupportedCount: 0,
    results: [{ providerId, credentialId, status: "passed", checkedAt, probePoint: "flow_web_credits",
      message: "read only", flowWeb }],
  } });
}

function props(): ComponentProps<typeof FlowWebProbeDialog> {
  return { document: route, providerIds: [providerId], t: zh => zh, onProbe: vi.fn(),
    onClose: vi.fn(), locked: false, draftReady: true, error: null };
}

describe("Google Flow read-only control plane", () => {
  it("uses the adapter or preset, not the pool name or a Music session", () => {
    expect(isFlowWebPool(route, providerId)).toBe(true);
    expect(isFlowWebPool(route, "flowmusic-web")).toBe(false);
    expect(isFlowWebPool({ ...route, providers: [{ id: "flow-web", preset: "producer" }] }, "flow-web")).toBe(false);
    expect(() => response({ kind: "credits", available: -1 })).toThrow();
    expect(() => response({ kind: "credits" })).toThrow();
    expect(() => response({ kind: "projects", projects: [{ id: "../" }], truncated: false })).toThrow();
    expect(() => response({ kind: "models", available: "0", families: [] })).toThrow();
    expect(() => response({ kind: "models", available: "0", families: [
      { kind: "video", title: "Test", variants: [{ id: "v", credits: -1 }] },
    ] })).toThrow();
  });

  it("uses only the selected account's estimate and distinguishes zero from an absent quote", async () => {
    const user = userEvent.setup();
    const onProbe = vi.fn().mockResolvedValue(response({
      kind: "models", available: "1050", families: [
        { kind: "image", title: "Image A", enabled: true, variants: [{ id: "image_a", credits: 0 }] },
        { kind: "video", title: "Video B", variants: [{ id: "clip_4s" }, { id: "clip_6s", credits: 18 }] },
      ],
    }));
    render(<FlowWebProbeDialog {...props()} accountId="one" onProbe={onProbe} />);
    await user.click(screen.getByRole("button", { name: "模型报价" }));
    expect(await screen.findByText("目录报价 · 0 · 可用积分 · 1050")).toBeVisible();
    const [, family, variant] = screen.getAllByRole("combobox");
    fireEvent.change(family, { target: { value: "1" } });
    expect(screen.getByText("目录报价 · 未提供 · 可用积分 · 1050")).toBeVisible();
    fireEvent.change(variant, { target: { value: "1" } });
    expect(screen.getByText("目录报价 · 18 · 可用积分 · 1050")).toBeVisible();
    fireEvent.change(family, { target: { value: "0" } });
    expect(screen.getByText("目录报价 · 0 · 可用积分 · 1050")).toBeVisible();
    expect(onProbe).toHaveBeenCalledExactlyOnceWith({ flowRead: "models", credentialIds: ["one"] }, providerId);
  });

  it("checks a zero-model account without an IQ plan, preserving a real zero and clearing stale results", async () => {
    const user = userEvent.setup();
    const onProbe = vi.fn().mockResolvedValue(response({ kind: "credits", available: "0" }));
    render(<FlowWebProbeDialog {...props()} onProbe={onProbe} />);
    const read = screen.getByRole("button", { name: "验证登录并查积分" });
    expect(read).toBeDisabled();
    expect(screen.queryByText("paused")).not.toBeInTheDocument();
    const select = screen.getByRole("combobox");
    const options = screen.getAllByRole("option");
    fireEvent.change(select, { target: { value: (options[1] as HTMLOptionElement).value } });
    expect(onProbe).not.toHaveBeenCalled();
    await user.click(read);
    expect(onProbe).toHaveBeenCalledExactlyOnceWith({ flowRead: "credits", credentialIds: ["one"] }, providerId);
    expect(await screen.findByText("可用积分 · 0")).toBeVisible();
    expect(screen.queryByText(/重置时间/)).not.toBeInTheDocument();
    fireEvent.change(select, { target: { value: (options[2] as HTMLOptionElement).value } });
    expect(screen.queryByText("可用积分 · 0")).not.toBeInTheDocument();
    await user.click(read);
    expect(screen.queryByText("可用积分 · 0")).not.toBeInTheDocument();
  });

  it("fetches projects only on demand for the locked account, excluding dirty drafts", async () => {
    const user = userEvent.setup();
    const onProbe = vi.fn().mockResolvedValue(response({
      kind: "projects", projects: [{ id: "6202be5b-1ee3-40df-a8e3-d380933de838", title: "Test Project" }],
      truncated: false,
    }, "two"));
    const bound = { ...props(), onProbe, accountId: "two" };
    const view = render(<FlowWebProbeDialog {...bound} draftReady={false} />);
    const button = screen.getByRole("button", { name: "读取项目" });
    expect(button).toBeDisabled();
    view.rerender(<FlowWebProbeDialog {...bound} />);
    expect(screen.getByRole("combobox")).toBeDisabled();
    expect(onProbe).not.toHaveBeenCalled();
    await user.click(button);
    expect(onProbe).toHaveBeenCalledExactlyOnceWith({ flowRead: "projects", credentialIds: ["two"] }, providerId);
    expect(await screen.findByText("Test Project")).toBeVisible();
    expect(screen.getByText(/图片和视频生成需要官网验证/)).toBeVisible();
  });
});
