import { Button } from "@neuro/ui";
import { Search, X } from "lucide-react";
import { memo, useState } from "react";
import { ProviderBrandIcon } from "./ProviderBrandIcon";
import {
  PROVIDER_ACCESS_KINDS,
  providerAccessKind,
  providerAccessKindLabel,
  type ProviderAccessKind,
} from "./providerAccessKind";
import type { ProviderCatalogTemplate } from "./providerCatalog";
import { providerCardVisual } from "./providerCardVisual";
import { templateAdaptationComplete, templateAdaptationPaused } from "./providerTemplateAdaptation";

export type CatalogCategoryFilter = "all" | ProviderAccessKind;

export function catalogTemplateCategory(entry: ProviderCatalogTemplate): ProviderAccessKind {
  if (entry.custom) return "custom";
  if (
    entry.id.endsWith("-oauth") ||
    ["lumalabs-mcp", "lobsterai", "nous-portal"].includes(entry.id)
  ) {
    return "oauth";
  }
  return providerAccessKind({
    providerPreset: entry.preset,
    adapter: entry.adapter,
    protocolProfile: entry.protocolProfile,
  });
}

type Props = {
  t(zh: string, en: string): string;
  category: CatalogCategoryFilter;
  filteredTemplates: readonly ProviderCatalogTemplate[];
  selectedTemplateId: string;
  setCategory(value: CatalogCategoryFilter): void;
  selectTemplate(template: ProviderCatalogTemplate): void;
};

export const ProviderCatalogDirectory = memo(function ProviderCatalogDirectory({
  t,
  category,
  filteredTemplates,
  selectedTemplateId,
  setCategory,
  selectTemplate,
}: Props) {
  const [query, setQuery] = useState("");
  return (
    <aside className="nt-provider-catalog__directory" aria-label={t("服务商目录", "Provider directory")}>
      <div
        className="nt-provider-catalog__categories u-segments"
        role="group"
        aria-label={t("模板分类", "Template group")}
      >
        {(["all", ...PROVIDER_ACCESS_KINDS] as const).map((value) => (
          <button
            type="button"
            key={value}
            aria-pressed={category === value}
            onClick={() => setCategory(value)}
          >
            {value === "all"
              ? t("全部", "All")
              : value === "oauth"
                ? "OAuth"
                : value === "api"
                  ? "API"
                  : providerAccessKindLabel(value, t)}
          </button>
        ))}
      </div>

      <div className="nt-provider-catalog__search">
        <Search size={12} aria-hidden="true" />
        <input
          type="search"
          className="nt-provider-catalog__search-input"
          aria-label={t("搜索服务商模板", "Search provider templates")}
          placeholder={t("搜索服务商…", "Search providers…")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        {query ? (
          <button
            type="button"
            className="nt-provider-catalog__search-clear"
            aria-label={t("清除搜索", "Clear search")}
            onClick={() => setQuery("")}
          >
            <X size={11} aria-hidden="true" />
          </button>
        ) : null}
      </div>

      <div className="nt-provider-catalog__list">
        {filteredTemplates
          .filter((template) =>
            `${template.providerId} ${template.labelZh} ${template.labelEn}`
              .toLowerCase()
              .includes(query.trim().toLowerCase()),
          )
          .map((template) => {
            const complete = templateAdaptationComplete(template.id);
            const paused = !complete && templateAdaptationPaused(template.id);
            const status = complete
              ? t("新调用流程已验收", "New call flow verified")
              : paused
                ? t(template.descriptionZh, template.descriptionEn) || t("未完成（已暂停）", "Incomplete (paused)")
                : undefined;
            const kind = catalogTemplateCategory(template);
            const kindLabel =
              kind === "oauth"
                ? "OAuth"
                : kind === "api"
                  ? "API"
                  : providerAccessKindLabel(kind, t);
            const visual = providerCardVisual({
              providerId: template.providerId,
              providerLabel: template.labelEn || template.providerId,
              providerPreset: template.preset,
              adapter: template.adapter,
              protocolProfile: template.protocolProfile,
            });
            return (
              <Button
                variant="quiet"
                compact
                key={template.id}
                aria-pressed={template.id === selectedTemplateId}
                data-adaptation={complete ? "complete" : "pending"}
                data-development={paused ? "paused" : undefined}
                data-kind-label={kindLabel}
                title={status}
                className="nt-provider-catalog__item"
                onClick={() => selectTemplate(template)}
              >
                <ProviderBrandIcon
                  size="xs"
                  iconKey={visual.iconKey}
                  fallback={visual.iconLabel}
                  cssFallback
                />
                <span className="nt-ep-truncate" title={template.providerId}>
                  {template.providerId}
                </span>
                {status && <span className="nt-visually-hidden">{status}</span>}
              </Button>
            );
          })}
      </div>
    </aside>
  );
});
