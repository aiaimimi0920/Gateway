import type { ComponentProps } from "react";
import { NeuroProvider } from "@neuro/ui";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ConsoleGlobalDialogs } from "./ConsoleGlobalDialogs";

const translate = (zh: string) => zh;
vi.mock("../../i18n/UiLocaleProvider", () => ({ useUiLocale: () => ({ t: translate }) }));
vi.mock("./AccountGroupDialog", () => ({ AccountGroupDialog: () => null }));
vi.mock("./ProviderCatalogDialog", () => ({ ProviderCatalogDialog: () => null }));
vi.mock("./CredentialPruneDialog", () => ({ CredentialPruneDialog: () => null }));
vi.mock("./GeminiManualAddDialog", () => ({ GeminiManualAddDialog: () => null }));
vi.mock("./PilotActionDialog", () => ({ PilotActionDialog: () => null }));
vi.mock("./useCredentialKeyReveal", () => ({ useCredentialKeyReveal: () => undefined }));
vi.mock("./useChatgptWebBrowserCapture", () => ({ useChatgptWebBrowserCapture: () => undefined }));
type Controller = ComponentProps<typeof ConsoleGlobalDialogs>["controller"];
afterEach(() => vi.useRealTimers());

function controller(): Controller {
  return {
    client: { request: vi.fn() }, session: { managementToken: "owner", secretGrant: { grant: "grant" }, confirmSecretAccess: vi.fn() },
    routeConfig: { routeConfig: { revision: { id: "saved-r1" } } },
    draftDocumentState: { document: { providers: [{ id: "renamed-dots", preset: "dots", base_url: "https://codex-cloud-backend.chatgpt.com", explicit_credentials_only: true, credentials: [] }] } },
    credentialDialogState: { mode: "add", initialValue: {
      providerId: "renamed-dots", credentialId: "", accountName: "", enabled: true,
      baseUrl: "", supportedModelsText: "", apiKeyOperation: "replace", apiKeyValue: "",
    } },
    accountPilotSections: [], credentialProviderOptions: [{ id: "renamed-dots", label: "Dots", preset: "dots" }], explicitCredentialIds: [],
    displayedAccountCatalog: { accounts: [] }, groupDirectory: [], editorLocked: false, draftDirty: false, draftMatchesActiveRevision: true,
    hasSecretAccess: true, setCredentialDialogState: vi.fn(), applyCredentialDialogValue: vi.fn(), refresh: vi.fn(), t: translate,
  } as unknown as Controller;
}

it("defaults to browser login and retains credential import only as fallback", () => {
  const owner = controller();
  render(<NeuroProvider><ConsoleGlobalDialogs controller={owner} /></NeuroProvider>);
  expect(screen.getByRole("button", { name: "通过 ChatGPT 登录" })).toBeEnabled();
  expect(screen.queryByLabelText("Dots 认证 JSON")).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "保存" })).not.toBeInTheDocument();
  fireEvent.change(screen.getByLabelText("录入方式"), { target: { value: "token" } });
  expect(screen.getByLabelText("Dots 认证 JSON")).toBeInTheDocument();
  expect(owner.client.request).not.toHaveBeenCalled();
});

it.each(["editorLocked", "draftDirty", "draftMatchesActiveRevision"] as const)("blocks login with unsafe host state: %s", (field) => {
  const owner = controller(); owner[field] = field !== "draftMatchesActiveRevision";
  render(<NeuroProvider><ConsoleGlobalDialogs controller={owner} /></NeuroProvider>);
  expect(screen.getByRole("button", { name: "通过 ChatGPT 登录" })).toBeDisabled();
});

it("opens and saves using the production OAuth client, then closes and refreshes without form submission", async () => {
  vi.useFakeTimers();
  const owner = controller();
  const request = vi.mocked(owner.client.request);
  request.mockImplementation(async (path, schema, options) => {
    const status = path.endsWith("/import") ? "succeeded" : path.endsWith("/cancel") ? "cancelled"
      : options?.method === "POST" ? "waiting_user" : "ready";
    return schema.parse({ session: { id: "dots-login", status, message: status,
      authorizationUrl: "https://auth.openai.com/oauth/authorize", credentialId: status === "succeeded" ? "saved-dots" : null } });
  });
  render(<NeuroProvider><ConsoleGlobalDialogs controller={owner} /></NeuroProvider>);
  await act(async () => { fireEvent.click(screen.getByRole("button", { name: "通过 ChatGPT 登录" })); });
  expect(request.mock.calls[0][2]).toEqual(expect.objectContaining({ body: { providerId: "renamed-dots", group: "free" }, secretGrant: "grant" }));
  expect(request.mock.calls.some(([path]) => path.endsWith("/open-browser"))).toBe(true);
  expect(screen.getByLabelText("录入方式")).toBeDisabled();
  await act(async () => { await vi.advanceTimersByTimeAsync(1500); });
  expect(request.mock.calls.filter(([path]) => path.endsWith("/import"))).toHaveLength(1);
  expect(owner.setCredentialDialogState).toHaveBeenCalledWith(null);
  expect(owner.refresh).toHaveBeenCalledOnce();
  expect(owner.applyCredentialDialogValue).not.toHaveBeenCalled();
});
