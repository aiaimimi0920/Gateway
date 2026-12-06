import { useEffect, useState, type ReactNode } from "react";
import { Notice, Panel } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { useGatewayHost } from "../../platform/HostProvider";
import { listenForTraySettings } from "../../platform/trayIntents";
import { useManagementSession } from "../../session/useManagementSession";
import {
  buildConsoleNavigation,
  type ConsoleWorkspaceId,
} from "../console/consoleNavigation";
import { ConsoleSettingsWorkspace } from "../settings/ConsoleSettingsWorkspace";
import {
  SettingsHeaderSlot,
  SettingsNavigationProvider,
  useSettingsNavigation,
  type SettingsCategory,
} from "../settings/SettingsNavigation";
import { AppShell } from "../shell/AppShell";
import { AuthCardHeader, inferAuthConnectionMode } from "./AuthCardChrome";
import { BootstrapPage } from "./BootstrapPage";
import { LoginPage } from "./LoginPage";
import { SessionErrorPage } from "./SessionErrorPage";

const VALID_SETTINGS_CATEGORIES: readonly SettingsCategory[] = [
  "appearance",
  "network",
  "diagnostics",
  "backup",
  "about",
];

export type ConsoleShellBoundaryProps = {
  renderAuthenticated(state: {
    initialWorkspace: ConsoleWorkspaceId;
    initialRailCollapsed: boolean;
  }): ReactNode;
};

function ConsoleShellBoundaryInner({ renderAuthenticated }: ConsoleShellBoundaryProps) {
  const session = useManagementSession();
  const host = useGatewayHost();
  const { t } = useUiLocale();
  const settingsNav = useSettingsNavigation();
  const [unauthWorkspace, setUnauthWorkspace] = useState<ConsoleWorkspaceId>("accounts");
  const [railCollapsed, setRailCollapsed] = useState(false);
  const connectionMode = inferAuthConnectionMode(host.apiOrigin);

  useEffect(() => {
    if (session.phase === "authenticated") return;
    const handleOpenSettings = (event: Event) => {
      const detail = (event as CustomEvent<string | null | undefined>).detail;
      setUnauthWorkspace("settings");
      if (detail && VALID_SETTINGS_CATEGORIES.includes(detail as SettingsCategory)) {
        settingsNav?.setCategory(detail as SettingsCategory);
      }
    };
    return listenForTraySettings(handleOpenSettings);
  }, [session.phase, settingsNav]);

  if (session.phase === "authenticated") {
    return (
      <>
        {renderAuthenticated({
          initialWorkspace: unauthWorkspace,
          initialRailCollapsed: railCollapsed,
        })}
      </>
    );
  }

  const { workspaceItems, utilityItems, accountItem, activeWorkspaceLabel } =
    buildConsoleNavigation(unauthWorkspace, t);

  const openNetworkSettings = () => {
    settingsNav?.setCategory("network");
    setUnauthWorkspace("settings");
  };

  return (
    <AppShell<ConsoleWorkspaceId>
      productName="Gateway"
      navLabel="Gateway console navigation"
      navItems={workspaceItems}
      utilityItems={utilityItems}
      accountItem={accountItem}
      activeNavId={unauthWorkspace}
      onNavigate={setUnauthWorkspace}
      railCollapsed={railCollapsed}
      onToggleRailCollapsed={() => setRailCollapsed((current) => !current)}
      title={activeWorkspaceLabel}
      headerLeading={unauthWorkspace === "settings" ? <SettingsHeaderSlot /> : undefined}
      onRefresh={
        unauthWorkspace === "settings"
          ? undefined
          : () => void session.retryInitialization()
      }
      refreshBusy={session.busy}
      showLocaleToggle
      shellClassName={`nt-shell--console${railCollapsed ? " nt-shell--console-rail-collapsed" : ""}`}
      stageClassName="nt-stage--console"
    >
      {unauthWorkspace === "settings" ? (
        <ConsoleSettingsWorkspace />
      ) : session.phase === "checking" ? (
        <div
          className="auth-page auth-page--embedded auth-page--status"
          aria-labelledby="auth-checking-title"
        >
          <Panel className="auth-panel">
            <AuthCardHeader
              id="auth-checking-title"
              title={t("正在检查状态", "Checking status")}
              embedded
              connectionMode={connectionMode}
              onOpenNetworkSettings={openNetworkSettings}
            />
            <Notice>
              {t("正在检查 Gateway 管理员初始化状态...", "Checking Gateway administrator setup...")}
            </Notice>
          </Panel>
        </div>
      ) : session.phase === "bootstrap-required" ? (
        <BootstrapPage
          embedded
          busy={session.busy}
          error={session.error}
          connectionMode={connectionMode}
          onOpenNetworkSettings={openNetworkSettings}
          onSubmit={session.bootstrap}
        />
      ) : session.phase === "error" ? (
        <SessionErrorPage
          embedded
          busy={session.busy}
          error={session.error}
          connectionMode={connectionMode}
          onRetry={session.retryInitialization}
          onOpenNetworkSettings={openNetworkSettings}
        />
      ) : (
        <LoginPage
          embedded
          busy={session.busy}
          error={session.error}
          connectionMode={connectionMode}
          onOpenNetworkSettings={openNetworkSettings}
          onSubmit={session.login}
        />
      )}
    </AppShell>
  );
}

/**
 * Keeps the unified console AppShell and Settings (including native local/remote
 * connection settings) accessible even before management-token sign-in.
 */
export function ConsoleShellBoundary(props: ConsoleShellBoundaryProps) {
  return (
    <SettingsNavigationProvider>
      <ConsoleShellBoundaryInner {...props} />
    </SettingsNavigationProvider>
  );
}
