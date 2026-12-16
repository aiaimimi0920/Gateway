import { act, fireEvent, render as renderBase, screen } from "@testing-library/react";
import { NeuroProvider } from "@neuro/ui";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ComponentProps } from "react";
import { consoleProviderProbeResponseSchema } from "../../api/schemas/credentials";
import { FlowWebProbeDialog, isFlowWebPool } from "./FlowWebProbeDialog";

const render = (ui: Parameters<typeof renderBase>[0]) => renderBase(ui, { wrapper: NeuroProvider });
const providerId = "video-pool";
const projectId = "6202be5b-1ee3-40df-a8e3-d380933de838";
const mediaId = "99999999-bbbb-4ccc-bddd-eeeeeeeeeeee";
const spec = { mode: "text", durationSeconds: 6, resolution: "720p", orientations: ["landscape", "portrait"] };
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

const tab = (name: string) => fireEvent.click(screen.getByRole("tab", { name }));
const button = (name: string) => screen.getByRole("button", { name });
const choose = (id: string) => fireEvent.change(screen.getByRole("combobox", { name: "账号" }), {
  target: { value: JSON.stringify([providerId, id]) },
});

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

  it("keeps all three snapshots across tabs but not across account, draft or authorization changes", async () => {
    const user = userEvent.setup();
    const credits = response({ kind: "credits", available: "42", resetAt: "2026-12-23T12:00:00Z" });
    const onProbe = vi.fn().mockResolvedValueOnce(credits)
      .mockResolvedValueOnce(response({ kind: "models", available: "42", families: [
        { kind: "image", title: "Test", variants: [{ id: "image-a" }] },
      ] }))
      .mockResolvedValueOnce(response({ kind: "projects", projects: [], truncated: false }))
      .mockResolvedValueOnce(credits).mockRejectedValueOnce(new Error("network error"));
    const bound = { ...props(), onProbe };
    const view = render(<FlowWebProbeDialog {...bound} />);
    expect(screen.getByRole("tab", { name: "积分" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("tablist").parentElement).toBe(screen.getByRole("dialog"));
    choose("one");
    tab("报价");
    tab("任务");
    tab("积分");
    expect(onProbe).not.toHaveBeenCalled();
    await user.click(button("验证登录并查积分"));
    expect(await screen.findByText("重置时间")).toBeVisible();
    tab("报价");
    expect(screen.getByText("尚未读取")).toBeVisible();
    await user.click(button("读取模型报价"));
    expect(await screen.findByText("image-a")).toBeVisible();
    tab("任务");
    await user.click(button("读取项目"));
    expect(await screen.findByText("暂无项目")).toBeVisible();
    tab("积分");
    expect(screen.getByText("42")).toBeVisible();
    tab("报价");
    expect(button("刷新模型报价")).toBeEnabled();
    expect(screen.getByText("image-a")).toBeVisible();
    tab("任务");
    expect(screen.getByText("暂无项目")).toBeVisible();
    choose("two");
    choose("one");
    for (const name of ["任务", "报价", "积分"]) {
      tab(name);
      expect(screen.getByText("尚未读取")).toBeVisible();
    }
    expect(onProbe).toHaveBeenCalledTimes(3);
    await user.click(button("验证登录并查积分"));
    expect(await screen.findByText("42")).toBeVisible();
    view.rerender(<FlowWebProbeDialog {...bound} draftReady={false} />);
    view.rerender(<FlowWebProbeDialog {...bound} />);
    expect(screen.queryByText("42")).toBeNull();
    await user.click(button("验证登录并查积分"));
    expect(await screen.findByText("network error")).toBeVisible();
    view.rerender(<FlowWebProbeDialog {...bound} authorizationContext="changed" />);
    expect(screen.queryByText("network error")).toBeNull();
    expect(onProbe).toHaveBeenCalledTimes(5);
  });

  it("ignores late responses after authorization changes and rejects the wrong kind or provider", async () => {
    const user = userEvent.setup();
    let resolve!: (value: ReturnType<typeof response>) => void;
    const late = new Promise<ReturnType<typeof response>>(done => { resolve = done; });
    const old = response({ kind: "credits", available: "456" });
    const onProbe = vi.fn().mockReturnValueOnce(late)
      .mockResolvedValueOnce(response({ kind: "projects", projects: [], truncated: false }))
      .mockResolvedValueOnce({ result: { ...old.result, providerId: "foreign" } });
    const bound = { ...props(), onProbe, accountId: "one" };
    const view = render(<FlowWebProbeDialog {...bound} />);
    await user.click(button("验证登录并查积分"));
    tab("报价");
    expect(button("读取模型报价")).toBeDisabled();
    view.rerender(<FlowWebProbeDialog {...bound} authorizationContext="new" />);
    await act(async () => resolve(old));
    tab("积分");
    expect(screen.queryByText("456")).toBeNull();
    for (let i = 0; i < 2; i++) {
      await user.click(button("验证登录并查积分"));
      expect(await screen.findByText(/查询结果与请求不符/)).toBeVisible();
      expect(screen.queryByText("456")).toBeNull();
    }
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
    tab("报价");
    await user.click(button("读取模型报价"));
    expect(await screen.findByText("可用积分 · 1050")).toBeVisible();
    expect(screen.getByText("0 积分")).toHaveAttribute("data-missing", "false");
    expect(screen.getAllByRole("combobox")).toHaveLength(2);
    const family = screen.getByRole("combobox", { name: "模型系列" });
    fireEvent.change(family, { target: { value: "1" } });
    expect(screen.getByText("未提供")).toHaveAttribute("data-missing", "true");
    expect(screen.getByText("clip_4s").closest(".nt-flow-quote-row")).toHaveTextContent("未提供");
    expect(screen.getByText("clip_6s").closest(".nt-flow-quote-row")).toHaveTextContent("18 积分");
    expect(screen.getByText("官网未标明是否启用。")).toBeVisible();
    fireEvent.change(family, { target: { value: "0" } });
    expect(screen.getByText("0 积分")).toBeVisible();
    expect(onProbe).toHaveBeenCalledExactlyOnceWith({ flowRead: "models", credentialIds: ["one"] }, providerId);
  });

  it("rejects foreign video metadata and ambiguous or out-of-bounds results", () => {
    const catalog = (videoSpec: unknown, kind = "video") => response({
      kind: "models", available: "20", families: [{ kind, title: "Test", variants: [{ id: "a", videoSpec }] }],
    });
    expect(() => catalog(spec, "image")).toThrow();
    for (const change of [
      { durationSeconds: 60 }, { durationSeconds: undefined }, { resolution: "auto" }, { mode: "upscale" },
      { mode: "fake" }, { orientations: ["portrait", "portrait"] }, { orientations: [] },
    ]) expect(() => catalog({ ...spec, ...change })).toThrow();
    const row = { status: "completed", mediaId };
    for (const videos of [
      [row, row], [{ ...row, status: "success" }], [{ ...row, mediaId: "not-an-id" }],
      [{ ...row, url: "private" }], [{ ...row, createdAt: "now" }], Array(51).fill(row),
    ]) expect(() => response({ kind: "videos", projectId, videos, truncated: false })).toThrow();
  });

  it("uses exact video filters locally, never substitutes a nearby quote and resets on family change", async () => {
    const user = userEvent.setup();
    const onProbe = vi.fn().mockResolvedValue(response({
      kind: "models", available: "80", families: [
        { kind: "video", title: "A", enabled: false, variants: [
          { id: "a", credits: 18, videoSpec: spec },
          { id: "b", credits: 0, videoSpec: { ...spec, mode: "first_frame", durationSeconds: 4, resolution: "360p", orientations: ["portrait"] } },
          { id: "mystery", credits: 10 },
        ] },
        { kind: "image", title: "B", enabled: true, variants: [{ id: "c", credits: 7 }] },
      ],
    }));
    render(<FlowWebProbeDialog {...props()} accountId="one" onProbe={onProbe} />);
    tab("报价");
    await user.click(button("读取模型报价"));
    expect(await screen.findByText("匹配规格 · 3 / 3")).toBeVisible();
    expect(screen.getByText("官网目录标记为未启用。")).toBeVisible();
    const set = (name: string, value: string) =>
      fireEvent.change(screen.getByRole("combobox", { name }), { target: { value } });
    set("模式", "first_frame");
    set("时长", "4");
    set("分辨率", "360p");
    set("方向", "portrait");
    expect(screen.getByText("匹配规格 · 1 / 3")).toBeVisible();
    expect(screen.getByText("0 积分")).toBeVisible();
    expect(screen.getByText("可用积分 · 80")).toBeVisible();
    for (const [name, wrong, right] of [
      ["方向", "landscape", "portrait"], ["分辨率", "720p", "360p"],
      ["时长", "6", "4"], ["模式", "text", "first_frame"],
    ]) {
      set(name, wrong);
      expect(screen.getByText(/没有完全匹配/)).toBeVisible();
      expect(document.querySelector(".nt-flow-quote-row")).toBeNull();
      set(name, right);
    }
    await user.click(button("清空筛选"));
    expect(screen.getByText("匹配规格 · 3 / 3")).toBeVisible();
    set("模式", "first_frame");
    set("模型系列", "1");
    expect(screen.getByText("7 积分")).toBeVisible();
    expect(screen.queryByRole("combobox", { name: "模式" })).toBeNull();
    set("模型系列", "0");
    expect(screen.getByText("匹配规格 · 3 / 3")).toBeVisible();
    expect(onProbe).toHaveBeenCalledTimes(1);
  });

  it("checks a zero-model account without an IQ plan, preserving a real zero and clearing stale results", async () => {
    const user = userEvent.setup();
    const onProbe = vi.fn().mockResolvedValue(response({ kind: "credits", available: "0" }));
    render(<FlowWebProbeDialog {...props()} onProbe={onProbe} />);
    const read = () => button("验证登录并查积分");
    expect(read()).toBeDisabled();
    expect(screen.queryByText("paused")).not.toBeInTheDocument();
    choose("one");
    expect(onProbe).not.toHaveBeenCalled();
    await user.click(read());
    expect(onProbe).toHaveBeenCalledExactlyOnceWith({ flowRead: "credits", credentialIds: ["one"] }, providerId);
    expect(await screen.findByText("0")).toBeVisible();
    expect(screen.getByText("登录有效")).toBeVisible();
    expect(screen.queryByText(/重置时间/)).not.toBeInTheDocument();
    choose("two");
    expect(screen.queryByText("0")).toBeNull();
    await user.click(read());
    expect(await screen.findByText(/查询结果与请求不符/)).toBeVisible();
    expect(screen.queryByText("0")).toBeNull();
  });

  it("fetches projects only on demand for the locked account, excluding dirty drafts", async () => {
    const user = userEvent.setup();
    const onProbe = vi.fn().mockResolvedValue(response({
      kind: "projects", projects: [{ id: "6202be5b-1ee3-40df-a8e3-d380933de838", title: "Test Project" }],
      truncated: false,
    }, "two"));
    const bound = { ...props(), onProbe, accountId: "two" };
    const view = render(<FlowWebProbeDialog {...bound} draftReady={false} />);
    tab("任务");
    expect(button("读取项目")).toBeDisabled();
    view.rerender(<FlowWebProbeDialog {...bound} />);
    expect(screen.getByRole("combobox")).toBeDisabled();
    expect(onProbe).not.toHaveBeenCalled();
    await user.click(button("读取项目"));
    expect(onProbe).toHaveBeenCalledExactlyOnceWith({ flowRead: "projects", credentialIds: ["two"] }, providerId);
    expect(await screen.findByText("Test Project")).toBeVisible();
    expect(screen.getByText("HTTP 只读 · 不扣积分")).toBeVisible();
  });

  it("keeps a single task selected across missing snapshots, without polling or accepting other tasks", async () => {
    const user = userEvent.setup();
    const listing = { kind: "videos", projectId, videos: [{ mediaId, status: "running" }], truncated: false };
    const onProbe = vi.fn()
      .mockResolvedValueOnce(response({ kind: "projects", projects: [{ id: projectId }], truncated: false }))
      .mockResolvedValueOnce(response(listing))
      .mockResolvedValueOnce(response({ ...listing, videos: [] }))
      .mockResolvedValueOnce(response({ ...listing, videos: [{ mediaId, status: "completed" }] }))
      .mockResolvedValueOnce(response(listing))
      .mockResolvedValueOnce(response({ ...listing, videos: [{ mediaId: projectId, status: "failed" }] }));
    render(<FlowWebProbeDialog {...props()} accountId="one" onProbe={onProbe} />);
    const click = async (name: string) => user.click(await screen.findByRole("button", { name }));
    tab("任务");
    await click("读取项目");
    await click("查询视频任务");
    await click("单独查看");
    expect(await screen.findByText(/本次未查到此任务/)).toBeVisible();
    expect(screen.getByText("媒体 ID · " + mediaId)).toBeVisible();
    expect(onProbe).toHaveBeenCalledTimes(3);
    await click("刷新状态");
    expect(await screen.findByText("已完成")).toBeVisible();
    await click("返回列表");
    expect(await screen.findByText("处理中")).toBeVisible();
    await click("单独查看");
    expect(await screen.findByText(/查询结果与请求不符/)).toBeVisible();
    expect(screen.queryByText("失败")).toBeNull();
    for (const n of [3, 4, 6]) {
      expect(onProbe).toHaveBeenNthCalledWith(n, {
        flowRead: { video: { projectId, mediaId } }, credentialIds: ["one"],
      }, providerId);
    }
    expect(onProbe).toHaveBeenNthCalledWith(5, { flowRead: { videos: projectId }, credentialIds: ["one"] }, providerId);
  });

  it("shows a failed RPC result rather than treating an HTTP 200 envelope as success", async () => {
    const message = "Google Flow RPC 7：访问被拒绝，未认定为登录失效。 (flow_web_access_denied)";
    const checkedAt = "2026-12-13T04:30:00Z";
    const failure = consoleProviderProbeResponseSchema.parse({ result: {
      providerId, checkedAt, message, status: "failed", failedCount: 1, totalCount: 1,
      passedCount: 0, unsupportedCount: 0, results: [{ providerId, checkedAt, message,
        credentialId: "one", status: "failed", probePoint: "flow_web_credits" }],
    } });
    const onProbe = vi.fn().mockResolvedValue(failure);
    render(<FlowWebProbeDialog {...props()} accountId="one" onProbe={onProbe} />);
    await userEvent.setup().click(screen.getByRole("button", { name: "验证登录并查积分" }));
    expect(await screen.findByText(message)).toBeVisible();
    expect(onProbe).toHaveBeenCalledTimes(1);
    expect(screen.queryByText(/可用积分/)).toBeNull();
  });

  it("reads only the chosen project's video statuses, refreshes manually and discards mismatches", async () => {
    const user = userEvent.setup();
    const projects = response({ kind: "projects", projects: [{ id: projectId, title: "First" }], truncated: false });
    const listing = { kind: "videos", projectId, videos: [{ mediaId, status: "running" }], truncated: false };
    const onProbe = vi.fn().mockResolvedValueOnce(projects).mockResolvedValueOnce(response(listing))
      .mockResolvedValueOnce(response({ ...listing, videos: [] })).mockResolvedValueOnce(projects)
      .mockResolvedValueOnce(response({ ...listing, projectId: mediaId }));
    render(<FlowWebProbeDialog {...props()} accountId="one" onProbe={onProbe} />);
    const click = async (name: string) => user.click(await screen.findByRole("button", { name }));
    tab("任务");
    await click("读取项目");
    await click("查询视频任务");
    expect(await screen.findByText("处理中")).toBeVisible();
    expect(screen.getByText("项目 › First (1)")).toBeVisible();
    expect(screen.getByText("媒体 ID · " + mediaId)).toBeVisible();
    expect(onProbe).toHaveBeenCalledTimes(2);
    await click("刷新状态");
    for (const n of [2, 3]) {
      expect(onProbe).toHaveBeenNthCalledWith(n, { flowRead: { videos: projectId }, credentialIds: ["one"] }, providerId);
    }
    expect(await screen.findByText(/本次未查到/)).toBeVisible();
    expect(screen.queryByText("处理中")).toBeNull();
    await click("返回项目");
    await click("查询视频任务");
    expect(await screen.findByText(/查询结果与请求不符/)).toBeVisible();
    expect(screen.queryByText("处理中")).toBeNull();
  });
});
