import {
  OperationsRequestTable,
  REQUEST_PAGE_SIZE,
  requestOrigin,
} from "./OperationsRequestTable";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Button, Input, SegmentedControl } from "@neuro/ui";
import type { ConsoleRequestAudit } from "../../api/contracts";
import { OperationsPaginationBar } from "./OperationsPaginationBar";
import { OperationsTrend } from "./OperationsTrend";
import { OperationsStatusStrip } from "./OperationsStatusStrip";
import type {
  OperationsWorkspaceProps,
  OperationsRequestFilterDraft,
} from "./operations-contracts";
import { isRequestModelMismatch, Panel } from "./OperationsPrimitives";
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
  const inFlightPagesRef = useRef<Set<number>>(new Set());

  const visible = useMemo(() => {
    const query = requestId.trim().toLowerCase();
    return (requests.data ?? []).filter((row) => {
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
        (status === "all" ||
          (status === "failed"
            ? row.status === "failed"
            : status === "mismatch"
              ? isRequestModelMismatch(row)
              : row.status === "completed" &&
                Number(row.routeTrace?.routeAttemptCount) > 1)) &&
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
  }, [requests.data, period, from, to, status, model, provider, requestId]);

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

  // Clear cached non-contiguous slices when a full refresh replaces the head row.
  const headRowId = requests.data?.[0]?.id ?? null;
  useEffect(() => {
    setRemotePages({});
    inFlightPagesRef.current.clear();
  }, [headRowId]);

  const loadedCount = requests.data?.length ?? 0;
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
  const localSlice = visible.slice(sliceStart, sliceStart + REQUEST_PAGE_SIZE);
  const needsRemoteFetch =
    isServerPageable &&
    expectedSliceLen > 0 &&
    localSlice.length < expectedSliceLen &&
    !remotePages[currentPage];

  useEffect(() => {
    if (
      !needsRemoteFetch ||
      !onLoadRequestRange ||
      inFlightPagesRef.current.has(currentPage)
    ) {
      return;
    }
    inFlightPagesRef.current.add(currentPage);
    let cancelled = false;
    void onLoadRequestRange(sliceStart, REQUEST_PAGE_SIZE)
      .then((rows) => {
        if (cancelled || !rows) return;
        setRemotePages((prev) => {
          const next = { ...prev, [currentPage]: rows };
          const keys = Object.keys(next).map(Number);
          if (keys.length > MAX_CACHED_REMOTE_PAGES) {
            delete next[keys[0]];
          }
          return next;
        });
      })
      .finally(() => {
        inFlightPagesRef.current.delete(currentPage);
      });
    return () => {
      cancelled = true;
    };
  }, [currentPage, needsRemoteFetch, onLoadRequestRange, sliceStart]);

  const pageRows =
    !isServerPageable || localSlice.length >= expectedSliceLen
      ? localSlice
      : (remotePages[currentPage] ?? localSlice);

  return (
    <>
      {samples && (
        <small className="n-muted">
          {t(
            "演示数据 · 仅用于界面预览，不计入真实请求",
            "Demo data · visual preview only, excluded from real requests",
          )}
        </small>
      )}
      <div className="nt-operations-request-filters">
        <SegmentedControl
          name="operations-period"
          hideLabel
          label={t("时间范围", "Time range")}
          value={period}
          onValueChange={setPeriod}
          options={[
            { value: "today", label: t("今天", "Today") },
            { value: "7", label: t("7 天", "7 days") },
            { value: "30", label: t("30 天", "30 days") },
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
        <SegmentedControl
          name="operations-status"
          hideLabel
          label={t("请求状态", "Request status")}
          value={status}
          onValueChange={setStatus}
          options={[
            { value: "all", label: t("全部", "All") },
            { value: "failed", label: t("失败", "Failed") },
            {
              value: "retry",
              label: t("重试后成功", "Succeeded after retry"),
            },
            {
              value: "mismatch",
              label: t("模型不符", "Model mismatch"),
            },
          ]}
        />
        <div className="nt-operations-filter-spacer" />
        <Input
          compact
          aria-label={t("请求 ID", "Request ID")}
          placeholder={t(
            "搜索模型、服务商、请求 ID",
            "Search model, provider, request ID",
          )}
          value={requestId}
          onChange={(event) => setRequestId(event.target.value)}
        />
        <Button
          compact
          onClick={() => {
            setModel("__all");
            setProvider("__all");
            setRequestId("");
            setStatus("all");
            setPeriod("all");
            setFrom("");
            setTo("");
            setPage(1);
          }}
        >
          {t("重置", "Reset")}
        </Button>
      </div>
      <OperationsStatusStrip rows={visible} t={t} />
      <OperationsTrend rows={visible} t={t} />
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
        loading={Boolean(props.requestPageLoading) || needsRemoteFetch}
        showPager={effectiveTotal > 0}
        onPageChange={setPage}
        t={t}
      />
      <Panel
        emptyLabel={t("没有匹配的请求", "No matching requests")}
        state={requests}
        t={t}
        title={t("请求列表", "Requests")}
      >
        {() => <OperationsRequestTable rows={pageRows} hidePager t={t} />}
      </Panel>
    </>
  );
}
