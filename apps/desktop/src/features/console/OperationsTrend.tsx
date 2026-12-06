import { useMemo, useState } from "react";
import { SegmentedControl } from "@neuro/ui";
import { ChartNoAxesColumn, ChartLine } from "lucide-react";
import type { ConsoleRequestAudit } from "../../api/contracts";
import type { TranslateFn } from "./operations-contracts";
import { computeSpeedTps, formatTimeShort } from "./OperationsPrimitives";
import { requestOrigin } from "./OperationsRequestTable";
import "./OperationsHoverDetail.css";

const colors = ["var(--n-signal)", "var(--n-info)", "var(--n-success)", "var(--n-danger)", "var(--n-warning)", "var(--n-muted)"];

function formatMetricValue(metric: string, value: number): string {
  if (metric === "cost") return `$${value.toFixed(4)}`;
  if (metric === "speed") return `${value.toFixed(1)} t/s`;
  return Math.round(value).toLocaleString("en-US");
}

/** Both chart styles project the same time buckets and category totals, with instant V2 hover micro-cards. */
export function OperationsTrend({ rows, t }: { rows: ConsoleRequestAudit[]; t: TranslateFn }) {
  const [metric, setMetric] = useState("tokens");
  const [group, setGroup] = useState("model");
  const [chart, setChart] = useState("bar");
  const [hoveredBucket, setHoveredBucket] = useState<number | null>(null);

  const series = useMemo(() => {
    const points = new Map<number, Map<string, { sum: number; count: number }>>();
    const totals = new Map<string, { sum: number; count: number }>();
    for (const row of rows) {
      const time = Date.parse(row.createdAt);
      const value =
        metric === "tokens"
          ? row.totalTokens
          : metric === "cache"
            ? row.cacheReadInputTokens
            : metric === "cost"
              ? typeof row.costMicros === "number" && row.costMicros >= 0
                ? row.costMicros / 1_000_000
                : null
              : metric === "speed"
                ? computeSpeedTps(row.completionTokens, row.durationMs)
                : 1;
      if (!Number.isFinite(time) || typeof value !== "number" || !Number.isFinite(value)) continue;
      const provider = requestOrigin(row).provider ?? t("未记录", "Unknown");
      const model = row.resolvedModel ?? row.requestedModel ?? t("未记录", "Unknown");
      const label = group === "provider" ? provider : group === "combined" ? `${model} · ${provider}` : model;
      const minute = Math.floor(time / 60000) * 60000;
      const bucket = points.get(minute) ?? new Map<string, { sum: number; count: number }>();
      const prev = bucket.get(label) ?? { sum: 0, count: 0 };
      bucket.set(label, { sum: prev.sum + value, count: prev.count + 1 });
      points.set(minute, bucket);
      const prevTotal = totals.get(label) ?? { sum: 0, count: 0 };
      totals.set(label, { sum: prevTotal.sum + value, count: prevTotal.count + 1 });
    }
    const times = [...points.keys()].sort((a, b) => a - b);
    const scoreOf = (entry: { sum: number; count: number }) =>
      metric === "speed" ? entry.sum / Math.max(1, entry.count) : entry.sum;
    // Bound SVG complexity without dropping the contribution of smaller categories.
    const ranked = [...totals].sort((a, b) => scoreOf(b[1]) - scoreOf(a[1]));
    const labels = ranked.slice(0, 11).map(([label]) => [label]);
    if (ranked.length > 11) labels.push(ranked.slice(11).map(([label]) => label));
    const groups = labels.map((members, index) => {
      const totalSum = members.reduce((acc, label) => acc + totals.get(label)!.sum, 0);
      const totalCount = members.reduce((acc, label) => acc + totals.get(label)!.count, 0);
      return {
        label: members.length > 1 ? t("其他", "Other") : members[0],
        color: colors[index % colors.length],
        total: metric === "speed" ? totalSum / Math.max(1, totalCount) : totalSum,
        values: times.map((time) => {
          const bucket = points.get(time)!;
          const sum = members.reduce((acc, label) => acc + (bucket.get(label)?.sum ?? 0), 0);
          const count = members.reduce((acc, label) => acc + (bucket.get(label)?.count ?? 0), 0);
          return count === 0 ? 0 : metric === "speed" ? sum / count : sum;
        }),
      };
    });
    const bucketMeans = metric === "speed" ? times.map((time) => {
      let sum = 0;
      let count = 0;
      for (const sample of points.get(time)!.values()) {
        sum += sample.sum;
        count += sample.count;
      }
      return sum / count;
    }) : null;
    return { times, groups, bucketMeans };
  }, [rows, metric, group, t]);

  const { times, groups } = series;
  const totals = times.map((_, index) => groups.reduce((sum, item) => sum + item.values[index], 0));
  const peak = Math.max(metric === "cost" ? 0.0001 : 1, ...totals);
  const x = (index: number) => 54 + ((index + 0.5) * 918) / Math.max(1, times.length);
  const y = (value: number) => 86 - (value / peak) * 74;
  const below = (groupIndex: number, index: number) =>
    groups.slice(0, groupIndex).reduce((sum, item) => sum + item.values[index], 0);

  const safeHover =
    hoveredBucket !== null && hoveredBucket >= 0 && hoveredBucket < times.length
      ? hoveredBucket
      : null;

  return (
    <section className="nt-operations-trend" aria-label={t("请求分布图", "Request distribution")}>
      <div className="nt-operations-trend-toolbar">
        <div className="nt-operations-chart-controls">
          <SegmentedControl
            name="operations-metric"
            hideLabel
            label={t("统计指标", "Metric")}
            value={metric}
            onValueChange={setMetric}
            options={[
              { value: "tokens", label: "Token" },
              { value: "cache", label: t("缓存", "Cache") },
              { value: "cost", label: t("费用", "Cost") },
              { value: "requests", label: t("请求", "Requests") },
              { value: "speed", label: t("速度", "Speed") },
            ]}
          />
          <div className="nt-operations-chart-types" role="group" aria-label={t("图表类型", "Chart type")}>
            <button
              type="button"
              aria-label={t("柱状图", "Bar chart")}
              title={t("柱状图", "Bar chart")}
              aria-pressed={chart === "bar"}
              onClick={() => setChart("bar")}
            >
              <ChartNoAxesColumn size={15} />
            </button>
            <button
              type="button"
              aria-label={t("折线图", "Line chart")}
              title={t("折线图", "Line chart")}
              aria-pressed={chart === "line"}
              onClick={() => setChart("line")}
            >
              <ChartLine size={15} />
            </button>
          </div>
        </div>
        <div className="nt-operations-trend-right">
          {groups.length > 0 && (
            <div className="nt-operations-chart-legend">
              {groups.map((item) => (
                <span key={item.label} title={item.label}>
                  <i style={{ background: item.color }} />
                  <span className="nt-operations-chart-legend__label">{item.label}</span>
                  <strong>{formatMetricValue(metric, item.total)}</strong>
                </span>
              ))}
            </div>
          )}
          <div className="nt-operations-chart-breakdown">
            <SegmentedControl
              name="operations-group"
              hideLabel
              label={t("拆分维度", "Breakdown")}
              value={group}
              onValueChange={setGroup}
              options={[
                { value: "model", label: t("模型", "Model") },
                { value: "combined", label: t("模型·供应商", "Model · provider") },
                { value: "provider", label: t("供应商", "Provider") },
              ]}
            />
          </div>
        </div>
      </div>
      <div
        className="nt-operations-chart-viewport"
        onMouseLeave={() => setHoveredBucket(null)}
      >
        {times.length ? (
          <div className="nt-operations-series-chart">
            <svg
              viewBox="0 0 1000 104"
              role="img"
              aria-label={
                chart === "line"
                  ? t("每分钟请求趋势", "Per-minute request trend")
                  : t("每分钟分类柱状图", "Per-minute grouped bars")
              }
            >
              <path d="M54 10V86H972" fill="none" stroke="var(--n-line)" />
              {safeHover !== null ? (
                <line
                  x1={x(safeHover)}
                  y1={10}
                  x2={x(safeHover)}
                  y2={86}
                  stroke="var(--n-signal)"
                  strokeDasharray="2 2"
                  opacity="0.55"
                />
              ) : null}
              {groups.map((item, groupIndex) => {
                const tops = item.values.map((value, index) => [
                  x(index),
                  y(below(groupIndex, index) + value),
                ]);
                const bottoms = item.values
                  .map((_, index) => [x(index), y(below(groupIndex, index))])
                  .reverse();
                return (
                  <g key={item.label} data-series={item.label}>
                    {chart === "line" ? (
                      <>
                        <polygon
                          points={[...tops, ...bottoms].map((point) => point.join(",")).join(" ")}
                          fill={item.color}
                          opacity="0.12"
                        />
                        <polyline
                          points={tops.map((point) => point.join(",")).join(" ")}
                          fill="none"
                          stroke={item.color}
                          strokeWidth="2"
                        />
                        {tops.map(([cx, cy], index) => (
                          <circle
                            key={times[index]}
                            cx={cx}
                            cy={cy}
                            r={safeHover === index ? "4" : "2.75"}
                            fill={item.color}
                          >
                            <title>{`${item.label} · ${new Date(times[index]).toLocaleString()}: ${formatMetricValue(metric, item.values[index])}`}</title>
                          </circle>
                        ))}
                      </>
                    ) : (
                      item.values.map((value, index) => {
                        const width = Math.max(1, Math.min(28, (918 / times.length) * 0.68));
                        return (
                          <rect
                            key={times[index]}
                            x={x(index) - width / 2}
                            y={y(below(groupIndex, index) + value)}
                            width={width}
                            height={(value / peak) * 74}
                            fill={item.color}
                          >
                            <title>{`${item.label} · ${new Date(times[index]).toLocaleString()}: ${formatMetricValue(metric, value)}`}</title>
                          </rect>
                        );
                      })
                    )}
                  </g>
                );
              })}
              {/* Full-height transparent hit bands so hovering anywhere in a time bucket pops up its micro-card */}
              {times.map((time, index) => {
                const slotWidth = 918 / Math.max(1, times.length);
                return (
                  <rect
                    key={`hit-${time}`}
                    x={54 + index * slotWidth}
                    y={10}
                    width={slotWidth}
                    height={76}
                    fill="transparent"
                    onMouseEnter={() => setHoveredBucket(index)}
                  />
                );
              })}
              <text x="54" y="100">{formatTimeShort(new Date(times[0]).toISOString())}</text>
              <text x="972" y="100" textAnchor="end">
                {formatTimeShort(new Date(times.at(-1)!).toISOString())}
              </text>
              <text x="46" y="18" textAnchor="end">{formatMetricValue(metric, peak)}</text>
            </svg>
            {safeHover !== null ? (
              <div
                className="nt-ops-chart-hover-card"
                style={
                  safeHover > times.length / 2
                    ? { right: 12 }
                    : { left: 58 }
                }
              >
                <div className="nt-ops-chart-hover-card__head">
                  <span className="n-muted">
                    {formatTimeShort(new Date(times[safeHover]).toISOString())}
                  </span>
                  <strong>
                    {series.bucketMeans
                      ? `${t("平均", "Avg")} ${formatMetricValue(metric, series.bucketMeans[safeHover])}`
                      : formatMetricValue(metric, totals[safeHover])}
                  </strong>
                </div>
                {groups
                  .filter((item) => item.values[safeHover] > 0)
                  .slice(0, 4)
                  .map((item) => (
                    <div key={item.label} className="nt-ops-chart-hover-card__row">
                      <span className="nt-ops-chart-hover-card__name">
                        <i style={{ background: item.color }} />
                        <span className="nt-ep-truncate">{item.label}</span>
                      </span>
                      <span>{formatMetricValue(metric, item.values[safeHover])}</span>
                    </div>
                  ))}
              </div>
            ) : null}
          </div>
        ) : (
          <div className="nt-operations-chart-empty">
            {rows.length
              ? t("这些请求没有可用的用量数据", "No usage data for these requests")
              : t("这段时间没有已加载的请求", "No loaded requests in this period")}
          </div>
        )}
      </div>
    </section>
  );
}
