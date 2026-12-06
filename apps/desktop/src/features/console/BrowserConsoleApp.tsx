import { useEffect, useState } from "react";
import { listenForTraySettings } from "../../platform/trayIntents";
import { Notice } from "@neuro/ui";
import { DEFAULT_OPERATIONS_LIST_VIEW } from "./operationsListView";
import { ConsoleTitlebarProvider, ConsoleTitlebarSlot } from "./ConsoleTitlebarSlots";
import type { ProviderPoolView } from "./providerPoolView";
import { useConsoleController } from "./useConsoleController";
import { useNAccountSession } from "../account/useNAccountSession";
import {
  SettingsHeaderSlot,
  SettingsNavigationProvider,
  useSettingsNavigation,
  type SettingsCategory,
} from "../settings/SettingsNavigation";
import { ModelNameProvider } from "./ModelDisplayName";
import { useConsoleFeedbackToasts } from "./useConsoleFeedbackToasts";
import {
  buildConsoleNavigation,
  ROUTE_CONFIG_INDEPENDENT_WORKSPACES,
  type ConsoleWorkspaceId,
} from "./consoleNavigation";
import { ConsoleIndependentWorkspace } from "./ConsoleIndependentWorkspace";
import { ConsoleRouteWorkspace } from "./ConsoleRouteWorkspace";
import { ConsoleGlobalDialogs } from "./ConsoleGlobalDialogs";
import { type ConsoleApi } from "../../api/console";
import { AppShell } from "../shell/AppShell";

export type BrowserConsoleAppProps = {
  consoleApi?: ConsoleApi;
  initialWorkspace?: ConsoleWorkspaceId;
  initialRailCollapsed?: boolean;
};

const OPEN_SETTINGS_CATEGORIES: readonly SettingsCategory[] = [
  "appearance",
  "network",
  "diagnostics",
  "backup",
  "about",
];

export function BrowserConsoleApp(props: BrowserConsoleAppProps) {
  const existingSettingsNav = useSettingsNavigation();
  if (existingSettingsNav) {
    return <BrowserConsoleContent {...props} />;
  }
  return (
    <SettingsNavigationProvider>
      <BrowserConsoleContent {...props} />
    </SettingsNavigationProvider>
  );
}

function BrowserConsoleContent({
  consoleApi,
  initialWorkspace = "accounts",
  initialRailCollapsed = false,
}: BrowserConsoleAppProps) {
  const controller = useConsoleController(consoleApi, initialWorkspace, initialRailCollapsed);
  const settingsNav = useSettingsNavigation();
  const accountSession = useNAccountSession();
  const [poolView, setPoolView] = useState<ProviderPoolView>({ query: "", sort: "default" });
  const [operationsView] = useState(DEFAULT_OPERATIONS_LIST_VIEW);
  const [groupPoolView, setGroupPoolView] = useState<ProviderPoolView>({ query: "", sort: "default" });
  const [modelPoolView, setModelPoolView] = useState<ProviderPoolView>({ query: "", sort: "default" });
  const {
    access,
    accountGroupSummaryError,
    accountLedgerProviderOptions,
    actionBusy,
    activeRouteDiagnostics,
    activeWorkspace,
    addAccountGroupRow,
    autosavePending,
    busy,
    consoleRailCollapsed,
    credentialPoolAutomationError,
    credentialRefillError,
    draftDirty,
    draftDocumentState,
    editorLocked,
    error,
    modelPoolDialogProviderOptions,
    mutationSupported,
    openAddCredentialDialog,
    openAddModelDialog,
    operations,
    providerCredentialInventoryError,
    refresh,
    routeConfig,
    setActiveWorkspace,
    setConsoleRailCollapsed,
    setProviderCatalogDialogOpen,
    t,
    telemetryError,
  } = controller;

  const openIncidentsCount = operations.panels.incidentSummary.data?.openIncidents ?? 0;
  const { workspaceItems, utilityItems, accountItem, activeWorkspaceLabel } =
    buildConsoleNavigation(
      activeWorkspace,
      t,
      {
        signedIn: accountSession.signedIn,
        displayName: accountSession.displayName,
        avatarUrl: accountSession.avatarUrl,
        avatarInitial: accountSession.avatarInitial,
      },
      openIncidentsCount,
    );
  useConsoleFeedbackToasts({
    routeLoaded: Boolean(routeConfig),
    mutationSupported,
    error,
    activeRouteDiagnostics,
    accountGroupSummaryError,
    draftInvalid: draftDocumentState.invalid,
    providerCredentialInventoryError,
    credentialPoolAutomationError,
    credentialRefillError,
    telemetryError,
    t,
  });

  // These pages read from Postgres/Redis instead of the route draft, so they
  // must not sit behind the `routeConfig` gate below.
  const routeConfigIndependent = ROUTE_CONFIG_INDEPENDENT_WORKSPACES.includes(activeWorkspace);

  useEffect(() => {
    const handleOpenSettings = (event: Event) => {
      const detail = (event as CustomEvent<string | null | undefined>).detail;
      setActiveWorkspace("settings");
      if (detail && OPEN_SETTINGS_CATEGORIES.includes(detail as SettingsCategory)) {
        settingsNav?.setCategory(detail as SettingsCategory);
      }
    };
    return listenForTraySettings(handleOpenSettings);
  }, [setActiveWorkspace, settingsNav]);

  return (
    <ConsoleTitlebarProvider>
      <ModelNameProvider document={draftDocumentState.document}>
        <AppShell<ConsoleWorkspaceId>
          productName="Gateway"
          navLabel="Gateway console navigation"
          navItems={workspaceItems}
          utilityItems={utilityItems}
          accountItem={accountItem}
          activeNavId={activeWorkspace}
          onNavigate={setActiveWorkspace}
          railCollapsed={consoleRailCollapsed}
          onToggleRailCollapsed={() => setConsoleRailCollapsed((current) => !current)}
          title={activeWorkspaceLabel}
          headerLeading={
            activeWorkspace === "settings" ? (
              <SettingsHeaderSlot />
            ) : activeWorkspace === "account" ? undefined : (
              <ConsoleTitlebarSlot slot="leading" />
            )
          }
          headerActions={null}
          titlebarActions={
            activeWorkspace === "settings" || activeWorkspace === "account" ? null : (
              <ConsoleTitlebarSlot slot="search" />
            )
          }
          onRefresh={
            activeWorkspace === "settings"
              ? undefined
              : () => {
                  if (activeWorkspace === "operations") {
                    void operations.refresh();
                    return;
                  }
                  if (activeWorkspace === "access") {
                    void access.refresh();
                    return;
                  }
                  if (activeWorkspace === "account") {
                    void accountSession.refreshSession();
                  }
                  void refresh();
                }
          }
          refreshBusy={
            activeWorkspace === "operations"
              ? operations.refreshing
              : activeWorkspace === "access"
                ? access.refreshing
                : busy || (activeWorkspace === "account" && accountSession.busy)
          }
          showLocaleToggle
          shellClassName={`nt-shell--console${consoleRailCollapsed ? " nt-shell--console-rail-collapsed" : ""}`}
          stageClassName="nt-stage--console"
          beforeStage={null}
        >
          {routeConfigIndependent ? (
            <ConsoleIndependentWorkspace
              activeWorkspace={
                activeWorkspace as "operations" | "access" | "settings" | "account"
              }
              operations={operations}
              operationsView={operationsView}
              access={access}
              accountSession={accountSession}
              editorLocked={editorLocked}
              t={t}
            />
          ) : busy && !routeConfig ? (
            // Keep navigation available when route storage is slow or unavailable.
            <Notice>{t("正在加载 Gateway 控制台...", "Loading Gateway console...")}</Notice>
          ) : routeConfig ? (
            <ConsoleRouteWorkspace
              activeWorkspace={activeWorkspace as "accounts" | "groups" | "models"}
              controller={controller}
              poolView={poolView}
              onPoolViewChange={setPoolView}
              groupPoolView={groupPoolView}
              modelPoolView={modelPoolView}
              onModelPoolViewChange={setModelPoolView}
              draftStructureNotice={null}
            />
          ) : null}
        </AppShell>
        <ConsoleGlobalDialogs controller={controller} />
      </ModelNameProvider>
    </ConsoleTitlebarProvider>
  );
}
