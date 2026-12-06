import { Button } from "@neuro/ui";
import { JoinedCopyCapsule } from "../settings/SettingsControls";
import { AccessKeySortSelect } from "./AccessKeyTopbar";
import type {
  AccessKeySort,
  AccessKeyStatusCounts,
} from "./accessKeyPresentation";
import type { TranslateFn } from "./accessKeysTypes";

export function AccessKeySummaryBar({
  apiBaseUrl,
  sort,
  onSort,
  counts,
  selectedCount,
  editableSelectedCount,
  activeSelectedCount,
  inactiveSelectedCount,
  canBatchEdit,
  locked,
  busy,
  selectableFilteredCount,
  onSelectAllFiltered,
  onSelectAllInvalid,
  onClearSelection,
  onOpenBatchEdit,
  onBatchDisable,
  onBatchEnable,
  onOpenBatchDelete,
  t,
}: {
  apiBaseUrl: string;
  sort: AccessKeySort;
  onSort: (value: AccessKeySort) => void;
  counts: AccessKeyStatusCounts;
  selectedCount: number;
  editableSelectedCount: number;
  activeSelectedCount: number;
  inactiveSelectedCount: number;
  canBatchEdit: boolean;
  locked: boolean;
  busy: boolean;
  selectableFilteredCount: number;
  onSelectAllFiltered: () => void;
  onSelectAllInvalid: () => void;
  onClearSelection: () => void;
  onOpenBatchEdit: () => void;
  onBatchDisable: () => void;
  onBatchEnable: () => void;
  onOpenBatchDelete: () => void;
  t: TranslateFn;
}) {
  const invalidTotal = counts.expired + counts.revoked;
  const selectFiltered = selectableFilteredCount > 0 && !locked ? (
    <Button compact type="button" className="nt-key-quick-select-btn" onClick={onSelectAllFiltered}>
      {t(`选中筛选结果 · ${selectableFilteredCount}`, `Select filtered results · ${selectableFilteredCount}`)}
    </Button>
  ) : null;

  if (selectedCount === 0) {
    return (
      <div className="nt-key-ledger-summary">
        <JoinedCopyCapsule value={apiBaseUrl} />
        <AccessKeySortSelect sort={sort} onSort={onSort} t={t} />
        {selectFiltered}
        {invalidTotal > 0 && !locked ? (
          <Button
            compact
            type="button"
            className="nt-key-quick-select-btn"
            onClick={onSelectAllInvalid}
          >
            {t(
              `选中失效 · ${invalidTotal}`,
              `Select invalid · ${invalidTotal}`,
            )}
          </Button>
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
        <span>{t(`已选 ${selectedCount} 项`, `${selectedCount} selected`)}</span>
        <button
          type="button"
          className="nt-key-batch-clear"
          aria-label={t("取消选择", "Clear")}
          disabled={busy}
          onClick={onClearSelection}
        >
          ✕
        </button>
      </span>
      <span className="nt-key-batch-sep" aria-hidden="true" />
      {selectFiltered}
      <Button
        compact
        type="button"
        className="u-btn-52"
        disabled={locked || editableSelectedCount === 0 || !canBatchEdit}
        onClick={onOpenBatchEdit}
      >
        {t("编辑", "Edit")}
      </Button>
      <Button
        compact
        type="button"
        className="u-btn-52"
        disabled={locked || activeSelectedCount === 0}
        onClick={onBatchDisable}
      >
        {t("停用", "Disable")}
      </Button>
      <Button
        compact
        type="button"
        className="u-btn-52"
        disabled={locked || inactiveSelectedCount === 0}
        onClick={onBatchEnable}
      >
        {t("启用", "Enable")}
      </Button>
      <Button
        compact
        type="button"
        className="u-btn-52 u-row-btn--danger nt-key-batch-delete-btn"
        disabled={locked}
        onClick={onOpenBatchDelete}
      >
        {t("删除", "Delete")}
      </Button>
    </div>
  );
}
