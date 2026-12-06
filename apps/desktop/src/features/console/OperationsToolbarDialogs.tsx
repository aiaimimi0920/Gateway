import { Button, Dialog, Field, Input } from "@neuro/ui";
import { useId, useState } from "react";
import {
  OPERATIONS_DEFAULT_REQUEST_FILTERS,
  type OperationsRequestFilterDraft,
  type OperationsWorkspaceProps,
} from "./operations-contracts";
import { OperationsLivePanels } from "./OperationsLivePanels";

type ServerFilterDialogProps = Pick<
  OperationsWorkspaceProps,
  | "t"
  | "editorLocked"
  | "requests"
  | "requestFilters"
  | "onRequestFiltersChange"
  | "onApplyRequestFilters"
> & {
  activeCount: number;
  patchFilters: (patch: Partial<OperationsRequestFilterDraft>) => void;
};

export function OperationsServerFilterDialog({
  t,
  editorLocked,
  requests,
  requestFilters,
  onRequestFiltersChange,
  onApplyRequestFilters,
  activeCount,
  patchFilters,
}: ServerFilterDialogProps) {
  const [open, setOpen] = useState(false);
  const formId = useId();
  const presetStatuses = [
    ["", t("全部", "All")],
    ["completed", t("成功", "Completed")],
    ["failed", t("失败", "Failed")],
    ["running", t("进行中", "Running")],
    ["pending", t("待处理", "Pending")],
    ["cancelled", t("已取消", "Cancelled")],
  ] as const;
  const hasCustomStatus =
    requestFilters.status !== "" &&
    !presetStatuses.some(([val]) => val === requestFilters.status);

  const fields = [
    {
      key: "projectId",
      label: t("项目 ID", "Project"),
      placeholder: t("全部项目", "All projects"),
    },
    {
      key: "providerAccountId",
      label: t("服务商账号", "Account"),
      placeholder: t("账号 ID", "Account ID"),
    },
    {
      key: "endpointKind",
      label: t("端点类型", "Endpoint"),
      placeholder: "chat / embeddings",
    },
    {
      key: "errorCode",
      label: t("错误码", "Error code"),
      placeholder: t("精确错误码", "Exact error code"),
    },
  ] as const;

  return (
    <Dialog
      open={open}
      onOpenChange={setOpen}
      className="u-modal--440 nt-operations-filter-dialog"
      title={t("服务端请求筛选", "Server request filters")}
      closeLabel={t("关闭", "Close")}
      trigger={
        <button
          type="button"
          className="u-dot-btn u-dot-btn--bar"
          data-active={activeCount > 0 ? "true" : undefined}
          aria-label={t("服务端请求筛选", "Server request filters")}
        >
          <span className="u-dot-btn__dot" aria-hidden="true" />
          <span>
            {activeCount > 0
              ? t(`筛选 ${activeCount}`, `Filter ${activeCount}`)
              : t("筛选", "Filter")}
          </span>
        </button>
      }
    >
      <form
        id={formId}
        className="nt-operations-server-filter-form"
        onSubmit={(event) => {
          event.preventDefault();
          if (!editorLocked && !requests.loading) {
            onApplyRequestFilters();
            setOpen(false);
          }
        }}
      >
        <div className="nt-operations-server-filter-grid">
          {fields.map(({ key, label, placeholder }) => (
            <div className="nt-catalog-sheet-row" key={key}>
              <Field label={label}>
                <Input
                  compact
                  value={requestFilters[key]}
                  placeholder={placeholder}
                  onChange={(event) => patchFilters({ [key]: event.target.value })}
                />
              </Field>
            </div>
          ))}
          <div className="nt-catalog-sheet-row">
            <Field label={t("状态", "Status")}>
              <select
                className="n-input n-input--compact nt-operations-filter-select"
                aria-label={t("状态", "Status")}
                value={requestFilters.status}
                onChange={(event) => patchFilters({ status: event.target.value })}
              >
                {presetStatuses.map(([val, label]) => (
                  <option key={val || "__all"} value={val}>
                    {label}
                  </option>
                ))}
                {hasCustomStatus ? (
                  <option value={requestFilters.status}>
                    {requestFilters.status}
                  </option>
                ) : null}
              </select>
            </Field>
          </div>
          <div className="nt-catalog-sheet-row">
            <Field label={t("上限", "Limit")}>
              <Input
                compact
                inputMode="numeric"
                value={requestFilters.limit}
                onChange={(event) => patchFilters({ limit: event.target.value })}
              />
            </Field>
          </div>
        </div>
        <div className="n-dialog-actions">
          <Button
            compact
            className="u-btn-52"
            type="button"
            disabled={editorLocked}
            onClick={() => onRequestFiltersChange({ ...OPERATIONS_DEFAULT_REQUEST_FILTERS })}
          >
            {t("重置", "Reset")}
          </Button>
          <Button compact className="u-btn-52" type="button" onClick={() => setOpen(false)}>
            {t("取消", "Cancel")}
          </Button>
          <Button
            compact
            className="u-btn-52"
            variant="primary"
            type="submit"
            disabled={editorLocked || requests.loading}
          >
            {requests.loading ? t("查询中", "Querying") : t("查询", "Query")}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

export function OperationsLoadDialog({
  t,
  pressure,
  readiness,
  operatorSummary,
  listView,
  alertCount,
}: Pick<
  OperationsWorkspaceProps,
  "t" | "pressure" | "readiness" | "operatorSummary" | "listView"
> & {
  alertCount: number;
}) {
  const loadKnown = Boolean(readiness.data && pressure.data && !readiness.error && !pressure.error);
  return (
    <Dialog
      className="u-modal--540 nt-operations-load-dialog"
      title={t("运行负载与依赖", "Runtime load & dependencies")}
      closeLabel={t("关闭", "Close")}
      trigger={
        <button
          type="button"
          className="u-dot-btn u-dot-btn--bar"
          data-dot={alertCount === 0 && loadKnown ? "ok" : undefined}
          data-alert={alertCount > 0 ? "true" : undefined}
          aria-label={t("运行负载与依赖", "Runtime load & dependencies")}
        >
          <span className="u-dot-btn__dot" aria-hidden="true" />
          <span>
            {alertCount > 0
              ? t(`负载 ${alertCount}`, `Load ${alertCount}`)
              : loadKnown ? t("负载", "Load") : t("负载 —", "Load —")}
          </span>
        </button>
      }
    >
      <OperationsLivePanels
        t={t}
        pressure={pressure}
        readiness={readiness}
        operatorSummary={operatorSummary}
        listView={listView}
      />
    </Dialog>
  );
}
