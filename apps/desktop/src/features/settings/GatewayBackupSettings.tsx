import { useEffect, useMemo, useRef, useState } from "react";
import { Button, Notice } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { useGatewayHost } from "../../platform/HostProvider";
import { useManagementSession } from "../../session/useManagementSession";
import { emptyDestination } from "./BackupDestinationForm";
import {
  GatewayBackupDialogs,
  type BackupDialogMode,
} from "./GatewayBackupDialogs";
import {
  gatewayBackupApi,
  readBackupFile,
  saveBackupFile,
  validateBackupDestination,
  type BackupDestination,
  type BackupPreview,
} from "./gatewayBackupApi";
import { SettingRow } from "./SettingsControls";

function destinationName(kind: BackupDestination["kind"]): string {
  if (kind === "webdav") return "WebDAV";
  if (kind === "s3") return "S3";
  return "GitHub";
}

/** All data operations belong to the selected backend; browser storage never holds backup passwords. */
export function GatewayBackupSettings({
  onInteractionChange,
}: {
  onInteractionChange?: (locked: boolean) => void;
}) {
  const { t } = useUiLocale();
  const host = useGatewayHost();
  const session = useManagementSession();
  const api = useMemo(() => gatewayBackupApi(host), [host]);
  const [destination, setDestination] = useState<BackupDestination | null>(null);
  const [draft, setDraft] = useState(emptyDestination("webdav"));
  const [mode, setMode] = useState<BackupDialogMode>("");
  const [password, setPassword] = useState("");
  const [repeat, setRepeat] = useState("");
  const [content, setContent] = useState("");
  const [preview, setPreview] = useState<BackupPreview | null>(null);
  const [revision, setRevision] = useState("");
  const [remoteRevision, setRemoteRevision] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [ready, setReady] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [testNotice, setTestNotice] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const request = useRef<AbortController | null>(null);
  const epoch = useRef(0);
  const token = session.managementToken;
  const grant = session.secretGrant?.grant;

  useEffect(() => {
    onInteractionChange?.(busy || !!mode);
  }, [busy, mode, onInteractionChange]);
  useEffect(() => () => onInteractionChange?.(false), [onInteractionChange]);

  useEffect(() => {
    const version = ++epoch.current;
    const controller = new AbortController();
    request.current = controller;
    setReady(false);
    setBusy(false);
    setMode("");
    setPassword("");
    setRepeat("");
    setContent("");
    setPreview(null);
    setRemoteRevision(null);
    setDestination(null);
    setPending(false);
    setError("");
    setNotice("");
    setTestNotice("");
    setDraft(emptyDestination("webdav"));
    if (token && grant) {
      void api({ action: "status" }, token, grant, controller.signal)
        .then((value) => {
          if (version !== epoch.current) return;
          setDestination(value.destination ?? null);
          setDraft(value.destination ?? emptyDestination("webdav"));
          setPending(value.pending === true);
          setRevision(value.revision ?? "");
          setReady(true);
        })
        .catch((err) => {
          if (version === epoch.current && !controller.signal.aborted) {
            setError(
              `无法读取备份设置：${err instanceof Error ? err.message : "请确认网关后端已更新且管理权限有效。"}`,
            );
          }
        })
        .finally(() => {
          if (version === epoch.current) request.current = null;
        });
    } else {
      request.current = null;
    }
    return () => {
      epoch.current++;
      controller.abort();
      request.current?.abort();
    };
  }, [api, token, grant]);

  const close = () => {
    if (!busy) {
      setMode("");
      setPassword("");
      setRepeat("");
      setContent("");
      setPreview(null);
      setError("");
      setTestNotice("");
      setDraft(destination ?? emptyDestination("webdav"));
    }
  };

  const run = async (
    action: Record<string, unknown>,
    accept: (value: Awaited<ReturnType<typeof api>>) => void,
  ) => {
    if (!token || !grant || request.current) return;
    const version = epoch.current;
    const controller = new AbortController();
    request.current = controller;
    setBusy(true);
    setError("");
    setNotice("");
    setTestNotice("");
    try {
      const value = await api(action, token, grant, controller.signal);
      if (version === epoch.current) accept(value);
    } catch (err) {
      if (version === epoch.current) {
        setError(
          `操作未完成：${err instanceof Error ? err.message : "请检查设置后重试。"}`,
        );
      }
    } finally {
      if (version === epoch.current) {
        request.current = null;
        setBusy(false);
      }
    }
  };

  const disabled = !ready || busy || pending;
  const finish = (message: string) => {
    setMode("");
    setPassword("");
    setRepeat("");
    setContent("");
    setPreview(null);
    setNotice(message);
  };

  const chooseFile = async (file?: File) => {
    if (!file) return;
    const version = epoch.current;
    try {
      const data = await readBackupFile(file);
      if (version === epoch.current) {
        setContent(data);
        setPreview(null);
        setPassword("");
        setMode("import");
        setError("");
      }
    } catch (err) {
      if (version === epoch.current) {
        setError(err instanceof Error ? err.message : "无法读取备份文件。");
      }
    }
  };

  const syncBadge = (
    <span className="nt-setting-pill" data-tone={destination ? "ok" : undefined}>
      {destination ? (
        <>
          <span className="nt-setting-pill__dot" aria-hidden="true" />
          {destinationName(destination.kind)}
        </>
      ) : (
        t("未配置", "Not configured")
      )}
    </span>
  );

  return (
    <>
      <SettingRow id="backup-export" label={t("本地加密备份", "Local encrypted backup")}>
        <Button
          compact
          className="u-btn-52"
          disabled={disabled}
          onClick={() => {
            setMode("export");
            setPassword("");
            setRepeat("");
          }}
        >
          {t("导出", "Export")}
        </Button>
        <Button
          compact
          className="u-btn-52"
          disabled={disabled}
          onClick={() => input.current?.click()}
        >
          {t("恢复", "Restore")}
        </Button>
        <input
          ref={input}
          hidden
          type="file"
          aria-label={t("选择加密备份", "Choose encrypted backup")}
          accept=".ngbk"
          onChange={(event) => {
            void chooseFile(event.target.files?.[0]);
            event.target.value = "";
          }}
        />
      </SettingRow>

      <SettingRow id="sync" label={t("云端同步", "Cloud sync")} badge={syncBadge}>
        {destination ? (
          <>
            <Button
              compact
              className="u-btn-52"
              disabled={disabled}
              onClick={() => {
                setMode("upload");
                setPassword("");
                setRepeat("");
              }}
            >
              {t("上传", "Upload")}
            </Button>
            <Button
              compact
              className="u-btn-52"
              disabled={disabled}
              onClick={() =>
                void run({ action: "download" }, (value) => {
                  if (!value.content || !value.remoteRevision) {
                    throw new Error("远端未返回完整备份。");
                  }
                  setContent(value.content);
                  setRemoteRevision(value.remoteRevision);
                  setPreview(null);
                  setPassword("");
                  setMode("import");
                })
              }
            >
              {t("下载", "Download")}
            </Button>
          </>
        ) : null}
        <Button
          compact
          className="u-btn-52"
          disabled={disabled}
          onClick={() => {
            setDraft(destination ?? emptyDestination("webdav"));
            setError("");
            setTestNotice("");
            setMode("settings");
          }}
        >
          {t("配置", "Configure")}
        </Button>
      </SettingRow>

      {pending ? (
        <Notice>
          恢复已准备好。请完全退出使用此数据目录的 Gateway 桌面端和后端，再重新启动。
          <Button
            compact
            disabled={busy}
            onClick={() =>
              void run({ action: "cancelRestore" }, (value) => {
                if (value.pending !== false) throw new Error("取消状态未确认。");
                setPending(false);
                finish("已取消待恢复任务，当前数据未改变。");
              })
            }
          >
            取消待恢复
          </Button>
        </Notice>
      ) : null}
      {!token ? (
        <Notice tone="info">
          {t(
            "登录后可管理此 Gateway 的加密备份与云端同步。",
            "Sign in to manage this Gateway's encrypted backups and cloud sync.",
          )}
        </Notice>
      ) : !grant ? (
        <Notice>正在获取敏感操作权限，请稍候。</Notice>
      ) : null}
      {notice ? <Notice>{notice}</Notice> : null}
      {error && !mode ? <Notice tone="danger">{error}</Notice> : null}

      <GatewayBackupDialogs
        mode={mode}
        busy={busy}
        error={error}
        testNotice={testNotice}
        destination={destination}
        draft={draft}
        password={password}
        repeat={repeat}
        content={content}
        preview={preview}
        remoteRevision={remoteRevision}
        onClose={close}
        onDraftChange={(next) => {
          setDraft(next);
          setError("");
          setTestNotice("");
        }}
        onPasswordChange={(next) => {
          setPassword(next);
          setPreview(null);
        }}
        onRepeatChange={setRepeat}
        onTestDestination={() => {
          const invalid = validateBackupDestination(draft);
          if (invalid) {
            setTestNotice("");
            setError(t(...invalid));
            return;
          }
          void run({ action: "status" }, (value) => {
            setPending(value.pending === true);
            if (value.revision) setRevision(value.revision);
            setTestNotice(
              t(
                `${destinationName(draft.kind)} 参数格式与网关备份通道校验通过，保存后可执行上传或下载。`,
                `${destinationName(draft.kind)} configuration format and backup channel verified. Save to upload or download.`,
              ),
            );
          });
        }}
        onSaveDestination={() =>
          void run({ action: "saveDestination", destination: draft }, (value) => {
            if (!value.saved) throw new Error("保存结果未确认。");
            setDestination(draft);
            setRemoteRevision(null);
            finish("同步设置已保存。");
          })
        }
        onPreviewImport={() =>
          void run({ action: "preview", content, password }, (value) => {
            if (!value.preview || !value.revision) {
              throw new Error("备份校验未完成。");
            }
            setPreview(value.preview);
            setRevision(value.revision);
          })
        }
        onRestoreImport={() =>
          void run(
            {
              action: "restore",
              content,
              password,
              expectedRevision: revision,
              confirmed: true,
            },
            (value) => {
              if (!value.pending) throw new Error("恢复状态未确认。");
              setPending(true);
              finish("备份已校验并准备恢复。");
            },
          )
        }
        onExportOrUpload={() =>
          void run(
            mode === "upload"
              ? {
                  action: "upload",
                  password,
                  expectedRemoteRevision: remoteRevision,
                }
              : { action: "export", password },
            (value) => {
              if (mode === "export") {
                if (!value.content) throw new Error("未收到备份文件。");
                saveBackupFile(value.content);
              } else {
                if (!value.uploaded) throw new Error("上传结果未确认。");
                setRemoteRevision(null);
              }
              finish(mode === "upload" ? "加密备份已上传。" : "加密备份已导出。");
            },
          )
        }
      />
    </>
  );
}
