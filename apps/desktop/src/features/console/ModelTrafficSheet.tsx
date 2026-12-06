import { Search, X } from "lucide-react";
import { useMemo, useState } from "react";
import type { TranslateFn } from "./accountCardTypes";
import { AvailabilityHeatmap } from "./AvailabilityHeatmap";
import { recentAvailabilityWindows } from "./availabilityWindows";
import type { CardModelTraffic } from "./cardModelTraffic";
import { ModelDisplayName } from "./ModelDisplayName";
import {
  aggregateSuccessWindows,
  buildProviderAvailabilityCells,
  formatAggregateRate,
} from "./providerCardMetrics";
import "./ModelTrafficSheet.css";

export type ModelTrafficSheetProps = {
  models: readonly string[];
  traffic?: CardModelTraffic;
  providerId?: string;
  label: string;
  inHeaderRight?: boolean;
  t: TranslateFn;
};

/**
 * V2 Model Traffic Sheet:
 * - `inHeaderRight` (Modal 4 `模型调用`, 480px): merges `[全部 N | 已调用 M]` + `24px` `[🔍 搜索…]`
 *   into the modal header right slot and renders a flush edge-to-edge 4-col left-aligned table.
 * - Inline (`编辑账号 -> 调用` tab, 420px): renders compact `28px` rounded rows inside `--u-track`.
 */
export function ModelTrafficSheet({
  models,
  traffic,
  providerId,
  label,
  inHeaderRight = false,
  t,
}: ModelTrafficSheetProps) {
  const [filter, setFilter] = useState<"all" | "called">("all");
  const [query, setQuery] = useState("");

  const uniqueModels = useMemo(() => {
    const combined = new Set<string>(models);
    if (traffic?.models) {
      for (const key of traffic.models.keys()) {
        combined.add(key);
      }
    }
    return [...combined];
  }, [models, traffic]);

  const rows = useMemo(() => {
    return uniqueModels
      .map((model) => {
        const stats = traffic?.models.get(model);
        const calls = stats ? stats.requestCount : (traffic?.emptyRequestCount ?? null);
        const success = stats?.successCount ?? null;
        const rateRatio = calls !== null && calls > 0 && success !== null ? success / calls : null;
        const windows = recentAvailabilityWindows(
          aggregateSuccessWindows([{ successWindows: stats ? [...stats.successWindows] : [] }]),
          6,
        );
        const cells = buildProviderAvailabilityCells(windows);
        return {
          model,
          calls,
          callsText: calls === null ? "—" : calls.toLocaleString("en-US"),
          hasCalls: (stats?.requestCount ?? 0) > 0,
          success,
          rateRatio,
          rateText: formatAggregateRate(rateRatio),
          cells,
        };
      })
      .sort(
        (left, right) =>
          (right.calls ?? -1) - (left.calls ?? -1) || left.model.localeCompare(right.model),
      );
  }, [traffic, uniqueModels]);

  const calledCount = useMemo(() => rows.filter((row) => row.hasCalls).length, [rows]);
  const normalizedQuery = query.trim().toLowerCase();
  const visibleRows = useMemo(
    () =>
      rows.filter(
        (row) =>
          (filter !== "called" || row.hasCalls) &&
          (!normalizedQuery || row.model.toLowerCase().includes(normalizedQuery)),
      ),
    [filter, normalizedQuery, rows],
  );

  const toneColorFor = (rateRatio: number | null) =>
    rateRatio === null
      ? "var(--n-muted)"
      : rateRatio >= 0.97
        ? "var(--u-ok, var(--n-success))"
        : rateRatio >= 0.8
          ? "var(--u-warn, var(--n-warning))"
          : "var(--u-danger, var(--n-danger))";

  const controls = (
    <div
      className={
        inHeaderRight ? "u-modal-head-right nt-cp-traffic-head-controls" : "nt-cp-traffic-toolbar"
      }
    >
      <div className="u-segments" role="group" aria-label={t("模型筛选", "Filter models")}>
        <button type="button" aria-pressed={filter === "all"} onClick={() => setFilter("all")}>
          <span>{t("全部", "All")}</span>
          <span className="u-segments__count">{rows.length}</span>
        </button>
        <button
          type="button"
          aria-pressed={filter === "called"}
          onClick={() => setFilter("called")}
        >
          <span>{t("已调用", "Called")}</span>
          <span className="u-segments__count">{calledCount}</span>
        </button>
      </div>

      <div className="nt-cp-traffic-search-box">
        <Search size={12} aria-hidden="true" />
        <input
          type="search"
          className="nt-cp-traffic-search-input"
          aria-label={t("搜索模型", "Search models")}
          placeholder={t("搜索…", "Search…")}
          value={query}
          onChange={(event) => setQuery(event.currentTarget.value)}
        />
        {query ? (
          <button
            type="button"
            className="nt-cp-traffic-search-clear"
            aria-label={t("清除搜索", "Clear search")}
            onClick={() => setQuery("")}
          >
            <X size={11} aria-hidden="true" />
          </button>
        ) : null}
      </div>
    </div>
  );

  if (!inHeaderRight) {
    return (
      <section aria-label={`${label} ${t("模型调用", "model traffic")}`}>
        {rows.length > 0 ? controls : null}
        <div className="nt-cp-traffic-track">
          {visibleRows.length > 0 ? (
            visibleRows.map((row) => (
              <div key={row.model} className="nt-cp-traffic-track-row" title={row.model}>
                <span className="nt-cp-traffic-track-row__name">
                  <ModelDisplayName
                    model={row.model}
                    providerIds={providerId ? [providerId] : []}
                  />
                </span>
                <span className="nt-cp-traffic-track-row__metrics">
                  <AvailabilityHeatmap
                    cells={row.cells}
                    compact
                    label={`${row.model} ${t("热度图", "heatmap")}`}
                    t={t}
                  />
                  <span style={{ color: row.hasCalls ? "var(--n-text)" : "var(--n-muted)" }}>
                    {row.callsText}
                  </span>
                  <span
                    style={{ color: toneColorFor(row.rateRatio) }}
                    title={
                      row.hasCalls && row.success !== null && row.calls !== null
                        ? `${row.success.toLocaleString("en-US")} / ${row.calls.toLocaleString("en-US")}`
                        : undefined
                    }
                  >
                    {row.rateText}
                  </span>
                </span>
              </div>
            ))
          ) : (
            <div style={{ padding: "18px 12px", textAlign: "center" }}>
              <span className="n-muted">
                {rows.length === 0
                  ? t("未声明模型", "No models declared")
                  : t("无匹配模型", "No matching models")}
              </span>
            </div>
          )}
        </div>
      </section>
    );
  }

  return (
    <section aria-label={`${label} ${t("模型调用", "model traffic")}`}>
      {controls}

      <div className="nt-cp-traffic-flush">
        <table className="nt-cp-traffic-flush-table">
          <colgroup>
            <col style={{ width: "44%" }} />
            <col style={{ width: "22%" }} />
            <col style={{ width: "18%" }} />
            <col style={{ width: "16%" }} />
          </colgroup>
          <thead>
            <tr>
              <th>{t("模型", "Model")}</th>
              <th>{t("近期可用", "Availability")}</th>
              <th>{t("调用数", "Calls")}</th>
              <th>{t("成功率", "Success")}</th>
            </tr>
          </thead>
          <tbody>
            {visibleRows.length > 0 ? (
              visibleRows.map((row) => (
                <tr key={row.model}>
                  <td title={row.model}>
                    <ModelDisplayName
                      model={row.model}
                      providerIds={providerId ? [providerId] : []}
                    />
                  </td>
                  <td>
                    <AvailabilityHeatmap
                      cells={row.cells}
                      compact
                      label={`${row.model} ${t("热度图", "heatmap")}`}
                      t={t}
                    />
                  </td>
                  <td
                    className="nt-cp-traffic-mono"
                    style={{ color: row.hasCalls ? "var(--n-text)" : "var(--n-muted)" }}
                  >
                    {row.callsText}
                  </td>
                  <td
                    className="nt-cp-traffic-mono"
                    style={{ color: toneColorFor(row.rateRatio) }}
                    title={
                      row.hasCalls && row.success !== null && row.calls !== null
                        ? `${row.success.toLocaleString("en-US")} / ${row.calls.toLocaleString("en-US")}`
                        : undefined
                    }
                  >
                    {row.rateText}
                  </td>
                </tr>
              ))
            ) : (
              <tr>
                <td colSpan={4} style={{ padding: "28px 16px", textAlign: "center" }}>
                  <span className="n-muted">
                    {rows.length === 0
                      ? t("未声明模型", "No models declared")
                      : t("无匹配模型", "No matching models")}
                  </span>
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </section>
  );
}
