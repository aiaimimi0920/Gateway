import { Button, EmptyState, Input } from "@neuro/ui";
import { Plus, Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";

import { pushAppToast } from "../../components/AppToast";
import { classifyModelCompany, MODEL_COMPANY_RULES } from "./modelDisplayCatalog";
import { ModelPoolRowGroup } from "./ModelPoolParentRow";
import type { ModelPoolCard } from "./modelPoolViewModel";
import { DEFAULT_POOL_CARD_VIEW, visibleModelCards } from "./poolCardView";
import type { ProviderPoolView } from "./providerPoolView";
import "./EntitlementPoolWorkspace.css";
import "./ModelPoolWorkspace.css";
import "./PoolDirectory.css";

const MODELS_PER_PAGE = 48;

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
  onUpdateFallback,
  onRenameModel,
  onResetChain,
  onToggleEnabled,
  onEditModel,
  onDeleteModel,
}: ModelPoolWorkspaceProps) {
  const [localQuery, setLocalQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState<"all" | "disabled">("all");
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
    const ordered = MODEL_COMPANY_RULES.filter((rule) => (counts.get(rule.id) ?? 0) > 0).map(
      (rule) => ({
        id: rule.id,
        label: rule.label,
        count: counts.get(rule.id) ?? 0,
      }),
    );
    const otherCount = counts.get("other") ?? 0;
    if (otherCount > 0) {
      ordered.push({ id: "other", label: t("其他", "Other"), count: otherCount });
    }
    return ordered;
  }, [models, t]);

  const disabledCount = useMemo(
    () => models.filter((card) => !card.enabled).length,
    [models],
  );

  const modelsById = useMemo(
    () => new Map(models.map((card) => [card.model, card])),
    [models],
  );

  const filtered = useMemo(() => {
    const searched = visibleModelCards(models, effectiveView);
    return searched.filter((card) => {
      if (statusFilter === "disabled" && card.enabled) {
        return false;
      }
      if (vendorFilter !== "all" && classifyModelCompany(card.model).id !== vendorFilter) {
        return false;
      }
      return true;
    });
  }, [effectiveView, models, statusFilter, vendorFilter]);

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
      <div className="nt-mp-toolbar">
        <div className="nt-mp-toolbar__left">
          <div
            className="nt-ep-view-switch"
            role="group"
            aria-label={t("模型状态筛选", "Filter by status")}
          >
            <button
              type="button"
              aria-pressed={statusFilter === "all"}
              onClick={() => setStatusFilter("all")}
            >
              <span>{t("全部", "All")}</span>
              <span className="nt-ep-view-switch__count">{models.length}</span>
            </button>
            <button
              type="button"
              aria-pressed={statusFilter === "disabled"}
              onClick={() => setStatusFilter("disabled")}
            >
              <span>{t("已停用", "Disabled")}</span>
              <span className="nt-ep-view-switch__count">{disabledCount}</span>
            </button>
          </div>

          <select
            className="nt-mp-select"
            aria-label={t("厂商筛选", "Filter by vendor")}
            value={vendorFilter}
            onChange={(event) => setVendorFilter(event.currentTarget.value)}
          >
            <option value="all">{t("全部厂商", "All vendors")}</option>
            {vendorBuckets.map((bucket) => (
              <option key={bucket.id} value={bucket.id}>
                {bucket.label} ({bucket.count})
              </option>
            ))}
          </select>

          <div className="nt-mp-search">
            <Search size={14} aria-hidden="true" />
            <Input
              type="search"
              aria-label={t("搜索模型", "Search models")}
              placeholder={t("搜索模型、渠道或兜底…", "Search models, channels, or fallbacks...")}
              value={queryValue}
              onChange={(event) => setQuery(event.currentTarget.value)}
            />
            {queryValue.trim().length > 0 ? (
              <button
                type="button"
                className="nt-ep-search__clear"
                aria-label={t("清除搜索", "Clear search")}
                onClick={() => setQuery("")}
              >
                <X size={13} aria-hidden="true" />
              </button>
            ) : null}
          </div>
        </div>

        <div className="nt-mp-toolbar__right">
          {autosaveStatus}
          {onAddModel ? (
            <Button
              variant="primary"
              compact
              aria-label={t("添加模型", "Add model")}
              disabled={editorLocked || addModelDisabled}
              onClick={onAddModel}
            >
              <Plus size={14} aria-hidden="true" />
              <span>{t("添加", "Add")}</span>
            </Button>
          ) : null}
        </div>
      </div>

      <div className="nt-ep-surface">
        <table className="nt-ep-table" aria-label={t("模型目录", "Model directory")}>
          <colgroup>
            <col style={{ width: "36%" }} />
            <col style={{ width: "40%" }} />
            <col style={{ width: "10%" }} />
            <col style={{ width: "14%" }} />
          </colgroup>
          <thead>
            <tr>
              <th>{t("模型", "Model")}</th>
              <th>{t("渠道顺序", "Channel order")}</th>
              <th className="nt-ep-col-right">{t("可用号", "Available")}</th>
              <th className="nt-ep-col-right">{t("操作", "Actions")}</th>
            </tr>
          </thead>
          <tbody>
            {models.length === 0 ? (
              <tr>
                <td colSpan={4} className="nt-ep-empty">
                  <EmptyState compact title={t("暂无模型", "No models yet")}>
                    {t(
                      "添加渠道凭据或手动新建模型后，将在此集中管理调度顺序与兜底。",
                      "Add provider credentials or create a model to configure channel order and fallbacks.",
                    )}
                  </EmptyState>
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
                    onUpdateFallback={onUpdateFallback}
                  />
                );
              })
            )}
          </tbody>
        </table>
        {pageCount > 1 ? (
          <nav
            className="nt-mp-pager"
            aria-label={t("模型列表分页", "Model list pagination")}
          >
            <Button
              variant="quiet"
              compact
              disabled={clampedPage === 0}
              aria-label={t("上一页", "Previous page")}
              onClick={() => setPage((current) => Math.max(0, current - 1))}
            >
              ‹
            </Button>
            <span className="nt-directory-cell-num">
              {clampedPage + 1} / {pageCount}
            </span>
            <Button
              variant="quiet"
              compact
              disabled={clampedPage >= pageCount - 1}
              aria-label={t("下一页", "Next page")}
              onClick={() => setPage((current) => Math.min(pageCount - 1, current + 1))}
            >
              ›
            </Button>
          </nav>
        ) : null}
      </div>
    </section>
  );
}
