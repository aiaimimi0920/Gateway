import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { GatewayApiClient } from "../../api/client";
import { GatewayApiError } from "../../api/errors";
import { ChatgptOAuthPanel } from "./ChatgptOAuthPanel";

const translate = (zh: string) => zh;
vi.mock("../../i18n/UiLocaleProvider", () => ({ useUiLocale: () => ({ t: translate }) }));
const api = vi.hoisted(() => ({ create: vi.fn(), get: vi.fn(), act: vi.fn() }));
vi.mock("../../api/console/chatgpt-auth", () => ({ createChatgptAuthApi: () => api }));
const client: GatewayApiClient = { request: async () => { throw new Error("Unexpected transport"); } };
const session = (status: string) => ({ session: { id: "dots-login", status, message: status,
  authorizationUrl: "https://auth.openai.com/oauth/authorize", credentialId: null } });
const props = { kind: "dots" as const, client, managementToken: "operator", secretGrant: "grant",
  providerId: "dots", disabled: false, onRequestSecretAccess: vi.fn(), onSaved: vi.fn() };
const click = async (name: string) => { await act(async () => { fireEvent.click(screen.getByRole("button", { name })); }); };
const tick = async () => { await act(async () => { await vi.advanceTimersByTimeAsync(1500); }); };
beforeEach(() => {
  vi.useFakeTimers(); vi.resetAllMocks();
  api.create.mockResolvedValue(session("waiting_user"));
  api.get.mockResolvedValue(session("ready"));
  api.act.mockImplementation(async (_id, action) => session(action === "import" ? "succeeded" : action === "cancel" ? "cancelled" : "waiting_user"));
});
afterEach(() => { vi.useRealTimers(); });

it("opens the browser and automatically saves Dots once without a subscription group", async () => {
  render(<ChatgptOAuthPanel {...props} />);
  expect(screen.queryByText("订阅分组")).not.toBeInTheDocument();
  await click("通过 ChatGPT 登录");
  expect(api.act).toHaveBeenCalledWith("dots-login", "open-browser");
  await tick();
  expect(api.act).toHaveBeenCalledWith("dots-login", "import", "grant", undefined);
  expect(props.onSaved).toHaveBeenCalledOnce();
  await tick();
  expect(api.act.mock.calls.filter((call) => call[1] === "import")).toHaveLength(1);
});

it("retains the authorization link when opening the browser fails", async () => {
  api.act.mockRejectedValue(new Error("Browser unavailable"));
  render(<ChatgptOAuthPanel {...props} />);
  await click("通过 ChatGPT 登录");
  expect(screen.getByRole("alert")).toHaveTextContent("Browser unavailable");
  expect(screen.getByRole("link", { name: "打开授权页面" })).toHaveAttribute("href", session("waiting_user").session.authorizationUrl);
  expect(props.onSaved).not.toHaveBeenCalled();
});

it("does not loop automatic imports after failure and allows explicit retry", async () => {
  render(<ChatgptOAuthPanel {...props} />);
  await click("通过 ChatGPT 登录");
  api.act.mockRejectedValueOnce(new Error("Save unavailable"));
  await tick(); await tick();
  expect(api.act.mock.calls.filter((call) => call[1] === "import")).toHaveLength(1);
  await click("保存到凭证池");
  expect(props.onSaved).toHaveBeenCalledOnce();
});

it("does not automatically save a late ready response after cancellation fails", async () => {
  let finish!: (value: ReturnType<typeof session>) => void;
  api.get.mockReturnValueOnce(new Promise((resolve) => { finish = resolve; }));
  render(<ChatgptOAuthPanel {...props} />);
  await click("通过 ChatGPT 登录"); await tick();
  api.act.mockRejectedValueOnce(new Error("Cancel unavailable"));
  await click("取消登录");
  await act(async () => { finish(session("ready")); });
  await tick();
  expect(api.act.mock.calls.filter((call) => call[1] === "import")).toHaveLength(0);
  expect(props.onSaved).not.toHaveBeenCalled();
});

it("does not resume automatic saving after cancellation during permission recovery", async () => {
  const view = render(<ChatgptOAuthPanel {...props} />);
  await click("通过 ChatGPT 登录");
  view.rerender(<ChatgptOAuthPanel {...props} secretGrant={null} />);
  await tick();
  expect(props.onRequestSecretAccess).toHaveBeenCalledOnce();
  await click("取消登录");
  view.rerender(<ChatgptOAuthPanel {...props} secretGrant="renewed" />);
  await tick();
  expect(api.act.mock.calls.filter((call) => call[1] === "import")).toHaveLength(0);
});

it.each(["unmount", "provider"])("ignores a late creation after %s", async (change) => {
  let finish!: (value: ReturnType<typeof session>) => void;
  api.create.mockReturnValueOnce(new Promise((resolve) => { finish = resolve; }));
  const view = render(<ChatgptOAuthPanel {...props} />);
  await click("通过 ChatGPT 登录");
  if (change === "unmount") view.unmount();
  else view.rerender(<ChatgptOAuthPanel {...props} providerId="another-dots" />);
  await act(async () => { finish(session("waiting_user")); });
  expect(api.act).toHaveBeenCalledWith("dots-login", "cancel");
  expect(api.act.mock.calls.filter((call) => ["open-browser", "import"].includes(call[1]))).toHaveLength(0);
  expect(props.onSaved).not.toHaveBeenCalled();
});

it("starts browser sign-in after initial save access is granted", async () => {
  const view = render(<ChatgptOAuthPanel {...props} secretGrant={null} />);
  await click("通过 ChatGPT 登录");
  expect(api.create).not.toHaveBeenCalled();
  await act(async () => { view.rerender(<ChatgptOAuthPanel {...props} secretGrant="renewed" />); });
  expect(api.create).toHaveBeenCalledExactlyOnceWith("dots", "free", "renewed");
  expect(api.act).toHaveBeenCalledWith("dots-login", "open-browser");
});

it("does not import an old ready session when a provider reset also enables saving", async () => {
  const view = render(<ChatgptOAuthPanel {...props} />);
  await click("通过 ChatGPT 登录");
  view.rerender(<ChatgptOAuthPanel {...props} disabled />);
  await tick();
  expect(api.act.mock.calls.filter((call) => call[1] === "import")).toHaveLength(0);
  view.rerender(<ChatgptOAuthPanel {...props} providerId="another-dots" />);
  await tick();
  expect(api.act.mock.calls.filter((call) => call[1] === "import")).toHaveLength(0);
  expect(props.onSaved).not.toHaveBeenCalled();
});

it("resumes one automatic save when expired save access is renewed", async () => {
  const view = render(<ChatgptOAuthPanel {...props} />);
  await click("通过 ChatGPT 登录");
  api.act.mockRejectedValueOnce(new GatewayApiError("Confirm access", 403, "console_secret_access_required"));
  await tick();
  expect(props.onRequestSecretAccess).toHaveBeenCalledOnce();
  await act(async () => { view.rerender(<ChatgptOAuthPanel {...props} secretGrant="renewed" />); });
  expect(api.act).toHaveBeenCalledWith("dots-login", "import", "renewed", undefined);
  expect(props.onSaved).toHaveBeenCalledOnce();
  await tick();
  expect(api.act.mock.calls.filter((call) => call[1] === "import")).toHaveLength(2);
});
