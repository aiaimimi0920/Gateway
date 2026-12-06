import { act, render, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { describe, expect, it, vi } from "vitest";

import type { ConsoleApi } from "../../api/console";
import { useOperationsData } from "./useOperationsData";
import { operationsRequestFixture } from "./OperationsWorkspace.fixtures";
import { OPERATIONS_DEFAULT_REQUEST_FILTERS } from "./operations-contracts";

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((resolvePromise) => {
    resolve = resolvePromise;
  });
  return { promise, resolve };
}

function OperationsProbe({ api }: { api: ConsoleApi }): ReactNode {
  useOperationsData({ api, managementToken: "management-token", active: true });
  return null;
}

describe("useOperationsData", () => {
  it("reloads with default request filters when clearing draft and applied filters in one event", async () => {
    const listRequestAudits = vi.fn().mockResolvedValue({ requests: [] });
    const api = { listRequestAudits } as unknown as ConsoleApi;
    const { result } = renderHook(() => useOperationsData({ api, active: true, managementToken: "fixture" }));
    await act(async () => result.current.setRequestFilters({ ...OPERATIONS_DEFAULT_REQUEST_FILTERS, status: "failed" }));
    await act(async () => result.current.applyRequestFilters());
    await waitFor(() => expect(listRequestAudits).toHaveBeenLastCalledWith("fixture", expect.objectContaining({ status: "failed" })));
    await act(async () => {
      result.current.setRequestFilters(OPERATIONS_DEFAULT_REQUEST_FILTERS);
      result.current.applyRequestFilters(OPERATIONS_DEFAULT_REQUEST_FILTERS);
    });
    await waitFor(() => expect(listRequestAudits.mock.lastCall?.[1]?.status).toBeUndefined());
    expect(result.current.appliedRequestFilters).toEqual(OPERATIONS_DEFAULT_REQUEST_FILTERS);
  });
  it("keeps the initial range contiguous after a nonsequential page jump", async () => {
    const head = [operationsRequestFixture("first")];
    const far = [operationsRequestFixture("offset-100")];
    const listRequestAudits = vi.fn().mockResolvedValueOnce({requests: head, totalCount: 101})
      .mockResolvedValueOnce({requests: far, totalCount: 101});
    const api = {listRequestAudits} as unknown as ConsoleApi;
    const {result} = renderHook(() => useOperationsData({api, active:true, managementToken:"fixture"}));
    await waitFor(() => expect(result.current.panels.requests.data).toEqual(head));
    await act(async () => expect(await result.current.loadRequestRange(100, 25)).toEqual(far));
    expect(result.current.panels.requests.data).toEqual(head);
  });
  it("starts request panels without waiting for the primary operations batch", async () => {
    type PressureResponse = Awaited<ReturnType<NonNullable<ConsoleApi["getRuntimePressure"]>>>;
    const pressure = deferred<PressureResponse>();
    const getRuntimePressure = vi.fn(() => pressure.promise);
    const listRequestAudits = vi.fn().mockResolvedValue({ requests: [] });
    const api = {
      getRuntimePressure,
      listRequestAudits,
    } as unknown as ConsoleApi;
    const view = render(<OperationsProbe api={api} />);

    try {
      await waitFor(() => expect(getRuntimePressure).toHaveBeenCalledTimes(1));
      expect(listRequestAudits).toHaveBeenCalledTimes(1);
    } finally {
      pressure.resolve({ pressure: {} } as PressureResponse);
      view.unmount();
    }
  });
});
