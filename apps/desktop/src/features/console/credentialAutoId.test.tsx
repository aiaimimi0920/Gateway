import { NeuroProvider } from "@neuro/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { UiLocaleProvider } from "../../i18n/UiLocaleProvider";
import { CredentialDialog } from "./CredentialDialog";
import { isAutoCredentialIdForProvider, nextAutoCredentialId } from "./credentialAutoId";

describe("credentialAutoId & CredentialDialog smart auto-numbering", () => {
  beforeEach(() => {
    localStorage.setItem("gateway-ui-locale", "zh-CN");
  });

  it("computes sequential <providerId>-<nextNumber> skipping existing IDs and detects custom edits", () => {
    expect(nextAutoCredentialId("openai-api", [])).toBe("openai-api-1");
    expect(nextAutoCredentialId("openai-api", ["openai-api-1", "openai-api-2"])).toBe(
      "openai-api-3",
    );
    expect(isAutoCredentialIdForProvider("", "openai-api")).toBe(true);
    expect(isAutoCredentialIdForProvider("openai-api-4", "openai-api")).toBe(true);
    expect(isAutoCredentialIdForProvider("my-vip-seat", "openai-api")).toBe(false);
    expect(isAutoCredentialIdForProvider("anthropic-1", "openai-api")).toBe(false);
  });

  it("auto-fills <providerId>-<N>, switches when untouched, locks custom edits across provider switches, and refills on empty blur", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn();
    render(
      <NeuroProvider>
        <UiLocaleProvider>
          <CredentialDialog
            open
            mode="add"
            providerOptions={[
              { id: "openai-api", label: "OpenAI Official" },
              { id: "anthropic-api", label: "Anthropic Official" },
            ]}
            existingCredentialIds={["openai-api-1", "openai-api-2", "anthropic-api-1"]}
            initialValue={{
              providerId: "openai-api",
              credentialId: "",
              accountName: "",
              enabled: true,
              baseUrl: "",
              supportedModelsText: "",
              apiKeyOperation: "replace",
              apiKeyValue: "",
            }}
            locked={false}
            hasSecretAccess
            onOpenChange={vi.fn()}
            onRequestSecretAccess={vi.fn()}
            onSubmit={onSubmit}
          />
        </UiLocaleProvider>
      </NeuroProvider>,
    );

    const providerSelect = screen.getByLabelText("Provider");
    const idInput = screen.getByLabelText("账号 ID");

    // 1. Default auto-fill skips taken IDs (openai-api-1, openai-api-2 -> openai-api-3)
    expect(idInput).toHaveValue("openai-api-3");

    // 2. Switching provider while untouched auto-switches to anthropic-api-2
    await user.selectOptions(providerSelect, "anthropic-api");
    expect(idInput).toHaveValue("anthropic-api-2");

    // 3. Clearing and blurring refills anthropic-api-2
    await user.clear(idInput);
    await user.tab();
    expect(idInput).toHaveValue("anthropic-api-2");

    // 4. User manually edits to custom format -> switching provider preserves custom name!
    await user.clear(idInput);
    await user.type(idInput, "my-vip-seat");
    await user.selectOptions(providerSelect, "openai-api");
    expect(idInput).toHaveValue("my-vip-seat");
  });
});
