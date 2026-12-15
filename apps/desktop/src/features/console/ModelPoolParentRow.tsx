import { Switch } from "@neuro/ui";
import { ChevronDown, ChevronRight, Copy } from "lucide-react";
import type { RefObject } from "react";

import { ModelPoolChildRows } from "./ModelPoolChildRows";
import { ModelAvailabilityRow } from "./ModelAvailability";
import type { ModelPoolCard } from "./modelPoolViewModel";

export type ModelPoolRowGroupProps = {
  card: ModelPoolCard;
  expanded: boolean;
  dimClass: string;
  shownLinks: ModelPoolCard["chain"];
  remainingCount: number;
  fallbackOff: boolean;
  canResetOrder: boolean;
  chainTooltip: string;
  isRenaming: boolean;
  renameDraft: string;
  renameInputRef: RefObject<HTMLInputElement | null>;
  allModels: readonly ModelPoolCard[];
  aliases?: Readonly<Record<string, string>>;
  editorLocked: boolean;
  t: (zh: string, en: string) => string;
  onToggleExpand: () => void;
  onStartRename: () => void;
  onRenameDraftChange: (value: string) => void;
  onCommitRename: () => void;
  onCancelRename: () => void;
  onCopyId: () => void;
  onEditModel: () => void;
  onResetChain: () => void;
  onToggleEnabled: (checked: boolean) => void;
  onDeleteModel: () => void;
  onMoveProvider: (model: string, providerId: string, direction: "up" | "down" | number) => void;
  onRemoveProvider?: (model: string, providerId: string) => void;
  onToggleProvider?: (model: string, providerId: string, enabled: boolean) => void;
  onUpdateFallback?: (model: string, fallbackModel: string | null) => void;
};

export function ModelPoolRowGroup({
  card,
  expanded,
  dimClass,
  shownLinks,
  remainingCount,
  fallbackOff,
  canResetOrder,
  chainTooltip,
  isRenaming,
  renameDraft,
  renameInputRef,
  allModels,
  aliases,
  editorLocked,
  t,
  onToggleExpand,
  onStartRename,
  onRenameDraftChange,
  onCommitRename,
  onCancelRename,
  onCopyId,
  onEditModel,
  onResetChain,
  onToggleEnabled,
  onDeleteModel,
  onMoveProvider,
  onRemoveProvider,
  onToggleProvider,
  onUpdateFallback,
}: ModelPoolRowGroupProps) {
  const { accountCount, enabledAccountCount } = card;
  return (
    <>
      <tr className="nt-mp-parent-row">
        <td className={dimClass}>
          <div className="nt-mp-model-cell">
            {isRenaming ? (
              <input
                ref={renameInputRef}
                className="nt-mp-rename-input"
                aria-label={t(`重命名 ${card.model}`, `Rename ${card.model}`)}
                value={renameDraft}
                onChange={(event) => onRenameDraftChange(event.currentTarget.value)}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    event.preventDefault();
                    onCommitRename();
                  } else if (event.key === "Escape") {
                    event.preventDefault();
                    onCancelRename();
                  }
                }}
                onBlur={onCommitRename}
              />
            ) : (
              <>
                <button
                  type="button"
                  className="nt-mp-expand-btn"
                  aria-expanded={expanded}
                  aria-label={card.model}
                  title={t(
                    "点击展开渠道与兜底配置 · 双击改名",
                    "Click to expand · Double-click to rename",
                  )}
                  onClick={onToggleExpand}
                  onDoubleClick={(event) => {
                    event.stopPropagation();
                    onStartRename();
                  }}
                >
                  {expanded ? (
                    <ChevronDown size={14} className="nt-mp-chevron" aria-hidden="true" />
                  ) : (
                    <ChevronRight size={14} className="nt-mp-chevron" aria-hidden="true" />
                  )}
                  <span className="nt-mp-model-name">{card.model}</span>
                </button>
                <button
                  type="button"
                  className="nt-mp-copy-btn"
                  aria-label={t(`复制 ${card.model}`, `Copy ${card.model}`)}
                  title={t("复制模型 ID", "Copy model ID")}
                  onClick={onCopyId}
                >
                  <Copy size={12} aria-hidden="true" />
                </button>
              </>
            )}
          </div>
          <ModelAvailabilityRow model={card.model} t={t} />
        </td>
        <td className={dimClass}>
          <div className="nt-mp-chain-cell">
            <div
              className="nt-mp-chain-flow"
              title={chainTooltip || undefined}
              onClick={onToggleExpand}
            >
              {shownLinks.length > 0 ? (
                <>
                  {shownLinks.map((link, index) => {
                    const linkClass =
                      index === shownLinks.findIndex((item) => item.enabledAccountCount > 0)
                        ? "nt-mp-chain-primary"
                        : link.enabledAccountCount === 0
                          ? "nt-mp-chain-off"
                          : "";
                    return (
                      <span
                        key={link.providerId}
                        style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
                      >
                        {index > 0 ? <span className="nt-mp-chain-sep">›</span> : null}
                        <span className={linkClass}>
                          {index + 1}. {link.providerLabel}
                        </span>
                      </span>
                    );
                  })}
                  {remainingCount > 0 ? (
                    <span className="nt-mp-chain-sep">+{remainingCount}</span>
                  ) : null}
                </>
              ) : (
                <span className="nt-mp-chain-off">
                  {t("无直连渠道", "No direct channels")}
                </span>
              )}
              {card.fallbackModel ? (
                <span
                  className="nt-mp-fallback-tail"
                  data-off={fallbackOff ? "true" : "false"}
                  title={t(
                    `当前置渠道全部无法调用时，自动回退调用 ${card.fallbackModel}`,
                    `Falls back to ${card.fallbackModel} when all direct channels fail`,
                  )}
                >
                  ↪ {card.fallbackModel}
                </span>
              ) : null}
            </div>
            {expanded && canResetOrder ? (
              <button
                type="button"
                className="nt-mp-quiet-btn"
                disabled={editorLocked}
                aria-label={t("恢复继承顺序", "Restore inherited order")}
                onClick={onResetChain}
              >
                {t("↺ 默认", "↺ Default")}
              </button>
            ) : null}
          </div>
        </td>
        <td className={`nt-directory-cell-num ${dimClass}`.trim()}>
          {accountCount === 0 ? (
            <span className="n-muted">0 / 0</span>
          ) : (
            <span className="nt-mp-avail-count" data-ok={enabledAccountCount > 0 ? "true" : undefined}>
              <i aria-hidden="true" />
              {enabledAccountCount} / {accountCount}
            </span>
          )}
        </td>
        <td>
          <div className="nt-mp-row-actions">
            <Switch
              checked={card.enabled}
              disabled={editorLocked}
              aria-label={t(`启用 ${card.model}`, `Enable ${card.model}`)}
              onChange={(event) => onToggleEnabled(event.currentTarget.checked)}
            />
            <button
              type="button"
              className="u-row-btn"
              disabled={editorLocked}
              aria-label={t("编辑模型", "Edit model")}
              onClick={onEditModel}
            >
              {t("编辑", "Edit")}
            </button>
            <button
              type="button"
              className="u-row-btn u-row-btn--danger"
              disabled={editorLocked}
              aria-label={t("删除模型", "Delete model")}
              title={t(`删除 ${card.model}`, `Delete ${card.model}`)}
              onClick={onDeleteModel}
            >
              {t("删除", "Delete")}
            </button>
          </div>
        </td>
      </tr>
      {expanded ? (
        <ModelPoolChildRows
          card={card}
          allModels={allModels}
          aliases={aliases}
          editorLocked={editorLocked}
          t={t}
          onMoveProvider={onMoveProvider}
          onRemoveProvider={onRemoveProvider}
          onToggleProvider={onToggleProvider}
          onUpdateFallback={onUpdateFallback}
        />
      ) : null}
    </>
  );
}
