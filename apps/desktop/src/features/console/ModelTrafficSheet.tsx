import { Input } from "@neuro/ui";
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

export type ModelTrafficSheetProps = {
  models: readonly string[];
  traffic?: CardModelTraffic;
  providerId?: string;
  label: string;
  t: TranslateFn;
};

/**
 * V5.1 clean 4-column per-model traffic sheet (`模型 | 可用分格 | 调用数 | 成功率`)
 * shared by provider model-count dialogs and account model-traffic inspection.
 */
export function ModelTrafficSheet({
  models,
  traffic,
  providerId,
  label,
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
        const calls = stats ? stats.requestCount : (traffic?.emptyRequestCount ?? 0);
        const success = stats?.successCount ?? null;
        const rateRatio = calls !== null && calls > 0 && success !== null ? success / calls : null;
        const windows = recentAvailabilityWindows(
          aggregateSuccessWindows([{ successWindows: stats ? [...stats.successWindows] : [] }]),
        );
        const cells = buildProviderAvailabilityCells(windows);
        return {
          model,
          calls: calls ?? 0,
          hasCalls: (stats?.requestCount ?? 0) > 0,
          success,
          rateRatio,
          rateText: formatAggregateRate(rateRatio),
          cells,
        };
      })
      .sort((left, right) => right.calls - left.calls || left.model.localeCompare(right.model));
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

  return (
    <section aria-label={`${label} ${t("模型调用", "model traffic")}`}>
      <div className="nt-cp-traffic-toolbar">
        <div className="nt-ep-view-switch" role="group" aria-label={t("模型筛选", "Filter models")}>
          <button
            type="button"
            aria-pressed={filter === "all"}
            onClick={() => setFilter("all")}
          >
            <span>{t("全部", "All")}</span>
            <span className="nt-ep-view-switch__count">{rows.length}</span>
          </button>
          <button
            type="button"
            aria-pressed={filter === "called"}
            onClick={() => setFilter("called")}
          >
            <span>{t("已调用", "Called")}</span>
            <span className="nt-ep-view-switch__count">{calledCount}</span>
          </button>
        </div>

        <div className="nt-ep-search">
          <Search size={13} aria-hidden="true" />
          <Input
            compact
            type="search"
            aria-label={t("搜索模型", "Search models")}
            placeholder={t("搜索模型…", "Search models…")}
            value={query}
            onChange={(event) => setQuery(event.currentTarget.value)}
          />
          {query ? (
            <button
              type="button"
              className="nt-ep-search__clear"
              aria-label={t("清除搜索", "Clear search")}
              onClick={() => setQuery("")}
            >
              <X size={12} aria-hidden="true" />
            </button>
          ) : null}
        </div>
      </div>

      <div className="nt-dlg-sheet nt-cp-traffic-scroll">
        <table className="nt-ep-table nt-cp-traffic-table">
          <colgroup>
            <col style={{ width: "44%" }} />
            <col style={{ width: "22%" }} />
            <col style={{ width: "17%" }} />
            <col style={{ width: "17%" }} />
          </colgroup>
          <thead>
            <tr>
              <th>{t("模型", "Model")}</th>
              <th>{t("可用分格", "Availability")}</th>
              <th className="nt-ep-col-right">{t("调用数", "Calls")}</th>
              <th className="nt-ep-col-right">{t("成功率", "Success")}</th>
            </tr>
          </thead>
          <tbody>
            {visibleRows.length > 0 ? (
              visibleRows.map((row) => {
                const toneColor =
                  row.rateRatio === null
                    ? "var(--n-muted)"
                    : row.rateRatio >= 0.97
                      ? "var(--n-success)"
                      : row.rateRatio >= 0.8
                        ? "var(--n-warning)"
                        : "var(--n-danger)";
                return (
                  <tr key={row.model} style={{ height: 36 }}>
                    <td
                      className="nt-ep-truncate"
                      style={{ fontFamily: "var(--nt-font-mono)" }}
                      title={row.model}
                    >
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
                      className="nt-ep-col-right nt-cp-num-cell"
                      style={{ color: row.hasCalls ? "var(--n-text)" : "var(--n-muted)" }}
                    >
                      {row.calls.toLocaleString("en-US")}
                    </td>
                    <td
                      className="nt-ep-col-right nt-cp-num-cell"
                      style={{ color: toneColor }}
                      title={
                        row.hasCalls && row.success !== null
                          ? `${row.success.toLocaleString("en-US")} / ${row.calls.toLocaleString("en-US")}`
                          : undefined
                      }
                    >
                      {row.rateText}
                    </td>
                  </tr>
                );
              })
            ) : (
              <tr>
                <td colSpan={4} className="nt-ep-empty" style={{ padding: "28px 16px" }}>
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
