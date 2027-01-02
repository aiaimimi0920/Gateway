import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { renderNeuro as render } from "../../test/renderNeuro";
import { AccountsLedgerWorkspace } from "./AccountsLedgerWorkspace";
import { pilotSection, workspaceProps } from "./AccountsLedgerWorkspace.fixtures";
import { ResponsesTransportFields } from "./ResponsesTransportFields";
import { readTransportPolicy, writeTransportSetting } from "./responsesTransportPolicy";
import { writeRequestClientProfile } from "./requestClientProfile";

const openai = { preset: "openai", base_url: "https://api.openai.com/v1" };
const codex = {
  preset: "chatgpt-codex-oauth-official-api",
  base_url: "https://chatgpt.com/backend-api/codex/",
  request_client_profile: "codex_cli",
  credentials: [{ id: "kept" }],
};

describe("Responses transport settings", () => {
  it("adds a policy without changing a legacy profile or any credential", () => {
    const provider: Record<string, unknown> = structuredClone(codex);
    expect(readTransportPolicy(provider)).toEqual({
      target: "codex", responses_zstd: "inherit", responses_ws_delta: "inherit",
    });
    expect(writeTransportSetting(provider, { feature: "responses_zstd", value: "codex" })).toBe(true);
    expect(provider).toEqual({ ...codex, call_flow: { fingerprint_adapter: "codex_cli", responses_zstd: "codex" } });
    expect(writeTransportSetting(provider, { feature: "responses_ws_delta", value: "off" })).toBe(true);
    expect(writeRequestClientProfile(provider, "auto")).toBe(true);
    expect(provider.call_flow).toMatchObject({ responses_ws_delta: "off", responses_zstd: "codex" });
    expect(provider.credentials).toEqual(codex.credentials);
  });

  it("restores inheritance for rollback and keeps unrelated route settings", () => {
    const provider = { ...openai, callFlow: { native_compact: false, call_adapter: "auto", special_adapter: "none" } };
    const first = structuredClone(provider);
    expect(writeTransportSetting(provider, { feature: "responses_ws_delta", value: "openai" })).toBe(true);
    expect(readTransportPolicy(provider)?.responses_ws_delta).toBe("openai");
    expect(writeTransportSetting(provider, { feature: "responses_ws_delta", value: "inherit" })).toBe(true);
    expect(provider).toEqual(first);
    const plain = { ...openai };
    expect(writeTransportSetting(plain, { feature: "responses_zstd", value: "off" })).toBe(true);
    expect(writeTransportSetting(plain, { feature: "responses_zstd", value: "inherit" })).toBe(true);
    expect(plain).toEqual(openai);
  });

  it("never enables a different product, malformed flow or alternate host", () => {
    for (const provider of [
      { ...openai, callFlow: {}, call_flow: {} }, { ...openai, call_flow: "invalid" },
      { ...openai, base_url: "https://api.openai.com.fake/v1" },
      { ...openai, base_url: "http://api.openai.com/v1" },
      { ...openai, base_url: "https://api.openai.com/v1?redirect=test" },
      { ...openai, base_url: "https://chatgpt.com/backend-api/codex" },
      { ...openai, call_flow: { fingerprint_adapter: "session" } },
      { ...openai, request_client_profile: "claude_cli" },
      { ...codex, codex_basispoints_enabled: true },
      { ...codex, call_flow: { special_adapter: "basispoints" } },
    ]) {
      const before = structuredClone(provider);
      expect(readTransportPolicy(provider)).toBeUndefined();
      expect(writeTransportSetting(provider, { feature: "responses_zstd", value: "openai" })).toBe(false);
      expect(provider).toEqual(before);
    }
    const changed = { base_url: "https://other.invalid", call_flow: { responses_zstd: "openai" } };
    expect(readTransportPolicy(changed)?.target).toBeUndefined();
    expect(writeTransportSetting(changed, { feature: "responses_ws_delta", value: "openai" })).toBe(false);
    expect(writeTransportSetting(changed, { feature: "responses_zstd", value: "inherit" })).toBe(true);
    expect(changed).not.toHaveProperty("call_flow");
  });

  it("offers only the matching target in provider settings and honors the editor lock", async () => {
    const onUpdateResponsesTransport = vi.fn();
    const policy = readTransportPolicy(codex)!;
    const view = render(<AccountsLedgerWorkspace {...workspaceProps({
      pilotSections: [pilotSection({ responsesTransport: policy })], onUpdateResponsesTransport,
    })} />);
    fireEvent.click(screen.getByRole("button", { name: /服务商设置 · Managed OpenAI/ }));
    fireEvent.click(await screen.findByText("Responses 传输"));
    const selector = screen.getByRole("combobox", { name: "上游 Zstd" });
    expect(within(selector).getAllByRole("option").map(o => o.textContent)).toEqual(["继承", "关闭", "Codex"]);
    fireEvent.change(selector, { target: { value: "codex" } });
    expect(onUpdateResponsesTransport).toHaveBeenCalledExactlyOnceWith("managed-provider",
      { feature: "responses_zstd", value: "codex" });
    view.unmount();
    render(<ResponsesTransportFields policy={policy} t={zh => zh} disabled onChange={vi.fn()} />);
    fireEvent.click(screen.getByText("Responses 传输"));
    expect(screen.getByRole("combobox", { name: "WS 自动续接" })).toBeDisabled();
  });
});
