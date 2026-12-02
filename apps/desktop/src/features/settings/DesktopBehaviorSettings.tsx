import { Notice, Switch } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import type { useDesktopPreferences } from "./useDesktopPreferences";
import { SettingRow } from "./SettingsControls";

export function DesktopBehaviorSettings({ preferences }: { preferences: ReturnType<typeof useDesktopPreferences> }) {
  const { t } = useUiLocale();
  const { value, pending, failed, update } = preferences;
  return (
    <>
      <SettingRow id="close" label={t("关闭到系统托盘", "Close to system tray")}>
        <Switch
          aria-label={t("关闭到系统托盘", "Close to system tray")}
          checked={value?.closeBehavior === "tray"}
          disabled={!value || pending}
          onChange={(event) => void update({ closeBehavior: event.target.checked ? "tray" : "exit" })}
        />
      </SettingRow>
      <SettingRow id="startup" label={t("开机自动启动", "Launch at startup")}>
        <Switch
          aria-label={t("开机自动启动", "Launch at startup")}
          checked={!!value?.autostart}
          disabled={!value?.autostartSupported || pending}
          onChange={(event) => void update({ autostart: event.target.checked })}
        />
      </SettingRow>
      {failed ? (
        <Notice tone="danger">
          {t("未能确认桌面设置，请检查当前配置后重试。", "Could not confirm desktop settings. Check the current configuration and retry.")}
        </Notice>
      ) : null}
    </>
  );
}
