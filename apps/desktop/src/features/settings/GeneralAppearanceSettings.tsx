import { SegmentedControl } from "@neuro/ui";
import { useUiLocale, type UiLocale } from "../../i18n/UiLocaleProvider";
import { useUiTheme, type UiThemeMode } from "../../theme/UiThemeProvider";
import { SettingRow } from "./SettingsControls";
import "./AppearanceSettings.css";

/** V2 General settings: segmented language and theme controls owned by their providers. */
export function GeneralAppearanceSettings() {
  const { mode, setMode } = useUiTheme();
  const { locale, setLocale, t } = useUiLocale();
  return (
    <>
      <SettingRow id="locale" label={t("语言", "Language")}>
        <SegmentedControl
          hideLabel
          name="settings-locale"
          label={t("语言", "Language")}
          value={locale}
          options={[
            { value: "zh-CN", label: "简体中文" },
            { value: "en-US", label: "English" },
          ]}
          onValueChange={(next) => setLocale(next as UiLocale)}
        />
      </SettingRow>
      <SettingRow id="theme" label={t("主题", "Theme")}>
        <SegmentedControl
          hideLabel
          name="settings-theme"
          label={t("主题", "Theme")}
          value={mode}
          options={[
            { value: "dark", label: t("深色", "Dark") },
            { value: "light", label: t("浅色", "Light") },
            { value: "system", label: t("跟随系统", "Follow system") },
          ]}
          onValueChange={(next) => setMode(next as UiThemeMode)}
        />
      </SettingRow>
    </>
  );
}
