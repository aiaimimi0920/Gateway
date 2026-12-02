import { GripVertical, Trash2, X } from "lucide-react";
import { useState, type DragEvent, type KeyboardEvent } from "react";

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
  onUpdateFallback,
}: ModelPoolChildRowsProps) {
  const [dragSourceId, setDragSourceId] = useState<string | null>(null);
  const [dragOverId, setDragOverId] = useState<string | null>(null);

  const fallbackOptions = buildFallbackModelOptions(allModels, card.model, aliases);
  const fallbackTarget = card.fallbackModel
    ? allModels.find((item) => item.model === card.fallbackModel) ?? null
    : null;
  const canRemoveChannel =
    Boolean(onRemoveProvider) &&
    (card.chain.length > 1 || (card.chain.length === 1 && Boolean(card.fallbackModel)));

  const handleGripKeyDown = (
    event: KeyboardEvent<HTMLButtonElement>,
    providerId: string,
    index: number,
  ) => {
    if (editorLocked) {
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

  const handleDrop = (event: DragEvent<HTMLTableRowElement>, targetIndex: number) => {
    event.preventDefault();
    setDragOverId(null);
    if (editorLocked || !dragSourceId) {
      return;
    }
    setDragSourceId(null);
    onMoveProvider(card.model, dragSourceId, targetIndex);
  };

  const fallbackActive = fallbackTarget?.enabledAccountCount ?? 0;
  const fallbackTotal = fallbackTarget?.accountCount ?? 0;

  return (
    <>
      {card.chain.map((link, index) => {
        const childDim = !card.enabled || link.enabledAccountCount === 0 ? "nt-ep-dim" : "";
        const isDragOver = dragOverId === link.providerId && dragSourceId !== link.providerId;
        return (
          <tr
            key={`${card.model}:channel:${link.providerId}`}
            className={`nt-mp-child-row${isDragOver ? " is-drag-over" : ""}`}
            draggable={!editorLocked}
            onDragStart={() => {
              if (!editorLocked) {
                setDragSourceId(link.providerId);
              }
            }}
            onDragOver={(event) => {
              if (!editorLocked && dragSourceId && dragSourceId !== link.providerId) {
                event.preventDefault();
                setDragOverId(link.providerId);
              }
            }}
            onDragLeave={() => {
              if (dragOverId === link.providerId) {
                setDragOverId(null);
              }
            }}
            onDragEnd={() => {
              setDragSourceId(null);
              setDragOverId(null);
            }}
            onDrop={(event) => handleDrop(event, index)}
          >
            <td className={childDim}>
              <div className="nt-ep-child-name">
                <span className="nt-ep-tree-branch" aria-hidden="true">
                  ├─
                </span>
                <button
                  type="button"
                  className="nt-mp-grip-btn"
                  disabled={editorLocked}
                  aria-label={t(
                    `拖动调整 ${link.providerLabel} 顺序`,
                    `Drag ${link.providerLabel} to reorder`,
                  )}
                  title={t("拖动或按上下方向键调整顺序", "Drag or use Up/Down keys to reorder")}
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
                {link.detached
                  ? t("未关联账号", "No accounts")
                  : index === 0
                    ? t("首选渠道", "Primary")
                    : t("备选渠道", "Backup")}
              </span>
            </td>
            <td className={`nt-ep-col-right nt-directory-cell-num ${childDim}`.trim()}>
              {link.accountCount === 0
                ? "0/0"
                : link.enabledAccountCount === link.accountCount
                  ? t(`${link.enabledAccountCount}号可用`, `${link.enabledAccountCount} active`)
                  : t(
                      `${link.enabledAccountCount}/${link.accountCount} 可用`,
                      `${link.enabledAccountCount}/${link.accountCount} active`,
                    )}
            </td>
            <td className="nt-ep-col-right">
              {canRemoveChannel ? (
                <button
                  type="button"
                  className="nt-ep-icon-btn nt-ep-icon-btn--danger"
                  disabled={editorLocked}
                  aria-label={t(
                    `从 ${card.model} 移除 ${link.providerLabel}`,
                    `Remove ${link.providerLabel} from ${card.model}`,
                  )}
                  title={t("从该模型移除此渠道", "Remove channel from this model")}
                  onClick={() => onRemoveProvider?.(card.model, link.providerId)}
                >
                  <Trash2 size={13} aria-hidden="true" />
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
              {t("无兜底（前置全败后直接报错）", "No fallback")}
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
        </td>
        <td
          className={`nt-ep-col-right nt-directory-cell-num ${!card.enabled ? "nt-ep-dim" : ""}`.trim()}
        >
          {!card.fallbackModel ? (
            <span className="n-muted">—</span>
          ) : !fallbackTarget ? (
            <span className="n-muted">{t("未声明", "Undeclared")}</span>
          ) : !fallbackTarget.enabled ? (
            <span className="n-muted">{t("已停用", "Disabled")}</span>
          ) : fallbackTotal === 0 ? (
            <span className="n-muted">—</span>
          ) : fallbackActive === fallbackTotal ? (
            t(`${fallbackActive}号可用`, `${fallbackActive} active`)
          ) : (
            t(`${fallbackActive}/${fallbackTotal} 可用`, `${fallbackActive}/${fallbackTotal} active`)
          )}
        </td>
        <td className="nt-ep-col-right">
          {card.fallbackModel && card.chain.length > 0 && onUpdateFallback ? (
            <button
              type="button"
              className="nt-ep-icon-btn"
              disabled={editorLocked}
              aria-label={t(
                `清除 ${card.model} 的兜底模型`,
                `Clear fallback model for ${card.model}`,
              )}
              title={t("清除兜底模型", "Clear fallback model")}
              onClick={() => onUpdateFallback(card.model, null)}
            >
              <X size={13} aria-hidden="true" />
            </button>
          ) : null}
        </td>
      </tr>
    </>
  );
}
