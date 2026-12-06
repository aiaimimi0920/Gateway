import { ConfirmDialog } from "@neuro/ui";
import { resolveProviderCardDialogFocus } from "./providerCardDialogFocus";

export type PendingProviderLifecycleAction = {
  kind: "prune" | "enable-permanent-delete" | "purge-archive";
  providerId: string;
  providerLabel: string;
  permanentDeleteEnabled: boolean;
  archivedCredentialCount: number;
};

type ProviderLifecycleActionDialogProps = {
  pending: PendingProviderLifecycleAction | null;
  onCancel: () => void;
  onConfirm: () => void;
  t: (zh: string, en: string) => string;
};

export function ProviderLifecycleActionDialog({
  pending,
  onCancel,
  onConfirm,
  t,
}: ProviderLifecycleActionDialogProps) {
  if (!pending) return null;
  const danger = pending.kind !== "prune" || pending.permanentDeleteEnabled;
  const title =
    pending.kind === "enable-permanent-delete"
      ? t("开启彻底删除", "Enable permanent delete")
      : pending.kind === "purge-archive"
        ? t("清空账号归档", "Purge account archive")
        : pending.permanentDeleteEnabled
          ? t("彻底删除失效号", "Delete invalid credentials")
          : t("归档失效号", "Archive invalid credentials");

  const summary =
    pending.kind === "enable-permanent-delete"
      ? t("跳过归档 · 保存后生效", "Skip archive · applies on save")
      : pending.kind === "purge-archive"
        ? t(
            `永久删除 ${pending.archivedCredentialCount} 个归档号`,
            `Delete ${pending.archivedCredentialCount} archived`,
          )
        : pending.permanentDeleteEnabled
          ? t("直接彻底删除失效号", "Permanently delete invalid")
          : t("移入账号归档目录", "Move invalid to archive");

  const confirmLabel =
    pending.kind === "enable-permanent-delete"
      ? t("开启", "Enable")
      : pending.kind === "purge-archive"
        ? t("清空", "Purge")
        : pending.permanentDeleteEnabled
          ? t("删除", "Delete")
          : t("归档", "Archive");

  return (
    <ConfirmDialog
      open
      onOpenChange={(open) => {
        if (!open) onCancel();
      }}
      onConfirm={onConfirm}
      resolveReturnFocus={resolveProviderCardDialogFocus}
      dismissOnOutside
      danger={danger}
      title={title}
      description=""
      cancelLabel={t("取消", "Cancel")}
      confirmLabel={confirmLabel}
    >
      <div className={`u-confirm-strip ${danger ? "u-confirm-strip--danger" : "u-confirm-strip--warn"}`}>
        <strong>{pending.providerLabel}</strong>
        <span>{summary}</span>
      </div>
    </ConfirmDialog>
  );
}
