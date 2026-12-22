import { fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { renderNeuro as render } from "../../test/renderNeuro";
import { DebugAuditDialog } from "./DebugAuditDialog";

const host = { apiOrigin: "http://127.0.0.1:5012" };
const grant = { grant: "local-grant", expiresAt: "2099-01-01T00:00:00Z" };
const session = { phase: "authenticated", managementToken: "admin", secretGrant: grant as typeof grant | null };
vi.mock("../../platform/HostProvider", () => ({ useGatewayHost: () => host }));
vi.mock("../../session/useManagementSession", () => ({ useManagementSession: () => session }));

const status = {
  settings: {
    enabled: false, model: "", provider: "", protocol: "", keyId: "", session: "",
    startMs: null, endMs: null, maxMib: 1024, reserveMib: 1024, retentionHours: 24,
  },
  active: false, count: 2, bytes: 640, pending: 1, generation: 7, lastClearMs: null,
  warning: null, dropped: 0, directory: "private",
};
const t = (zh: string) => zh;
const click = async (name: string) => fireEvent.click(await screen.findByRole("button", { name }));
function mockServer() {
  const calls: Record<string, unknown>[] = [];
  vi.stubGlobal("fetch", vi.fn(async (_url: string, options: RequestInit) => {
    expect(options.cache).toBe("no-store");
    expect(options.redirect).toBe("error");
    const op = JSON.parse(String(options.body));
    calls.push(op);
    if (op.action === "detail") {
      if (op.id === "cleared") return Response.json({ state: "cleared" });
      return Response.json({
        state: "retained", traceId: "lab", comparison: { candidates: ["upstream_reported_zero"] },
        attachments: [{ stage: "entry", bytes: 4, sha256: "digest", at: 1, state: "retained", attempt: 0,
          text: op.raw ? "private-body" : undefined }],
      });
    }
    return Response.json(op.action === "clear" ? { ...status, count: 0, bytes: 0 } : status);
  }));
  return calls;
}
afterEach(() => {
  session.secretGrant = grant;
  vi.unstubAllGlobals();
});

describe("Debug audit", () => {
  it("previews current storage and requires a separate irreversible confirmation", async () => {
    const calls = mockServer();
    render(<DebugAuditDialog t={t} />);
    await click("审计设置");
    await screen.findByText("已留存 2 · 640 B");
    await click("清空全部已留存的上下文…");
    await screen.findByText(/将清空此实例/);
    expect(calls.map(c => c.action)).toEqual(["status", "status"]);
    await click("确认永久清空");
    await screen.findByText("已留存 0 · 0 B");
    expect(calls.at(-1)).toEqual({ action: "clear", generation: 7, confirm: "CLEAR_DEBUG_CONTEXTS" });
  });
  it("does not enable the hour window until saved", async () => {
    const calls = mockServer();
    render(<DebugAuditDialog t={t} />);
    await click("审计设置");
    await click("预填观察 1 小时");
    expect(calls).toHaveLength(1);
    await click("保存设置");
    await waitFor(() => expect(calls[1]).toMatchObject({ action: "configure", settings: { enabled: true, endMs: expect.any(Number) } }));
  });
  it("only loads bodies on demand and hides them on grant loss", async () => {
    const calls = mockServer();
    const view = render(<DebugAuditDialog t={t} id="row" />);
    await click("上下文对比");
    await screen.findByText("已留存");
    expect(calls[0].raw).toBe(false);
    await click("读取并核验本条全部私密原文");
    await screen.findByText("private-body");
    session.secretGrant = null;
    view.rerender(<DebugAuditDialog t={t} id="row" />);
    expect(screen.queryByText("private-body")).toBeNull();
    expect(calls).toHaveLength(2);
  });
  it("shows a tombstone rather than an empty attachment", async () => {
    mockServer();
    render(<DebugAuditDialog t={t} id="cleared" />);
    await click("上下文对比");
    await screen.findByText("上下文已清除");
    expect(screen.queryByText(/读取并核验/)).toBeNull();
  });
});
