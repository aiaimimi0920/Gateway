import { ConfirmDialog } from "@neuro/ui";
import type { AccountsLedgerPilotSection } from "./accountsLedgerTypes";

export function ProviderRemoveDialog({
  pending,
  locked,
  onCancel,
  onConfirm,
  t,
}: {
  pending: AccountsLedgerPilotSection | null;
  locked: boolean;
  onCancel(): void;
  onConfirm(): void;
  t(zh: string, en: string): string;
}) {
  const accountCount = pending?.directAccounts.length ?? 0;
  return (
    <ConfirmDialog
      open={pending !== null}
      danger
      onOpenChange={(open) => {
        if (!open) onCancel();
      }}
      title={t("删除服务商", "Delete provider")}
      description=""
      confirmLabel={t("删除", "Delete")}
      cancelLabel={t("取消", "Cancel")}
      confirmDisabled={locked}
      dismissOnOutside
      onConfirm={onConfirm}
    >
      <div className="u-confirm-strip u-confirm-strip--danger">
        <strong>{pending?.providerLabel ?? ""}</strong>
        <span>{t(`${accountCount} 账号`, `${accountCount} accounts`)}</span>
      </div>
    </ConfirmDialog>
  );
}
