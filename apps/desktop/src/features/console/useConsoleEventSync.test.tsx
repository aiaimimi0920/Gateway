import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ConsoleApi, ConsoleEventStreamOptions } from "../../api/console";
import { useConsoleEventSync } from "./useConsoleEventSync";

afterEach(() => vi.useRealTimers());

describe("useConsoleEventSync", () => {
  it("coalesces burst SSE notifications, skips while blocked, and defers hidden refreshes until visible", async () => {
    vi.useFakeTimers();
    let visibility: DocumentVisibilityState = "visible";
    const visibilitySpy = vi
      .spyOn(document, "visibilityState", "get")
      .mockImplementation(() => visibility);

    try {
      let streamOptions!: ConsoleEventStreamOptions;
      const subscribeToConsoleEvents = vi.fn(
        async (_token: string, options: ConsoleEventStreamOptions) => {
          streamOptions = options;
        },
      );
      const refreshRouteData = vi.fn().mockResolvedValue(undefined);
      const refreshOperations = vi.fn();
      const api = { subscribeToConsoleEvents } as unknown as ConsoleApi;

      const hook = renderHook(
        (props: { blocked: boolean }) =>
          useConsoleEventSync({
            api,
            managementToken: "token",
            activeWorkspace: "operations",
            blocked: props.blocked,
            refreshRouteData,
            refreshOperations,
          }),
        { initialProps: { blocked: false } },
      );

      expect(subscribeToConsoleEvents).toHaveBeenCalledTimes(1);
      act(() => {
        streamOptions.onEvent({ id: "1", kind: "config", timestamp: "now", data: {} });
        streamOptions.onEvent({ id: "2", kind: "config", timestamp: "now", data: {} });
        streamOptions.onEvent({ id: "3", kind: "ping", timestamp: "now", data: {} });
      });
      await act(() => vi.advanceTimersByTimeAsync(300));
      expect(refreshRouteData).toHaveBeenCalledTimes(1);
      expect(refreshOperations).toHaveBeenCalledTimes(1);

      hook.rerender({ blocked: true });
      act(() => {
        streamOptions.onEvent({ id: "4", kind: "config", timestamp: "now", data: {} });
      });
      await act(() => vi.advanceTimersByTimeAsync(300));
      expect(refreshRouteData).toHaveBeenCalledTimes(1);

      hook.rerender({ blocked: false });
      visibility = "hidden";
      act(() => {
        streamOptions.onEvent({ id: "5", kind: "config", timestamp: "now", data: {} });
      });
      await act(() => vi.advanceTimersByTimeAsync(1000));
      expect(refreshRouteData).toHaveBeenCalledTimes(1);

      visibility = "visible";
      act(() => {
        document.dispatchEvent(new Event("visibilitychange"));
      });
      expect(refreshRouteData).toHaveBeenCalledTimes(2);
      expect(refreshOperations).toHaveBeenCalledTimes(2);

      hook.unmount();
      expect(streamOptions.signal?.aborted).toBe(true);
    } finally {
      visibilitySpy.mockRestore();
    }
  });

  it("no-ops cleanly when api.subscribeToConsoleEvents is undefined", () => {
    const refreshRouteData = vi.fn().mockResolvedValue(undefined);
    const hook = renderHook(() =>
      useConsoleEventSync({
        api: {} as ConsoleApi,
        managementToken: "token",
        activeWorkspace: "accounts",
        blocked: false,
        refreshRouteData,
      }),
    );
    hook.unmount();
    expect(refreshRouteData).not.toHaveBeenCalled();
  });
});
