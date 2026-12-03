import React, { Suspense } from "react";
import { createRoot } from "react-dom/client";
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
const EmbeddedDesktopSettings = React.lazy(() =>
  import("./features/settings/EmbeddedDesktopSettings").then((module) => ({
    default: module.EmbeddedDesktopSettings,
  })),
);
const TrayMenu = React.lazy(() => import("./features/shell/TrayMenu"));

const rootElement = document.getElementById("root");
if (!rootElement) {
  throw new Error("Neuro Gateway desktop root element was not found");
}

const embeddedSettings = window.__GATEWAY_EMBEDDED_SETTINGS__;
const tray = window.__GATEWAY_TRAY__ === true;
initializeDisplayPreferences();

createRoot(rootElement).render(
  <React.StrictMode>
    {tray ? (
      <Suspense fallback={null}>
        <TrayMenu />
      </Suspense>
    ) : (
      <UiThemeProvider initialMode={embeddedSettings?.theme}>
        <UiLocaleProvider initialLocale={embeddedSettings?.locale}>
          {!embeddedSettings && <DesktopWindowChrome />}
          <Suspense fallback={null}>
            {embeddedSettings ? (
              <EmbeddedDesktopSettings context={embeddedSettings} />
            ) : (
              <DesktopConnectionApp />
            )}
          </Suspense>
          <AppToastViewport />
        </UiLocaleProvider>
      </UiThemeProvider>
    )}
  </React.StrictMode>,
);
