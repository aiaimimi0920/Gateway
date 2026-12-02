import type { ConsoleRequestAudit } from "../../api/contracts";
import type { TranslateFn } from "./operations-contracts";
import { formatCostMicros, isRequestModelMismatch } from "./OperationsPrimitives";

/** Summary, chart and table use the same loaded audit scope without fabricating missing usage. */
export function OperationsStatusStrip({ rows, t }: { rows: ConsoleRequestAudit[]; t: TranslateFn }) {
  const sum = (field: "totalTokens" | "promptTokens" | "completionTokens") => {
    if (!rows.length) return "—";
    const values = rows.map(row => row[field]);
    return values.every(value => typeof value === "number")
      ? values.reduce<number>((total, value) => total + (value ?? 0), 0).toLocaleString("en-US")
      : "—";
  };
  const failed = rows.filter(row => row.status === "failed").length;
  const mismatched = rows.filter(isRequestModelMismatch).length;
  const requestDetail =
    failed > 0 && mismatched > 0
      ? t(`${failed} 失败 · ${mismatched} 模型不符`, `${failed} failed · ${mismatched} model mismatch`)
      : failed > 0
        ? t(`${failed} 个失败`, `${failed} failed`)
        : mismatched > 0
          ? t(`${mismatched} 个模型不符`, `${mismatched} model mismatch`)
          : t("没有失败", "No failures");

  const pricedRows = rows.filter(
    row => typeof row.costMicros === "number" && Number.isFinite(row.costMicros) && row.costMicros >= 0,
  );
  const totalCostMicros = pricedRows.reduce((acc, row) => acc + (row.costMicros ?? 0), 0);
  const costValue = pricedRows.length > 0 ? formatCostMicros(totalCostMicros) : "—";
  const costDetail =
    pricedRows.length > 0
      ? pricedRows.length === rows.length
        ? t("已结算费用合计", "Settled cost total")
        : t(`${pricedRows.length}/${rows.length} 条含计费`, `${pricedRows.length}/${rows.length} billed`)
      : t("暂无计费数据", "Billing unavailable");

  const cacheRows = rows.filter(
    row =>
      typeof row.cacheReadInputTokens === "number" &&
      row.cacheReadInputTokens >= 0 &&
      typeof row.promptTokens === "number" &&
      row.promptTokens > 0,
  );
  const cacheReadSum = cacheRows.reduce((acc, row) => acc + (row.cacheReadInputTokens ?? 0), 0);
  const cacheBaseSum = cacheRows.reduce((acc, row) => {
    const prompt = row.promptTokens ?? 0;
    const read = row.cacheReadInputTokens ?? 0;
    return acc + (read > prompt ? prompt + read + (row.cacheCreationInputTokens ?? 0) : prompt);
  }, 0);
  const cacheValue = cacheRows.length > 0 && cacheBaseSum > 0 ? `${((cacheReadSum / cacheBaseSum) * 100).toFixed(1)}%` : "—";
  const cacheDetail =
    cacheRows.length > 0
      ? t(`缓存读取 ${cacheReadSum.toLocaleString("en-US")}`, `Cache read ${cacheReadSum.toLocaleString("en-US")}`)
      : t("暂无缓存用量", "Cache usage unavailable");

  const timedRows = rows.filter(
    row =>
      typeof row.completionTokens === "number" &&
      row.completionTokens > 0 &&
      typeof row.durationMs === "number" &&
      row.durationMs > 0,
  );
  const totalCompletion = timedRows.reduce((acc, row) => acc + (row.completionTokens ?? 0), 0);
  const totalDurationSec = timedRows.reduce((acc, row) => acc + (row.durationMs ?? 0) / 1000, 0);
  const speedValue = timedRows.length > 0 && totalDurationSec > 0 ? `${(totalCompletion / totalDurationSec).toFixed(1)} t/s` : "—";
  const speedDetail =
    timedRows.length > 0
      ? t(`${timedRows.length} 条有效计时`, `${timedRows.length} timed outputs`)
      : t("暂无流式计时", "Stream timing unavailable");

  const metrics: Array<[string, string, string]> = [
    ["Token", sum("totalTokens"), t(`输入 ${sum("promptTokens")} · 输出 ${sum("completionTokens")}`, `Input ${sum("promptTokens")} · Output ${sum("completionTokens")}`)],
    [t("请求", "Requests"), String(rows.length), requestDetail],
    [t("费用", "Cost"), costValue, costDetail],
    [t("缓存命中率", "Cache hit rate"), cacheValue, cacheDetail],
    [t("输出速度", "Output speed"), speedValue, speedDetail],
  ];
  return (
    <div className="nt-operations-overview" aria-label={t("统计当前已加载的请求", "Currently loaded requests")}>
      <div className="nt-operations-dashboard">
        {metrics.map(([label, value, detail]) => (
          <dl className="nt-operations-dashboard-group" key={label}>
            <dt>{label}</dt>
            <dd>{value}</dd>
            <small>{detail}</small>
          </dl>
        ))}
      </div>
    </div>
  );
}