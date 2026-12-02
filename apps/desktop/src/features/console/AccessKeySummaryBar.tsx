import { Button } from "@neuro/ui";
import type { AccessKeyStatusCounts } from "./AccessKeyHeader";
import type { TranslateFn } from "./accessKeysTypes";

export function AccessKeySummaryBar({
  counts,
  filteredCount,
  isFiltered,
  hasUnselectedInFiltered,
  selectedCount,
  editableSelectedCount,
  activeSelectedCount,
  inactiveSelectedCount,
  canBatchEdit,
  locked,
  busy,
  onSelectAllInvalid,
  onSelectAllFiltered,
  onClearSelection,
  onOpenBatchEdit,
  onBatchDisable,
  onBatchEnable,
  onOpenBatchDelete,
  t,
}: {
  counts: AccessKeyStatusCounts;
  filteredCount: number;
  isFiltered: boolean;
  hasUnselectedInFiltered: boolean;
  selectedCount: number;
  editableSelectedCount: number;
  activeSelectedCount: number;
  inactiveSelectedCount: number;
  canBatchEdit: boolean;
  locked: boolean;
  busy: boolean;
  onSelectAllInvalid: () => void;
  onSelectAllFiltered: () => void;
  onClearSelection: () => void;
  onOpenBatchEdit: () => void;
  onBatchDisable: () => void;
  onBatchEnable: () => void;
  onOpenBatchDelete: () => void;
  t: TranslateFn;
}) {
  const invalidTotal = counts.expired + counts.revoked;

  if (selectedCount === 0) {
    return (
      <div className="nt-key-ledger-summary">
        <strong>
          {isFiltered
            ? t(
                `筛选密钥：${filteredCount} / 共 ${counts.all} 个`,
                `Filtered: ${filteredCount} / ${counts.all} keys`,
              )
            : t(`总密钥数：${counts.all}`, `Total keys: ${counts.all}`)}
        </strong>
        {counts.all > 0 ? (
          <>
            <span className="n-muted">·</span>
            <span className="nt-key-count-active">
              {t(`${counts.active} 生效`, `${counts.active} active`)}
            </span>
            <span className="n-muted">
              {t(
                `· ${counts.inactive} 停用 · ${invalidTotal} 已失效`,
                `· ${counts.inactive} disabled · ${invalidTotal} invalid`,
              )}
            </span>
            {invalidTotal > 0 && !locked ? (
              <Button
                compact
                type="button"
                className="nt-key-quick-select-btn"
                onClick={onSelectAllInvalid}
              >
                {t(
                  `一键选中已失效 (${invalidTotal})`,
                  `Select invalid (${invalidTotal})`,
                )}
              </Button>
            ) : null}
          </>
        ) : null}
      </div>
    );
  }

  return (
    <div
      className="nt-key-batch-bar"
      role="region"
      aria-label={t("批量密钥操作", "Batch key actions")}
    >
      <span className="nt-key-batch-pill">
        {t(`已选 ${selectedCount} 项`, `${selectedCount} selected`)}
      </span>
      {hasUnselectedInFiltered ? (
        <Button
          compact
          type="button"
          disabled={locked}
          onClick={onSelectAllFiltered}
        >
          {t(`全选当前列表 (${filteredCount})`, `Select all (${filteredCount})`)}
        </Button>
      ) : null}
      <Button
        compact
        variant="quiet"
        type="button"
        disabled={busy}
        onClick={onClearSelection}
      >
        {t("取消选择", "Clear")}
      </Button>
      <span className="nt-key-batch-sep" aria-hidden="true" />
      <Button
        compact
        type="button"
        disabled={locked || editableSelectedCount === 0 || !canBatchEdit}
        onClick={onOpenBatchEdit}
      >
        {t(
          `批量编辑 (${editableSelectedCount})`,
          `Batch edit (${editableSelectedCount})`,
        )}
      </Button>
      {activeSelectedCount > 0 ? (
        <Button
          compact
          type="button"
          disabled={locked}
          onClick={onBatchDisable}
        >
          {t("批量停用", "Disable selected")}
        </Button>
      ) : null}
      {inactiveSelectedCount > 0 ? (
        <Button
          compact
          type="button"
          disabled={locked}
          onClick={onBatchEnable}
        >
          {t("批量启用", "Enable selected")}
        </Button>
      ) : null}
      <Button
        compact
        type="button"
        className="nt-key-batch-delete-btn"
        disabled={locked}
        onClick={onOpenBatchDelete}
      >
        {t(`批量删除 (${selectedCount})`, `Batch delete (${selectedCount})`)}
      </Button>
    </div>
  );
}
