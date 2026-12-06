import { Button, Dialog, Notice } from "@neuro/ui";
import type { ConsoleAccessKey } from "../../api/contracts";
import { accessKeyStatus } from "./accessKeyPresentation";
import type { TranslateFn } from "./accessKeysTypes";

export function AccessKeyBatchDeleteDialog({
  open,
  keys,
  busy,
  error,
  onKeepInvalidOnly,
  onClose,
  onConfirm,
  t,
}: {
  open: boolean;
  keys: ConsoleAccessKey[];
  busy: boolean;
  error: string | null;
  onKeepInvalidOnly: () => void;
  onClose: () => void;
  onConfirm: () => void;
  t: TranslateFn;
}) {
  const activeKeys = keys.filter((key) => accessKeyStatus(key) === "active");
  const invalidKeys = keys.filter((key) => {
    const st = accessKeyStatus(key);
    return st === "expired" || st === "revoked";
  });

  return (
    <Dialog
      title={t(
        `批量删除 API Key（${keys.length} 个）`,
        `Batch delete API Keys (${keys.length})`,
      )}
      className="nt-key-dialog nt-key-dialog--structured u-modal--360"
      closeLabel={t("关闭", "Close")}
      busy={busy}
      open={open && keys.length > 0}
      onOpenChange={(next) => {
        if (!next && !busy) onClose();
      }}
    >
      <div className="nt-key-dialog__body nt-key-batch-body">
        <div
          className={`u-confirm-strip${activeKeys.length > 0 ? " u-confirm-strip--warn" : ""}`}
        >
          <strong>
            {activeKeys.length > 0
              ? t(
                  `已选 ${keys.length} 项（包含 ${activeKeys.length} 个正在生效中的密钥）`,
                  `${keys.length} selected (${activeKeys.length} active)`,
                )
              : t(`待删除 ${keys.length} 个密钥`, `Delete ${keys.length} key(s)`)}
          </strong>
          {activeKeys.length === 0 ? (
            <code>
              {t(`${invalidKeys.length} 失效`, `${invalidKeys.length} invalid`)}
            </code>
          ) : null}
        </div>

        {activeKeys.length > 0 && invalidKeys.length > 0 ? (
          <Button
            compact
            type="button"
            className="nt-key-batch-keep-invalid"
            disabled={busy}
            onClick={onKeepInvalidOnly}
          >
            {t(
              `剔除生效与停用项，仅保留 ${invalidKeys.length} 个已失效密钥`,
              `Exclude active/disabled, keep ${invalidKeys.length} invalid key(s)`,
            )}
          </Button>
        ) : null}

        <ul
          className="u-track-list nt-key-batch-preview"
          aria-label={t("待删除密钥预览", "Keys to delete")}
        >
          {keys.slice(0, 8).map((item) => (
            <li key={item.id} className="u-track-item">
              <span>{item.displayName}</span>
              <code>{item.publicKeyPrefix}…</code>
            </li>
          ))}
          {keys.length > 8 ? (
            <li className="u-track-item is-more">
              {t(
                `…其余 ${keys.length - 8} 个密钥`,
                `…and ${keys.length - 8} more key(s)`,
              )}
            </li>
          ) : null}
        </ul>

        {error ? <Notice tone="danger">{error}</Notice> : null}
      </div>

      <footer className="u-modal-footer u-modal-footer--end">
        <Button
          compact
          type="button"
          className="u-btn-52"
          disabled={busy}
          onClick={onClose}
        >
          {t("取消", "Cancel")}
        </Button>
        <Button
          compact
          variant="danger"
          type="button"
          className="u-btn-52"
          loading={busy}
          disabled={busy || keys.length === 0}
          onClick={onConfirm}
        >
          {t("删除", "Delete")}
        </Button>
      </footer>
    </Dialog>
  );
}
