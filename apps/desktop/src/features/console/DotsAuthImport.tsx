import { Button, Notice } from "@neuro/ui";
import { useId, useLayoutEffect, useRef, useState } from "react";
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
  const inputId = useId();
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
      setError(t("Dots 认证材料无效。原凭据未改变。", "Invalid Dots auth material. Existing credentials were not changed."));
    } finally { setSource(""); }
  };
  if (!hasSecretAccess) {
    return <Button compact disabled={disabled} onClick={onRequestSecretAccess}>
      {t("授权导入 ChatGPT 账号", "Authorize ChatGPT account import")}
    </Button>;
  }
  return <section className="nt-dots-import" aria-label={t("Dots 认证材料导入", "Dots auth import")}>
    <div className="nt-dots-import-capsule">
      <label htmlFor={inputId} className="nt-dots-import-capsule__prefix">{t("认证 JSON", "Auth JSON")}</label>
      <input id={inputId} aria-label={t("Dots 认证 JSON", "Dots auth JSON")} className="nt-dots-import-capsule__input"
        type="text" value={source} disabled={disabled || busy} autoComplete="off" spellCheck={false}
        placeholder={t("粘贴 auth.json", "Paste auth.json")}
        onKeyDown={(event) => {
          // A single-line input must not implicitly submit the surrounding account form.
          if (event.key !== "Enter" || event.nativeEvent.isComposing) return;
          event.preventDefault();
          if (!disabled && !busy && source.trim()) read(source);
        }}
        onPaste={(event) => {
          // Project clipboard content directly without inserting secrets into the input.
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
      {source.trim() && <Button compact className="nt-dots-import-capsule__btn" disabled={disabled || busy}
        onClick={() => { if (!disabled && !busy) read(source); }}>
        {t("提取 Dots 凭据", "Extract Dots credentials")}
      </Button>}
      <Button compact className="nt-dots-import-capsule__btn" disabled={disabled || busy} loading={busy}
        onClick={() => fileInput.current?.click()}>
        {t("选择文件", "Choose file")}
      </Button>
    </div>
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
    {loaded && <Notice tone="success" role="status">{t("已提取凭据（尚未验证上游）",
      "Credentials extracted (upstream access is not verified yet)")}</Notice>}
    {error && <Notice tone="danger">{error}</Notice>}
  </section>;
}
