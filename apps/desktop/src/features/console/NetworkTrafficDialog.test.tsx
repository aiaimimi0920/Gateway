import { fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { renderNeuro as render } from "../../test/renderNeuro";
import { NetworkTrafficDialog } from "./NetworkTrafficDialog";
import { bytes, clientRatio, percent, ratio, selectTraffic, type TrafficRow } from "./networkTraffic";

const host = { apiOrigin: "http://127.0.0.1:5012" };
const session = { phase: "authenticated", managementToken: "test-management" };
vi.mock("../../platform/HostProvider", () => ({ useGatewayHost: () => host }));
vi.mock("../../session/useManagementSession", () => ({ useManagementSession: () => session }));
const t = (zh: string) => zh;
const click = async (name: string) => fireEvent.click(await screen.findByRole("button", { name }));
const filters = { provider: "", model: "", protocol: "" };
const single: TrafficRow = {
  bucket: 172800, provider: "one", model: "m", transport: "sse", upstreamTransport: "sse",
  requests: 1, attempts: 2, failed: 0, cancelled: 0, partial: 0, incomplete: 0, unmeasured: 0,
  responses: 1, incremental: 0, automatic: 0, zstd: 1, compressionUs: 523,
  clientRequestWireBytes: 12, clientRequestDecodedBytes: 100,
  upstreamRequestWireBytes: 10, upstreamRequestDecodedBytes: 100,
  upstreamResponseWireBytes: 20, clientResponseWireBytes: 25,
};
const rows = [single, {
  ...single, provider: "two", model: "m2", transport: "ws", upstreamTransport: "ws",
  requests: 3, attempts: 3, responses: 3, incremental: 2, automatic: 1, zstd: 0, compressionUs: 0,
  upstreamRequestWireBytes: 900, upstreamRequestDecodedBytes: 900, incomplete: 1, unmeasured: 2,
}];
const summary = { hours: 24, bucketSeconds: 3600, rows, truncated: true };

afterEach(() => {
  session.managementToken = "test-management";
  vi.unstubAllGlobals();
});

describe("Network traffic", () => {
  it("uses byte-weighted compression and request-weighted continuation across all matching groups", () => {
    const { sum, breakdown } = selectTraffic(rows, filters, "time");
    expect(breakdown).toHaveLength(1);
    expect(sum).toMatchObject({ requests: 4, attempts: 5, upstreamRequestWireBytes: 910 });
    expect(ratio(sum)).toBe("9.0%");
    expect(clientRatio(sum)).toBe("88.0%");
    expect(percent(sum.incremental, sum.responses)).toBe("50.0%");
    expect(bytes(2 ** 30)).toBe("1 GiB");
    expect(selectTraffic(rows, filters, "provider").breakdown.map(b => b.name)).toEqual(["two", "one"]);
    const selected = selectTraffic(rows, { ...filters, model: "m2", protocol: "WS → WS" }, "provider");
    expect(selected.sum.attempts).toBe(3);
    expect(ratio(selectTraffic([], filters, "time").sum)).toBe("—");
  });

  it("loads the private summary only on demand, flags coverage gaps and clears on logout", async () => {
    const request = vi.fn(async (_url: string, _init: RequestInit) => Response.json(summary));
    vi.stubGlobal("fetch", request);
    const view = render(<NetworkTrafficDialog t={t} />);
    expect(request).not.toHaveBeenCalled();
    await click("网络流量");
    await screen.findByText(/分组超过/);
    expect(screen.getByText(/计量不完整 1 · 尚无计量 2/)).toBeTruthy();
    expect(screen.getByText("01-03 00:00")).toBeTruthy();
    expect(screen.getAllByText("9.0%")).toHaveLength(2);
    expect(screen.getAllByText("50.0%")).toHaveLength(2);
    expect(screen.getByText("88.0%")).toBeTruthy();
    expect(screen.getByText("其中网关自动续接")).toBeTruthy();
    expect(screen.getByText("应用层出站 960 B")).toBeTruthy();
    expect(screen.getByText("上游上传 94.8%")).toBeTruthy();
    expect(screen.getByText("客户端下载 5.2%")).toBeTruthy();
    const [url, options] = request.mock.calls[0];
    expect(url).toBe(host.apiOrigin + "/v1/internal/gateway/analysis/traffic?hours=24");
    expect(options).toMatchObject({ redirect: "error", cache: "no-store", credentials: "omit" });
    const headers = new Headers(options.headers);
    expect(headers.get("x-management-token")).toBe("test-management");
    expect(headers.has("x-secret-grant")).toBe(false);
    fireEvent.click(screen.getByText("传输"));
    await screen.findByText("WS → WS");
    fireEvent.click(screen.getByText("7 天"));
    await waitFor(() => expect(request.mock.calls[1][0]).toMatch(/hours=168$/));
    await screen.findByText("WS → WS");
    await click("刷新");
    await waitFor(() => expect(request.mock.calls[2][0]).toMatch(/hours=168$/));
    await screen.findByText("WS → WS");
    session.managementToken = "";
    view.rerender(<NetworkTrafficDialog t={t} />);
    expect(screen.queryByText("WS → WS")).toBeNull();
    expect(screen.queryByText("应用层出站 960 B")).toBeNull();
    expect(request).toHaveBeenCalledTimes(3);
    session.managementToken = "new-session";
    view.rerender(<NetworkTrafficDialog t={t} />);
    await screen.findByText("01-03 00:00");
    expect(request).toHaveBeenCalledTimes(4);
  });

  it("names all filters, keeps long labels distinct and lets the keyboard reset an individual filter", async () => {
    const user = userEvent.setup();
    const model = "variant-".repeat(20);
    const data = { ...summary, rows: [{ ...single, provider: "all", model }, rows[1]] };
    vi.stubGlobal("fetch", vi.fn(async () => Response.json(data)));
    render(<NetworkTrafficDialog t={t} />);
    await click("网络流量");
    const provider = await screen.findByRole("combobox", { name: "服务商" });
    const models = screen.getByRole("combobox", { name: "模型" });
    expect(provider).toHaveTextContent("全部服务商");
    expect(models).toHaveTextContent("全部模型");
    expect(screen.getByRole("combobox", { name: "客户端 → 上游" })).toHaveTextContent("全部传输方式");
    await user.click(provider);
    await user.click(await screen.findByRole("option", { name: "all" }));
    expect(provider).toHaveTextContent("all");
    expect(screen.getByText("应用层出站 35 B")).toBeTruthy();
    await user.click(models);
    await user.click(await screen.findByRole("option", { name: model }));
    expect(models).toHaveTextContent(model);
    expect(models).toHaveAttribute("title", model);
    provider.focus();
    await user.keyboard("{Enter}");
    await screen.findByRole("option", { name: "全部服务商" });
    await user.keyboard("{Home}{Enter}");
    await waitFor(() => expect(provider).toHaveTextContent("全部服务商"));
    expect(models).toHaveTextContent(model);
    await click("清除筛选");
    expect(models).toHaveTextContent("全部模型");
    expect(screen.getByText("应用层出站 960 B")).toBeTruthy();
  });

  it("rejects malformed or out-of-range data without displaying the reply", async () => {
    vi.stubGlobal("fetch", vi.fn(async () => Response.json({
      ...summary, rows: [{ ...single, provider: "must-not-render", attempts: -1 }],
    })));
    render(<NetworkTrafficDialog t={t} />);
    await click("网络流量");
    await screen.findByText(/无法读取流量统计/);
    expect(screen.queryByText(/must-not-render/)).toBeNull();
  });
});
