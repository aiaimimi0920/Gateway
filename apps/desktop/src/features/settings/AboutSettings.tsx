import { version } from "../../../package.json";
import { useEffect, useRef, useState } from "react";
import { Button, Dialog, Notice } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { checkPublicRelease, projectUrl, releasesUrl, type PublicRelease } from "./aboutRelease";

export function AboutSettings() {
  const { t } = useUiLocale();
  const [release, setRelease] = useState<PublicRelease | null>(null);
  const [checked, setChecked] = useState(false);
  const [busy, setBusy] = useState(false);
  const [errorMessage, setErrorMessage] = useState("");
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
    setErrorMessage("");
    try {
      const value = await checkPublicRelease(controller.signal);
      if (!controller.signal.aborted) {
        setRelease(value);
        setChecked(true);
      }
    } catch (error) {
      if (request.current === controller) {
        setErrorMessage(
          error instanceof Error ? error.message : t("检查失败，请重试。", "Check failed. Retry."),
        );
      }
    } finally {
      clearTimeout(timeout);
      if (request.current === controller) {
        request.current = null;
        setBusy(false);
      }
    }
  };

  const formattedCurrent =
    version.startsWith("v") || version.startsWith("V") ? version : `v${version}`;

  return (
    <>
      <div className="nt-setting-row" data-setting-id="version" tabIndex={-1}>
        <div className="nt-about-inline-title">
          <span className="nt-setting-label">{t("当前版本", "Current version")}</span>
          <code className="nt-settings-version-badge">{formattedCurrent}</code>
          {checked ? (
            <span className="nt-setting-pill" data-tone={release ? "warn" : "ok"}>
              <span className="nt-setting-pill__dot" aria-hidden="true" />
              {release
                ? t(`最新正式版本：${release.version}`, `Latest release: ${release.version}`)
                : t("已是最新", "Up to date")}
            </span>
          ) : null}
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

      {errorMessage ? <Notice tone="danger">{errorMessage}</Notice> : null}
      <Dialog
        open={notes}
        onOpenChange={setNotes}
        className="u-modal--440"
        title={t("更新内容", "Release notes")}
      >
        {release?.version ? (
          <div className="u-modal-head-right">
            <code className="nt-settings-version-badge">{release.version}</code>
          </div>
        ) : null}
        <pre className="nt-release-notes">
          {release?.notes || t("此版本未提供更新说明。", "No release notes provided.")}
        </pre>
        <div className="u-modal-footer u-modal-footer--end">
          <Button compact className="u-btn-52" onClick={() => setNotes(false)}>
            {t("关闭", "Close")}
          </Button>
        </div>
      </Dialog>
    </>
  );
}
