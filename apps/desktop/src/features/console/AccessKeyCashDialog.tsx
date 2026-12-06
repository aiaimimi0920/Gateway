import { useEffect, useState } from "react";
import {
  Badge,
  Button,
  DataTable,
  EmptyState,
  Notice,
  SegmentedControl,
  type TableColumn,
} from "@neuro/ui";
import type {
  ConsoleAccessKey,
  ConsoleAccessKeyBalance,
} from "../../api/contracts";
import { CashDialog } from "./CashDialog";
import { CashReceiptDetails } from "./CashReceiptDetails";
import { PagerA } from "./OperationsPaginationBar";
import { useCashBillingApi } from "./useCashBillingApi";
import { cashRemaining, formatCashMicros } from "./cashAmount";
import { formatTimestamp } from "./accessWorkspaceFormatting";
import type { CashReceipt } from "./cashBillingApi";
import type { TranslateFn } from "./accessKeysTypes";
import "./accessKeyCashDialog.css";

export function AccessKeyCashDialog({
  accessKey,
  balance,
  onClose,
  t,
}: {
  accessKey: ConsoleAccessKey;
  balance?: ConsoleAccessKeyBalance;
  onClose(): void;
  t: TranslateFn;
}) {
  const { api, token } = useCashBillingApi();
  const [rows, setRows] = useState<CashReceipt[] | null>(null);
  const [error, setError] = useState("");
  const [retry, setRetry] = useState(0);
  const [filter, setFilter] = useState<"all" | CashReceipt["status"]>("all");
  const [page, setPage] = useState(1);

  useEffect(() => {
    const controller = new AbortController();
    setRows(null);
    setError("");
    if (token) {
      void api
        .ledger(token, accessKey.id, controller.signal)
        .then((result) => {
          if (!controller.signal.aborted) setRows(result);
        })
        .catch(() => {
          if (!controller.signal.aborted) {
            setError(
              t("账单读取失败，请重试。", "Could not load bills. Retry."),
            );
          }
        });
    }
    return () => controller.abort();
  }, [api, token, accessKey.id, retry, t]);

  const status = {
    settled: t("已结算", "Settled"),
    reserved: t("预占中", "Reserved"),
    unresolved: t("待核对", "Unresolved"),
    released: t("已释放", "Released"),
  };
  const filtered = (rows ?? []).filter(
    (row) => filter === "all" || row.status === filter,
  );
  const totalPages = Math.max(1, Math.ceil(filtered.length / 10));
  const currentPage = Math.min(page, totalPages);

  const columns: TableColumn<CashReceipt>[] = [
    {
      key: "details",
      header: t("时间 / 明细", "Time / details"),
      width: "44%",
      rowHeader: true,
      cell: (receipt) => (
        <>
          {formatTimestamp(receipt.createdAt)}
          <CashReceiptDetails receipt={receipt} t={t} />
        </>
      ),
    },
    {
      key: "status",
      header: t("状态", "Status"),
      cell: (receipt) => (
        <Badge
          tone={
            receipt.status === "settled"
              ? "success"
              : receipt.status === "released"
                ? "neutral"
                : "warning"
          }
        >
          {status[receipt.status]}
        </Badge>
      ),
    },
    {
      key: "reserved",
      header: t("预占金额", "Reserved amount"),
      cell: (receipt) => formatCashMicros(receipt.reservedMicros),
    },
    {
      key: "settled",
      header: t("结算金额", "Settled amount"),
      cell: (receipt) =>
        receipt.amountMicros === null
          ? "—"
          : formatCashMicros(receipt.amountMicros),
    },
  ];

  return (
    <CashDialog
      className="nt-cash-dialog--key-bills u-modal--540"
      title={t(
        `密钥账单 · ${accessKey.displayName}`,
        `Key bills · ${accessKey.displayName}`,
      )}
      onClose={onClose}
      t={t}
    >
      {token && rows && rows.length > 0 ? (
        <div className="u-modal-head-right">
          <SegmentedControl
            hideLabel
            name="cash-bill-status"
            label={t("账单状态", "Bill status")}
            value={filter}
            options={[
              { value: "all", label: t("全部", "All") },
              { value: "settled", label: status.settled },
              { value: "reserved", label: status.reserved },
              { value: "released", label: status.released },
              { value: "unresolved", label: status.unresolved },
            ]}
            onValueChange={(next) => {
              setFilter(next as typeof filter);
              setPage(1);
            }}
          />
        </div>
      ) : null}

      <div className="nt-key-bills-body">
        {balance?.cash ? (
          <div className="nt-key-bills-kpis">
            <div>
              <small>{t("总额度", "Total")}</small>
              <strong>${formatCashMicros(balance.cash.totalMicros)}</strong>
            </div>
            <div>
              <small>{t("已结算", "Settled")}</small>
              <strong>${formatCashMicros(balance.cash.spentMicros)}</strong>
            </div>
            <div>
              <small>{t("预占中", "Reserved")}</small>
              <strong>${formatCashMicros(balance.cash.reservedMicros)}</strong>
            </div>
            <div>
              <small>{t("可用余额", "Available")}</small>
              <strong>${formatCashMicros(cashRemaining(balance.cash))}</strong>
            </div>
          </div>
        ) : null}
        {!token ? (
          <Notice tone="danger">
            {t("请先登录管理会话。", "Sign in to the management session.")}
          </Notice>
        ) : null}
        {error ? <Notice tone="danger">{error}</Notice> : null}
        {token && !rows && !error ? (
          <Notice>{t("读取中…", "Loading…")}</Notice>
        ) : null}
        {token && rows?.length === 0 ? (
          <div role="status">
            <EmptyState
              title={t("暂无现金账单记录", "No cash billing records")}
            />
          </div>
        ) : null}
        {token && rows && rows.length > 0 ? (
          <div className="nt-cash-ledger">
            <DataTable
              label={t("最近 100 条账单", "Latest 100 bills")}
              rows={filtered.slice((currentPage - 1) * 10, currentPage * 10)}
              columns={columns}
              getRowKey={(receipt) => receipt.requestId}
              empty={
                <div role="status">
                  <EmptyState
                    title={t("没有此状态的账单", "No bills with this status")}
                  />
                </div>
              }
            />
          </div>
        ) : null}
        {error ? (
          <Button
            compact
            type="button"
            className="u-btn-52"
            disabled={!token}
            onClick={() => setRetry(retry + 1)}
          >
            {t("重试", "Retry")}
          </Button>
        ) : null}
      </div>
      <footer className="u-modal-footer">
        <small className="n-muted">
          {t("最近 100 条流水", "Latest 100 entries")}
        </small>
        <div className="u-modal-footer__group">
          {token && rows && rows.length > 0 && totalPages > 1 ? (
            <PagerA
              currentPage={currentPage}
              pageCount={totalPages}
              navLabel={t("账单分页", "Bills pagination")}
              onPageChange={setPage}
              t={t}
            />
          ) : null}
        </div>
      </footer>
    </CashDialog>
  );
}
