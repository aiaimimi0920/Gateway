import React, { Suspense } from "react";
import { createRoot } from "react-dom/client";
import { ConsoleShellBoundary } from "./features/auth/ConsoleShellBoundary";
import { HostProvider } from "./platform/HostProvider";
import { createBrowserHost } from "./platform/browserHost";
import type { GatewayUiTarget } from "./platform/types";
import { ManagementSessionProvider } from "./session/ManagementSessionProvider";
import { UiLocaleProvider } from "./i18n/UiLocaleProvider";
import { UiThemeProvider } from "./theme/UiThemeProvider";
import { AppToastViewport } from "./components/AppToast";
import { DesktopWindowChrome } from "./features/shell/DesktopWindowChrome";
import "./styles.css";
import "@neuro/ui/styles.css";
import { initializeDisplayPreferences } from "./features/settings/displayPreferences";

const DesktopConnectionApp = React.lazy(() =>
  import("./features/connection/DesktopConnectionApp").then((module) => ({
    default: module.DesktopConnectionApp,
  })),
);
const BrowserConsoleApp = React.lazy(() =>
  import("./features/console/BrowserConsoleApp").then((module) => ({
    default: module.BrowserConsoleApp,
  })),
);
const EmbeddedDesktopSettings = React.lazy(() =>
  import("./features/settings/EmbeddedDesktopSettings").then((module) => ({
    default: module.EmbeddedDesktopSettings,
  })),
);

declare const __GATEWAY_UI_TARGET__: GatewayUiTarget | undefined;

const rootElement = document.getElementById("root");

if (!rootElement) {
  throw new Error("Neuro Gateway desktop root element was not found");
}

const target = typeof __GATEWAY_UI_TARGET__ === "undefined" ? "web" : __GATEWAY_UI_TARGET__;
const embeddedSettings = target === "tauri" ? window.__GATEWAY_EMBEDDED_SETTINGS__ : undefined;
const tray = target === "tauri" && window.__GATEWAY_TRAY__ === true;
const TrayMenu = React.lazy(() => import("./features/shell/TrayMenu"));
initializeDisplayPreferences();

createRoot(rootElement).render(
  <React.StrictMode>
    {tray ? <Suspense fallback={null}><TrayMenu /></Suspense> : <>
    <UiThemeProvider initialMode={embeddedSettings?.theme}>
      <UiLocaleProvider initialLocale={embeddedSettings?.locale}>
        {!embeddedSettings && <DesktopWindowChrome />}
        <Suspense fallback={null}>
          {embeddedSettings ? (
            <EmbeddedDesktopSettings context={embeddedSettings} />
          ) : target === "web" ? (
            <HostProvider adapter={createBrowserHost()}>
              <ManagementSessionProvider>
                <ConsoleShellBoundary
                  renderAuthenticated={({ initialWorkspace, initialRailCollapsed }) => (
                    <BrowserConsoleApp
                      initialWorkspace={initialWorkspace}
                      initialRailCollapsed={initialRailCollapsed}
                    />
                  )}
                />
              </ManagementSessionProvider>
            </HostProvider>
          ) : (
            <DesktopConnectionApp />
          )}
        </Suspense>
        <AppToastViewport />
      </UiLocaleProvider>
    </UiThemeProvider>
    </>}
  </React.StrictMode>,
);
