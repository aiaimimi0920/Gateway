import { Button, NeuroProvider } from "@neuro/ui";
import { invoke } from "@tauri-apps/api/core";
import { Check, ChevronRight, Languages, Monitor, Power, Settings, ToggleLeft, ToggleRight } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import "./TrayMenu.css";

declare global { interface Window { __GATEWAY_TRAY__?: boolean } }

export default function TrayMenu() {
  const [english, setEnglish] = useState(() => localStorage.getItem("gateway-ui-locale") === "en-US");
  const [light, setLight] = useState(false);
  const [languages, setLanguages] = useState(false);
  const [startup, setStartup] = useState<boolean | null>(null);
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const menu = useRef<HTMLDivElement>(null);
  const lang = useRef<HTMLButtonElement>(null);
  const t = (zh: string, en: string) => english ? en : zh;
  const act = (action: string) => void invoke("tray_action", { action }).catch(() => setFailed(true));
  useEffect(() => {
    let generation = 0;
    const refresh = () => {
      const current = ++generation;
      setLanguages(false); setFailed(false); setStartup(null);
      void invoke<[boolean, boolean]>("tray_appearance").then(([en, day]) => {
        if (current === generation) { setEnglish(en); setLight(day); }
      }).catch(() => { if (current === generation) setFailed(true); });
      void invoke<boolean | null>("tray_startup").then(value => {
        if (current === generation) setStartup(value);
      }).catch(() => { if (current === generation) setFailed(true); });
      menu.current?.querySelector("button")?.focus();
    };
    refresh();
    window.addEventListener("focus", refresh);
    return () => { ++generation; window.removeEventListener("focus", refresh); };
  }, []);
  useEffect(() => { if (languages) menu.current?.querySelector<HTMLButtonElement>("[aria-checked=true]")?.focus(); }, [languages]);
  function back() { setLanguages(false); requestAnimationFrame(() => lang.current?.focus()); }
  async function toggleStartup() {
    if (busy || startup === null) return;
    setBusy(true); setFailed(false);
    try { setStartup(await invoke<boolean | null>("tray_startup", { enabled: !startup })); }
    catch { setFailed(true); }
    finally { setBusy(false); }
  }
  return <NeuroProvider mode={light ? "light" : "dark"}>
    <div className="gateway-tray-menu" role="menu" ref={menu} aria-label="Gateway"
      onContextMenu={e => e.preventDefault()} onKeyDown={e => {
        if (e.key === "Escape" || (languages && e.key === "ArrowLeft")) {
          e.preventDefault(); if (languages) back(); else act("dismiss"); return;
        }
        if (e.key === "ArrowRight" && e.target === lang.current) { setLanguages(true); return; }
        const rows = Array.from(e.currentTarget.querySelectorAll<HTMLButtonElement>("button:not(:disabled)"));
        const i = rows.indexOf(document.activeElement as HTMLButtonElement);
        const step = e.key === "ArrowDown" || (e.key === "Tab" && !e.shiftKey) ? 1 :
          e.key === "ArrowUp" || (e.key === "Tab" && e.shiftKey) ? -1 : 0;
        if (step) { e.preventDefault(); rows[(i + step + rows.length) % rows.length]?.focus(); }
      }}>
      {languages ? <>
        <Button compact variant="quiet" role="menuitem" onClick={back}>‹ {t("语言", "Language")}</Button>
        {([["简体中文", "chinese", !english], ["English", "english", english]] as const).map(([label, action, checked]) =>
          <Button compact variant="quiet" role="menuitemradio" key={action} aria-checked={checked} onClick={() => act(action)}>
            {label}{checked && <Check size={15} />}
          </Button>)}
      </> : <>
        <Button compact variant="quiet" role="menuitem" onClick={() => act("open")}><Monitor />{t("打开", "Open")}</Button>
        <Button compact variant="quiet" role="menuitem" ref={lang} aria-haspopup="menu" aria-expanded={false} onClick={() => setLanguages(true)}>
          <Languages />{t("语言", "Language")}<ChevronRight className="tray-end" />
        </Button>
        <Button compact variant="quiet" role="menuitem" onClick={() => act("settings")}><Settings />{t("设置", "Settings")}</Button>
        <Button compact variant="quiet" role="menuitemcheckbox" aria-checked={startup ?? false} disabled={busy || startup === null} onClick={toggleStartup}>
          {startup ? <ToggleRight /> : <ToggleLeft />}{t("自启动", "Autostart")}{startup && <Check className="tray-end" />}
        </Button>
        <Button compact variant="quiet" role="menuitem" onClick={() => act("exit")}><Power />{t("退出", "Exit")}</Button>
      </>}
      {failed && <small role="alert">{t("操作未完成，请重试", "Action failed. Please retry.")}</small>}
    </div>
  </NeuroProvider>;
}
