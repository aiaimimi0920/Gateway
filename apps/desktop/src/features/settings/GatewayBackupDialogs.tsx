import { Button, Dialog, Notice, SegmentedControl } from "@neuro/ui";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import { BackupDestinationForm, emptyDestination } from "./BackupDestinationForm";
import {
  saveBackupFile,
  type BackupDestination,
  type BackupPreview,
} from "./gatewayBackupApi";
import { PrefixTextInput } from "./SettingsControls";

export type BackupDialogMode = "" | "settings" | "export" | "import" | "upload";

export function GatewayBackupDialogs({
  mode,
  busy,
  error,
  testNotice,
  destination,
  draft,
  password,
  repeat,
  content,
  preview,
  remoteRevision,
  onClose,
  onDraftChange,
  onPasswordChange,
  onRepeatChange,
  onTestDestination,
  onSaveDestination,
  onPreviewImport,
  onRestoreImport,
  onExportOrUpload,
}: {
  mode: BackupDialogMode;
  busy: boolean;
  error: string;
  testNotice?: string;
  destination: BackupDestination | null;
  draft: BackupDestination;
  password: string;
  repeat: string;
  content: string;
  preview: BackupPreview | null;
  remoteRevision: string | null;
  onClose(): void;
  onDraftChange(next: BackupDestination): void;
  onPasswordChange(next: string): void;
  onRepeatChange(next: string): void;
  onTestDestination?(): void;
  onSaveDestination(): void;
  onPreviewImport(): void;
  onRestoreImport(): void;
  onExportOrUpload(): void;
}) {
  const { t } = useUiLocale();
  const passwordValid = password.length >= 8 && password.length <= 1024;

  return (
    <Dialog
      open={!!mode}
      busy={busy}
      className={mode === "settings" ? "u-modal--440" : "u-modal--420"}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={
        mode === "settings"
          ? t("云端同步配置", "Cloud sync settings")
          : mode === "import"
            ? t("恢复备份", "Restore backup")
            : mode === "upload"
              ? t("上传备份", "Upload backup")
              : t("导出备份", "Export backup")
      }
    >
      {mode === "settings" ? (
        <>
          <div className="u-modal-head-right">
            <SegmentedControl
              hideLabel
              name="backup-destination"
              label={t("同步方式", "Sync provider")}
              value={draft.kind}
              disabled={busy}
              options={[
                { value: "s3", label: "S3" },
                { value: "webdav", label: "WebDAV" },
                { value: "github", label: "GitHub" },
              ]}
              onValueChange={(kind) =>
                onDraftChange(
                  destination?.kind === kind
                    ? destination
                    : emptyDestination(kind as BackupDestination["kind"]),
                )
              }
            />
          </div>
          <div className="nt-backup-dialog-stack">
            <BackupDestinationForm
              value={draft}
              disabled={busy}
              onChange={onDraftChange}
            />
            {testNotice ? <Notice tone="info">{testNotice}</Notice> : null}
            {error ? <Notice tone="danger">{error}</Notice> : null}
          </div>
          <div className="u-modal-footer">
            <Button
              compact
              className="u-btn-52"
              disabled={busy}
              onClick={onTestDestination}
            >
              {t("校验格式", "Check format")}
            </Button>
            <div className="u-modal-footer__group">
              <Button
                compact
                className="u-btn-52"
                disabled={busy}
                onClick={onClose}
              >
                {t("取消", "Cancel")}
              </Button>
              <Button
                compact
                variant="primary"
                className="u-btn-52"
                disabled={busy}
                onClick={onSaveDestination}
              >
                {t("保存", "Save")}
              </Button>
            </div>
          </div>
        </>
      ) : (
        <>
          <div className="nt-backup-dialog-stack">
            <PrefixTextInput
              label={t("备份密码", "Backup password")}
              ariaLabel={t("备份密码", "Backup password")}
              secret
              autoComplete="new-password"
              maxLength={1024}
              disabled={busy}
              value={password}
              onChange={onPasswordChange}
            />
            {mode !== "import" ? (
              <PrefixTextInput
                label={t("确认密码", "Confirm password")}
                ariaLabel={t("确认密码", "Confirm password")}
                secret
                autoComplete="new-password"
                maxLength={1024}
                disabled={busy}
                value={repeat}
                onChange={onRepeatChange}
              />
            ) : null}
            {mode === "import" && preview ? (
              <>
                <div className="u-confirm-strip u-confirm-strip--warn">
                  <span>
                    {preview.createdAt} · {preview.providers} 个服务商 ·{" "}
                    {preview.accounts} 个账号
                  </span>
                </div>
                <Notice tone="warning">
                  将替换此网关的配置、账号、管理密钥、AI 调用密钥和余额；恢复前的旧数据会保留为副本。
                </Notice>
              </>
            ) : null}
            {mode === "upload" && remoteRevision ? (
              <Notice tone="warning">
                将覆盖上次下载的远端备份；远端版本已变化时会拒绝覆盖。
              </Notice>
            ) : null}
            {error ? <Notice tone="danger">{error}</Notice> : null}
          </div>
          {mode === "import" ? (
            <div className="u-modal-footer">
              <Button
                compact
                className="u-btn-52"
                disabled={busy || !content}
                onClick={() => saveBackupFile(content)}
              >
                {t("另存", "Save file")}
              </Button>
              <div className="u-modal-footer__group">
                <Button
                  compact
                  className="u-btn-52"
                  disabled={busy}
                  onClick={onClose}
                >
                  {t("取消", "Cancel")}
                </Button>
                {!preview ? (
                  <Button
                    compact
                    variant="primary"
                    className="u-btn-52"
                    disabled={busy || !passwordValid || !content}
                    onClick={onPreviewImport}
                  >
                    {t("校验", "Verify")}
                  </Button>
                ) : (
                  <Button
                    compact
                    variant="primary"
                    className="u-btn-52"
                    disabled={busy}
                    onClick={onRestoreImport}
                  >
                    {t("恢复", "Restore")}
                  </Button>
                )}
              </div>
            </div>
          ) : (
            <div className="u-modal-footer u-modal-footer--end">
              <Button
                compact
                className="u-btn-52"
                disabled={busy}
                onClick={onClose}
              >
                {t("取消", "Cancel")}
              </Button>
              <Button
                compact
                variant="primary"
                className="u-btn-52"
                disabled={busy || !passwordValid || password !== repeat}
                onClick={onExportOrUpload}
              >
                {mode === "upload"
                  ? t("上传", "Upload")
                  : t("导出", "Export")}
              </Button>
            </div>
          )}
        </>
      )}
    </Dialog>
  );
}
