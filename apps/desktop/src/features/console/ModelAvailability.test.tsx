import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ModelAvailabilityProvider, ModelAvailabilityRow } from "./ModelAvailability";

afterEach(cleanup);
const t = (zh: string) => zh;
const base = {
  lastAt: null, failedSince: null, nextAt: null, hidden: false,
  queued: false, testing: false, viaFallback: false,
};

function show(grant?: string) {
  const request = vi.fn().mockResolvedValue({
    models: {
      "glm-5.2": { ...base, lastAt: 300, failedSince: 100, nextAt: 123000, hidden: true },
      "gpt-5.4": { ...base, lastAt: 100, viaFallback: true },
      "qwen3": { ...base, testing: true },
    },
  });
  const requestAccess = vi.fn();
  render(
    <ModelAvailabilityProvider client={{ request }} managementToken="test" secretGrant={grant}
      locked={false} t={t} requestAccess={requestAccess}>
      {["glm-5.2", "gpt-5.4", "qwen3", "gpt-image-2"].map((model) =>
        <ModelAvailabilityRow key={model} model={model} t={t} />)}
    </ModelAvailabilityProvider>,
  );
  return { request, requestAccess };
}

it("shows model status independently of account counts and restores only hidden entries", async () => {
  const { request } = show("fixture");
  await screen.findByText("不公布");
  expect(screen.getByText("可用 · 兜底").dataset.state).toBe("green");
  expect(screen.getByText("待测试").dataset.state).toBe("gray");
  expect(screen.getByText("不可用").dataset.state).toBe("red");
  expect(screen.getByText("不可用").parentElement?.title).toContain("下次测试");
  expect(screen.getAllByText("解除限制")).toHaveLength(1);
  expect(screen.queryByLabelText("立即测试 gpt-image-2")).toBeNull();
  expect(screen.getByLabelText("立即测试 qwen3").hasAttribute("disabled")).toBe(true);
  fireEvent.click(screen.getByText("解除限制"));
  await waitFor(() => expect(request).toHaveBeenCalledWith(
    "/v1/internal/gateway/console/model-availability", expect.anything(),
    expect.objectContaining({ method: "POST", secretGrant: "fixture", body: { model: "glm-5.2", action: "reset" } }),
  ));
});

it("requires a secret grant before a paid probe", async () => {
  const { request, requestAccess } = show();
  fireEvent.click(await screen.findByLabelText("立即测试 gpt-5.4"));
  expect(requestAccess).toHaveBeenCalledOnce();
  expect(request).toHaveBeenCalledTimes(1);
});
