import { useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@neuro/ui";
import { ChevronDown, Plus, Search } from "lucide-react";
import type { EntitlementPoolDetails } from "./entitlementPoolViewModel";
import type { TranslateFn } from "./credentialGroupsWorkspaceTypes";
import "./EntitlementPoolTopbar.css";

const MAX_VISIBLE_SLOTS = 4;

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
  const groupRef = useRef<HTMLDivElement>(null);
  const moreRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const skipBlurRef = useRef(false);
  const lastClickRef = useRef<{ rowId: string; time: number }>({ rowId: "", time: 0 });
  const [slotCap, setSlotCap] = useState(MAX_VISIBLE_SLOTS);
  const [promotedRowId, setPromotedRowId] = useState<string | null>(null);
  const [moreOpen, setMoreOpen] = useState(false);
  const [moreQuery, setMoreQuery] = useState("");

  useEffect(() => {
    if ((renamingRowId || creatingNew) && inputRef.current) {
      inputRef.current.focus();
      inputRef.current.select();
    }
  }, [renamingRowId, creatingNew]);

  useEffect(() => {
    const activeIndex = pools.findIndex((p) => p.rowId === activeRowId);
    if (activeIndex >= Math.max(1, slotCap - 1)) {
      setPromotedRowId(activeRowId);
    }
  }, [activeRowId, pools, slotCap]);

  useEffect(() => {
    if (typeof ResizeObserver === "undefined") return;
    const parent = groupRef.current?.closest(".nt-titlebar__drag");
    if (!parent) return;
    const updateCap = () => {
      const w = parent.clientWidth;
      setSlotCap(w < 380 ? 2 : w < 480 ? 3 : MAX_VISIBLE_SLOTS);
    };
    updateCap();
    const observer = new ResizeObserver(updateCap);
    observer.observe(parent);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!moreOpen) return;
    const handleOutside = (event: MouseEvent) => {
      if (!moreRef.current?.contains(event.target as Node)) {
        setMoreOpen(false);
      }
    };
    document.addEventListener("mousedown", handleOutside);
    return () => document.removeEventListener("mousedown", handleOutside);
  }, [moreOpen]);

  const { visiblePools, promotedRankByRowId } = useMemo(() => {
    const ranks = new Map<string, number>();
    if (creatingNew) {
      const maxExisting = Math.max(0, slotCap - 1);
      return {
        visiblePools: pools.length <= maxExisting ? pools : pools.slice(0, maxExisting),
        promotedRankByRowId: ranks,
      };
    }
    if (pools.length <= slotCap) {
      return { visiblePools: pools, promotedRankByRowId: ranks };
    }
    const fixedCount = Math.max(1, slotCap - 1);
    const front = pools.slice(0, fixedCount);
    const backIdx = promotedRowId
      ? pools.findIndex((p, idx) => idx >= fixedCount && p.rowId === promotedRowId)
      : -1;
    const slotFour = backIdx >= 0 ? pools[backIdx]! : pools[fixedCount]!;
    if (backIdx >= fixedCount) {
      ranks.set(slotFour.rowId, backIdx + 1);
    }
    return { visiblePools: [...front, slotFour], promotedRankByRowId: ranks };
  }, [creatingNew, pools, promotedRowId, slotCap]);

  const hiddenCount = Math.max(0, pools.length - slotCap);
  const filteredAllPools = useMemo(() => {
    const q = moreQuery.trim().toLowerCase();
    return q ? pools.filter((p) => p.name.toLowerCase().includes(q)) : pools;
  }, [moreQuery, pools]);

  const handleTabClick = (pool: EntitlementPoolDetails) => {
    const now = Date.now();
    if (
      !locked &&
      !pool.isDefault &&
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
    <div ref={groupRef} className="nt-ep-topbar-group">
      <div
        className="nt-ep-slot-rail"
        role="tablist"
        aria-label={t("权益池列表", "Entitlement pools")}
      >
        {visiblePools.map((pool) => {
          const isActive = pool.rowId === activeRowId;
          const isRenaming = pool.rowId === renamingRowId;
          const rank = promotedRankByRowId.get(pool.rowId);
          const dotTone = !pool.enabled
            ? undefined
            : pool.activeAccounts === 0
              ? "warning"
              : "active";

          if (isRenaming) {
            return (
              <div key={pool.rowId} className="nt-ep-slot-pill nt-ep-slot-pill--editing">
                <span className="nt-ep-tab__dot" data-tone={dotTone} aria-hidden="true" />
                <input
                  ref={inputRef}
                  type="text"
                  className="nt-ep-slot-pill__input"
                  aria-label={t("编辑权益池名称", "Edit entitlement pool name")}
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
              className="nt-ep-slot-pill"
              title={
                locked || pool.isDefault
                  ? pool.name
                  : `${pool.name} · ${t("双击改名", "Double-click to rename")}`
              }
              onClick={() => handleTabClick(pool)}
              onDoubleClick={() => {
                if (!locked && !pool.isDefault) {
                  onStartRename(pool.rowId, pool.name);
                }
              }}
            >
              <span className="nt-ep-tab__dot" data-tone={dotTone} aria-hidden="true" />
              <span className="nt-ep-slot-pill__name">{pool.name}</span>
              {rank ? <span className="nt-ep-slot-pill__rank">#{rank}</span> : null}
            </button>
          );
        })}

        {creatingNew ? (
          <div className="nt-ep-slot-pill nt-ep-slot-pill--editing">
            <span className="nt-ep-tab__dot" data-tone="warning" aria-hidden="true" />
            <input
              ref={inputRef}
              type="text"
              className="nt-ep-slot-pill__input"
              aria-label={t("编辑权益池名称", "Edit entitlement pool name")}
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

        {hiddenCount > 0 ? (
          <div ref={moreRef} className="nt-ep-more-wrap">
            <button
              type="button"
              className="nt-ep-more-btn"
              aria-expanded={moreOpen}
              aria-label={t(`更多权益池 (+${hiddenCount})`, `More pools (+${hiddenCount})`)}
              onClick={() => {
                setMoreQuery("");
                setMoreOpen((prev) => !prev);
              }}
            >
              <span>+{hiddenCount}</span>
              <ChevronDown size={11} aria-hidden="true" />
            </button>
            {moreOpen ? (
              <div className="nt-ep-more-popover" role="dialog" aria-label={t("全部权益池", "All entitlement pools")}>
                <div className="u-topbar-search" style={{ width: "100%" }}>
                  <Search size={12} aria-hidden="true" />
                  <input
                    type="search"
                    aria-label={t("搜索权益池", "Search pools")}
                    placeholder={t("搜索权益池…", "Search pools…")}
                    value={moreQuery}
                    onChange={(e) => setMoreQuery(e.target.value)}
                  />
                </div>
                <div className="u-track-list nt-ep-more-list">
                  {filteredAllPools.map((pool, idx) => (
                    <button
                      key={pool.rowId}
                      type="button"
                      className="u-track-item nt-ep-more-item"
                      aria-selected={pool.rowId === activeRowId}
                      onClick={() => {
                        onSelect(pool.rowId);
                        setMoreOpen(false);
                      }}
                    >
                      <span className="nt-ep-truncate">{pool.name}</span>
                      <span className="n-muted" style={{ fontFamily: "var(--nt-font-mono)" }}>
                        #{idx + 1}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            ) : null}
          </div>
        ) : null}
      </div>

      <Button
        compact
        variant="quiet"
        className="nt-ep-new-btn"
        aria-label={t("新建池", "New")}
        disabled={locked}
        onClick={onCreateNew}
      >
        <Plus size={14} aria-hidden="true" />
        <span>{t("新建池", "New")}</span>
      </Button>
    </div>
  );
}
