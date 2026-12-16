import { Button, EmptyState, SegmentedControl } from "@neuro/ui";
import { Plus } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";

import { pushAppToast } from "../../components/AppToast";
import {
  ConsoleTitlebarPortal,
  TitlebarSearchInput,
} from "./ConsoleTitlebarSlots";
import { classifyModelCompany, MODEL_COMPANY_RULES } from "./modelDisplayCatalog";
import { ModelPoolRowGroup } from "./ModelPoolParentRow";
import { useModelAvailability } from "./ModelAvailability";
import { ModelPoolVendorBar } from "./ModelPoolVendorBar";
import type { ModelPoolCard } from "./modelPoolViewModel";
import { PagerA } from "./OperationsPaginationBar";
import { DEFAULT_POOL_CARD_VIEW, visibleModelCards } from "./poolCardView";
import type { ProviderPoolView } from "./providerPoolView";
import "./EntitlementPoolWorkspace.css";
import "./ModelPoolWorkspace.css";
import "./PoolDirectory.css";

const MODELS_PER_PAGE = 48;

export function isModelCardCallable(
  card: ModelPoolCard,
  modelsById: ReadonlyMap<string, ModelPoolCard>,
  aliases?: Readonly<Record<string, string>>,
  hiddenMap?: Readonly<Record<string, { hidden: boolean }>>,
): boolean {
  let id = card.model;
  const seen = new Set<string>();
  for (let hop = 0; hop <= 4; hop++) {
    if (seen.has(id) || hiddenMap?.[id]?.hidden) return false;
    const current = hop === 0 ? card : modelsById.get(id);
    if (current && !current.enabled) return false;
    if (current && current.enabledAccountCount > 0) return true;
    seen.add(id);
    const alias = aliases && Object.hasOwn(aliases, id) ? aliases[id] : undefined;
    const next = current?.fallbackModel?.trim() || alias?.trim();
    if (!next) return false;
    id = next;
  }
  return false;
}

export type ModelPoolWorkspaceProps = {
  t: (zh: string, en: string) => string;
  notice?: ReactNode;
  editorLocked: boolean;
  models: ModelPoolCard[];
  aliases?: Readonly<Record<string, string>>;
  poolView?: ProviderPoolView;
  onPoolViewChange?: (next: ProviderPoolView) => void;
  accountCards?: unknown;
  autosaveStatus?: ReactNode;
  addModelDisabled?: boolean;
  onAddModel?: () => void;
  onMoveProvider: (model: string, providerId: string, direction: "up" | "down" | number) => void;
  onRemoveProvider?: (model: string, providerId: string) => void;
  onToggleProvider?: (model: string, providerId: string, enabled: boolean) => void;
  onUpdateFallback?: (model: string, fallbackModel: string | null) => void;
  onRenameModel?: (oldModel: string, nextModel: string) => void;
  onResetChain: (model: string) => void;
  onToggleEnabled: (model: string, enabled: boolean) => void;
  onEditModel: (model: string) => void;
  onDeleteModel: (model: string) => void;
};

export function ModelPoolWorkspace({
  t,
  editorLocked,
  models,
  aliases,
  poolView,
  onPoolViewChange,
  autosaveStatus,
  addModelDisabled = false,
  onAddModel,
  onMoveProvider,
  onRemoveProvider,
  onToggleProvider,
  onUpdateFallback,
  onRenameModel,
  onResetChain,
  onToggleEnabled,
  onEditModel,
  onDeleteModel,
}: ModelPoolWorkspaceProps) {
  const [localQuery, setLocalQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState<"all" | "enabled" | "unbacked" | "disabled" | "hidden">("all");
  const availability = useModelAvailability()?.models;
  const [vendorFilter, setVendorFilter] = useState<string>("all");
  const [expandedModels, setExpandedModels] = useState<ReadonlySet<string>>(() => new Set());
  const [renamingModel, setRenamingModel] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState("");
  const [page, setPage] = useState(0);
  const renameInputRef = useRef<HTMLInputElement>(null);

  const effectiveView: ProviderPoolView = poolView
    ? poolView
    : { ...DEFAULT_POOL_CARD_VIEW, query: localQuery };
  const queryValue = poolView ? poolView.query : localQuery;

  const setQuery = (nextQuery: string) => {
    if (onPoolViewChange) {
      onPoolViewChange({ ...(poolView ?? DEFAULT_POOL_CARD_VIEW), query: nextQuery });
    } else {
      setLocalQuery(nextQuery);
    }
    setPage(0);
  };

  useEffect(() => {
    setPage(0);
  }, [effectiveView.query, effectiveView.sort, statusFilter, vendorFilter]);

  useEffect(() => {
    if (renamingModel && renameInputRef.current) {
      renameInputRef.current.focus();
      renameInputRef.current.select();
    }
  }, [renamingModel]);

  const vendorBuckets = useMemo(() => {
    const counts = new Map<string, number>();
    for (const card of models) {
      const { id } = classifyModelCompany(card.model);
      counts.set(id, (counts.get(id) ?? 0) + 1);
    }
    const ordered = MODEL_COMPANY_RULES.filter((rule) => (counts.get(rule.id) ?? 0) > 0)
      .map((rule) => ({
        id: rule.id,
        label: rule.id === "anthropic" ? "Anthropic" : rule.label,
        count: counts.get(rule.id) ?? 0,
      }))
      .sort((a, b) => b.count - a.count);
    const otherCount = counts.get("other") ?? 0;
    if (otherCount > 0) {
      ordered.push({ id: "other", label: t("其他", "Other"), count: otherCount });
    }
    return ordered;
  }, [models, t]);

  const modelsById = useMemo(
    () => new Map(models.map((card) => [card.model, card])),
    [models],
  );

  const groups = useMemo(() => {
    const buckets = {
      enabled: new Set<string>(), unbacked: new Set<string>(),
      disabled: new Set<string>(), hidden: new Set<string>(),
    };
    for (const card of models) {
      if (!card.enabled) buckets.disabled.add(card.model);
      if (availability?.[card.model]?.hidden) buckets.hidden.add(card.model);
      else if (card.enabled) {
        const callable = isModelCardCallable(card, modelsById, aliases, availability);
        buckets[callable ? "enabled" : "unbacked"].add(card.model);
      }
    }
    return buckets;
  }, [models, modelsById, aliases, availability]);
  const callableCount = groups.enabled.size;
  const unbackedCount = groups.unbacked.size;
  const disabledCount = groups.disabled.size;
  const hiddenCount = groups.hidden.size;

  const searched = useMemo(
    () => visibleModelCards(models, effectiveView),
    [effectiveView, models],
  );

  const filtered = useMemo(() => {
    return searched.filter((card) => {
      if (statusFilter !== "all" && !groups[statusFilter].has(card.model)) return false;
      if (vendorFilter !== "all" && classifyModelCompany(card.model).id !== vendorFilter) {
        return false;
      }
      return true;
    });
  }, [groups, searched, statusFilter, vendorFilter]);

  const pageCount = Math.max(1, Math.ceil(filtered.length / MODELS_PER_PAGE));
  const clampedPage = Math.min(page, pageCount - 1);
  const pageSlice = filtered.slice(
    clampedPage * MODELS_PER_PAGE,
    (clampedPage + 1) * MODELS_PER_PAGE,
  );

  const toggleExpand = (model: string) => {
    setExpandedModels((current) => {
      const next = new Set(current);
      if (next.has(model)) {
        next.delete(model);
      } else {
        next.add(model);
      }
      return next;
    });
  };

  const commitInlineRename = (originalModel: string) => {
    if (renamingModel !== originalModel) {
      return;
    }
    const trimmed = renameDraft.trim();
    setRenamingModel(null);
    if (!trimmed || trimmed === originalModel || !onRenameModel) {
      return;
    }
    onRenameModel(originalModel, trimmed);
    setExpandedModels((current) => {
      if (!current.has(originalModel)) {
        return current;
      }
      const next = new Set(current);
      next.delete(originalModel);
      next.add(trimmed);
      return next;
    });
  };

  const copyModelId = (model: string) => {
    void navigator.clipboard?.writeText(model).catch(() => {});
    pushAppToast("info", t(`已复制 ${model}`, `Copied ${model}`));
  };

  return (
    <section
      className="nt-mp-workspace"
      aria-label={t("模型池管理", "Model pool administration")}
    >
      <ConsoleTitlebarPortal
        leading={
          <SegmentedControl
            hideLabel
            name="model-pool-status"
            label={t("模型状态筛选", "Filter by status")}
            value={statusFilter}
            options={[
              { value: "all", label: `${t("全部", "All")} ${models.length}` },
              { value: "enabled", label: `${t("启用", "Enabled")} ${callableCount}` },
              ...(unbackedCount || statusFilter === "unbacked" ? [
                { value: "unbacked", label: `${t("无可用号", "No account")} ${unbackedCount}` },
              ] : []),
              { value: "disabled", label: `${t("停用", "Disabled")} ${disabledCount}` },
              ...(hiddenCount || statusFilter === "hidden" ? [
                { value: "hidden", label: `${t("不公布", "Unlisted")} ${hiddenCount}` },
              ] : []),
            ]}
            onValueChange={(next) =>
              setStatusFilter(next as typeof statusFilter)
            }
          />
        }
        search={
          <TitlebarSearchInput
            value={queryValue}
            onChange={setQuery}
            ariaLabel={t("搜索模型", "Search models")}
            clearLabel={t("清除搜索", "Clear search")}
            placeholder={t("搜索模型或渠道…", "Search models or channels…")}
          />
        }
      />

      <div className="u-stage-bar nt-mp-toolbar">
        <div className="u-stage-bar__left nt-mp-toolbar__left">
          <ModelPoolVendorBar
            buckets={vendorBuckets}
            value={vendorFilter}
            onChange={setVendorFilter}
            t={t}
          />
        </div>

        <div className="u-stage-bar__right nt-mp-toolbar__right">
          {autosaveStatus}
          {models.length > 0 ? (
            <PagerA
              currentPage={clampedPage + 1}
              pageCount={pageCount}
              navLabel={t("模型列表分页", "Model list pagination")}
              onPageChange={(nextPage) => setPage(nextPage - 1)}
              t={t}
            />
          ) : null}
          {onAddModel ? (
            <Button
              variant="primary"
              compact
              aria-label={t("添加模型", "Add model")}
              disabled={editorLocked || addModelDisabled}
              onClick={onAddModel}
            >
              <Plus size={14} aria-hidden="true" />
              <span>{t("添加模型", "Add model")}</span>
            </Button>
          ) : null}
        </div>
      </div>

      <div className="nt-ep-surface">
        <table className="nt-ep-table nt-mp-table" aria-label={t("模型目录", "Model directory")}>
          <colgroup>
            <col style={{ width: "calc((100% - 248px) * 0.40)" }} />
            <col style={{ width: "calc((100% - 248px) * 0.60)" }} />
            <col style={{ width: "92px" }} />
            <col style={{ width: "156px" }} />
          </colgroup>
          <thead>
            <tr>
              <th>{t("模型", "Model")}</th>
              <th>{t("服务商路由优先级与兜底", "Channel order & fallback")}</th>
              <th>{t("可用号", "Available")}</th>
              <th>{t("操作", "Actions")}</th>
            </tr>
          </thead>
          <tbody>
            {models.length === 0 ? (
              <tr>
                <td colSpan={4} className="nt-ep-empty">
                  <EmptyState compact title={t("暂无模型", "No models yet")} />
                </td>
              </tr>
            ) : filtered.length === 0 ? (
              <tr>
                <td colSpan={4} className="nt-ep-empty">
                  {t(
                    "无匹配的模型，请调整或清除筛选条件。",
                    "No matching models. Change or clear the search.",
                  )}
                </td>
              </tr>
            ) : (
              pageSlice.map((card) => {
                const expanded = expandedModels.has(card.model);
                const dimClass = !card.enabled ? "nt-ep-dim" : "";
                const shownLinks = card.chain.slice(0, 3);
                const remainingCount = card.chain.length - shownLinks.length;
                const fallbackTarget = card.fallbackModel
                  ? modelsById.get(card.fallbackModel) ?? null
                  : null;
                const fallbackOff = fallbackTarget ? !fallbackTarget.enabled : false;
                const canResetOrder = card.customOrder ?? card.pinned;
                const chainTooltip = card.chain.map((link) => link.providerLabel).join(" · ");

                return (
                  <ModelPoolRowGroup
                    key={card.rowId}
                    card={card}
                    expanded={expanded}
                    dimClass={dimClass}
                    shownLinks={shownLinks}
                    remainingCount={remainingCount}
                    fallbackOff={fallbackOff}
                    canResetOrder={canResetOrder}
                    chainTooltip={chainTooltip}
                    isRenaming={renamingModel === card.model}
                    renameDraft={renameDraft}
                    renameInputRef={renameInputRef}
                    allModels={models}
                    aliases={aliases}
                    editorLocked={editorLocked}
                    t={t}
                    onToggleExpand={() => toggleExpand(card.model)}
                    onStartRename={() => {
                      if (!editorLocked && onRenameModel) {
                        setRenamingModel(card.model);
                        setRenameDraft(card.model);
                      }
                    }}
                    onRenameDraftChange={setRenameDraft}
                    onCommitRename={() => commitInlineRename(card.model)}
                    onCancelRename={() => setRenamingModel(null)}
                    onCopyId={() => copyModelId(card.model)}
                    onEditModel={() => onEditModel(card.model)}
                    onResetChain={() => onResetChain(card.model)}
                    onToggleEnabled={(checked) => onToggleEnabled(card.model, checked)}
                    onDeleteModel={() => onDeleteModel(card.model)}
                    onMoveProvider={onMoveProvider}
                    onRemoveProvider={onRemoveProvider}
                    onToggleProvider={onToggleProvider}
                    onUpdateFallback={onUpdateFallback}
                  />
                );
              })
            )}
          </tbody>
        </table>
      </div>
    </section>
  );
}
