import { Dialog, Notice } from "@neuro/ui";
import { useEffect, useRef, useState } from "react";
import { useUiLocale } from "../../i18n/UiLocaleProvider";
import type { ProviderModelMappingEntry } from "./providerModelMappingDocument";
import { modelIdLimit, validModelId, type ModelIdPolicy } from "./providerModelId";
import { ProviderModelMappingRow, type ModelMappingRowItem } from "./ProviderModelMappingRow";
import "./ProviderModelMappingDialog.css";

export type { ProviderModelMappingEntry } from "./providerModelMappingDocument";

export type ProviderModelMappingDialogProps = {
  open: boolean;
  providerLabel: string;
  providerId: string;
  modelOptions: string[];
  upstreamModelOptions: string[];
  initialEntries: ProviderModelMappingEntry[];
  locked: boolean;
  savePending?: boolean;
  saveError?: string | null;
  modelPolicy?: ModelIdPolicy;
  onOpenChange(open: boolean): void;
  onSubmit(entries: ProviderModelMappingEntry[]): void;
};

function buildRowsFromEntries(entries: readonly ProviderModelMappingEntry[]): ModelMappingRowItem[] {
  const grouped = new Map<string, string[]>();
  for (const entry of entries) {
    const existing = grouped.get(entry.model) ?? [];
    if (!existing.includes(entry.upstreamModel)) {
      existing.push(entry.upstreamModel);
    }
    grouped.set(entry.model, existing);
  }
  if (grouped.size === 0) {
    return [{ id: "row-0", source: "", targets: [] }];
  }
  return [...grouped.entries()].map(([source, targets], idx) => ({
    id: `row-${idx}-${source}`,
    source,
    targets,
  }));
}

function flattenRows(rows: readonly ModelMappingRowItem[]): ProviderModelMappingEntry[] {
  return rows.flatMap((row) =>
    row.source ? row.targets.map((upstreamModel) => ({ model: row.source, upstreamModel })) : [],
  );
}

/** V2 500px single-row 1 -> N provider model mapping dialog (autosaves valid edits + 44px footer). */
export function ProviderModelMappingDialog({
  open,
  providerId,
  providerLabel,
  modelOptions,
  upstreamModelOptions,
  initialEntries,
  locked,
  savePending = false,
  saveError = null,
  modelPolicy = "standard",
  onOpenChange,
  onSubmit,
}: ProviderModelMappingDialogProps) {
  const { t } = useUiLocale();
  const firstInputRef = useRef<HTMLInputElement>(null);
  const rowSeqRef = useRef(1);
  const openedEntriesRef = useRef<ProviderModelMappingEntry[]>([]);
  const entriesRef = useRef<ProviderModelMappingEntry[]>([]);
  const sourceDrafts = useRef(new Map<string, string>());
  const [rows, setRows] = useState<ModelMappingRowItem[]>([{ id: "row-0", source: "", targets: [] }]);
  const [extraTargets, setExtraTargets] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    const cloned = initialEntries.map((entry) => ({ ...entry }));
    openedEntriesRef.current = cloned;
    entriesRef.current = cloned;
    sourceDrafts.current.clear();
    setRows(buildRowsFromEntries(cloned));
    setExtraTargets(
      cloned
        .map((entry) => entry.upstreamModel)
        .filter((model) => !upstreamModelOptions.includes(model)),
    );
    setError(null);
    // Only reopening resets the editor; telemetry refresh must not overwrite local edits.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, providerId]);

  const maxBytes = modelIdLimit(modelPolicy);
  const validName = (name: string) => validModelId(name, modelPolicy);
  const invalidSyntaxMsg = () =>
    t(
      `请输入符合产品语法、不含通配符的模型名（最多 ${maxBytes} 字节）。`,
      `Enter an exact model name matching product syntax, without wildcards (at most ${maxBytes} bytes).`,
    );

  const commitRows = (nextRows: ModelMappingRowItem[]): boolean => {
    if (locked) return false;
    const nextEntries = flattenRows(nextRows);
    const counts = new Map<string, number>();
    for (const entry of nextEntries) {
      if (!validName(entry.model) || !validName(entry.upstreamModel)) {
        setError(invalidSyntaxMsg());
        return false;
      }
      counts.set(entry.model, (counts.get(entry.model) ?? 0) + 1);
    }
    if (counts.size > 512 || [...counts.values()].some((count) => count > 32)) {
      setError(
        t(
          "每个模型最多关联 32 个目标，此池最多保存 512 个映射。",
          "Link at most 32 targets per model and 512 mappings per pool.",
        ),
      );
      return false;
    }
    setError(null);
    setRows(nextRows);
    if (JSON.stringify(nextEntries) !== JSON.stringify(entriesRef.current)) {
      entriesRef.current = nextEntries;
      onSubmit(nextEntries);
    }
    return true;
  };

  const allSourceOptions = [...new Set([...modelOptions, ...rows.map((r) => r.source).filter(Boolean)])];
  const allTargetOptions = [
    ...new Set([
      ...upstreamModelOptions,
      ...extraTargets,
      ...rows.flatMap((r) => r.targets),
    ]),
  ];

  const handleAddRow = () => {
    if (locked || rows.length >= 512) return;
    rowSeqRef.current += 1;
    setRows((prev) => [...prev, { id: `row-new-${rowSeqRef.current}`, source: "", targets: [] }]);
    setError(null);
  };

  const handleCancel = () => {
    if (
      !locked &&
      JSON.stringify(entriesRef.current) !== JSON.stringify(openedEntriesRef.current)
    ) {
      entriesRef.current = openedEntriesRef.current;
      onSubmit(openedEntriesRef.current);
    }
    onOpenChange(false);
  };

  const handleSave = () => {
    if (locked || savePending) return;
    const nextRows = rows.map((row) => ({
      ...row,
      source: sourceDrafts.current.get(row.id)?.trim() ?? row.source,
    }));
    const sources = new Set<string>();
    for (const row of nextRows) {
      if (!row.source && row.targets.length > 0) {
        setError(t("请为已选目标模型填写或选择请求模型。", "Select or enter a requested model for mapped targets."));
        return;
      }
      if (row.source && !validName(row.source)) {
        setError(invalidSyntaxMsg());
        return;
      }
      if (row.source && sources.has(row.source)) {
        setError(t(`模型 ${row.source} 已存在映射行。`, `Model ${row.source} already has a mapping row.`));
        return;
      }
      if (row.source) sources.add(row.source);
    }
    if (!commitRows(nextRows)) return;
    sourceDrafts.current.clear();
    if (!saveError) {
      onOpenChange(false);
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      className="nt-model-map-dialog u-modal--500"
      title={t(`模型映射 · ${providerLabel}`, `Model mapping · ${providerLabel}`)}
      closeLabel={t("关闭", "Close")}
      initialFocusRef={firstInputRef}
    >
      <div className="nt-mm-body">
        <div className="nt-mm-list" role="list" aria-label={t("模型映射列表", "Model mappings")}>
          {rows.map((row, idx) => {
            const otherSources = new Set(
              rows.filter((_, i) => i !== idx).map((item) => item.source).filter(Boolean),
            );
            const rowSources = allSourceOptions.filter(
              (candidate) => candidate === row.source || !otherSources.has(candidate),
            );
            return (
              <ProviderModelMappingRow
                key={row.id}
                row={row}
                sourceOptions={rowSources}
                targetOptions={allTargetOptions}
                maxModelLength={maxBytes}
                disabled={locked}
                autoFocusRef={idx === 0 ? firstInputRef : undefined}
                t={t}
                onSourceDraftChange={(next) => {
                  if (next === null) sourceDrafts.current.delete(row.id);
                  else sourceDrafts.current.set(row.id, next);
                }}
                onCommitSource={(nextSource) => {
                  if (!nextSource) {
                    if (row.targets.length) {
                      setError(t("请为已选目标模型填写或选择请求模型。", "Select or enter a requested model for mapped targets."));
                      return false;
                    }
                    const nextRows = rows.map((item, i) =>
                      i === idx ? { ...item, source: "" } : item,
                    );
                    return commitRows(nextRows);
                  }
                  if (!validName(nextSource)) {
                    setError(invalidSyntaxMsg());
                    return false;
                  }
                  if (otherSources.has(nextSource)) {
                    setError(
                      t(
                        `模型 ${nextSource} 已存在映射行。`,
                        `Model ${nextSource} already has a mapping row.`,
                      ),
                    );
                    return false;
                  }
                  const nextRows = rows.map((item, i) =>
                    i === idx ? { ...item, source: nextSource } : item,
                  );
                  return commitRows(nextRows);
                }}
                onToggleTarget={(targetName, checked) => {
                  if (!validName(targetName)) {
                    setError(invalidSyntaxMsg());
                    return false;
                  }
                  const currentTargets = row.targets;
                  if (checked && !currentTargets.includes(targetName) && currentTargets.length >= 32) {
                    setError(
                      t(
                        "每个模型最多关联 32 个目标，此池最多保存 512 个映射。",
                        "Link at most 32 targets per model and 512 mappings per pool.",
                      ),
                    );
                    return false;
                  }
                  const nextTargets = checked
                    ? [...new Set([...currentTargets, targetName])]
                    : currentTargets.filter((item) => item !== targetName);
                  const nextRows = rows.map((item, i) =>
                    i === idx ? { ...item, targets: nextTargets } : item,
                  );
                  return commitRows(nextRows);
                }}
                onAddCustomTarget={(customName) => {
                  if (!validName(customName)) {
                    setError(invalidSyntaxMsg());
                    return false;
                  }
                  if (!row.targets.includes(customName) && row.targets.length >= 32) {
                    setError(
                      t(
                        "每个模型最多关联 32 个目标，此池最多保存 512 个映射。",
                        "Link at most 32 targets per model and 512 mappings per pool.",
                      ),
                    );
                    return false;
                  }
                  setExtraTargets((prev) =>
                    prev.includes(customName) ? prev : [...prev, customName],
                  );
                  const nextRows = rows.map((item, i) =>
                    i === idx
                      ? { ...item, targets: [...new Set([...item.targets, customName])] }
                      : item,
                  );
                  return commitRows(nextRows);
                }}
                onClearTargets={() => {
                  const nextRows = rows.map((item, i) =>
                    i === idx ? { ...item, targets: [] } : item,
                  );
                  commitRows(nextRows);
                }}
                onDeleteRow={() => {
                  const remaining = rows.filter((_, i) => i !== idx);
                  const nextRows =
                    remaining.length > 0 ? remaining : [{ id: "row-0", source: "", targets: [] }];
                  commitRows(nextRows);
                }}
              />
            );
          })}
        </div>

        {error || saveError ? (
          <Notice tone="danger" role="alert">
            {error || saveError}
          </Notice>
        ) : null}
        {savePending ? (
          <Notice tone="neutral" role="status">
            {t("保存中…", "Saving…")}
          </Notice>
        ) : null}
      </div>

      <footer className="u-modal-footer nt-mm-footer">
        <button
          type="button"
          className="nt-mm-footer-btn"
          disabled={locked || rows.length >= 512}
          onClick={handleAddRow}
        >
          {t("添加", "Add")}
        </button>
        <div className="nt-mm-footer-right">
          <button type="button" className="nt-mm-footer-btn" onClick={handleCancel}>
            {t("取消", "Cancel")}
          </button>
          <button
            type="button"
            className="nt-mm-footer-btn nt-mm-footer-btn--primary"
            disabled={locked || savePending}
            onClick={handleSave}
          >
            {t("保存", "Save")}
          </button>
        </div>
      </footer>
    </Dialog>
  );
}
