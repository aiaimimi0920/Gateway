import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";
import { Button, Dialog } from "@neuro/ui";
import { ChevronDown, Plus, X } from "lucide-react";
import type { AccountGroupDraftRow } from "./accountGroupDraft";
import type { TranslateFn } from "./credentialGroupsWorkspaceTypes";
import "./EntitlementPreModelMappingDialog.css";

type MappingDraftRow = {
  id: string;
  source: string;
  target: string;
};

let nextMappingRowSeq = 1;
function makeMappingRow(source = "", target = ""): MappingDraftRow {
  nextMappingRowSeq += 1;
  return { id: `premap-${nextMappingRowSeq}`, source, target };
}

function validMappingToken(value: string): boolean {
  return (
    value.length > 0 &&
    value.length <= 256 &&
    !value.includes("*") &&
    !/[\s\u0000-\u001f\u007f]/.test(value)
  );
}

function ModelCombobox(props: {
  value: string;
  options: readonly string[];
  placeholder: string;
  ariaLabel: string;
  chevronLabel: string;
  disabled: boolean;
  onChange: (next: string) => void;
}) {
  const { value, options, placeholder, ariaLabel, chevronLabel, disabled, onChange } = props;
  const anchorRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const portalRef = useRef<HTMLDivElement>(null);
  const suppressFocusResetRef = useRef(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [showAll, setShowAll] = useState(false);
  const [portalHost, setPortalHost] = useState<HTMLElement | null>(null);
  const [portalStyle, setPortalStyle] = useState<CSSProperties | null>(null);

  const filtered = useMemo(() => {
    const q = showAll ? "" : value.trim().toLowerCase();
    const matches = q
      ? options.filter((item) => item.toLowerCase().includes(q))
      : options;
    return matches.slice(0, 64);
  }, [options, showAll, value]);

  const syncPosition = useCallback(() => {
    const el = anchorRef.current;
    if (!el || typeof document === "undefined") return;
    const host = (el.closest('[role="dialog"]') as HTMLElement | null) ?? document.body;
    setPortalHost(host);
    const rect = el.getBoundingClientRect();
    const hostRect = host === document.body ? null : host.getBoundingClientRect();
    const viewportHeight = window.innerHeight || 720;
    const spaceBelow = viewportHeight - rect.bottom - 12;
    const spaceAbove = rect.top - 12;
    const flipUp = spaceBelow < 180 && spaceAbove > spaceBelow;
    const maxHeight = Math.max(120, Math.min(240, flipUp ? spaceAbove : spaceBelow));
    const width = Math.max(rect.width, 180);
    const originLeft = hostRect ? hostRect.left + host.clientLeft : 0;
    const originTop = hostRect ? hostRect.top + host.clientTop : 0;
    const originBottom = hostRect ? hostRect.bottom - host.clientTop : viewportHeight;
    setPortalStyle(
      flipUp
        ? {
            position: hostRect ? "absolute" : "fixed",
            left: rect.left - originLeft,
            width,
            bottom: originBottom - rect.top + 4,
            maxHeight,
          }
        : {
            position: hostRect ? "absolute" : "fixed",
            left: rect.left - originLeft,
            width,
            top: rect.bottom - originTop + 4,
            maxHeight,
          },
    );
  }, []);

  useLayoutEffect(() => {
    if (!menuOpen || filtered.length === 0) return;
    syncPosition();
    const handleResize = () => syncPosition();
    const handleScroll = (event: Event) => {
      if (portalRef.current && event.target === portalRef.current) return;
      syncPosition();
    };
    window.addEventListener("resize", handleResize);
    window.addEventListener("scroll", handleScroll, true);
    return () => {
      window.removeEventListener("resize", handleResize);
      window.removeEventListener("scroll", handleScroll, true);
    };
  }, [filtered.length, menuOpen, syncPosition]);

  useEffect(() => {
    if (!menuOpen || typeof document === "undefined") return;
    const handleOutside = (event: Event) => {
      const target = event.target as Node | null;
      if (!target) return;
      if (anchorRef.current?.contains(target) || portalRef.current?.contains(target)) {
        return;
      }
      setMenuOpen(false);
    };
    document.addEventListener("pointerdown", handleOutside, true);
    document.addEventListener("focusin", handleOutside, true);
    return () => {
      document.removeEventListener("pointerdown", handleOutside, true);
      document.removeEventListener("focusin", handleOutside, true);
    };
  }, [menuOpen]);

  return (
    <div ref={anchorRef} className="nt-ep-premap-combo">
      <input
        ref={inputRef}
        type="text"
        className="nt-ep-premap-input"
        value={value}
        placeholder={placeholder}
        aria-label={ariaLabel}
        disabled={disabled}
        onFocus={() => {
          if (suppressFocusResetRef.current) {
            suppressFocusResetRef.current = false;
          } else {
            setShowAll(false);
          }
          setMenuOpen(true);
        }}
        onChange={(e) => {
          setShowAll(false);
          onChange(e.target.value);
          setMenuOpen(true);
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape" && menuOpen) {
            e.preventDefault();
            e.stopPropagation();
            setMenuOpen(false);
          } else if (e.key === "Tab") {
            setMenuOpen(false);
          }
        }}
      />
      <button
        type="button"
        tabIndex={-1}
        className="nt-ep-premap-chevron"
        aria-label={chevronLabel}
        disabled={disabled || options.length === 0}
        onMouseDown={(e) => {
          e.preventDefault();
          if (disabled || options.length === 0) return;
          setShowAll(true);
          setMenuOpen((prev) => {
            const next = !prev;
            if (next) {
              suppressFocusResetRef.current = true;
              inputRef.current?.focus();
            }
            return next;
          });
        }}
      >
        <ChevronDown size={13} aria-hidden="true" />
      </button>
      {menuOpen && filtered.length > 0 && portalStyle && portalHost
        ? createPortal(
            <div
              ref={portalRef}
              className="nt-ep-premap-menu-portal"
              role="listbox"
              aria-label={chevronLabel}
              style={portalStyle}
              onWheel={(e) => e.stopPropagation()}
              onTouchMove={(e) => e.stopPropagation()}
            >
              {filtered.map((option) => (
                <button
                  key={option}
                  type="button"
                  role="option"
                  aria-selected={option === value}
                  className="nt-ep-premap-option"
                  onMouseDown={(e) => {
                    e.preventDefault();
                  }}
                  onClick={() => {
                    onChange(option);
                    setMenuOpen(false);
                  }}
                >
                  {option}
                </button>
              ))}
            </div>,
            portalHost,
          )
        : null}
    </div>
  );
}

export type EntitlementPreModelMappingControlProps = {
  visible: boolean;
  poolName: string;
  locked: boolean;
  groupDraft: AccountGroupDraftRow;
  poolModelOptions: readonly string[];
  modelPoolOptions?: readonly string[];
  t: TranslateFn;
  onUpdate: (patch: { mappings?: Record<string, string>; enabled?: boolean }) => void;
};

export function EntitlementPreModelMappingControl({
  visible,
  poolName,
  locked,
  groupDraft,
  poolModelOptions,
  modelPoolOptions,
  t,
  onUpdate,
}: EntitlementPreModelMappingControlProps) {
  const [open, setOpen] = useState(false);
  const [rows, setRows] = useState<MappingDraftRow[]>(() => [makeMappingRow()]);
  const [error, setError] = useState<string | null>(null);
  const [statusText, setStatusText] = useState<string>("");

  const savedEntries = useMemo(
    () => Object.entries(groupDraft.preModelMappings ?? {}),
    [groupDraft.preModelMappings],
  );
  const savedCount = savedEntries.length;
  const enabled = Boolean(groupDraft.preModelMappingEnabled);

  const mergedOptions = useMemo(() => {
    const seen = new Set<string>();
    const list: string[] = [];
    for (const item of [...(modelPoolOptions ?? []), ...poolModelOptions]) {
      const trimmed = item.trim();
      if (trimmed && !seen.has(trimmed)) {
        seen.add(trimmed);
        list.push(trimmed);
      }
    }
    return list;
  }, [modelPoolOptions, poolModelOptions]);

  useEffect(() => {
    if (!open) return;
    setRows(
      savedEntries.length > 0
        ? savedEntries.map(([source, target]) => makeMappingRow(source, target))
        : [makeMappingRow()],
    );
    setError(null);
    setStatusText("");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, groupDraft.id]);

  const validateRows = (): Record<string, string> | null => {
    const cleaned: Record<string, string> = Object.create(null);
    const seen = new Set<string>();
    for (let i = 0; i < rows.length; i += 1) {
      const src = rows[i].source.trim();
      const dst = rows[i].target.trim();
      if (!src && !dst) continue;
      if (!src || !dst) {
        setError(t(`第 ${i + 1} 行未填写完整`, `Row ${i + 1} is incomplete`));
        return null;
      }
      if (!validMappingToken(src) || !validMappingToken(dst)) {
        setError(
          t(
            `第 ${i + 1} 行模型名不可包含空格或通配符`,
            `Row ${i + 1} contains whitespace or wildcards`,
          ),
        );
        return null;
      }
      if (src === dst) {
        setError(t(`第 ${i + 1} 行源模型与目标模型相同`, `Row ${i + 1} maps a model to itself`));
        return null;
      }
      if (seen.has(src)) {
        setError(t(`源模型「${src}」重复`, `Duplicate source model "${src}"`));
        return null;
      }
      seen.add(src);
      cleaned[src] = dst;
    }
    setError(null);
    return cleaned;
  };

  const handleSave = () => {
    const cleaned = validateRows();
    if (!cleaned) return;
    onUpdate({ mappings: cleaned });
    const entries = Object.entries(cleaned);
    setRows(
      entries.length > 0
        ? entries.map(([source, target]) => makeMappingRow(source, target))
        : [makeMappingRow()],
    );
    setStatusText(t("已保存", "Saved"));
  };

  const handleToggleEnable = () => {
    if (!enabled) {
      const cleaned = validateRows();
      if (!cleaned) return;
      onUpdate({ mappings: cleaned, enabled: true });
      setStatusText(t("已启用", "Enabled"));
    } else {
      onUpdate({ enabled: false });
      setStatusText(t("已停用", "Disabled"));
    }
  };

  if (!visible) {
    return null;
  }

  return (
    <>
      <button
        type="button"
        className="nt-ep-premap-trigger"
        disabled={locked}
        onClick={() => setOpen(true)}
      >
        {savedCount > 0 ? (
          <span
            className="nt-ep-premap-dot"
            data-active={enabled ? "true" : undefined}
            aria-hidden="true"
          />
        ) : null}
        <span>{t("前置模型映射", "Pre-model mapping")}</span>
        {savedCount > 0 ? <span className="nt-ep-premap-count">{savedCount}</span> : null}
      </button>

      <span className="nt-ep-sep" aria-hidden="true" />

      <Dialog
        open={open}
        onOpenChange={setOpen}
        title={t(`前置模型映射 · ${poolName}`, `Pre-model mapping · ${poolName}`)}
        closeLabel={t("关闭", "Close")}
        className="nt-ep-dialog nt-ep-premap-dialog"
      >
        <div style={{ display: "grid", gap: 12 }}>
          <div
            className="nt-ep-premap-rows"
            data-scrollable={rows.length > 6 ? "true" : undefined}
          >
            {rows.map((row, idx) => (
              <div key={row.id} className="nt-ep-premap-row">
                <ModelCombobox
                  value={row.source}
                  options={mergedOptions}
                  placeholder={t("源模型", "Source model")}
                  ariaLabel={t(`源模型 ${idx + 1}`, `Source model ${idx + 1}`)}
                  chevronLabel={t(`展开源模型 ${idx + 1}`, `Expand source models ${idx + 1}`)}
                  disabled={locked}
                  onChange={(value) => {
                    setError(null);
                    setStatusText("");
                    setRows((prev) =>
                      prev.map((item, i) => (i === idx ? { ...item, source: value } : item)),
                    );
                  }}
                />
                <span className="nt-ep-premap-arrow" aria-hidden="true">
                  →
                </span>
                <ModelCombobox
                  value={row.target}
                  options={mergedOptions}
                  placeholder={t("目标模型", "Target model")}
                  ariaLabel={t(`目标模型 ${idx + 1}`, `Target model ${idx + 1}`)}
                  chevronLabel={t(`展开目标模型 ${idx + 1}`, `Expand target models ${idx + 1}`)}
                  disabled={locked}
                  onChange={(value) => {
                    setError(null);
                    setStatusText("");
                    setRows((prev) =>
                      prev.map((item, i) => (i === idx ? { ...item, target: value } : item)),
                    );
                  }}
                />
                <button
                  type="button"
                  className="nt-ep-premap-del"
                  disabled={locked}
                  aria-label={t(`删除第 ${idx + 1} 行`, `Remove row ${idx + 1}`)}
                  onClick={() => {
                    setError(null);
                    setStatusText("");
                    setRows((prev) => {
                      const next = prev.filter((_, i) => i !== idx);
                      return next.length > 0 ? next : [makeMappingRow()];
                    });
                  }}
                >
                  <X size={14} aria-hidden="true" />
                </button>
              </div>
            ))}
          </div>

          {error ? (
            <div role="alert" className="nt-ep-premap-error">
              {error}
            </div>
          ) : null}

          <div className="n-dialog-actions nt-ep-premap-footer">
            <div className="nt-ep-premap-footer-left">
              <Button
                compact
                variant="quiet"
                disabled={locked || rows.length >= 256}
                onClick={() => {
                  setError(null);
                  setRows((prev) => [...prev, makeMappingRow()]);
                }}
              >
                <Plus size={13} aria-hidden="true" />
                <span>{t("添加", "Add")}</span>
              </Button>
              {statusText ? <span className="n-muted">{statusText}</span> : null}
            </div>

            <div className="nt-ep-premap-footer-right">
              <button
                type="button"
                className="nt-ep-premap-enable-btn"
                data-enabled={enabled ? "true" : undefined}
                aria-pressed={enabled}
                disabled={locked}
                onClick={handleToggleEnable}
              >
                <span
                  className="nt-ep-premap-dot"
                  data-active={enabled ? "true" : undefined}
                  aria-hidden="true"
                />
                <span>{enabled ? t("已启用", "Enabled") : t("启用", "Enable")}</span>
              </button>
              <Button compact variant="primary" disabled={locked} onClick={handleSave}>
                {t("保存", "Save")}
              </Button>
            </div>
          </div>
        </div>
      </Dialog>
    </>
  );
}
