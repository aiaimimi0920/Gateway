import { useState } from "react";
import { SegmentedControl } from "@neuro/ui";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DesktopWindowChrome } from "./DesktopWindowChrome";

afterEach(() => {
  cleanup();
  delete window.__GATEWAY_WINDOW_CHROME__;
});

describe("desktop window chrome", () => {
  it("leaves ordinary browser pages without native controls or shortcut interception", () => {
    render(<DesktopWindowChrome />);
    expect(screen.queryByRole("group", { name: "窗口操作" })).toBeNull();
    expect(fireEvent.keyDown(document, { key: "g", ctrlKey: true, shiftKey: true })).toBe(true);
  });

  it("keeps window controls available without a duplicate connection button in titlebar", async () => {
    const send = vi.fn();
    window.__GATEWAY_WINDOW_CHROME__ = { send };
    render(<DesktopWindowChrome />);
    expect(send).toHaveBeenCalledWith("ready");
    expect(screen.queryByRole("button", { name: /连接设置/ })).toBeNull();
    for (const [label, action] of [
      ["最小化", "minimize"],
      ["最大化或还原", "toggle-maximize"], ["关闭", "close"],
    ]) {
      await userEvent.click(screen.getByRole("button", { name: label }));
      expect(send).toHaveBeenLastCalledWith(action);
    }
  });

  it("preserves native shortcuts and removes listeners when unmounted", () => {
    const send = vi.fn();
    window.__GATEWAY_WINDOW_CHROME__ = { send };
    const { rerender } = render(<><DesktopWindowChrome /><div data-gateway-drag-region data-testid="drag-surface" /></>);
    const surface = screen.getByTestId("drag-surface");
    fireEvent.keyDown(document, { key: "G", ctrlKey: true, shiftKey: true });
    expect(send).toHaveBeenLastCalledWith("connection");
    fireEvent.keyDown(document, { key: "q", ctrlKey: true });
    expect(send).toHaveBeenLastCalledWith("quit");
    expect(fireEvent.mouseDown(surface, { detail: 1 })).toBe(false);
    expect(send).toHaveBeenLastCalledWith("drag");
    rerender(<>{null}<div data-gateway-drag-region data-testid="drag-surface" /></>);
    expect(screen.getByTestId("drag-surface")).toBe(surface);
    send.mockClear();
    expect(fireEvent.keyDown(document, { key: "g", ctrlKey: true, shiftKey: true })).toBe(true);
    expect(fireEvent.mouseDown(surface, { detail: 1 })).toBe(true);
    expect(send).not.toHaveBeenCalled();
  });

  it("supports drag and double-click without stealing toolbar-button or segmented-pill interaction", async () => {
    const send = vi.fn();
    window.__GATEWAY_WINDOW_CHROME__ = { send };
    function Harness() {
      const [status, setStatus] = useState("all");
      const [period, setPeriod] = useState("all");
      return (
        <>
          <DesktopWindowChrome />
          <div data-tauri-drag-region data-testid="drag">
            <button type="button">Back</button>
            <div className="nt-titlebar__leading">
              <SegmentedControl
                hideLabel
                name="key-status"
                label="密钥状态"
                value={status}
                options={[
                  { value: "all", label: "全部 1" },
                  { value: "active", label: "生效 1" },
                  { value: "inactive", label: "停用 0" },
                ]}
                onValueChange={setStatus}
              />
              <div className="nt-operations-topbar-period">
                <SegmentedControl
                  hideLabel
                  name="operations-period"
                  label="时间范围"
                  value={period}
                  options={[
                    { value: "today", label: "今天" },
                    { value: "7", label: "7天" },
                    { value: "30", label: "30天" },
                    { value: "all", label: "全部" },
                    { value: "custom", label: "自定义" },
                  ]}
                  onValueChange={setPeriod}
                />
              </div>
            </div>
          </div>
        </>
      );
    }
    render(<Harness />);
    send.mockClear();
    fireEvent.mouseDown(screen.getByRole("button", { name: "Back" }), { button: 0 });
    expect(send).not.toHaveBeenCalled();
    await userEvent.click(screen.getByText("生效 1"));
    expect(screen.getByRole("radio", { name: "生效 1" })).toBeChecked();
    await userEvent.click(screen.getByText("7天"));
    expect(screen.getByRole("radio", { name: "7天" })).toBeChecked();
    expect(send).not.toHaveBeenCalled();
    fireEvent.mouseDown(screen.getByTestId("drag"), { button: 0, detail: 1 });
    expect(send).toHaveBeenLastCalledWith("drag");
    fireEvent.mouseDown(screen.getByTestId("drag"), { button: 0, detail: 2 });
    expect(send).toHaveBeenLastCalledWith("toggle-maximize");
  });
});
