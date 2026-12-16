import "@testing-library/jest-dom/vitest";
import { NeuroProvider } from "@neuro/ui";
import { render as renderUi, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { GeminiManualAddDialog } from "./GeminiManualAddDialog";

const render = (ui: React.ReactNode) => renderUi(ui, { wrapper: NeuroProvider });

function Harness() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button onClick={() => setOpen(true)}>Open auth</button>
      <button>Outside action</button>
      <GeminiManualAddDialog
        geminiManualAddDialogState={open ? {
          targetFamily: "gemini-canvas",
          providerId: "canvas-account",
          session: null,
          busy: true,
        } : null}
        closeGeminiManualAddDialog={() => setOpen(false)}
        requestGeminiManualAddCompletion={async () => { }}
        t={(_zh, en) => en}
      />
    </>
  );
}

describe("Gemini manual auth keyboard lifecycle", () => {
  it("focuses the dialog and keeps tab navigation inside it", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.click(screen.getByRole("button", { name: "Open auth" }));
    const close = screen.getByRole("button", { name: "Close" });
    await waitFor(() => expect(close).toHaveFocus());
    await user.tab();
    expect(close).toHaveFocus();
    await user.tab({ shift: true });
    expect(close).toHaveFocus();
  });

  it("closes with Escape and restores focus to the launching control", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    const opener = screen.getByRole("button", { name: "Open auth" });
    await user.click(opener);
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await waitFor(() => expect(opener).toHaveFocus());
  });

  it("exposes auth progress as a polite live status", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.click(screen.getByRole("button", { name: "Open auth" }));
    expect(screen.getByRole("status")).toHaveTextContent("Starting the web sign-in helper.");
  });

  it("shows AI Studio instructions without offering the Canvas completion signal", () => {
    render(<GeminiManualAddDialog geminiManualAddDialogState={{
      targetFamily: "aistudio-web", providerId: "pool", busy: false,
      session: {
        id: "session", targetFamily: "aistudio-web", providerId: "pool", status: "waiting_user",
        createdAt: "2026-11-01T00:00:00Z", updatedAt: "2026-11-01T00:00:00Z", generatedDrafts: [],
        message: "Close the dedicated window after signing in."
      }
    }} closeGeminiManualAddDialog={() => { }}
      requestGeminiManualAddCompletion={async () => { }} t={(_zh, en) => en} />);
    expect(screen.getByRole("dialog", { name: "AI Studio account import" })).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Close the dedicated window after signing in.");
    expect(screen.getAllByRole("button")).toHaveLength(1);
  });

  it("shows JSON progress without claiming to launch a browser", () => {
    render(<GeminiManualAddDialog geminiManualAddDialogState={{
      targetFamily: "aistudio-web", providerId: "pool", busy: true,
      importMethod: "json", session: null
    }} closeGeminiManualAddDialog={() => { }}
      requestGeminiManualAddCompletion={async () => { }} t={(_zh, en) => en} />);
    expect(screen.getByRole("status")).toHaveTextContent("Parsing web session JSON.");
    expect(screen.queryByText("Starting the web sign-in helper.")).not.toBeInTheDocument();
  });

  it("gives Web sign-in the exact validation prompt instead of a Canvas completion action", async () => {
    const user = userEvent.setup();
    render(<GeminiManualAddDialog geminiManualAddDialogState={{
      targetFamily: "gemini-web", providerId: "web-pool", busy: false, importMethod: "browser",
      session: {
        id: "session", targetFamily: "gemini-web", providerId: "web-pool", status: "waiting_user",
        createdAt: "now", updatedAt: "now", generatedDrafts: [], message: "Send the validation prompt.",
      },
    }} closeGeminiManualAddDialog={() => { }}
      requestGeminiManualAddCompletion={async () => { }} t={(_zh, en) => en} />);
    expect(screen.getByRole("status")).toHaveTextContent("法国的首都在哪里");
    expect(screen.queryByRole("button", { name: /finished login/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Copy" }));
    expect(await navigator.clipboard.readText()).toBe("法国的首都在哪里");
    const write = vi.spyOn(navigator.clipboard, "writeText").mockRejectedValueOnce(new Error("denied"));
    try {
      await user.click(screen.getByRole("button", { name: "Copied" }));
      expect(screen.getByRole("status")).toHaveTextContent("Copy failed");
      await user.click(screen.getByRole("button", { name: "Copy failed" }));
      expect(screen.getByRole("status")).toHaveTextContent("Copied");
    } finally {
      write.mockRestore();
    }
  });

  it("offers a single footer action only for a waiting legacy Canvas session", async () => {
    const user = userEvent.setup();
    const complete = vi.fn(async () => {});
    render(<GeminiManualAddDialog geminiManualAddDialogState={{
      targetFamily: "gemini-canvas", providerId: "canvas-pool", busy: false, importMethod: "browser",
      session: {
        id: "legacy", targetFamily: "gemini-canvas", providerId: "canvas-pool", status: "waiting_user",
        createdAt: "now", updatedAt: "now", generatedDrafts: [], message: "Sign in.",
      },
    }} closeGeminiManualAddDialog={() => {}}
      requestGeminiManualAddCompletion={complete} t={(_zh, en) => en} />);
    expect(screen.getByText("Waiting")).toBeVisible();
    expect(screen.queryByText(/waiting_user|gemini-canvas/)).not.toBeInTheDocument();
    const action = screen.getByRole("button", { name: "I finished login, continue import" });
    expect(action.closest(".u-modal-footer")?.childElementCount).toBe(1);
    await user.click(action);
    expect(complete).toHaveBeenCalledOnce();
  });

  it.each(["succeeded", "failed"] as const)("shows %s without asserting persistence", (status) => {
    render(<GeminiManualAddDialog geminiManualAddDialogState={{
      targetFamily: "gemini-web", providerId: "web-pool", busy: false, importMethod: "system_browser",
      session: {
        id: "system", targetFamily: "gemini-web", providerId: "web-pool", status, browserMode: "system",
        createdAt: "now", updatedAt: "now", generatedDrafts: [], message: "Session ended.",
      },
    }} closeGeminiManualAddDialog={() => {}}
      requestGeminiManualAddCompletion={async () => {}} t={(_zh, en) => en} />);
    expect(screen.getByRole("status")).toHaveTextContent("Session ended.");
    expect(screen.getByText(status === "succeeded" ? "Detected" : "Failed")).toBeVisible();
    expect(screen.getAllByRole("button")).toHaveLength(1);
    if (status === "succeeded") expect(screen.getByRole("note")).toHaveTextContent("Check the save notification.");
    else expect(screen.queryByRole("note")).not.toBeInTheDocument();
  });

  it.each(["gemini-web", "gemini-canvas"] as const)("shows close-window automatic import for %s without old helper actions", (family) => {
    render(<GeminiManualAddDialog geminiManualAddDialogState={{
      targetFamily: family, providerId: "pool", busy: false, importMethod: "system_browser",
      session: {
        id: "normal", targetFamily: family, providerId: "pool", status: "waiting_user", browserMode: "system",
        createdAt: "now", updatedAt: "now", generatedDrafts: [], message: "Close this browser window; automatic import follows.",
      },
    }} closeGeminiManualAddDialog={() => {}}
      requestGeminiManualAddCompletion={async () => {}} t={(_zh, en) => en} />);
    expect(screen.getByRole("status")).toHaveTextContent("Close this browser window; automatic import follows.");
    expect(screen.queryByText(/法国的首都在哪里/)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /finished login/ })).not.toBeInTheDocument();
    expect(screen.getAllByRole("button")).toHaveLength(1);
  });

  it.each(["button", "overlay"])("closes from %s and restores focus", async (target) => {
    const user = userEvent.setup();
    render(<Harness />);
    const opener = screen.getByRole("button", { name: "Open auth" });
    await user.click(opener);
    const dismiss = target === "button"
      ? screen.getByRole("button", { name: "Close" })
      : document.querySelector(".n-overlay");
    expect(dismiss).not.toBeNull();
    await user.click(dismiss as Element);
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await waitFor(() => expect(opener).toHaveFocus());
  });
});
