import {
  OperationsRequestTable,
  REQUEST_PAGE_SIZE,
  requestOrigin,
} from "./OperationsRequestTable";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Button, Input, Notice, SegmentedControl } from "@neuro/ui";
import type { ConsoleRequestAudit } from "../../api/contracts";
import { ConsoleTitlebarPortal, TitlebarSearchInput } from "./ConsoleTitlebarSlots";
import { OperationsPaginationBar } from "./OperationsPaginationBar";
import { OperationsTrend } from "./OperationsTrend";
import { OperationsStatusStrip } from "./OperationsStatusStrip";
import {
  OPERATIONS_DEFAULT_REQUEST_FILTERS,
  type OperationsWorkspaceProps,
  type OperationsRequestFilterDraft,
} from "./operations-contracts";
import { isRequestModelMismatch } from "./OperationsPrimitives";
import { operationsPreviewData } from "./operationsPreviewData";

type Props = Pick<
  OperationsWorkspaceProps,
  | "t"
  | "listView"
  | "operatorSummary"
  | "editorLocked"
  | "requests"
  | "requestSummary"
  | "usageSummary"
  | "promptCache"
  | "requestFilters"
  | "onRequestFiltersChange"
  | "onApplyRequestFilters"
  | "requestsTotalCount"
  | "requestPageLoading"
  | "onLoadRequestRange"
> & {
  patchFilters: (patch: Partial<OperationsRequestFilterDraft>) => void;
  summary?: ReactNode;
  inFlightCount?: number | null;
  activeServerFilters?: number;
  serverFilterTrigger?: ReactNode;
  toolbarTrailing?: ReactNode;
};

const MAX_CACHED_REMOTE_PAGES = 24;

/** Show query-scoped outcomes, not internal routing, storage or cache diagnostics. */
export function OperationsRequestPanels(props: Props) {
  const { t, onLoadRequestRange } = props;
  const [samples] = useState(() =>
    new URLSearchParams(window.location.search).get("operationsDemo") === "1"
      ? operationsPreviewData()
      : null,
  );
  const requests = samples
    ? { ...props.requests, data: samples, loading: false, error: null }
    : props.requests;
  const [model, setModel] = useState("__all");
  const [provider, setProvider] = useState("__all");
  const [requestId, setRequestId] = useState("");
  const [period, setPeriod] = useState("all");
  const [status, setStatus] = useState("all");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [page, setPage] = useState(1);
  const [remotePages, setRemotePages] = useState<
    Record<number, ConsoleRequestAudit[]>
  >({});

  // Counts, trends and local filters can use every loaded row. Server offsets
  // can only index the contiguous head or an explicitly addressed remote page.
  const loadedRows = useMemo(() => {
    const head = requests.data ?? [];
    if (!Object.keys(remotePages).length) return head;
    const byId = new Map(head.map((row) => [row.id, row]));
    for (const rows of Object.values(remotePages)) {
      for (const row of rows) if (!byId.has(row.id)) byId.set(row.id, row);
    }
    return [...byId.values()];
  }, [requests.data, remotePages]);

  const baseFilteredRows = useMemo(() => {
    const query = requestId.trim().toLowerCase();
    return loadedRows.filter((row) => {
      const time = Date.parse(row.createdAt);
      const start =
        period === "today"
          ? new Date().setHours(0, 0, 0, 0)
          : period === "custom"
            ? from
              ? new Date(from + "T00:00:00").getTime()
              : -Infinity
            : period === "all"
              ? -Infinity
              : Date.now() - Number(period) * 86400000;
      const end =
        period === "custom" && to
          ? new Date(to + "T23:59:59.999").getTime()
          : Infinity;
      const originProvider =
        provider === "__all" && !query ? null : requestOrigin(row).provider;
      return (
        (period === "all" || (time >= start && time <= end)) &&
        (model === "__all" ||
          (row.resolvedModel ?? row.requestedModel) === model) &&
        (provider === "__all" || originProvider === provider) &&
        (!query ||
          [
            row.id,
            row.requestedModel,
            row.resolvedModel,
            originProvider,
            row.sessionId,
          ].some((value) => value?.toLowerCase().includes(query)))
      );
    });
  }, [loadedRows, period, from, to, model, provider, requestId]);

  const statusCounts = useMemo(() => {
    let failed = 0;
    let retry = 0;
    let mismatch = 0;
    for (const row of baseFilteredRows) {
      if (row.status === "failed") failed += 1;
      if (row.status === "completed" && Number(row.routeTrace?.routeAttemptCount) > 1) {
        retry += 1;
      }
      if (isRequestModelMismatch(row)) mismatch += 1;
    }
    return { failed, retry, mismatch };
  }, [baseFilteredRows]);

  const visible = useMemo(() => {
    if (status === "all") return baseFilteredRows;
    return baseFilteredRows.filter((row) =>
      status === "failed"
        ? row.status === "failed"
        : status === "mismatch"
          ? isRequestModelMismatch(row)
          : row.status === "completed" &&
            Number(row.routeTrace?.routeAttemptCount) > 1,
    );
  }, [baseFilteredRows, status]);

  const hasLocalFilter =
    period !== "all" ||
    status !== "all" ||
    model !== "__all" ||
    provider !== "__all" ||
    requestId.trim() !== "" ||
    Boolean(props.listView?.query.trim());

  const isServerPageable =
    !samples &&
    !hasLocalFilter &&
    (!props.listView ||
      props.listView.sort === "default" ||
      props.listView.sort === "newest") &&
    typeof onLoadRequestRange === "function";

  // Reset to page 1 when filters change (never when appending a newly loaded page).
  useEffect(() => {
    setPage(1);
  }, [
    period,
    from,
    to,
    status,
    model,
    provider,
    requestId,
    props.listView?.query,
    props.listView?.sort,
  ]);

  // Even with the same first ID, a refresh can change filters, rows or offsets.
  useEffect(() => {
    setRemotePages({});
  }, [requests.data]);

  const loadedCount = loadedRows.length;
  const totalDenominator = isServerPageable
    ? Math.max(props.requestsTotalCount ?? 0, loadedCount)
    : loadedCount;
  const effectiveTotal = isServerPageable
    ? Math.max(props.requestsTotalCount ?? 0, visible.length)
    : visible.length;
  const pageCount = Math.max(1, Math.ceil(effectiveTotal / REQUEST_PAGE_SIZE));
  const currentPage = Math.min(page, pageCount);
  const sliceStart = (currentPage - 1) * REQUEST_PAGE_SIZE;
  const expectedSliceLen = Math.max(
    0,
    Math.min(REQUEST_PAGE_SIZE, effectiveTotal - sliceStart),
  );
  const localSlice = (isServerPageable ? requests.data ?? [] : visible)
    .slice(sliceStart, sliceStart + REQUEST_PAGE_SIZE);
  const needsRemoteFetch =
    isServerPageable &&
    expectedSliceLen > 0 &&
    localSlice.length < expectedSliceLen &&
    !remotePages[currentPage];

  useEffect(() => {
    if (
      !needsRemoteFetch ||
      !onLoadRequestRange
    ) {
      return;
    }
    let cancelled = false;
    void onLoadRequestRange(sliceStart, REQUEST_PAGE_SIZE)
      .then((rows) => {
        if (cancelled || !rows) return;
        setRemotePages((prev) => {
          const next = { ...prev, [currentPage]: rows };
          const previousKeys = Object.keys(prev);
          if (previousKeys.length >= MAX_CACHED_REMOTE_PAGES && !prev[currentPage]) {
            delete next[Number(previousKeys[0])];
          }
          return next;
        });
      });
    return () => {
      cancelled = true;
    };
  }, [currentPage, needsRemoteFetch, onLoadRequestRange, sliceStart, requests.data]);

  const pageRows =
    !isServerPageable || localSlice.length >= expectedSliceLen
      ? localSlice
      : (remotePages[currentPage] ?? localSlice);

  return (
    <>
      <ConsoleTitlebarPortal
        leading={
          <div className="nt-operations-topbar-period">
            <SegmentedControl
              name="operations-period"
              hideLabel
              label={t("时间范围", "Time range")}
              value={period}
              onValueChange={setPeriod}
              options={[
                { value: "today", label: t("今天", "Today") },
                { value: "7", label: t("7天", "7 days") },
                { value: "30", label: t("30天", "30 days") },
                { value: "all", label: t("全部", "All") },
                { value: "custom", label: t("自定义", "Custom") },
              ]}
            />
            {period === "custom" && (
              <div className="nt-operations-date-range">
                <Input
                  compact
                  type="date"
                  aria-label={t("开始日期", "Start date")}
                  value={from}
                  onChange={(event) => setFrom(event.target.value)}
                />
                <span>—</span>
                <Input
                  compact
                  type="date"
                  aria-label={t("结束日期", "End date")}
                  value={to}
                  onChange={(event) => setTo(event.target.value)}
                />
              </div>
            )}
          </div>
        }
        search={
          <TitlebarSearchInput
            inputRole="textbox"
            value={requestId}
            onChange={setRequestId}
            ariaLabel={t("请求 ID", "Request ID")}
            clearLabel={t("清除搜索", "Clear search")}
            placeholder={t(
              "搜索模型、服务商、请求 ID",
              "Search model, provider, request ID",
            )}
          />
        }
      />
      {samples && (
        <small className="n-muted">
          {t(
            "演示数据 · 仅用于界面预览，不计入真实请求",
            "Demo data · visual preview only, excluded from real requests",
          )}
        </small>
      )}
      <div className="u-stage-bar nt-operations-request-filters">
        <div className="u-stage-bar__left">
          <SegmentedControl
            name="operations-status"
            hideLabel
            label={t("请求状态", "Request status")}
            value={status}
            onValueChange={setStatus}
            options={[
              { value: "all", label: t("全部", "All") },
              {
                value: "failed",
                label: t(`失败 ${statusCounts.failed}`, `Failed ${statusCounts.failed}`),
              },
              {
                value: "retry",
                label: t(
                  `重试成功 ${statusCounts.retry}`,
                  `Succeeded after retry ${statusCounts.retry}`,
                ),
              },
              {
                value: "mismatch",
                label: t(
                  `模型不符 ${statusCounts.mismatch}`,
                  `Model mismatch ${statusCounts.mismatch}`,
                ),
              },
            ]}
          />
          {props.serverFilterTrigger}
          {(hasLocalFilter || (props.activeServerFilters ?? 0) > 0) && (
            <Button
              compact
              className="u-btn-52"
              onClick={() => {
                setModel("__all");
                setProvider("__all");
                setRequestId("");
                setStatus("all");
                setPeriod("all");
                setFrom("");
                setTo("");
                setPage(1);
                if ((props.activeServerFilters ?? 0) > 0) {
                  props.onRequestFiltersChange({
                    ...OPERATIONS_DEFAULT_REQUEST_FILTERS,
                  });
                  props.onApplyRequestFilters(OPERATIONS_DEFAULT_REQUEST_FILTERS);
                }
              }}
            >
              {t("重置", "Reset")}
            </Button>
          )}
        </div>

        <div className="u-stage-bar__right">
          {props.toolbarTrailing}
          <OperationsPaginationBar
            summary={
              <small className="n-muted">
                {t(
                  `已加载记录：${visible.length} / ${totalDenominator}`,
                  `Loaded records: ${visible.length} / ${totalDenominator}`,
                )}
              </small>
            }
            currentPage={currentPage}
            pageCount={pageCount}
            loading={Boolean(props.requestPageLoading)}
            showPager={effectiveTotal > 0}
            onPageChange={setPage}
            t={t}
          />
        </div>
      </div>
      <OperationsStatusStrip rows={visible} inFlightCount={props.inFlightCount} t={t} />
      <OperationsTrend rows={visible} t={t} />
      {requests.error ? <Notice tone="warning">{requests.error}</Notice> : null}
      {requests.loading && requests.data === null ? (
        <Notice>{t("正在读取…", "Loading…")}</Notice>
      ) : requests.data === null && requests.error ? null : (
        <OperationsRequestTable rows={pageRows} hidePager t={t} />
      )}
    </>
  );
}
