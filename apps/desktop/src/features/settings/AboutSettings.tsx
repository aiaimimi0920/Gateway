import { version } from "../../../package.json";
import { useEffect, useRef, useState } from "react";
import { Button, Dialog, Notice } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { checkPublicRelease, projectUrl, releasesUrl, type PublicRelease } from "./aboutRelease";

export function AboutSettings() {
  const { t } = useUiLocale();
  const [release, setRelease] = useState<PublicRelease | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [notes, setNotes] = useState(false);
  const request = useRef<AbortController | null>(null);

  useEffect(
    () => () => {
      request.current?.abort();
      request.current = null;
    },
    [],
  );

  const check = async () => {
    if (request.current) return;
    const controller = new AbortController();
    request.current = controller;
    const timeout = setTimeout(() => controller.abort(), 20_000);
    setBusy(true);
    setMessage("");
    try {
      const value = await checkPublicRelease(controller.signal);
      if (!controller.signal.aborted) {
        setRelease(value);
        setMessage(
          value
            ? t(`最新正式版本：${value.version}`, `Latest release: ${value.version}`)
            : t("尚无正式发布版本。", "No stable release is available."),
        );
      }
    } catch (error) {
      if (request.current === controller) {
        setMessage(error instanceof Error ? error.message : t("检查失败，请重试。", "Check failed. Retry."));
      }
    } finally {
      clearTimeout(timeout);
      if (request.current === controller) {
        request.current = null;
        setBusy(false);
      }
    }
  };

  return (
    <>
      <div className="nt-setting-row" data-setting-id="version" tabIndex={-1}>
        <div className="nt-about-inline-title">
          <span className="nt-setting-label">{t("当前版本", "Current version")}</span>
          <code className="nt-settings-version-badge">{version.startsWith("v") || version.startsWith("V") ? version : `v${version}`}</code>
        </div>
        <div className="nt-setting-control">
          {release ? (
            <Button compact onClick={() => setNotes(true)}>
              {t("更新说明", "Release notes")}
            </Button>
          ) : null}
          <Button compact disabled={busy} onClick={() => void check()}>
            {busy ? t("检查中…", "Checking…") : t("检查更新", "Check for updates")}
          </Button>
        </div>
      </div>

      <div className="nt-setting-row" data-setting-id="website" tabIndex={-1}>
        <span className="nt-setting-label">{t("开源与支持", "Open source & support")}</span>
        <div className="nt-about-links">
          <a href={projectUrl} target="_blank" rel="noreferrer noopener">
            GitHub ↗
          </a>
          <a href={releasesUrl} target="_blank" rel="noreferrer noopener">
            {t("更新日志", "Releases")} ↗
          </a>
          <a href={`${projectUrl}/issues`} target="_blank" rel="noreferrer noopener">
            {t("问题反馈", "Issues")} ↗
          </a>
          <a href={`${projectUrl}/blob/main/LICENSE`} target="_blank" rel="noreferrer noopener">
            MIT License
          </a>
        </div>
      </div>

      {message ? <Notice>{message}</Notice> : null}
      <Dialog open={notes} onOpenChange={setNotes} title={t("更新内容", "Release notes")}>
        <pre style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
          {release?.notes || t("此版本未提供更新说明。", "No release notes provided.")}
        </pre>
      </Dialog>
    </>
  );
}
