import { Notice } from "@neuro/ui";
import { useImperativeHandle, useRef, useState, type Ref } from "react";
import type { CatalogFieldsProps } from "./ProviderCatalogFields";
import { ProviderModelMappingRow, type ModelMappingRowItem } from "./ProviderModelMappingRow";
import "./ProviderModelMappingDialog.css";

type MappingResult = { mappings: Record<string, string[]> } | { error: string };
export type ReadCatalogMappings = () => MappingResult;

function validCatalogModelName(value: string): boolean {
  return (
    value.trim() === value &&
    value.length > 0 &&
    new TextEncoder().encode(value).length <= 256 &&
    !/[*?\u0000-\u001f\u007f-\u009f]/u.test(value)
  );
}

function initialCatalogMappingRows(mappings: Record<string, string[]>): ModelMappingRowItem[] {
  const entries = Object.entries(mappings);
  if (entries.length === 0) {
    return [{ id: "cat-map-0", source: "", targets: [] }];
  }
  return entries.map(([source, targets], idx) => ({
    id: `cat-map-${idx}`,
    source,
    targets: [...targets],
  }));
}

/** V2 single-row 1 -> N model mapping editor inside ProviderCatalogDialog. */
export function ProviderCatalogMappingFields({
  t,
  workflow,
  update,
  locked,
  models,
  readMappingsRef,
}: CatalogFieldsProps & { models: string[]; readMappingsRef: Ref<ReadCatalogMappings> }) {
  const seqRef = useRef(0);
  const sourceDrafts = useRef(new Map<string, string>());
  const [rows, setRows] = useState<ModelMappingRowItem[]>(() =>
    initialCatalogMappingRows(workflow.mappings),
  );
  const [knownTargets, setKnownTargets] = useState<string[]>(() =>
    Object.values(workflow.mappings).flat(),
  );
  const [error, setError] = useState("");

  const missingSource = () =>
    t("请为已选目标模型填写或选择请求模型。", "Select or enter a requested model for mapped targets.");
  const invalidSource = () =>
    t("请输入精确模型名，最多 512 个映射。", "Enter an exact model name, at most 512 mappings.");
  const duplicateSource = (source: string) =>
    t(`模型 ${source} 已存在映射行。`, `Model ${source} already has a mapping row.`);

  // The dialog can submit from another tab, after blur rejected a draft.
  useImperativeHandle(readMappingsRef, () => () => {
    const sources = new Set<string>();
    const entries: [string, string[]][] = [];
    for (const row of rows) {
      const source = sourceDrafts.current.get(row.id)?.trim() ?? row.source;
      if (!source) {
        if (row.targets.length) return { error: missingSource() };
        continue;
      }
      if (!validCatalogModelName(source)) return { error: invalidSource() };
      if (sources.has(source)) return { error: duplicateSource(source) };
      sources.add(source);
      entries.push([source, [...row.targets]]);
    }
    return { mappings: Object.fromEntries(entries) };
  });

  const syncRows = (nextRows: ModelMappingRowItem[]): boolean => {
    const namedRows = nextRows.filter((row) => row.source.length > 0);
    if (namedRows.length > 512) {
      setError(t("最多保存 512 个映射。", "At most 512 mappings."));
      return false;
    }
    setError("");
    setRows(nextRows);
    // Object.fromEntries safely defines prototype-like keys such as __proto__ and constructor.
    const nextMappings = Object.fromEntries(
      namedRows.map((row) => [row.source, [...row.targets]]),
    );
    update({ mappings: nextMappings });
    return true;
  };

  const allSources = [
    ...new Set([...models, ...Object.keys(workflow.mappings), ...rows.map((r) => r.source).filter(Boolean)]),
  ];
  const allTargets = [
    ...new Set([
      ...models,
      ...knownTargets,
      ...Object.values(workflow.mappings).flat(),
      ...rows.flatMap((r) => r.targets),
    ]),
  ];

  return (
    <div className="nt-mm-body">
      <div className="nt-mm-list">
        {rows.map((row, idx) => {
          const otherSources = new Set(
            rows.filter((_, i) => i !== idx).map((item) => item.source).filter(Boolean),
          );
          const sourceOptions = allSources.filter(
            (candidate) => candidate === row.source || !otherSources.has(candidate),
          );
          return (
            <ProviderModelMappingRow
              key={row.id}
              row={row}
              sourceOptions={sourceOptions}
              targetOptions={allTargets}
              maxModelLength={256}
              disabled={locked}
              t={t}
              onSourceDraftChange={(next) => {
                if (next === null) sourceDrafts.current.delete(row.id);
                else sourceDrafts.current.set(row.id, next);
              }}
              onCommitSource={(nextSource) => {
                if (!nextSource) {
                  if (row.targets.length) {
                    setError(missingSource());
                    return false;
                  }
                  return syncRows(
                    rows.map((item, i) => (i === idx ? { ...item, source: "" } : item)),
                  );
                }
                if (!validCatalogModelName(nextSource)) {
                  setError(invalidSource());
                  return false;
                }
                if (otherSources.has(nextSource)) {
                  setError(duplicateSource(nextSource));
                  return false;
                }
                return syncRows(
                  rows.map((item, i) => (i === idx ? { ...item, source: nextSource } : item)),
                );
              }}
              onToggleTarget={(targetName, checked) => {
                if (!validCatalogModelName(targetName)) {
                  setError(t("请输入精确模型名。", "Enter an exact model name."));
                  return false;
                }
                if (checked && !row.targets.includes(targetName) && row.targets.length >= 32) {
                  setError(t("每个模型最多关联 32 个目标。", "At most 32 targets per model."));
                  return false;
                }
                if (checked) {
                  setKnownTargets((prev) =>
                    prev.includes(targetName) ? prev : [...prev, targetName],
                  );
                }
                const nextTargets = checked
                  ? [...new Set([...row.targets, targetName])]
                  : row.targets.filter((entry) => entry !== targetName);
                return syncRows(
                  rows.map((item, i) => (i === idx ? { ...item, targets: nextTargets } : item)),
                );
              }}
              onAddCustomTarget={(customName) => {
                if (!validCatalogModelName(customName)) {
                  setError(t("请输入精确模型名。", "Enter an exact model name."));
                  return false;
                }
                if (!row.targets.includes(customName) && row.targets.length >= 32) {
                  setError(t("每个模型最多关联 32 个目标。", "At most 32 targets per model."));
                  return false;
                }
                setKnownTargets((prev) =>
                  prev.includes(customName) ? prev : [...prev, customName],
                );
                return syncRows(
                  rows.map((item, i) =>
                    i === idx
                      ? { ...item, targets: [...new Set([...item.targets, customName])] }
                      : item,
                  ),
                );
              }}
              onClearTargets={() => {
                syncRows(rows.map((item, i) => (i === idx ? { ...item, targets: [] } : item)));
              }}
              onDeleteRow={() => {
                sourceDrafts.current.delete(row.id);
                const remaining = rows.filter((_, i) => i !== idx);
                syncRows(
                  remaining.length > 0 ? remaining : [{ id: "cat-map-0", source: "", targets: [] }],
                );
              }}
            />
          );
        })}
      </div>

      <div>
        <button
          type="button"
          className="nt-catalog-mini-btn"
          aria-label={t("添加映射行", "Add mapping row")}
          disabled={locked || rows.length >= 512}
          onClick={() => {
            seqRef.current += 1;
            setRows((prev) => [
              ...prev,
              { id: `cat-map-new-${seqRef.current}`, source: "", targets: [] },
            ]);
            setError("");
          }}
        >
          {t("+ 映射", "+ Mapping")}
        </button>
      </div>

      {error ? <Notice tone="danger">{error}</Notice> : null}
    </div>
  );
}
