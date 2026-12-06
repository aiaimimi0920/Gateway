import { Button, Dialog } from "@neuro/ui";
import { Activity } from "lucide-react";
import { createContext, useContext, type ComponentProps } from "react";
import { SiteHealthWorkspace } from "./SiteHealthWorkspace";
import "./ProviderSiteHealthSettings.css";

export type ProviderSettingsTab = "pool" | "health";
export const ProviderSettingsTabContext = createContext<ProviderSettingsTab | null>(null);
export const useProviderSettingsTab = () => useContext(ProviderSettingsTabContext);

/**
 * Inside the unified V2 480px Provider Settings dialog, renders inline when the
 * `站点健康` tab is active (no nested 900px modal). Standalone callers retain the
 * trigger-owned Dialog lifecycle.
 */
export function ProviderSiteHealthSettings(
  props: ComponentProps<typeof SiteHealthWorkspace> & { providerId: string; providerLabel: string },
) {
  const settingsTab = useProviderSettingsTab();
  const { providerLabel, t, ...healthProps } = props;

  if (settingsTab !== null) {
    if (settingsTab !== "health") return null;
    return (
      <div className="nt-provider-site-health__inline">
        <SiteHealthWorkspace {...healthProps} t={t} initiallyOpen />
      </div>
    );
  }

  return (
    <Dialog
      className="nt-provider-site-health u-modal--480"
      closeLabel={t("关闭", "Close")}
      title={t(`${providerLabel} · 站点健康`, `${providerLabel} · Site health`)}
      trigger={
        <Button compact>
          <Activity size={14} aria-hidden="true" />
          {t("站点健康", "Site health")}
        </Button>
      }
    >
      <div className="nt-provider-site-health__body">
        <SiteHealthWorkspace {...healthProps} t={t} initiallyOpen />
      </div>
    </Dialog>
  );
}
