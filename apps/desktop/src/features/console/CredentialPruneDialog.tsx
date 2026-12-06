import { Button, Checkbox, Dialog, EmptyState, Notice } from "@neuro/ui";
import { useEffect, useState } from "react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import type { CredentialPruneReview } from "./useCredentialPruneReview";
import "./CredentialPruneDialog.css";

type Props = {
  review: CredentialPruneReview | null;
  locked: boolean;
  onClose(): void;
  onApply(ids: string[]): Promise<void>;
};

const MAX_PRUNE_BATCH = 128;

export function CredentialPruneDialog({ review, locked, onClose, onApply }: Props) {
  const { t } = useUiLocale();
  const [selected, setSelected] = useState<string[]>([]);
  useEffect(() => {
    setSelected([]);
  }, [review?.providerId, review?.preview?.digest]);
  if (!review) return null;

  const labels: Record<string, string> = {
    permanent_auth_failure: t("永久认证失效", "Permanent authentication failure"),
    account_deleted: t("账号已删除", "Account deleted"),
    permanent_upstream_rejection: t("永久拒绝", "Permanent upstream rejection"),
    archived_and_removed: t("已归档并移除", "Archived and removed"),
    archive_failed: t("归档失败，已保留", "Archive failed; retained"),
    archive_budget_exhausted: t("归档预算用尽，已保留", "Archive budget exhausted; retained"),
    retained_revision_changed: t("配置已变化，已保留", "Configuration changed; retained"),
    commit_unconfirmed: t("提交结果未确认，请刷新核对", "Commit unconfirmed; reload to verify"),
  };

  const previewItems = review.preview?.items ?? [];
  const selectableCap = Math.min(MAX_PRUNE_BATCH, previewItems.length);
  const allSelected = selectableCap > 0 && selected.length >= selectableCap;
  const someSelected = selected.length > 0 && !allSelected;

  return (
    <Dialog
      open
      busy={review.applying}
      className="nt-prune-dialog u-modal--400"
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={t("清理失效号", "Clean invalid credentials")}
      closeLabel={t("关闭清理窗口", "Close cleanup dialog")}
    >
      {review.loading && <Notice tone="info">{t("正在检查…", "Inspecting…")}</Notice>}
      {review.error && <Notice tone="danger">{review.error}</Notice>}
      {review.receipt ? (
        <>
          <Notice tone={review.receipt.removedCount === null ? "warning" : "success"}>
            {review.receipt.removedCount === null
              ? labels.commit_unconfirmed
              : t(
                  `已移除 ${review.receipt.removedCount} 个账号。`,
                  `${review.receipt.removedCount} credentials removed.`,
                )}
          </Notice>
          {review.receipt.items.length > 0 ? (
            <ul className="u-track-list nt-prune-dialog__list">
              {review.receipt.items.map((item) => (
                <li key={item.credentialId} className="u-track-item">
                  <span style={{ fontFamily: "var(--nt-font-mono)" }}>{item.credentialId}</span>
                  <span>{labels[item.status]}</span>
                </li>
              ))}
            </ul>
          ) : null}
        </>
      ) : (
        review.preview && (
          <>
            {!previewItems.length ? (
              <EmptyState
                compact
                role="status"
                title={t("没有可清理的永久失效账号。", "No permanently invalid credentials to remove.")}
              />
            ) : (
              <ul className="u-track-list nt-prune-dialog__list">
                {previewItems.map((item) => (
                  <li key={item.credentialId} className="u-track-item">
                    <Checkbox
                      label={item.credentialId}
                      checked={selected.includes(item.credentialId)}
                      disabled={
                        locked ||
                        review.applying ||
                        !!review.error ||
                        (!selected.includes(item.credentialId) && selected.length >= MAX_PRUNE_BATCH)
                      }
                      onChange={(event) =>
                        setSelected((ids) =>
                          event.target.checked
                            ? [...ids, item.credentialId]
                            : ids.filter((id) => id !== item.credentialId),
                        )
                      }
                    />
                    <span style={{ color: "var(--n-danger)" }}>{labels[item.classification]}</span>
                  </li>
                ))}
              </ul>
            )}
          </>
        )
      )}

      <div className="u-modal-footer n-dialog-actions" style={{ justifyContent: "space-between" }}>
        <div>
          {review.preview && !review.receipt && previewItems.length > 0 ? (
            <Checkbox
              checked={allSelected}
              indeterminate={someSelected}
              disabled={locked || review.applying || !!review.error}
              label={`${t("全选", "Select all")} (${selected.length}/${previewItems.length})`}
              onChange={(event) =>
                setSelected(
                  event.target.checked
                    ? previewItems.slice(0, MAX_PRUNE_BATCH).map((item) => item.credentialId)
                    : [],
                )
              }
            />
          ) : null}
        </div>
        <div className="nt-dlg-ctrl">
          <Button
            compact
            aria-label={t("关闭", "Close")}
            disabled={review.applying}
            onClick={onClose}
          >
            {review.receipt ? t("关闭", "Close") : t("取消", "Cancel")}
          </Button>
          {review.preview && !review.receipt && (
            <Button
              compact
              variant="danger"
              loading={review.applying}
              aria-label={t(
                `归档并移除所选 (${selected.length})`,
                `Archive and remove selected (${selected.length})`,
              )}
              disabled={locked || review.applying || !!review.error || !selected.length}
              onClick={() => void onApply(selected)}
            >
              {t("清理", "Clean")}
            </Button>
          )}
        </div>
      </div>
    </Dialog>
  );
}
