import { ConfirmDialog } from "@neuro/ui";

import type { PendingCredentialRemoval, TranslateFn } from "./accountCardTypes";

/** Keeps the destructive account action behind the V2 360px confirmation template. */
export function CredentialRemoveDialog(props: {
  t: TranslateFn;
  pending: PendingCredentialRemoval | null;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const { t, pending, onCancel, onConfirm } = props;
  return (
    <ConfirmDialog
      open={pending !== null}
      danger
      onOpenChange={(open) => {
        if (!open) onCancel();
      }}
      title={t("删除账号", "Delete account")}
      description=""
      confirmLabel={t("删除", "Delete")}
      cancelLabel={t("取消", "Cancel")}
      dismissOnOutside
      onConfirm={onConfirm}
    >
      <div className="u-confirm-strip u-confirm-strip--danger">
        <strong>{pending?.displayName ?? ""}</strong>
        <span>{pending?.accountId ?? ""}</span>
      </div>
    </ConfirmDialog>
  );
}
