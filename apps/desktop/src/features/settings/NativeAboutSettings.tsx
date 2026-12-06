import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { Button, Dialog, Notice, Switch } from "@neuro/ui";
import { z } from "zod";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { pollWhileVisible } from "../../utils/documentVisibility";
import { JoinedCopyCapsule, SettingRow } from "./SettingsControls";
import { projectUrl, releasesUrl } from "./aboutRelease";

const preferencesSchema = z.object({
  showButton: z.boolean(),
  automatic: z.boolean(),
  intervalHours: z.union([z.literal(1), z.literal(6), z.literal(24)]),
  channel: z.enum(["stable", "all"]),
  autoDownload: z.boolean(),
  autoRestart: z.boolean(),
  downloadSource: z.string(),
});
const statusSchema = z.object({
  preferences: preferencesSchema,
  currentVersion: z.string(),
  canInstall: z.boolean(),
  configDirectory: z.string(),
  busy: z.boolean(),
  release: z
    .object({
      version: z.string(),
      notes: z.string(),
      page: z.string(),
      asset: z.string(),
      checksum: z.string(),
    })
    .nullable(),
  downloaded: z.boolean(),
  lastChecked: z.number(),
  error: z.string().nullable(),
});
type Preferences = z.infer<typeof preferencesSchema>;
type Status = z.infer<typeof statusSchema>;

/** Runs exclusively in packaged local content. Streamlined to 4 crisp Loom-style rows. */
export function NativeAboutSettings({ onInteractionChange }: { onInteractionChange?: (busy: boolean) => void }) {
  const { t } = useUiLocale();
  const [status, setStatus] = useState<Status | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const [dialog, setDialog] = useState<"" | "notes" | "install">("");
  const alive = useRef(false);
  const running = useRef(false);

  const call = async (action: string, preferences?: Preferences) =>
    statusSchema.parse(await invoke("gateway_about_action", { action, preferences: preferences ?? null }));

  useEffect(() => {
    alive.current = true;
    let reading = false;
    const poll = async () => {
      if (reading || running.current) return;
      reading = true;
      try {
        const value = await call("status");
        if (alive.current) setStatus(value);
      } catch (err) {
        if (alive.current) setError(String(err));
      } finally {
        reading = false;
      }
    };
    const stop = pollWhileVisible(() => void poll(), 4000);
    return () => {
      alive.current = false;
      stop();
    };
  }, []);

  useEffect(() => {
    onInteractionChange?.(!!dialog);
    return () => onInteractionChange?.(false);
  }, [dialog, onInteractionChange]);

  const run = async (action: string, preferences?: Preferences) => {
    if (running.current) return;
    running.current = true;
    setPending(true);
    setError("");
    try {
      const value = await call(action, preferences);
      if (alive.current) {
        setStatus(value);
        setDialog("");
      }
    } catch (err) {
      if (alive.current) setError(String(err));
    } finally {
      running.current = false;
      if (alive.current) setPending(false);
    }
  };

  const prefs = status?.preferences;
  const busy = pending || status?.busy || !prefs;
  const save = (patch: Partial<Preferences>) => {
    if (prefs) void run("save", { ...prefs, ...patch });
  };

  return (
    <>
      <div className="nt-setting-row" data-setting-id="version" tabIndex={-1}>
        <div className="nt-about-inline-title">
          <span className="nt-setting-label">{t("当前版本", "Current version")}</span>
          <code className="nt-settings-version-badge">{status?.currentVersion ?? "—"}</code>
          {status?.release ? (
            <span className="nt-setting-pill" data-tone="warn">
              <span className="nt-setting-pill__dot" aria-hidden="true" />
              {t(`可更新 ${status.release.version}`, `Update ${status.release.version}`)}
            </span>
          ) : status?.lastChecked && !status.error ? (
            <span className="nt-setting-pill" data-tone="ok">
              <span className="nt-setting-pill__dot" aria-hidden="true" />
              {t("已是最新", "Up to date")}
            </span>
          ) : null}
        </div>
        <div className="nt-setting-control">
          {status?.release ? (
            <Button compact onClick={() => setDialog("notes")}>
              {t("更新说明", "Release notes")}
            </Button>
          ) : null}
          <Button compact disabled={busy} onClick={() => void run("check")}>
            {t("检查更新", "Check for updates")}
          </Button>
          {status?.release && !status.downloaded ? (
            <Button compact variant="primary" className="u-btn-52" disabled={busy} onClick={() => void run("download")}>
              {t("更新", "Update")}
            </Button>
          ) : null}
          {status?.downloaded ? (
            <Button
              compact
              variant="primary"
              className="u-btn-52"
              disabled={busy || !status.canInstall}
              onClick={() => setDialog("install")}
            >
              {t("更新", "Update")}
            </Button>
          ) : null}
        </div>
      </div>

      <SettingRow id="auto-update" label={t("自动检查更新", "Automatic update checks")}>
        <Switch
          aria-label={t("自动检查更新", "Automatic update checks")}
          checked={!!prefs?.automatic}
          disabled={busy}
          onChange={(event) =>
            save(
              event.target.checked
                ? { automatic: true }
                : { automatic: false, autoDownload: false, autoRestart: false },
            )
          }
        />
      </SettingRow>

      <SettingRow id="config-directory" label={t("数据配置目录", "Data directory")}>
        <JoinedCopyCapsule value={status?.configDirectory ?? ""} disabled={busy} />
        <Button compact disabled={busy} onClick={() => void run("openDirectory")}>
          {t("打开目录", "Open folder")}
        </Button>
      </SettingRow>

      <div className="nt-setting-row" data-setting-id="website" tabIndex={-1}>
        <span className="nt-setting-label">{t("开源与支持", "Open source & support")}</span>
        <div className="nt-about-links">
          <a
            href={projectUrl}
            onClick={(event) => {
              event.preventDefault();
              void run("openProject");
            }}
          >
            GitHub ↗
          </a>
          <a
            href={releasesUrl}
            onClick={(event) => {
              event.preventDefault();
              void run("openReleases");
            }}
          >
            {t("更新日志", "Releases")} ↗
          </a>
          <a
            href={`${projectUrl}/issues`}
            onClick={(event) => {
              event.preventDefault();
              void run("openCommunity");
            }}
          >
            {t("问题反馈", "Issues")} ↗
          </a>
          <a
            href={`${projectUrl}/blob/main/LICENSE`}
            onClick={(event) => {
              event.preventDefault();
              void run("openLicense");
            }}
          >
            MIT License
          </a>
        </div>
      </div>

      {error || status?.error ? (
        <Notice tone="danger">
          {error || status?.error}
          <Button compact disabled={pending} onClick={() => void run("status")}>
            {t("重试", "Retry")}
          </Button>
        </Notice>
      ) : null}

      <Dialog
        open={!!dialog}
        busy={pending}
        className={dialog === "install" ? "u-modal--360" : "u-modal--440"}
        onOpenChange={(open) => {
          if (!open) setDialog("");
        }}
        title={dialog === "install" ? t("重启并更新", "Restart and update") : t("更新内容", "Release notes")}
      >
        {status?.release?.version ? (
          <div className="u-modal-head-right">
            <code className="nt-settings-version-badge">{status.release.version}</code>
          </div>
        ) : null}
        {dialog === "install" ? (
          <>
            <div className="u-confirm-strip u-confirm-strip--warn">
              <span>
                {t(
                  "重启桌面端并更新本机后端（保留数据，远程服务器不受影响）。",
                  "Restart desktop and update local backend (data kept; remote servers unaffected).",
                )}
              </span>
            </div>
            {error ? <Notice tone="danger">{error}</Notice> : null}
            <div className="u-modal-footer u-modal-footer--end">
              <Button compact className="u-btn-52" disabled={pending} onClick={() => setDialog("")}>
                {t("取消", "Cancel")}
              </Button>
              <Button compact variant="primary" className="u-btn-52" disabled={pending} onClick={() => void run("install")}>
                {t("更新", "Update")}
              </Button>
            </div>
          </>
        ) : (
          <>
            <pre className="nt-release-notes">
              {status?.release?.notes || t("此版本未提供更新说明。", "No release notes provided.")}
            </pre>
            {error ? <Notice tone="danger">{error}</Notice> : null}
            <div className="u-modal-footer u-modal-footer--end">
              <Button compact className="u-btn-52" onClick={() => setDialog("")}>
                {t("关闭", "Close")}
              </Button>
            </div>
          </>
        )}
      </Dialog>
    </>
  );
}
