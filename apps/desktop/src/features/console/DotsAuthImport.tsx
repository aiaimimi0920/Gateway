import { Button, Field, Notice, Textarea } from "@neuro/ui";
import { useLayoutEffect, useRef, useState } from "react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { DOTS_AUTH_MAX_BYTES, parseDotsAuthImport, type DotsAuthMaterial } from "./dotsAuthMaterial";

type Props = {
  disabled: boolean;
  hasSecretAccess: boolean;
  resetKey: unknown;
  onRequestSecretAccess(): void;
  onReadingChange?(reading: boolean): void;
  onMaterial(value: DotsAuthMaterial): void;
};

/** User-selected data stays in this transient grant-gated field; no file discovery or refresh. */
export function DotsAuthImport({ disabled, hasSecretAccess, resetKey, onRequestSecretAccess, onReadingChange, onMaterial }: Props) {
  const { t } = useUiLocale();
  const generation = useRef(0);
  const fileInput = useRef<HTMLInputElement | null>(null);
  const [source, setSource] = useState("");
  const [error, setError] = useState("");
  const [loaded, setLoaded] = useState(false);
  const [busy, setBusy] = useState(false);
  // Invalidate at commit, before a pending file-read microtask can use revoked access.
  useLayoutEffect(() => {
    generation.current += 1;
    setSource(""); setError(""); setLoaded(false); setBusy(false);
    return () => { generation.current += 1; onReadingChange?.(false); };
  }, [disabled, hasSecretAccess, resetKey, onReadingChange]);
  const read = (text: string) => {
    try { onMaterial(parseDotsAuthImport(text)); setLoaded(true); setError(""); }
    catch {
      setLoaded(false);
      setError(t("请选择用 ChatGPT 登录 Codex 后的 auth.json，或粘贴含 access_token 的单账号 JSON。仅有 API Key、Refresh Token 或冲突字段的材料无法导入。原凭据未改变。",
        "Choose auth.json from a Codex ChatGPT sign-in, or paste single-account JSON containing access_token. API-key-only, refresh-token-only and conflicting material cannot be imported. Existing credentials were not changed."));
    } finally { setSource(""); }
  };
  if (!hasSecretAccess) {
    return <Button compact disabled={disabled} onClick={onRequestSecretAccess}>
      {t("授权导入 ChatGPT 账号", "Authorize ChatGPT account import")}
    </Button>;
  }
  return <section className="nt-credential-auth-card" aria-label={t("Dots 认证材料导入", "Dots auth import")}>
    <h3>{t("导入已登录的 ChatGPT 账号", "Import a signed-in ChatGPT account")}</h3>
    <div className="nt-actions">
      <Button compact disabled={disabled || busy} loading={busy} onClick={() => fileInput.current?.click()}>
        {t("选择 Codex 认证文件", "Choose Codex auth file")}
      </Button>
    </div>
    <p>{t("用 ChatGPT 登录 Codex 后，文件模式默认在 ", "After signing in to Codex with ChatGPT, file storage defaults to ")}
      <code>%USERPROFILE%\.codex\auth.json</code>
      {t("；自定义 CODEX_HOME 时在该目录下。", "; for a custom CODEX_HOME, look there instead.")}</p>
    <Field label={t("Dots 认证 JSON", "Dots auth JSON")}>
      <Textarea compact rows={3} value={source} disabled={disabled || busy} autoComplete="off" spellCheck={false}
        placeholder={t("已有 OAuth JSON？粘贴即可导入", "Already have OAuth JSON? Paste to import")}
        onPaste={(event) => {
          // Project clipboard content directly instead of inserting secrets into the visible textarea.
          event.preventDefault();
          if (!disabled && !busy) read(event.clipboardData.getData("text/plain"));
        }}
        onChange={(event) => {
          generation.current += 1; setError(""); setLoaded(false);
          const text = event.currentTarget.value;
          if (text.length > DOTS_AUTH_MAX_BYTES || new TextEncoder().encode(text).length > DOTS_AUTH_MAX_BYTES) {
            setSource(""); setError(t("Dots 认证材料不能超过 128 KiB。", "Dots auth material must not exceed 128 KiB."));
          } else setSource(text);
        }} />
    </Field>
    {source.trim() && <div className="nt-actions">
      <Button compact disabled={disabled || busy}
        onClick={() => { if (!disabled && !busy) read(source); }}>{t("提取 Dots 凭据", "Extract Dots credentials")}</Button>
    </div>}
    <p>{t("只导入 Access Token 和可选 Account ID，不保存原始 JSON，不读取或刷新其他应用的凭据。",
      "Only the access token and optional account ID are imported. The original JSON is not saved; other apps' credentials are not read automatically or refreshed.")}</p>
    <input ref={fileInput} hidden aria-label={t("选择 Dots 认证文件", "Select Dots auth file")} type="file"
      accept=".json,application/json" disabled={disabled || busy}
      onChange={async (event) => {
        const file = event.currentTarget.files?.[0]; event.currentTarget.value = "";
        if (!file || disabled || busy || !hasSecretAccess) return;
        const request = ++generation.current;
        setSource(""); setError(""); setLoaded(false);
        if (file.size > DOTS_AUTH_MAX_BYTES) {
          setError(t("Dots 认证材料不能超过 128 KiB。", "Dots auth material must not exceed 128 KiB.")); return;
        }
        setBusy(true);
        onReadingChange?.(true);
        try { const text = await file.text(); if (request === generation.current) read(text); }
        catch {
          if (request === generation.current) setError(t("Dots 认证文件读取失败。原凭据未改变。", "Failed to read Dots auth file. Existing credentials were not changed."));
        } finally {
          if (request === generation.current) { setBusy(false); onReadingChange?.(false); }
        }
      }} />
    {loaded && <Notice tone="success" role="status">{t("已读取凭据。点击保存以添加或更新账号；尚未验证上游。",
      "Credentials imported. Save to add or update the account; upstream access is not verified yet.")}</Notice>}
    {error && <Notice tone="danger">{error}</Notice>}
  </section>;
}
