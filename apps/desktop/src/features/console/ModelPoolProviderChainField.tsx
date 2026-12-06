import { ArrowDown, ArrowUp, GripVertical, Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

import type {
  ModelPoolModelDialogMode,
  ModelPoolModelDialogProviderOption,
} from "./ModelPoolModelDialog";

export type ModelPoolProviderChainFieldProps = {
  open: boolean;
  mode?: ModelPoolModelDialogMode;
  locked: boolean;
  choices: readonly ModelPoolModelDialogProviderOption[];
  selectedIds: readonly string[];
  t: (zh: string, en: string) => string;
  onToggleProvider: (providerId: string) => void;
  onMoveProvider: (providerId: string, direction: "up" | "down" | number) => void;
  onClearProviders?: () => void;
};

/**
 * R3 Scalable 460px Channel Dispatch Order section aligned 1:1 with model_pool_ui_alignment.html:
 * 1. Header (`渠道调度顺序` + `已选 X / Y` + `清空`)
 * 2. Collapsible 32px Search-to-Add Combobox (`收起 ▴` / `展开 ▾` + 152px unselected `+` list)
 * 3. Active Ordered Chain (`max-height: 172px`, grip drag + `↑` / `↓` / `✕` + account count)
 */
export function ModelPoolProviderChainField({
  open,
  mode = "edit",
  locked,
  choices,
  selectedIds,
  t,
  onToggleProvider,
  onMoveProvider,
  onClearProviders,
}: ModelPoolProviderChainFieldProps) {
  const [query, setQuery] = useState("");
  const [pickerOpen, setPickerOpen] = useState<boolean>(
    () => mode === "add" || selectedIds.length === 0,
  );
  const chainListRef = useRef<HTMLOListElement>(null);
  const dragRef = useRef<{
    id: string;
    signature: string;
    startY: number;
    moved: boolean;
  } | null>(null);
  const [dragSourceId, setDragSourceId] = useState<string | null>(null);
  const [dragOverId, setDragOverId] = useState<string | null>(null);

  useEffect(() => {
    if (open) {
      setQuery("");
      setPickerOpen(mode === "add" || selectedIds.length === 0);
      dragRef.current = null;
      setDragSourceId(null);
      setDragOverId(null);
    }
    // Reset open/collapsed initial state only when the dialog opens or switches mode.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, mode]);

  const selectedSet = useMemo(() => new Set(selectedIds), [selectedIds]);
  const unselectedChoices = useMemo(
    () => choices.filter((option) => !selectedSet.has(option.id)),
    [choices, selectedSet],
  );

  const normalizedQuery = query.trim().toLowerCase();
  const matchingUnselected = useMemo(
    () =>
      normalizedQuery
        ? unselectedChoices.filter(
            (option) =>
              option.label.toLowerCase().includes(normalizedQuery) ||
              option.id.toLowerCase().includes(normalizedQuery),
          )
        : unselectedChoices,
    [unselectedChoices, normalizedQuery],
  );

  const optionById = useMemo(
    () => new Map(choices.map((option) => [option.id, option])),
    [choices],
  );

  const signature = selectedIds.join("\u0000");
  const canReorder = !locked && selectedIds.length > 1;

  const cancelDrag = () => {
    dragRef.current = null;
    setDragSourceId(null);
    setDragOverId(null);
  };

  const resolveTargetProvider = (clientX: number, clientY: number): string | null => {
    if (typeof document.elementFromPoint !== "function") {
      return null;
    }
    const row = document
      .elementFromPoint(clientX, clientY)
      ?.closest<HTMLElement>("li[data-mp-dlg-provider]");
    if (!row || !chainListRef.current?.contains(row)) {
      return null;
    }
    return row.dataset.mpDlgProvider ?? null;
  };

  const handleGripPointerDown = (
    event: PointerEvent<HTMLButtonElement>,
    providerId: string,
  ) => {
    if (!canReorder || event.button !== 0) {
      return;
    }
    dragRef.current = {
      id: providerId,
      signature,
      startY: event.clientY,
      moved: false,
    };
    event.currentTarget.setPointerCapture?.(event.pointerId);
  };

  const handleGripPointerMove = (event: PointerEvent<HTMLButtonElement>) => {
    const current = dragRef.current;
    if (!current) {
      return;
    }
    if (!current.moved && Math.abs(event.clientY - current.startY) < 4) {
      return;
    }
    if (!current.moved) {
      current.moved = true;
      setDragSourceId(current.id);
    }
    setDragOverId(resolveTargetProvider(event.clientX, event.clientY));
  };

  const handleGripPointerUp = (event: PointerEvent<HTMLButtonElement>) => {
    const current = dragRef.current;
    const hitProvider = resolveTargetProvider(event.clientX, event.clientY) ?? dragOverId;
    const toIndex = hitProvider ? selectedIds.indexOf(hitProvider) : -1;
    cancelDrag();
    if (event.currentTarget.hasPointerCapture?.(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
    if (
      canReorder &&
      current?.moved &&
      current.signature === signature &&
      toIndex >= 0 &&
      selectedIds[toIndex] !== current.id
    ) {
      onMoveProvider(current.id, toIndex);
    }
  };

  const handleGripKeyDown = (
    event: KeyboardEvent<HTMLButtonElement>,
    providerId: string,
    index: number,
  ) => {
    if (event.key === "Escape") {
      cancelDrag();
      return;
    }
    if (!canReorder) {
      return;
    }
    if (event.key === "ArrowUp" && index > 0) {
      event.preventDefault();
      onMoveProvider(providerId, "up");
    } else if (event.key === "ArrowDown" && index < selectedIds.length - 1) {
      event.preventDefault();
      onMoveProvider(providerId, "down");
    }
  };

  const dragFromIndex = dragSourceId ? selectedIds.indexOf(dragSourceId) : -1;

  return (
    <section
      className="nt-mp-dlg-channels"
      aria-label={t("渠道调度顺序", "Channel dispatch order")}
    >
      <header className="nt-mp-dlg-section-head">
        <span className="nt-mp-dlg-label">{t("渠道调度顺序", "Channel dispatch order")}</span>
        <div className="nt-mp-dlg-section-meta">
          <span className="nt-mp-dlg-count">
            {t(
              `已选 ${selectedIds.length} / ${choices.length}`,
              `Selected ${selectedIds.length} / ${choices.length}`,
            )}
          </span>
          {selectedIds.length > 1 && onClearProviders ? (
            <button
              type="button"
              className="nt-mp-dlg-clear-all"
              disabled={locked}
              onClick={onClearProviders}
            >
              {t("清空", "Clear")}
            </button>
          ) : null}
        </div>
      </header>

      <div
        className="nt-mp-dlg-combobox"
        data-open={pickerOpen ? "true" : undefined}
        role="group"
        aria-label={t("添加服务商", "Add providers")}
      >
        <div className="nt-mp-dlg-search-bar">
          <Search size={13} aria-hidden="true" />
          <input
            type="search"
            aria-label={t("搜索服务商", "Search providers")}
            placeholder={t(
              `搜索并添加服务商（剩余 ${unselectedChoices.length} 个可选）…`,
              `Search and add providers (${unselectedChoices.length} remaining)…`,
            )}
            disabled={locked}
            value={query}
            onFocus={() => {
              if (!pickerOpen) setPickerOpen(true);
            }}
            onChange={(event) => {
              setQuery(event.currentTarget.value);
              if (!pickerOpen) setPickerOpen(true);
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                if (matchingUnselected.length > 0 && !locked) {
                  onToggleProvider(matchingUnselected[0].id);
                }
              } else if (event.key === "Escape" && query.length > 0) {
                event.preventDefault();
                event.stopPropagation();
                setQuery("");
              }
            }}
          />
          {query.length > 0 ? (
            <button
              type="button"
              className="u-topbar-search__clear"
              disabled={locked}
              aria-label={t("清除服务商搜索", "Clear provider search")}
              onClick={() => setQuery("")}
            >
              <X size={12} aria-hidden="true" />
            </button>
          ) : null}
          <button
            type="button"
            className="nt-mp-dlg-toggle-btn"
            aria-expanded={pickerOpen}
            disabled={locked}
            onClick={() => setPickerOpen((prev) => !prev)}
          >
            {pickerOpen ? t("收起 ▴", "Collapse ▴") : t("展开 ▾", "Expand ▾")}
          </button>
        </div>

        {pickerOpen ? (
          <div className="nt-mp-dlg-candidates">
            {matchingUnselected.length === 0 ? (
              <div role="status" className="nt-mp-dlg-empty">
                {t("无匹配的可选服务商", "No matching available providers")}
              </div>
            ) : (
              matchingUnselected.map((option) => (
                <button
                  key={option.id}
                  type="button"
                  className="nt-mp-dlg-candidate-btn"
                  disabled={locked}
                  aria-label={t(`添加 ${option.label}`, `Add ${option.label}`)}
                  onClick={() => onToggleProvider(option.id)}
                >
                  <span className="nt-mp-dlg-candidate-main">
                    <span className="nt-mp-dlg-candidate-plus" aria-hidden="true">
                      +
                    </span>
                    <span className="nt-mp-dlg-candidate-label">{option.label}</span>
                  </span>
                  <span className="nt-mp-dlg-candidate-meta" aria-hidden="true">
                    {option.accountSummary
                      ? `${option.id} · ${option.accountSummary}`
                      : option.id}
                  </span>
                </button>
              ))
            )}
          </div>
        ) : null}
      </div>

      <div className="nt-model-dialog__chain-box">
        {selectedIds.length > 0 ? (
          <ol
            ref={chainListRef}
            className="nt-model-dialog__chain"
            aria-label={t("已选渠道顺序", "Selected channel order")}
          >
            {selectedIds.map((providerId, index) => {
              const option = optionById.get(providerId);
              const label = option?.label ?? providerId;
              const accountSummary = option?.accountSummary;
              const isDragging = dragSourceId === providerId;
              const isDragOver = dragOverId === providerId && dragSourceId !== providerId;
              const dragOverClass = isDragOver
                ? dragFromIndex >= 0 && dragFromIndex < index
                  ? " is-drag-over is-drag-over-after"
                  : " is-drag-over is-drag-over-before"
                : "";
              return (
                <li
                  key={`selected:${providerId}`}
                  data-mp-dlg-provider={providerId}
                  className={`nt-model-dialog__chain-row${isDragging ? " is-dragging" : ""}${dragOverClass}`}
                >
                  <div className="nt-model-dialog__chain-main">
                    <button
                      type="button"
                      className="nt-mp-grip-btn"
                      disabled={!canReorder}
                      aria-label={t(`拖动调整 ${label} 顺序`, `Drag ${label} to reorder`)}
                      title={t("拖动或按上下方向键调整顺序", "Drag or use Up/Down keys to reorder")}
                      onPointerDown={(event) => handleGripPointerDown(event, providerId)}
                      onPointerMove={handleGripPointerMove}
                      onPointerUp={handleGripPointerUp}
                      onPointerCancel={cancelDrag}
                      onLostPointerCapture={cancelDrag}
                      onKeyDown={(event) => handleGripKeyDown(event, providerId, index)}
                    >
                      <GripVertical size={13} aria-hidden="true" />
                    </button>
                    <span className="nt-model-dialog__chain-order" aria-hidden="true">
                      {index + 1}
                    </span>
                    <strong className="nt-model-dialog__chain-label" title={providerId}>
                      {label}
                    </strong>
                    {accountSummary ? (
                      <span className="nt-model-dialog__chain-acc" aria-hidden="true">
                        · {accountSummary}
                      </span>
                    ) : null}
                  </div>
                  <div className="nt-model-dialog__chain-actions">
                    <button
                      type="button"
                      className="nt-mp-dlg-step-btn"
                      disabled={locked || index === 0}
                      aria-label={t(`将 ${label} 上移一位`, `Move ${label} up one slot`)}
                      onClick={() => onMoveProvider(providerId, "up")}
                    >
                      <ArrowUp size={12} aria-hidden="true" />
                    </button>
                    <button
                      type="button"
                      className="nt-mp-dlg-step-btn"
                      disabled={locked || index === selectedIds.length - 1}
                      aria-label={t(`将 ${label} 下移一位`, `Move ${label} down one slot`)}
                      onClick={() => onMoveProvider(providerId, "down")}
                    >
                      <ArrowDown size={12} aria-hidden="true" />
                    </button>
                    <button
                      type="button"
                      className="nt-mp-dlg-step-btn"
                      disabled={locked}
                      title={t("移出", "Remove")}
                      aria-label={t(`移除 ${label}`, `Remove ${label}`)}
                      onClick={() => onToggleProvider(providerId)}
                    >
                      <X size={12} aria-hidden="true" />
                    </button>
                  </div>
                </li>
              );
            })}
          </ol>
        ) : (
          <p className="nt-mp-dlg-empty">
            {t(
              "尚未选择直连服务商（可从上方搜索添加，或仅配置兜底模型）",
              "No direct providers selected (add above or set a fallback model).",
            )}
          </p>
        )}
      </div>
    </section>
  );
}
