import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { UiThemeProvider } from "../../theme/UiThemeProvider";
import { deferred, renderWithProviders } from "../console/BrowserConsoleApp.render-fixture";
import { ConsoleSettingsWorkspace } from "./ConsoleSettingsWorkspace";

const lanApi = vi.hoisted(() => ({ load: vi.fn(), save: vi.fn() }));
const proxyApi = vi.hoisted(() => ({ load: vi.fn(), save: vi.fn(), test: vi.fn() }));
vi.mock("./gatewayLanSharingApi", () => ({ gatewayLanSharingApi: () => lanApi }));
vi.mock("./gatewayProxyApi", () => ({ gatewayProxyApi: () => proxyApi }));

function LocaleToggle() {
  const { toggleLocale } = useUiLocale();
  return <button onClick={toggleLocale}>Toggle locale</button>;
}
function setup() {
  renderWithProviders(
    <UiThemeProvider>
      <LocaleToggle />
      <ConsoleSettingsWorkspace />
    </UiThemeProvider>,
  );
  return userEvent.setup();
}
function category(name: RegExp) {
  return screen.getByRole("tab", { name });
}

beforeEach(() => {
  vi.resetAllMocks();
  localStorage.clear();
  lanApi.load.mockResolvedValue({ enabled: true });
  lanApi.save.mockResolvedValue({ enabled: false });
  proxyApi.load.mockResolvedValue({ mode: "auto", url: "", effectiveMode: "auto", restartRequired: false });
});

it("renders the streamlined network card with API endpoint at top, proxy dropdown, and LAN switch", async () => {
  const user = setup();
  expect(category(/^常规$/)).toHaveAttribute("aria-current", "page");
  expect(lanApi.load).not.toHaveBeenCalled();

  await user.click(category(/^网络$/));
  expect(category(/^网络$/)).toHaveAttribute("aria-current", "page");
  expect(screen.getByRole("tabpanel")).toHaveClass("nt-settings-workspace__content--network");
  const endpoint = screen.getByText(/^https?:\/\/[^/]+$/);
  expect(endpoint).toBeVisible();
  await user.click(screen.getByRole("button", { name: "复制" }));
  expect(await navigator.clipboard.readText()).toBe(endpoint.textContent);
  expect(await screen.findByRole("radio", { name: "跟随系统" })).toBeEnabled();
  expect(await screen.findByRole("switch", { name: "局域网共享" })).toBeChecked();
  expect(screen.queryByLabelText("管理密钥一")).not.toBeInTheDocument();
  expect(screen.queryByLabelText("管理密钥二")).not.toBeInTheDocument();
});

it("keeps local appearance and language preferences independent and omits dead web rows", async () => {
  const user = setup();
  expect(screen.queryByText("仅桌面客户端可用")).not.toBeInTheDocument();
  await user.click(screen.getByRole("radio", { name: "浅色" }));
  expect(localStorage.getItem("gateway-ui-theme")).toBe("light");
  await user.click(screen.getByRole("radio", { name: "English" }));
  expect(localStorage.getItem("gateway-ui-locale")).toBe("en-US");
  expect(lanApi.load).not.toHaveBeenCalled();
});

it("locks category tabs while an in-flight network save is pending and survives locale toggles", async () => {
  const pending = deferred<{ enabled: boolean }>();
  lanApi.save.mockReturnValue(pending.promise);
  const user = setup();
  await user.click(category(/^网络$/));
  const toggle = await screen.findByRole("switch", { name: "局域网共享" });
  await waitFor(() => expect(toggle).toBeEnabled());
  await user.click(toggle);
  expect(category(/^常规$/)).toBeDisabled();
  fireEvent.click(screen.getByText("Toggle locale"));
  expect(category(/^General$/)).toBeDisabled();
  await act(async () => pending.resolve({ enabled: false }));
  await waitFor(() => expect(category(/^General$/)).toBeEnabled());
  expect(lanApi.save).toHaveBeenCalledExactlyOnceWith("management-secret", false, expect.any(AbortSignal));
});
