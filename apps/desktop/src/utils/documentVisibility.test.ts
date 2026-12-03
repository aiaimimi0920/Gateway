import { expect, it, vi } from "vitest";
import { pollWhileVisible } from "./documentVisibility";

it("does not schedule on hidden mount, suspends on hide, and resumes once", () => {
  vi.useFakeTimers();
  let visibility: DocumentVisibilityState = "hidden";
  const spy = vi.spyOn(document, "visibilityState", "get").mockImplementation(() => visibility);
  const poll = vi.fn();
  const stop = pollWhileVisible(poll, 3000);
  try {
    vi.advanceTimersByTime(6000);
    expect(poll).not.toHaveBeenCalled();
    visibility = "visible"; document.dispatchEvent(new Event("visibilitychange"));
    vi.advanceTimersByTime(3000);
    expect(poll).toHaveBeenCalledTimes(2);
    visibility = "hidden"; document.dispatchEvent(new Event("visibilitychange"));
    expect(vi.getTimerCount()).toBe(0);
    visibility = "visible"; document.dispatchEvent(new Event("visibilitychange"));
    expect(poll).toHaveBeenCalledTimes(3);
  } finally { stop(); spy.mockRestore(); vi.useRealTimers(); }
});
