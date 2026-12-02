import { Switch } from "@neuro/ui";
import { SlidersHorizontal } from "lucide-react";
import type { EntitlementModelRow } from "./entitlementPoolViewModel";
import type { TranslateFn } from "./credentialGroupsWorkspaceTypes";

export type EntitlementModelsTableProps = {
  t: TranslateFn;
  models: readonly EntitlementModelRow[];
  query: string;
  locked: boolean;
  onToggleModelEnabled: (model: string, enabled: boolean) => void;
  onOpenAdvanced: (model: string) => void;
};

export function EntitlementModelsTable({
  t,
  models,
  query,
  locked,
  onToggleModelEnabled,
  onOpenAdvanced,
}: EntitlementModelsTableProps) {
  const normalizedQuery = query.trim().toLowerCase();
  const filtered = models.filter((item) => {
    if (!normalizedQuery) return true;
    const sourcesText = item.sources.map((s) => s.poolName).join(" ");
    return `${item.model} ${sourcesText}`.toLowerCase().includes(normalizedQuery);
  });

  if (filtered.length === 0) {
    return (
      <div className="nt-ep-empty">
        <p className="n-muted">
          {normalizedQuery ? t("无匹配项", "No matches") : t("暂无模型", "No models")}
        </p>
      </div>
    );
  }

  return (
    <table className="nt-ep-table" aria-label={t("可用模型", "Available models")}>
      <colgroup>
        <col style={{ width: "34%" }} />
        <col style={{ width: "38%" }} />
        <col style={{ width: "14%" }} />
        <col style={{ width: "14%" }} />
      </colgroup>
      <thead>
        <tr>
          <th scope="col">{t("模型", "Model")}</th>
          <th scope="col">{t("来源", "Sources")}</th>
          <th scope="col" className="nt-ep-col-right">
            {t("可用号", "Accounts")}
          </th>
          <th scope="col" className="nt-ep-col-right">
            {t("操作", "Actions")}
          </th>
        </tr>
      </thead>
      <tbody>
        {filtered.map((item) => {
          const dim = !item.callable ? "nt-ep-dim" : "";
          return (
            <tr key={item.model} className="nt-ep-model-row">
              <td className={dim}>
                <div style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}>
                  <span
                    className="nt-ep-tab__dot"
                    data-tone={item.callable ? "active" : undefined}
                    aria-hidden="true"
                  />
                  <span
                    className="nt-ep-truncate"
                    style={{ fontFamily: "var(--nt-font-mono)", fontWeight: 500 }}
                    title={item.model}
                  >
                    {item.model}
                  </span>
                </div>
              </td>
              <td className={dim}>
                <div className="nt-ep-source-pills">
                  {item.sources.map((src) => (
                    <span
                      key={src.poolId}
                      className="nt-ep-source-pill"
                      data-empty={src.activeCount === 0 ? "true" : undefined}
                    >
                      <span>{src.poolName}</span>
                      <span
                        className="n-muted nt-directory-cell-num"
                        style={{ fontFamily: "var(--nt-font-mono)" }}
                      >
                        {src.activeCount}/{src.totalCount}
                      </span>
                    </span>
                  ))}
                </div>
              </td>
              <td
                className={`nt-ep-col-right nt-directory-cell-num ${dim}`}
                style={{ fontFamily: "var(--nt-font-mono)" }}
              >
                {item.activeAccountCount > 0 ? (
                  item.activeAccountCount === item.totalAccountCount ? (
                    <strong>{item.activeAccountCount}</strong>
                  ) : (
                    <>
                      <strong>{item.activeAccountCount}</strong>
                      <span className="n-muted">/{item.totalAccountCount}</span>
                    </>
                  )
                ) : (
                  <span style={{ color: "var(--n-signal)" }}>0/{item.totalAccountCount}</span>
                )}
              </td>
              <td className="nt-ep-col-right">
                <div className="nt-ep-row-actions">
                  <Switch
                    aria-label={t(`${item.model} 启用`, `${item.model} enabled`)}
                    checked={item.modelEnabled}
                    disabled={locked}
                    onChange={(e) => onToggleModelEnabled(item.model, e.target.checked)}
                  />
                  <button
                    type="button"
                    className={`nt-ep-icon-btn${item.hasOverride ? " nt-ep-icon-btn--active" : ""}`}
                    title={t("高级配置", "Advanced")}
                    aria-label={t(`${item.model} 高级配置`, `${item.model} advanced`)}
                    onClick={() => onOpenAdvanced(item.model)}
                  >
                    <SlidersHorizontal size={13} aria-hidden="true" />
                  </button>
                </div>
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
