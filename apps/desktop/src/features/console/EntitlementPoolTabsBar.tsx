import { useEffect, useRef } from "react";
import { Button } from "@neuro/ui";
import { Plus } from "lucide-react";
import type { EntitlementPoolDetails } from "./entitlementPoolViewModel";
import type { TranslateFn } from "./credentialGroupsWorkspaceTypes";

export type EntitlementPoolTabsBarProps = {
  t: TranslateFn;
  pools: readonly EntitlementPoolDetails[];
  activeRowId: string;
  renamingRowId: string | null;
  creatingNew?: boolean;
  renameDraft: string;
  locked: boolean;
  onSelect: (rowId: string) => void;
  onStartRename: (rowId: string, currentName: string) => void;
  onRenameDraftChange: (value: string) => void;
  onCommitRename: (rowId: string) => void;
  onCancelRename: (rowId: string) => void;
  onCreateNew: () => void;
};

export function EntitlementPoolTabsBar({
  t,
  pools,
  activeRowId,
  renamingRowId,
  creatingNew = false,
  renameDraft,
  locked,
  onSelect,
  onStartRename,
  onRenameDraftChange,
  onCommitRename,
  onCancelRename,
  onCreateNew,
}: EntitlementPoolTabsBarProps) {
  const inputRef = useRef<HTMLInputElement>(null);
  const skipBlurRef = useRef(false);
  const lastClickRef = useRef<{ rowId: string; time: number }>({ rowId: "", time: 0 });

  useEffect(() => {
    if ((renamingRowId || creatingNew) && inputRef.current) {
      inputRef.current.focus();
      inputRef.current.select();
    }
  }, [renamingRowId, creatingNew]);

  const handleTabClick = (pool: EntitlementPoolDetails) => {
    const now = Date.now();
    if (
      !locked &&
      lastClickRef.current.rowId === pool.rowId &&
      now - lastClickRef.current.time < 320
    ) {
      lastClickRef.current = { rowId: "", time: 0 };
      onStartRename(pool.rowId, pool.name);
      return;
    }
    lastClickRef.current = { rowId: pool.rowId, time: now };
    if (activeRowId !== pool.rowId) {
      onSelect(pool.rowId);
    }
  };

  return (
    <div className="nt-ep-tabs-bar">
      <div
        className="nt-ep-tabs-list"
        role="tablist"
        aria-label={t("权益池列表", "Entitlement pools")}
      >
        {pools.map((pool) => {
          const isActive = pool.rowId === activeRowId;
          const isRenaming = pool.rowId === renamingRowId;
          const dotTone = !pool.enabled
            ? undefined
            : pool.activeAccounts === 0
              ? "warning"
              : "active";

          if (isRenaming) {
            return (
              <div key={pool.rowId} className="nt-ep-tab nt-ep-tab--editing">
                <span className="nt-ep-tab__dot" data-tone={dotTone} aria-hidden="true" />
                <input
                  ref={inputRef}
                  type="text"
                  className="nt-ep-tab__input"
                  aria-label={t("编辑权益池名称", "Edit entitlement pool name")}
                  style={{ width: `${Math.max(5, renameDraft.length + 1)}em` }}
                  value={renameDraft}
                  onChange={(e) => onRenameDraftChange(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      skipBlurRef.current = true;
                      onCommitRename(pool.rowId);
                    } else if (e.key === "Escape") {
                      e.preventDefault();
                      skipBlurRef.current = true;
                      onCancelRename(pool.rowId);
                    }
                  }}
                  onBlur={() => {
                    if (skipBlurRef.current) {
                      skipBlurRef.current = false;
                      return;
                    }
                    onCommitRename(pool.rowId);
                  }}
                />
              </div>
            );
          }

          return (
            <button
              key={pool.rowId}
              type="button"
              role="tab"
              aria-selected={isActive}
              className="nt-ep-tab"
              title={locked ? pool.name : t("双击改名", "Double-click to rename")}
              onClick={() => handleTabClick(pool)}
              onDoubleClick={() => {
                if (!locked) onStartRename(pool.rowId, pool.name);
              }}
            >
              <span className="nt-ep-tab__dot" data-tone={dotTone} aria-hidden="true" />
              <span>{pool.name}</span>
            </button>
          );
        })}
        {creatingNew ? (
          <div className="nt-ep-tab nt-ep-tab--editing">
            <span className="nt-ep-tab__dot" data-tone="warning" aria-hidden="true" />
            <input
              ref={inputRef}
              type="text"
              className="nt-ep-tab__input"
              aria-label={t("编辑权益池名称", "Edit entitlement pool name")}
              style={{ width: `${Math.max(5, renameDraft.length + 1)}em` }}
              value={renameDraft}
              onChange={(e) => onRenameDraftChange(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  skipBlurRef.current = true;
                  onCommitRename("__new__");
                } else if (e.key === "Escape") {
                  e.preventDefault();
                  skipBlurRef.current = true;
                  onCancelRename("__new__");
                }
              }}
              onBlur={() => {
                if (skipBlurRef.current) {
                  skipBlurRef.current = false;
                  return;
                }
                onCommitRename("__new__");
              }}
            />
          </div>
        ) : null}
      </div>

      <Button
        compact
        variant="quiet"
        className="nt-ep-new-btn"
        disabled={locked}
        onClick={onCreateNew}
      >
        <Plus size={14} aria-hidden="true" />
        <span>{t("新建", "New")}</span>
      </Button>
    </div>
  );
}
