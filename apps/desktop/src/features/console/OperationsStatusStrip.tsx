import * as Tooltip from "@radix-ui/react-tooltip";
import type { ReactNode } from "react";
import type { ConsoleRequestAudit } from "../../api/contracts";
import type { TranslateFn } from "./operations-contracts";
import { HoverCardHeader, HoverDetailCard, type HoverBadgeTone } from "./OperationsHoverDetail";
import { formatCostMicros, isRequestModelMismatch } from "./OperationsPrimitives";

/** Summary, chart and table use the same loaded audit scope without fabricating missing usage. */
export function OperationsStatusStrip({
  rows,
  inFlightCount,
  t,
}: {
  rows: ConsoleRequestAudit[];
  inFlightCount?: number | null;
  t: TranslateFn;
}) {
  const sumNum = (field: "totalTokens" | "promptTokens" | "completionTokens"): number | null => {
    if (!rows.length) return null;
    const values = rows.map((row) => row[field]);
    return values.every((value) => typeof value === "number")
      ? values.reduce<number>((total, value) => total + (value ?? 0), 0)
      : null;
  };
  const sum = (field: "totalTokens" | "promptTokens" | "completionTokens") => {
    const val = sumNum(field);
    return val === null ? "—" : val.toLocaleString("en-US");
  };

  const completed = rows.filter((row) => row.status === "completed").length;
  const failed = rows.filter((row) => row.status === "failed").length;
  const mismatched = rows.filter(isRequestModelMismatch).length;
  const successRate =
    rows.length > 0 ? `${((completed / rows.length) * 100).toFixed(1)}%` : "—";

  const baseRequestDetail =
    failed > 0 && mismatched > 0
      ? t(`${failed} 失败 · ${mismatched} 模型不符`, `${failed} failed · ${mismatched} model mismatch`)
      : failed > 0
        ? t(`${failed} 个失败`, `${failed} failed`)
        : mismatched > 0
          ? t(`${mismatched} 个模型不符`, `${mismatched} model mismatch`)
          : t("没有失败", "No failures");
  const requestDetail =
    typeof inFlightCount === "number" && inFlightCount > 0
      ? `${t(`${inFlightCount} 进行中`, `${inFlightCount} running`)} · ${baseRequestDetail}`
      : baseRequestDetail;

  const pricedRows = rows.filter(
    (row) => typeof row.costMicros === "number" && Number.isFinite(row.costMicros) && row.costMicros >= 0,
  );
  const totalCostMicros = pricedRows.reduce((acc, row) => acc + (row.costMicros ?? 0), 0);
  const maxCostMicros = pricedRows.reduce(
    (max, row) => Math.max(max, row.costMicros ?? 0),
    0,
  );
  const costValue = pricedRows.length > 0 ? formatCostMicros(totalCostMicros) : "—";
  const avgCostValue =
    pricedRows.length > 0
      ? formatCostMicros(Math.round(totalCostMicros / pricedRows.length))
      : "—";
  const costDetail =
    pricedRows.length > 0
      ? pricedRows.length === rows.length
        ? t("已结算费用合计", "Settled cost total")
        : t(`${pricedRows.length}/${rows.length} 条含计费`, `${pricedRows.length}/${rows.length} billed`)
      : t("暂无计费数据", "Billing unavailable");

  const cacheRows = rows.filter(
    (row) =>
      typeof row.cacheReadInputTokens === "number" &&
      row.cacheReadInputTokens >= 0 &&
      typeof row.promptTokens === "number" &&
      row.promptTokens > 0,
  );
  const cacheReadSum = cacheRows.reduce((acc, row) => acc + (row.cacheReadInputTokens ?? 0), 0);
  const cacheWriteSum = cacheRows.reduce((acc, row) => acc + (row.cacheCreationInputTokens ?? 0), 0);
  const cacheBaseSum = cacheRows.reduce((acc, row) => {
    const prompt = row.promptTokens ?? 0;
    const read = row.cacheReadInputTokens ?? 0;
    return acc + (read > prompt ? prompt + read + (row.cacheCreationInputTokens ?? 0) : prompt);
  }, 0);
  const cacheValue =
    cacheRows.length > 0 && cacheBaseSum > 0
      ? `${((cacheReadSum / cacheBaseSum) * 100).toFixed(1)}%`
      : "—";
  const cacheDetail =
    cacheRows.length > 0
      ? t(`缓存读取 ${cacheReadSum.toLocaleString("en-US")}`, `Cache read ${cacheReadSum.toLocaleString("en-US")}`)
      : t("暂无缓存用量", "Cache usage unavailable");

  const timedRows = rows.filter(
    (row) =>
      typeof row.completionTokens === "number" &&
      row.completionTokens > 0 &&
      typeof row.durationMs === "number" &&
      row.durationMs > 0,
  );
  const totalCompletion = timedRows.reduce((acc, row) => acc + (row.completionTokens ?? 0), 0);
  const totalDurationSec = timedRows.reduce((acc, row) => acc + (row.durationMs ?? 0) / 1000, 0);
  const speedValue =
    timedRows.length > 0 && totalDurationSec > 0
      ? `${(totalCompletion / totalDurationSec).toFixed(1)} t/s`
      : "—";
  const speedDetail =
    timedRows.length > 0
      ? t(`${timedRows.length} 条有效计时`, `${timedRows.length} timed outputs`)
      : t("暂无流式计时", "Stream timing unavailable");

  const totalTokNum = sumNum("totalTokens");
  const avgTokText =
    totalTokNum !== null && rows.length > 0
      ? Math.round(totalTokNum / rows.length).toLocaleString("en-US")
      : "—";

  const metrics: Array<{
    label: string;
    value: string;
    detail: string;
    renderHover: () => ReactNode;
  }> = [
    {
      label: "Token",
      value: sum("totalTokens"),
      detail: t(
        `输入 ${sum("promptTokens")} · 输出 ${sum("completionTokens")}`,
        `Input ${sum("promptTokens")} · Output ${sum("completionTokens")}`,
      ),
      renderHover: () => (
        <div className="nt-request-hover-body">
          <HoverCardHeader title={t("Token 用量拆解", "Token breakdown")} badge={sum("totalTokens")} tone="info" />
          <dl className="nt-request-hover-dl">
            <div><dt>{t("输入 Token", "Input tokens")}</dt><dd>{sum("promptTokens")}</dd></div>
            <div><dt>{t("输出 Token", "Output tokens")}</dt><dd>{sum("completionTokens")}</dd></div>
            <div><dt>{t("单均 Token", "Avg / request")}</dt><dd>{avgTokText}</dd></div>
          </dl>
        </div>
      ),
    },
    {
      label: t("请求", "Requests"),
      value: String(rows.length),
      detail: requestDetail,
      renderHover: () => {
        const tone: HoverBadgeTone = failed > 0 ? "danger" : mismatched > 0 ? "warn" : "ok";
        return (
          <div className="nt-request-hover-body">
            <HoverCardHeader title={t("请求状态分布", "Request breakdown")} badge={successRate} tone={tone} />
            <dl className="nt-request-hover-dl">
              <div><dt>{t("成功 / 总计", "Completed / Total")}</dt><dd>{completed} / {rows.length}</dd></div>
              <div><dt>{t("失败请求", "Failed")}</dt><dd>{failed}</dd></div>
              <div><dt>{t("模型不符", "Model mismatch")}</dt><dd>{mismatched}</dd></div>
              {typeof inFlightCount === "number" ? (
                <div><dt>{t("实时进行中", "In flight")}</dt><dd>{inFlightCount}</dd></div>
              ) : null}
            </dl>
          </div>
        );
      },
    },
    {
      label: t("费用", "Cost"),
      value: costValue,
      detail: costDetail,
      renderHover: () => (
        <div className="nt-request-hover-body">
          <HoverCardHeader title={t("费用结算拆解", "Cost breakdown")} badge={costValue} tone="info" />
          <dl className="nt-request-hover-dl">
            <div><dt>{t("含计费记录", "Billed records")}</dt><dd>{pricedRows.length} / {rows.length}</dd></div>
            <div><dt>{t("单均费用", "Avg / billed")}</dt><dd>{avgCostValue}</dd></div>
            <div><dt>{t("最高单笔", "Peak request")}</dt><dd>{pricedRows.length > 0 ? formatCostMicros(maxCostMicros) : "—"}</dd></div>
          </dl>
        </div>
      ),
    },
    {
      label: t("缓存命中率", "Cache hit rate"),
      value: cacheValue,
      detail: cacheDetail,
      renderHover: () => (
        <div className="nt-request-hover-body">
          <HoverCardHeader
            title={t("缓存命中明细", "Cache hit details")}
            badge={cacheValue}
            tone={cacheRows.length > 0 ? "ok" : "muted"}
          />
          <dl className="nt-request-hover-dl">
            <div><dt>{t("缓存读取", "Cache read")}</dt><dd>{cacheRows.length > 0 ? cacheReadSum.toLocaleString("en-US") : "—"}</dd></div>
            <div><dt>{t("缓存创建", "Cache write")}</dt><dd>{cacheRows.length > 0 ? cacheWriteSum.toLocaleString("en-US") : "—"}</dd></div>
            <div><dt>{t("有效样本数", "Sampled rows")}</dt><dd>{cacheRows.length} / {rows.length}</dd></div>
          </dl>
        </div>
      ),
    },
    {
      label: t("输出速度", "Output speed"),
      value: speedValue,
      detail: speedDetail,
      renderHover: () => (
        <div className="nt-request-hover-body">
          <HoverCardHeader title={t("流式吞吐拆解", "Throughput details")} badge={speedValue} tone="info" />
          <dl className="nt-request-hover-dl">
            <div><dt>{t("有效计时条数", "Timed rows")}</dt><dd>{timedRows.length} / {rows.length}</dd></div>
            <div><dt>{t("累计输出 Token", "Timed output")}</dt><dd>{timedRows.length > 0 ? totalCompletion.toLocaleString("en-US") : "—"}</dd></div>
            <div><dt>{t("累计生成耗时", "Total duration")}</dt><dd>{timedRows.length > 0 ? `${totalDurationSec.toFixed(1)}s` : "—"}</dd></div>
          </dl>
        </div>
      ),
    },
  ];

  return (
    <Tooltip.Provider delayDuration={140} skipDelayDuration={100}>
      <div className="nt-operations-overview" aria-label={t("统计当前已加载的请求", "Currently loaded requests")}>
        <div className="nt-operations-dashboard">
          {metrics.map((metric) => (
            <HoverDetailCard
              key={metric.label}
              className="nt-request-hover-trigger--kpi"
              renderDetail={metric.renderHover}
            >
              <dl className="nt-operations-dashboard-group">
                <dt>{metric.label}</dt>
                <dd>{metric.value}</dd>
                <small>{metric.detail}</small>
              </dl>
            </HoverDetailCard>
          ))}
        </div>
      </div>
    </Tooltip.Provider>
  );
}
