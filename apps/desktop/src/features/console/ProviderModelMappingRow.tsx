import { Checkbox } from "@neuro/ui";
import { useEffect, useRef, useState } from "react";

export type ModelMappingRowItem = {
  id: string;
  source: string;
  targets: string[];
};

export type ProviderModelMappingRowProps = {
  row: ModelMappingRowItem;
  sourceOptions: readonly string[];
  targetOptions: readonly string[];
  maxModelLength: number;
  disabled: boolean;
  autoFocusRef?: React.RefObject<HTMLInputElement | null>;
  t(zh: string, en: string): string;
  onSourceDraftChange?(next: string | null): void;
  onCommitSource(nextSource: string): boolean;
  onToggleTarget(target: string, checked: boolean): boolean;
  onAddCustomTarget(target: string): boolean;
  onClearTargets(): void;
  onDeleteRow(): void;
};

/** Single-row V2 1 -> N model mapping control: [source ▾/input] -> [target ✕]... [+ ▾] [✕]. */
export function ProviderModelMappingRow({
  row,
  sourceOptions,
  targetOptions,
  maxModelLength,
  disabled,
  autoFocusRef,
  t,
  onSourceDraftChange,
  onCommitSource,
  onToggleTarget,
  onAddCustomTarget,
  onClearTargets,
  onDeleteRow,
}: ProviderModelMappingRowProps) {
  const rowRef = useRef<HTMLDivElement>(null);
  const [sourceDraft, setSourceDraft] = useState(row.source);
  const [srcOpen, setSrcOpen] = useState(false);
  const [srcFilter, setSrcFilter] = useState("");
  const [targetOpen, setTargetOpen] = useState(false);
  const [customTarget, setCustomTarget] = useState("");
  const [sessionTargets, setSessionTargets] = useState<string[]>(() => [...row.targets]);

  useEffect(() => {
    if (row.targets.length === 0) return;
    setSessionTargets((prev) => {
      const next = [...prev];
      let changed = false;
      for (const item of row.targets) {
        if (!next.includes(item)) {
          next.push(item);
          changed = true;
        }
      }
      return changed ? next : prev;
    });
  }, [row.targets]);

  useEffect(() => {
    setSourceDraft(row.source);
  }, [row.source]);

  useEffect(() => {
    if (!srcOpen && !targetOpen) return;
    const handlePointerDown = (event: PointerEvent) => {
      if (rowRef.current && !rowRef.current.contains(event.target as Node)) {
        setSrcOpen(false);
        setTargetOpen(false);
      }
    };
    document.addEventListener("pointerdown", handlePointerDown);
    return () => document.removeEventListener("pointerdown", handlePointerDown);
  }, [srcOpen, targetOpen]);

  const commitDraftSource = (raw: string) => {
    const trimmed = raw.trim();
    if (trimmed === row.source) {
      setSourceDraft(row.source);
      onSourceDraftChange?.(null);
      return true;
    }
    if (!trimmed && row.targets.length === 0 && !row.source) {
      setSourceDraft("");
      return true;
    }
    const ok = onCommitSource(trimmed);
    if (ok) {
      setSourceDraft(trimmed);
      onSourceDraftChange?.(null);
    }
    return ok;
  };

  const submitCustomTarget = () => {
    const trimmed = customTarget.trim();
    if (!trimmed || disabled) return;
    if (onAddCustomTarget(trimmed)) {
      setCustomTarget("");
    }
  };

  const mergedTargets = [...new Set([...targetOptions, ...sessionTargets, ...row.targets])];
  const filteredTargets = customTarget.trim()
    ? mergedTargets.filter((item) => item.toLowerCase().includes(customTarget.trim().toLowerCase()))
    : mergedTargets;
  const filteredSources = srcFilter.trim()
    ? sourceOptions.filter((item) => item.toLowerCase().includes(srcFilter.trim().toLowerCase()))
    : sourceOptions;

  return (
    <div
      ref={rowRef}
      className="nt-mm-row"
      onKeyDown={(event) => {
        if (event.key === "Escape" && (srcOpen || targetOpen)) {
          event.preventDefault();
          event.stopPropagation();
          setSrcOpen(false);
          setTargetOpen(false);
        }
      }}
    >
      <div className="nt-mm-cell">
        <div className="nt-mm-src-box">
          <input
            ref={autoFocusRef}
            className="nt-mm-src-input"
            value={sourceDraft}
            maxLength={maxModelLength}
            disabled={disabled}
            placeholder={t("请求模型", "Requested model")}
            aria-label={
              row.source
                ? t(`请求模型 ${row.source}`, `Requested model ${row.source}`)
                : t("请求模型", "Requested model")
            }
            onChange={(event) => {
              const next = event.currentTarget.value;
              setSourceDraft(next);
              onSourceDraftChange?.(next);
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                commitDraftSource(sourceDraft);
              }
            }}
            onBlur={() => {
              commitDraftSource(sourceDraft);
            }}
          />
          {sourceOptions.length > 0 ? (
            <button
              type="button"
              className="nt-mm-src-toggle"
              disabled={disabled}
              aria-expanded={srcOpen}
              aria-label={
                row.source
                  ? t(`切换请求模型 ${row.source}`, `Switch requested model ${row.source}`)
                  : t("选择请求模型", "Select requested model")
              }
              onClick={() => {
                setTargetOpen(false);
                setSrcFilter("");
                setSrcOpen((prev) => !prev);
              }}
            >
              ▾
            </button>
          ) : null}
        </div>

        {srcOpen ? (
          <div className="nt-mm-popover" role="region" aria-label={t("候选请求模型", "Candidate requested models")}>
            {sourceOptions.length > 6 ? (
              <input
                className="nt-mm-custom-input"
                value={srcFilter}
                placeholder={t("搜索用户模型…", "Search requested models…")}
                aria-label={t("搜索用户模型", "Search requested models")}
                onChange={(event) => setSrcFilter(event.currentTarget.value)}
              />
            ) : null}
            <div className="nt-mm-option-list u-track-list">
              {filteredSources.map((candidate) => (
                <button
                  type="button"
                  key={candidate}
                  className="nt-mm-opt-btn"
                  aria-selected={candidate === row.source}
                  onClick={() => {
                    if (commitDraftSource(candidate)) {
                      setSrcOpen(false);
                    }
                  }}
                >
                  {candidate}
                </button>
              ))}
              {filteredSources.length === 0 ? (
                <p className="nt-mm-empty">{t("无匹配模型", "No matching models")}</p>
              ) : null}
            </div>
          </div>
        ) : null}
      </div>

      <span className="nt-mm-arrow" aria-hidden="true">
        →
      </span>

      <div className="nt-mm-cell">
        <div className="nt-mm-targets-box">
          {row.targets.map((targetName) => (
            <span key={targetName} className="nt-mm-chip" title={targetName}>
              <span className="nt-mm-chip__text">{targetName}</span>
              <button
                type="button"
                className="nt-mm-chip__remove"
                disabled={disabled}
                aria-label={t(`移除映射目标 ${targetName}`, `Remove mapped target ${targetName}`)}
                onClick={() => {
                  onToggleTarget(targetName, false);
                }}
              >
                ✕
              </button>
            </span>
          ))}
          <button
            type="button"
            className="nt-mm-add-target-btn"
            disabled={disabled}
            aria-expanded={targetOpen}
            aria-label={
              row.source
                ? t(`选择映射目标 · ${row.source}`, `Select mapped targets · ${row.source}`)
                : t("选择映射目标", "Select mapped targets")
            }
            onClick={() => {
              setSrcOpen(false);
              setTargetOpen((prev) => !prev);
            }}
          >
            + ▾
          </button>
        </div>

        {targetOpen ? (
          <div className="nt-mm-popover" role="region" aria-label={t("映射目标列表", "Mapped target options")}>
            <div className="nt-mm-custom-bar">
              <input
                className="nt-mm-custom-input"
                value={customTarget}
                maxLength={maxModelLength}
                disabled={disabled}
                placeholder={t("搜索或输入精确目标模型…", "Search or enter exact target…")}
                aria-label={t("自定义映射模型", "Custom mapped model")}
                onChange={(event) => setCustomTarget(event.currentTarget.value)}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    event.preventDefault();
                    submitCustomTarget();
                  }
                }}
              />
              <button
                type="button"
                className="nt-mm-mini-btn"
                disabled={disabled || !customTarget.trim()}
                aria-label={t("添加映射模型", "Add mapped model")}
                onClick={submitCustomTarget}
              >
                {t("添加", "Add")}
              </button>
              {row.targets.length > 0 ? (
                <button
                  type="button"
                  className="nt-mm-mini-btn"
                  disabled={disabled}
                  aria-label={t("清空关联", "Clear links")}
                  onClick={onClearTargets}
                >
                  {t("清空", "Clear")}
                </button>
              ) : null}
            </div>
            <div className="nt-mm-option-list u-track-list">
              {filteredTargets.map((targetName) => (
                <div key={targetName} className="nt-mm-check-item">
                  <Checkbox
                    label={targetName}
                    title={targetName}
                    checked={row.targets.includes(targetName)}
                    disabled={disabled}
                    onChange={(event) => {
                      onToggleTarget(targetName, event.target.checked);
                    }}
                  />
                </div>
              ))}
              {filteredTargets.length === 0 ? (
                <p className="nt-mm-empty">
                  {mergedTargets.length
                    ? t("无匹配池内模型，可直接点击添加", "No matching pool model; click Add to use exact ID")
                    : t("暂无候选模型，可输入精确模型添加", "No candidate models; type an exact model ID")}
                </p>
              ) : null}
            </div>
          </div>
        ) : null}
      </div>

      <button
        type="button"
        className="nt-mm-row-del"
        disabled={disabled}
        aria-label={
          row.source
            ? t(`删除映射 ${row.source}`, `Delete mapping ${row.source}`)
            : t("删除映射行", "Delete mapping row")
        }
        onClick={onDeleteRow}
      >
        ✕
      </button>
    </div>
  );
}
