import { useEffect, useState } from "react";
import { Button, Field, Input } from "@neuro/ui";
import type { ConsoleGeminiAuthFamily } from "../../api/contracts";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { GoogleWebJsonField } from "./GoogleWebJsonField";

/** Match the persisted preset, not the user-editable provider ID or brand label. */
export function googleWebAuthFamily(preset: unknown): ConsoleGeminiAuthFamily | null {
  if (preset === "aistudio-web-reverse") return "aistudio-web";
  if (preset === "flow-web") return "flow-web";
  if (preset === "stitch-web") return "stitch-web";
  if (["gemini-canvas", "gemini-canvas-browser-relay", "gemini-canvas-program-relay"].includes(String(preset))) return "gemini-canvas";
  if (preset === "gemini-canvas-chat") return "gemini-canvas-chat";
  if (preset === "gemini-web-chat" || preset === "gemini-web-chat-modular") return "gemini-web";
  return null;
}

type Props = {
  preset: unknown;
  providerId: string;
  disabled: boolean;
  onStart: (family: ConsoleGeminiAuthFamily, providerId: string, accountLabel?: string) => void;
  onImportJson?: (family: ConsoleGeminiAuthFamily, providerId: string, accountLabel: string | undefined, source: string) => void;
  hasSecretAccess?: boolean;
  onRequestSecretAccess?: () => void;
};

export function GoogleWebAccountImport({ preset, providerId, disabled, onStart, onImportJson, hasSecretAccess, onRequestSecretAccess }: Props) {
  const { t } = useUiLocale();
  const [label, setLabel] = useState("");
  const [selectedMethod, setSelectedMethod] = useState<"browser" | "json" | null>(null);
  useEffect(() => { setLabel(""); setSelectedMethod(null); }, [providerId, preset]);
  const family = googleWebAuthFamily(preset);
  if (!family) return null;
  const hasJson = !!onImportJson && family !== "gemini-canvas-chat";
  const systemBrowser = family === "gemini-web" || family === "gemini-canvas";
  const method = hasJson ? selectedMethod ?? "browser" : "browser";
  const name = family === "stitch-web" ? "Google Stitch" : family === "flow-web" ? "Google Flow" : family === "aistudio-web" ? "AI Studio" : family.startsWith("gemini-canvas") ? "Gemini Canvas" : "Gemini Web";
  return <section className="n-stack nt-google-web-import" aria-label={`${name} ${t("账号导入", "account import")}`}>
    <Field label={t("账号名称", "Account name")}>
      <Input compact autoComplete="off" maxLength={128} value={label} disabled={disabled}
        onChange={(event) => setLabel(event.currentTarget.value)} />
    </Field>
    {hasJson && <div className="nt-credential-inline-bar">
      <span className="nt-credential-inline-bar__prefix">{t("录入方式", "Import method")}</span>
      <div className="nt-credential-auth-mode-bar" role="group" aria-label={t("录入方式切换", "Import method options")}>
        <button type="button" disabled={disabled} aria-pressed={method === "browser"} onClick={() => setSelectedMethod("browser")}>
          {t("浏览器登录", "Browser")}
        </button>
        <button type="button" disabled={disabled} aria-pressed={method === "json"} onClick={() => setSelectedMethod("json")}>
          {t("会话 JSON", "Session JSON")}
        </button>
        <select className="nt-visually-hidden" tabIndex={-1} aria-label={t("录入方式", "Import method")}
          value={method} disabled={disabled}
          onChange={event => setSelectedMethod(event.currentTarget.value === "json" ? "json" : "browser")}>
          <option value="browser">{t("浏览器登录", "Browser")}</option>
          <option value="json">{t("会话 JSON", "Session JSON")}</option>
        </select>
      </div>
    </div>}
    {method === "json" && onImportJson ? hasSecretAccess
      ? <GoogleWebJsonField key={`${providerId}:${family}`} provider={family} disabled={disabled}
        onImport={source => onImportJson(family, providerId, label.trim() || undefined, source)} />
      : <Button variant="primary" disabled={disabled} onClick={onRequestSecretAccess}>{t("确认敏感信息访问权限", "Confirm secret access")}</Button>
      : systemBrowser && !hasSecretAccess && onRequestSecretAccess
        ? <Button variant="primary" disabled={disabled} onClick={onRequestSecretAccess}>{t("确认敏感信息访问权限", "Confirm secret access")}</Button>
      : <Button variant="primary" wrap disabled={disabled}
        onClick={() => onStart(family, providerId, label.trim() || undefined)}>
        {`${name} ${t("网页登录并导入", "sign in and import")}`}
      </Button>}
  </section>;
}
