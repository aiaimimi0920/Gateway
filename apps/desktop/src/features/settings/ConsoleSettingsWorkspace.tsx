import { useEffect, useState } from "react";
import { Notice, TabPanel, TabsRoot } from "@neuro/ui";
import { GeneralAppearanceSettings } from "./GeneralAppearanceSettings";
import { GatewayDiagnosticsSettings } from "./GatewayDiagnosticsSettings";
import { DesktopSettingsEntry } from "./DesktopSettingsEntry";
import {
  settingsCategories,
  SettingsTabs,
  useSettingsNavigation,
  type SettingsCategory,
} from "./SettingsNavigation";
import "./ConsoleSettingsWorkspace.css";
import { JoinedCopyCapsule, SettingRow } from "./SettingsControls";
import { AboutSettings } from "./AboutSettings";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { useGatewayHost } from "../../platform/HostProvider";
import { useManagementSession } from "../../session/useManagementSession";
import { GatewayProxySettings } from "./GatewayProxySettings";
import { GatewayLanSharingSettings } from "./GatewayLanSharingSettings";
import { GatewayBackupSettings } from "./GatewayBackupSettings";

function formatApiEndpoint(raw: string): string {
  if (!raw) return "";
  try {
    return new URL(raw).origin;
  } catch {
    return raw.replace(/\/+$/, "");
  }
}

/** Server content never receives native IPC access; native forms occupy an isolated local child view. */
export function ConsoleSettingsWorkspace() {
  const navigation = useSettingsNavigation();
  const { t } = useUiLocale();
  const host = useGatewayHost();
  const session = useManagementSession();
  const authenticated = session.phase === "authenticated" && Boolean(session.managementToken);
  const [localCategory, setLocalCategory] = useState<SettingsCategory>("appearance");
  const [nativeLocked, setNativeLocked] = useState(false);
  const [managementLocked, setManagementLocked] = useState(false);
  const [proxyLocked, setProxyLocked] = useState(false);
  const [sharingLocked, setSharingLocked] = useState(false);
  const category = navigation?.category ?? localCategory;
  const locked = nativeLocked || managementLocked || proxyLocked || sharingLocked;
  const setLocked = navigation?.setLocked;
  useEffect(() => {
    setLocked?.(locked);
    return () => setLocked?.(false);
  }, [locked, setLocked]);
  useEffect(() => {
    if (!navigation?.target) return;
    const frame = requestAnimationFrame(() => {
      const rawId = navigation.target?.id ?? "";
      const id = window.__GATEWAY_WINDOW_CHROME__
        ? rawId === "startup"
          ? "close"
          : rawId === "auto-update" || rawId === "config-directory"
            ? "version"
            : rawId
        : rawId;
      const row = document.querySelector<HTMLElement>(`[data-setting-id="${id}"]`);
      row?.scrollIntoView?.({ block: "center", behavior: "instant" });
      row?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(frame);
  }, [navigation?.target]);

  const native = !!window.__GATEWAY_WINDOW_CHROME__;
  const suspended = managementLocked || proxyLocked || sharingLocked || !!navigation?.searchOpen;
  const webEndpoint = formatApiEndpoint(host.apiOrigin || window.location.origin);

  const renderCategoryBody = (targetCategory: SettingsCategory) => {
    if (targetCategory === "appearance") {
      return (
        <>
          <div className="nt-settings-card">
            <GeneralAppearanceSettings />
          </div>
          {native ? (
            <div className="nt-settings-card">
              <DesktopSettingsEntry category="desktop" onInteractionChange={setNativeLocked} suspended={suspended} />
            </div>
          ) : null}
        </>
      );
    }
    if (targetCategory === "network") {
      return (
        <>
          <div className="nt-settings-card">
            {native ? (
              <DesktopSettingsEntry category="backend" onInteractionChange={setNativeLocked} suspended={suspended} />
            ) : (
              <SettingRow id="endpoint" label={t("API 接入地址", "API endpoint")}>
                <JoinedCopyCapsule value={webEndpoint} />
              </SettingRow>
            )}
          </div>
          <div className="nt-settings-card">
            <GatewayProxySettings onInteractionChange={setProxyLocked} />
            <GatewayLanSharingSettings onInteractionChange={setSharingLocked} disabled={nativeLocked || proxyLocked} />
          </div>
          {!authenticated ? (
            <Notice tone="info">
              {t("登录后可管理此 Gateway 的代理与局域网共享。", "Sign in to manage this Gateway's proxy and LAN sharing.")}
            </Notice>
          ) : null}
        </>
      );
    }
    if (targetCategory === "diagnostics") {
      return (
        <div className="nt-settings-card">
          <GatewayDiagnosticsSettings onInteractionChange={setManagementLocked} />
        </div>
      );
    }
    if (targetCategory === "backup") {
      return (
        <div className="nt-settings-card">
          <GatewayBackupSettings onInteractionChange={setManagementLocked} />
        </div>
      );
    }
    if (targetCategory === "about") {
      return (
        <div className="nt-settings-card">
          {native ? (
            <DesktopSettingsEntry category="about" onInteractionChange={setNativeLocked} suspended={suspended} />
          ) : (
            <AboutSettings />
          )}
        </div>
      );
    }
    return null;
  };

  const content = (
    <div className="nt-settings-workspace">
      {!navigation && <SettingsTabs category={category} locked={locked} onChange={setLocalCategory} />}
      {settingsCategories.map((item) => (
        <TabPanel
          key={item}
          value={item}
          className={`nt-settings-workspace__content nt-settings-workspace__content--${item}`}
        >
          {item === category ? renderCategoryBody(item) : null}
        </TabPanel>
      ))}
    </div>
  );

  return navigation ? (
    content
  ) : (
    <TabsRoot
      className="nt-settings-navigation-root"
      value={category}
      onValueChange={(next) => {
        if (!locked) setLocalCategory(next as SettingsCategory);
      }}
    >
      {content}
    </TabsRoot>
  );
}
