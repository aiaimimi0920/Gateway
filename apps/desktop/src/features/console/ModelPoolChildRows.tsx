import { GripVertical, X } from "lucide-react";
import { Switch } from "@neuro/ui";
import { useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

import {
  buildFallbackModelOptions,
  type FallbackGraphNodeLike,
} from "./modelFallbackChain";
import type { ModelPoolCard } from "./modelPoolViewModel";

export type ModelPoolChildRowsProps = {
  card: ModelPoolCard;
  allModels: readonly FallbackGraphNodeLike[];
  aliases?: Readonly<Record<string, string>>;
  editorLocked: boolean;
  t: (zh: string, en: string) => string;
  onMoveProvider: (model: string, providerId: string, direction: "up" | "down" | number) => void;
  onRemoveProvider?: (model: string, providerId: string) => void;
  onToggleProvider?: (model: string, providerId: string, enabled: boolean) => void;
  onUpdateFallback?: (model: string, fallbackModel: string | null) => void;
};

export function ModelPoolChildRows({
  card,
  allModels,
  aliases,
  editorLocked,
  t,
  onMoveProvider,
  onRemoveProvider,
  onToggleProvider,
  onUpdateFallback,
}: ModelPoolChildRowsProps) {
  const dragRef = useRef<{
    id: string;
    fromIndex: number;
    signature: string;
    startY: number;
    moved: boolean;
  } | null>(null);
  const [dragSourceId, setDragSourceId] = useState<string | null>(null);
  const [dragOverId, setDragOverId] = useState<string | null>(null);

  const signature = card.chain.map((link) => link.providerId).join("\u0000");
  const canReorder = !editorLocked && card.chain.length > 1;
  const primary = card.chain.findIndex((link) => !link.disabled && link.enabledAccountCount > 0);
  const fallbackOptions = useMemo(
    () => buildFallbackModelOptions(allModels, card.model, aliases),
    [aliases, allModels, card.model],
  );
  const fallbackTarget = card.fallbackModel
    ? allModels.find((item) => item.model === card.fallbackModel) ?? null
    : null;
  const canRemoveChannel =
    Boolean(onRemoveProvider) &&
    (card.chain.length > 1 || (card.chain.length === 1 && Boolean(card.fallbackModel)));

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
      ?.closest<HTMLElement>("tr[data-mp-provider]");
    if (!row || row.dataset.mpModel !== card.model) {
      return null;
    }
    return row.dataset.mpProvider ?? null;
  };

  const handleGripPointerDown = (
    event: PointerEvent<HTMLButtonElement>,
    providerId: string,
    index: number,
  ) => {
    if (!canReorder || event.button !== 0) {
      return;
    }
    dragRef.current = {
      id: providerId,
      fromIndex: index,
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
    const toIndex = hitProvider
      ? card.chain.findIndex((item) => item.providerId === hitProvider)
      : -1;
    cancelDrag();
    if (event.currentTarget.hasPointerCapture?.(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
    if (
      canReorder &&
      current?.moved &&
      current.signature === signature &&
      toIndex >= 0 &&
      card.chain[toIndex]?.providerId !== current.id
    ) {
      onMoveProvider(card.model, current.id, toIndex);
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
      onMoveProvider(card.model, providerId, "up");
    } else if (event.key === "ArrowDown" && index < card.chain.length - 1) {
      event.preventDefault();
      onMoveProvider(card.model, providerId, "down");
    }
  };

  const fallbackActive = fallbackTarget?.enabledAccountCount ?? 0;
  const fallbackTotal = fallbackTarget?.accountCount ?? 0;
  const dragFromIndex = dragSourceId
    ? card.chain.findIndex((item) => item.providerId === dragSourceId)
    : -1;

  return (
    <>
      {card.chain.map((link, index) => {
        const childDim = !card.enabled || link.enabledAccountCount === 0 ? "nt-ep-dim" : "";
        const isDragging = dragSourceId === link.providerId;
        const isDragOver = dragOverId === link.providerId && dragSourceId !== link.providerId;
        const dragOverClass = isDragOver
          ? dragFromIndex >= 0 && dragFromIndex < index
            ? " is-drag-over is-drag-over-after"
            : " is-drag-over is-drag-over-before"
          : "";
        return (
          <tr
            key={`${card.model}:channel:${link.providerId}`}
            data-mp-model={card.model}
            data-mp-provider={link.providerId}
            className={`nt-mp-child-row${isDragging ? " is-dragging" : ""}${dragOverClass}`}
          >
            <td className={childDim}>
              <div className="nt-ep-child-name">
                <span className="nt-ep-tree-branch" aria-hidden="true">
                  ├─
                </span>
                <button
                  type="button"
                  className="nt-mp-grip-btn"
                  disabled={!canReorder}
                  aria-label={t(
                    `拖动调整 ${link.providerLabel} 顺序`,
                    `Drag ${link.providerLabel} to reorder`,
                  )}
                  title={t("拖动或按上下方向键调整顺序", "Drag or use Up/Down keys to reorder")}
                  onPointerDown={(event) => handleGripPointerDown(event, link.providerId, index)}
                  onPointerMove={handleGripPointerMove}
                  onPointerUp={handleGripPointerUp}
                  onPointerCancel={cancelDrag}
                  onLostPointerCapture={cancelDrag}
                  onKeyDown={(event) => handleGripKeyDown(event, link.providerId, index)}
                >
                  <GripVertical size={13} aria-hidden="true" />
                </button>
                <span className="nt-mp-idx" aria-hidden="true">
                  {index + 1}
                </span>
                <span className="nt-ep-truncate" title={link.providerId}>
                  {link.providerLabel}
                </span>
              </div>
            </td>
            <td className={childDim}>
              <span className="n-muted">
                {link.disabled ? t("已停用", "Disabled") : link.detached
                  ? t("未关联账号", "No accounts")
                  : index === primary
                    ? card.pinned
                      ? t("主路由", "Primary")
                      : t("自动优选", "Advisory")
                    : t("顺位备选", "Backup")}
              </span>
              <span className="nt-mp-native-id" title={[link.providerId, ...(link.upstreamIds ?? [])].join(" · ")}>
                {link.providerId !== link.providerLabel ? link.providerId : ""}
                {link.upstreamIds?.some((id) => id !== card.model) ? " → " + link.upstreamIds.join(", ") : ""}
              </span>
            </td>
            <td className={`nt-directory-cell-num ${childDim}`.trim()}>
              {link.enabledAccountCount} / {link.accountCount}
            </td>
            <td>
              {onToggleProvider && (
                <Switch
                  checked={!link.disabled}
                  disabled={editorLocked}
                  aria-label={t(`启用 ${card.model} 的 ${link.providerLabel}`, `Enable ${link.providerLabel} for ${card.model}`)}
                  onChange={(event) => onToggleProvider(card.model, link.providerId, event.currentTarget.checked)}
                />
              )}
              {canRemoveChannel && (!onToggleProvider || link.detached) ? (
                <button
                  type="button"
                  className="u-row-btn u-row-btn--danger"
                  disabled={editorLocked}
                  aria-label={t(
                    `从 ${card.model} 移除 ${link.providerLabel}`,
                    `Remove ${link.providerLabel} from ${card.model}`,
                  )}
                  title={t("从该模型移除此渠道", "Remove channel from this model")}
                  onClick={() => onRemoveProvider?.(card.model, link.providerId)}
                >
                  {t("移除", "Remove")}
                </button>
              ) : null}
            </td>
          </tr>
        );
      })}
      <tr className="nt-mp-child-row nt-mp-child-row--fallback">
        <td className={!card.enabled ? "nt-ep-dim" : undefined}>
          <div className="nt-ep-child-name">
            <span className="nt-ep-tree-branch" aria-hidden="true">
              └─
            </span>
            <span className="nt-mp-fb-icon" aria-hidden="true">
              ↪
            </span>
            <span className="n-muted">{t("兜底模型", "Fallback model")}</span>
          </div>
        </td>
        <td className={!card.enabled ? "nt-ep-dim" : undefined}>
          <div className="nt-mp-fallback-capsule">
            <select
              className="nt-mp-select nt-mp-select--inline"
              data-empty={card.fallbackModel ? "false" : "true"}
              aria-label={t(`${card.model} 兜底模型`, `${card.model} fallback model`)}
              disabled={editorLocked || !onUpdateFallback}
              value={card.fallbackModel ?? ""}
              onChange={(event) => {
                const next = event.currentTarget.value.trim();
                onUpdateFallback?.(card.model, next.length > 0 ? next : null);
              }}
            >
              <option value="">
                {t("无兜底", "No fallback")}
              </option>
              {fallbackOptions.map((option) =>
                option.cyclePath ? (
                  <option key={option.model} value={option.model} disabled>
                    {t(
                      `${option.model}（禁止：会形成循环 ${option.cyclePath.join(" ↪ ")}）`,
                      `${option.model} (blocked: cycle ${option.cyclePath.join(" ↪ ")})`,
                    )}
                  </option>
                ) : (
                  <option key={option.model} value={option.model}>
                    {option.enabled
                      ? option.model
                      : t(`${option.model}（已停用）`, `${option.model} (disabled)`)}
                  </option>
                ),
              )}
            </select>
            {card.fallbackModel && card.chain.length > 0 && onUpdateFallback ? (
              <button
                type="button"
                className="nt-mp-fallback-clear"
                disabled={editorLocked}
                aria-label={t(
                  `清除 ${card.model} 的兜底模型`,
                  `Clear fallback model for ${card.model}`,
                )}
                title={t("清除兜底模型", "Clear fallback model")}
                onClick={() => onUpdateFallback(card.model, null)}
              >
                <X size={12} aria-hidden="true" />
              </button>
            ) : null}
          </div>
        </td>
        <td
          className={`nt-directory-cell-num ${!card.enabled ? "nt-ep-dim" : ""}`.trim()}
        >
          {!card.fallbackModel ? (
            <span className="n-muted">—</span>
          ) : !fallbackTarget ? (
            <span className="n-muted">{t("未声明", "Undeclared")}</span>
          ) : !fallbackTarget.enabled ? (
            <span className="n-muted">{t("已停用", "Disabled")}</span>
          ) : (
            `${fallbackActive} / ${fallbackTotal}`
          )}
        </td>
        <td />
      </tr>
    </>
  );
}
