import { useEffect, useState } from "react";
import { Button, Field, Input, Select } from "@neuro/ui";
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
  return <section className="n-stack" aria-label={`${name} ${t("账号导入", "account import")}`}>
    <Field label={t("账号名称", "Account name")}>
      <Input autoComplete="off" maxLength={128} value={label} disabled={disabled}
        onChange={(event) => setLabel(event.currentTarget.value)} />
    </Field>
    {hasJson && <Field label={t("录入方式", "Import method")}>
      <Select disabled={disabled} value={method}
        onChange={event => setSelectedMethod(event.currentTarget.value === "json" ? "json" : "browser")}>
        <option value="browser">{systemBrowser ? t("普通浏览器登录并自动导入", "Regular browser sign-in and automatic import") : t("网页登录", "Browser sign-in")}</option>
        <option value="json">{t("网页会话 JSON（高级）", "Web session JSON (advanced)")}</option>
      </Select>
    </Field>}
    {systemBrowser && method === "browser" && <p className="n-muted">{t(
      "将在 Gateway 所在电脑打开普通 Chrome/Edge 的独立录入窗口。只登录本次要导入的账号，进入 Gemini 后关闭该浏览器窗口，Gateway 自动检测并导入；无需获取 JSON 或发送提示词，不读取日常浏览器资料。",
      "A separate regular Chrome/Edge window opens on the Gateway computer. Sign in to only the account you want to import, enter Gemini, then close that browser window. Gateway checks and imports it automatically, without JSON, a prompt, or access to your everyday browser profile.",
    )}</p>}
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
