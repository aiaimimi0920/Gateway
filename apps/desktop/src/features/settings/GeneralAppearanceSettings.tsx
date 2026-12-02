import { Select } from "@neuro/ui";
import { useUiLocale, type UiLocale } from "../../i18n/UiLocaleProvider";
import { useUiTheme, type UiThemeMode } from "../../theme/UiThemeProvider";
import { SettingRow } from "./SettingsControls";
import "./AppearanceSettings.css";

/** Loom-aligned General settings: language and theme dropdowns owned by their providers. */
export function GeneralAppearanceSettings() {
  const { mode, setMode } = useUiTheme();
  const { locale, setLocale, t } = useUiLocale();
  return (
    <>
      <SettingRow id="locale" label={t("语言", "Language")}>
        <Select
          compact
          className="nt-setting-select"
          aria-label={t("语言", "Language")}
          value={locale}
          onChange={(event) => setLocale(event.target.value as UiLocale)}
        >
          <option value="zh-CN">简体中文</option>
          <option value="en-US">English</option>
        </Select>
      </SettingRow>
      <SettingRow id="theme" label={t("主题", "Theme")}>
        <Select
          compact
          className="nt-setting-select"
          aria-label={t("主题", "Theme")}
          value={mode}
          onChange={(event) => setMode(event.target.value as UiThemeMode)}
        >
          <option value="dark">{t("深色", "Dark")}</option>
          <option value="light">{t("浅色", "Light")}</option>
          <option value="system">{t("跟随系统", "Follow system")}</option>
        </Select>
      </SettingRow>
    </>
  );
}
