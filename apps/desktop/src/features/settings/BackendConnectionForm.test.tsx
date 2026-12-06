import { useState } from "react";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { renderWithProviders } from "../console/BrowserConsoleApp.render-fixture";
import { BackendConnectionForm } from "./BackendConnectionForm";

it("keeps fixed-right test and save buttons on unchanged local port and only enables save for a valid changed port", async () => {
  const apply = vi.fn();
  function Form() {
    const [mode, setMode] = useState<"local" | "existing">("local");
    const [port, setPort] = useState(4400);
    const [remote, setRemote] = useState("");
    return (
      <BackendConnectionForm
        current="http://127.0.0.1:4400/ui/"
        localAddress={`http://127.0.0.1:${port}`}
        mode={mode}
        remote={remote}
        busy=""
        message=""
        error={false}
        onMode={setMode}
        onRemote={setRemote}
        onLocalPort={setPort}
        onTest={vi.fn()}
        onApply={apply}
      />
    );
  }
  renderWithProviders(<Form />);
  const user = userEvent.setup();
  expect(screen.getByText("http://127.0.0.1:4400")).toBeVisible();
  await user.click(screen.getByRole("button", { name: "复制" }));
  expect(await navigator.clipboard.readText()).toBe("http://127.0.0.1:4400");
  expect(screen.getByRole("button", { name: "保存" })).toBeDisabled();

  const port = screen.getByRole("textbox", { name: "本机端口" });
  await user.clear(port);
  expect(port).toHaveValue("");
  expect(screen.getByRole("button", { name: "保存" })).toBeDisabled();

  await user.type(port, "99999");
  expect(port).toHaveValue("99999");
  expect(screen.getByRole("button", { name: "保存" })).toBeDisabled();

  await user.clear(port);
  await user.type(port, "4500");
  const applyBtn = screen.getByRole("button", { name: "保存" });
  expect(applyBtn).toBeEnabled();
  await user.click(applyBtn);
  expect(apply).toHaveBeenCalledOnce();

  await user.click(screen.getByRole("radio", { name: "远程" }));
  await user.type(screen.getByRole("textbox", { name: "远程主机" }), "https://gateway.example.com:8443");
  expect(screen.getByRole("combobox", { name: "远程协议" })).toHaveValue("https");
  expect(screen.getByRole("textbox", { name: "远程主机" })).toHaveValue("gateway.example.com");
  expect(screen.getByRole("textbox", { name: "远程端口" })).toHaveValue("8443");
  expect(screen.getByRole("button", { name: "保存" })).toBeEnabled();
});
