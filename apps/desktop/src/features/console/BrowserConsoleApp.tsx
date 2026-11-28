import { useState } from "react";
import { Notice } from "@neuro/ui";
import { ProviderPoolToolbar } from "./ProviderPoolToolbar";
import { DEFAULT_OPERATIONS_LIST_VIEW } from "./operationsListView";
import { AccessKeyHeaderProvider, AccessKeyHeaderSlot } from "./AccessKeyHeader";
import type { ProviderPoolView } from "./providerPoolView";
import { useConsoleController } from "./useConsoleController";
import { SettingsHeaderSlot, SettingsNavigationProvider } from "../settings/SettingsNavigation";
import { ModelNameProvider } from "./ModelDisplayName";
import { buildConsoleRouteFeedback } from "./consoleRouteFeedback";
import {
  buildConsoleNavigation,
  ROUTE_CONFIG_INDEPENDENT_WORKSPACES,
  type ConsoleWorkspaceId,
} from "./consoleNavigation";
import { ConsoleWorkspaceHeaderActions } from "./ConsoleWorkspaceHeaderActions";
import { ConsoleIndependentWorkspace } from "./ConsoleIndependentWorkspace";
import { ConsoleRouteWorkspace } from "./ConsoleRouteWorkspace";
import { ConsoleGlobalDialogs } from "./ConsoleGlobalDialogs";
import { type ConsoleApi } from "../../api/console";
import { AppShell } from "../shell/AppShell";

export type BrowserConsoleAppProps = {
  consoleApi?: ConsoleApi;
};

export function BrowserConsoleApp(props: BrowserConsoleAppProps) {
  return (
    <SettingsNavigationProvider>
      <BrowserConsoleContent {...props} />
    </SettingsNavigationProvider>
  );
}

function BrowserConsoleContent({ consoleApi }: BrowserConsoleAppProps) {
  const controller = useConsoleController(consoleApi);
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
    draftDirty,
    draftDocumentState,
    editorLocked,
    error,
    modelPoolDialogProviderOptions,
    mutationSupported,
    openAddCredentialDialog,
    openAddModelDialog,
    operations,
    refresh,
    routeConfig,
    setActiveWorkspace,
    setConsoleRailCollapsed,
    setProviderCatalogDialogOpen,
    t,
  } = controller;

  const { workspaceItems, utilityItems, activeWorkspaceLabel } = buildConsoleNavigation(
    activeWorkspace,
    t,
  );
  const { activeDiagnosticsFeedback, accountSummaryFeedback, draftStructureNotice } =
    buildConsoleRouteFeedback({
      activeRouteDiagnostics,
      accountGroupSummaryError,
      draftDocumentState,
      t,
    });

  // These pages read from Postgres/Redis instead of the route draft, so they
  // must not sit behind the `routeConfig` gate below.
  const routeConfigIndependent = ROUTE_CONFIG_INDEPENDENT_WORKSPACES.includes(activeWorkspace);
  const workspaceHeaderActions =
    activeWorkspace === "accounts" || activeWorkspace === "groups" || activeWorkspace === "models" ? (
      <ConsoleWorkspaceHeaderActions
        activeWorkspace={activeWorkspace}
        actionBusy={actionBusy}
        autosavePending={autosavePending}
        draftDirty={draftDirty}
        editorLocked={editorLocked}
        accountLedgerProviderOptions={accountLedgerProviderOptions}
        modelPoolDialogProviderOptions={modelPoolDialogProviderOptions}
        setProviderCatalogDialogOpen={setProviderCatalogDialogOpen}
        openAddCredentialDialog={openAddCredentialDialog}
        addAccountGroupRow={addAccountGroupRow}
        openAddModelDialog={openAddModelDialog}
        t={t}
      />
    ) : activeWorkspace === "access" ? (
      <AccessKeyHeaderSlot slot="actions" />
    ) : null;

  return (
    <AccessKeyHeaderProvider>
      <ModelNameProvider document={draftDocumentState.document}>
        <AppShell<ConsoleWorkspaceId>
          productName="Gateway"
          navLabel="Gateway console navigation"
          navItems={workspaceItems}
          utilityItems={utilityItems}
          activeNavId={activeWorkspace}
          onNavigate={setActiveWorkspace}
          railCollapsed={consoleRailCollapsed}
          onToggleRailCollapsed={() => setConsoleRailCollapsed((current) => !current)}
          title={activeWorkspaceLabel}
          headerLeading={
            activeWorkspace === "groups" ? (
              <ProviderPoolToolbar
                scope="groups"
                value={groupPoolView}
                onChange={setGroupPoolView}
                t={t}
              />
            ) : activeWorkspace === "models" ? (
              <ProviderPoolToolbar
                scope="models"
                value={modelPoolView}
                onChange={setModelPoolView}
                t={t}
              />
            ) : activeWorkspace === "operations" ? null : activeWorkspace === "access" ? (
              <AccessKeyHeaderSlot slot="leading" />
            ) : activeWorkspace === "settings" ? (
              <SettingsHeaderSlot />
            ) : undefined
          }
          headerActions={activeWorkspace === "accounts" ? null : workspaceHeaderActions}
          onRefresh={() => void refresh()}
          refreshBusy={busy}
          showLocaleToggle
          shellClassName={`nt-shell--console${consoleRailCollapsed ? " nt-shell--console-rail-collapsed" : ""}`}
          stageClassName="nt-stage--console"
          beforeStage={
            <>
              {activeWorkspace === "accounts" && (
                <div className="nt-credential-pool-header">
                  <ProviderPoolToolbar value={poolView} onChange={setPoolView} t={t} />
                  {workspaceHeaderActions}
                </div>
              )}
              {error ? (
                <Notice tone="danger" className="nt-shell-feedback">
                  <span>{error}</span>
                </Notice>
              ) : null}
            </>
          }
        >
          {routeConfigIndependent ? (
            <ConsoleIndependentWorkspace
              activeWorkspace={activeWorkspace as "operations" | "access" | "settings"}
              operations={operations}
              operationsView={operationsView}
              access={access}
              editorLocked={editorLocked}
              t={t}
            />
          ) : busy && !routeConfig ? (
            // Keep navigation available when route storage is slow or unavailable.
            <Notice>{t("正在加载 Gateway 控制台...", "Loading Gateway console...")}</Notice>
          ) : routeConfig ? (
            <>
              {activeDiagnosticsFeedback}
              {accountSummaryFeedback}
              <section className="nt-workspace-ops">
                {!mutationSupported ? (
                  <Notice tone="warning" className="nt-diagnostics-report">
                    <strong>{t("当前实例是只读模式", "This instance is read only")}</strong>
                    <ul>
                      <li>
                        {t(
                          "route-config runtime 没有启用写入支持，浏览器控制台暂时只能查看。",
                          "Route-config mutation support is disabled, so this browser console is currently view-only.",
                        )}
                      </li>
                    </ul>
                  </Notice>
                ) : null}
              </section>
              <ConsoleRouteWorkspace
                activeWorkspace={activeWorkspace as "accounts" | "groups" | "models"}
                controller={controller}
                poolView={poolView}
                groupPoolView={groupPoolView}
                modelPoolView={modelPoolView}
                draftStructureNotice={draftStructureNotice}
              />
            </>
          ) : null}
        </AppShell>
        <ConsoleGlobalDialogs controller={controller} />
      </ModelNameProvider>
    </AccessKeyHeaderProvider>
  );
}
