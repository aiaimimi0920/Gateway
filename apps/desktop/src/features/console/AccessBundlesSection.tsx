import { useMemo, useState } from "react";
import { Layers } from "lucide-react";
import { Badge, Button, CheckboxGroup, DataTable, EmptyState, Field, Input, Notice, Panel, type TableColumn } from "@neuro/ui";

import type { ConsoleAccessBundle, ConsoleAccessCatalog } from "../../api/contracts";
import { Section } from "./AccessWorkspacePrimitives";
import {
  ACCESS_DEFAULT_BUNDLE_DRAFT,
  type AccessBundleDraft,
  type AccessPanelState,
  type AccessSectionId,
  type TranslateFn,
} from "./accessKeysTypes";
import { accessStatusTone, formatCount, formatText } from "./accessWorkspaceFormatting";

const PAGE_SIZE = 120;

export type AccessBundlesSectionProps = {
  t: TranslateFn;
  editorLocked: boolean;
  catalog: AccessPanelState<ConsoleAccessCatalog>;
  bundleDraft: AccessBundleDraft;
  onBundleDraftChange: (next: AccessBundleDraft) => void;
  onCreateBundle: () => void;
  creatingBundle: boolean;
  onReplaceBundleItems?: (bundleId: string, platformAccessIds: string[]) => Promise<boolean>;
  savingBundleItems?: boolean;
  bundleFormIncomplete: boolean;
  bundles: ConsoleAccessBundle[];
  itemCountByBundle: Map<string, number>;
  catalogEmpty: boolean;
  onToggle: (id: AccessSectionId) => void;
  open: boolean;
};

export function AccessBundlesSection({
  t,
  editorLocked,
  catalog,
  bundleDraft,
  onBundleDraftChange,
  onCreateBundle,
  creatingBundle,
  onReplaceBundleItems,
  savingBundleItems = false,
  bundleFormIncomplete,
  bundles,
  itemCountByBundle,
  catalogEmpty,
  onToggle,
  open,
}: AccessBundlesSectionProps) {
  const [selectedBundleId, setSelectedBundleId] = useState<string>("");
  const [selectedAccessIds, setSelectedAccessIds] = useState<string[]>([]);
  const [itemFilter, setItemFilter] = useState<string>("");
  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);
  const grantsLocked = editorLocked || savingBundleItems;
  const platformAccessRows = catalog.data?.platformAccessRows ?? [];
  const bundleItems = catalog.data?.bundleItems ?? [];

  const selectBundleForEdit = (bundleId: string) => {
    setItemFilter("");
    setVisibleCount(PAGE_SIZE);
    setSelectedBundleId(bundleId);
    setSelectedAccessIds(
      bundleItems
        .filter((item) => item.bundleId === bundleId)
        .map((item) => item.platformAccessId),
    );
  };

  const { options, total } = useMemo(() => {
    if (!selectedBundleId) return { options: [], total: 0 };
    const q = itemFilter.trim().toLowerCase();
    const selectedSet = new Set(selectedAccessIds);
    const selected: { value: string; label: string }[] = [];
    const available: typeof selected = [];
    const inactive = t("不可用，可移除", "Unavailable, can be removed");
    for (const row of platformAccessRows) {
      const checked = selectedSet.delete(row.id);
      const active = row.status === "active" && row.enabledForSale;
      if (!checked && !active) continue;
      const label = `${row.providerAccountId} · ${row.modelCode} (${row.endpointKind})`;
      if (q && !label.toLowerCase().includes(q) && !row.id.toLowerCase().includes(q)) continue;
      (checked ? selected : available).push({ value: row.id, label: active ? label : `${label} · ${inactive}` });
    }
    // A grant can outlive its catalog row. Keep it visible and removable.
    for (const id of selectedSet) {
      if (!q || id.toLowerCase().includes(q)) selected.push({ value: id, label: `${id} · ${inactive}` });
    }
    const matches = selected.concat(available);
    return { options: matches.slice(0, visibleCount), total: matches.length };
  }, [itemFilter, platformAccessRows, selectedAccessIds, selectedBundleId, t, visibleCount]);

  const handleVisibleAccessChange = (nextVisibleValues: string[]) => {
    const visibleIds = new Set(options.map((option) => option.value));
    const preservedHidden = selectedAccessIds.filter((id) => !visibleIds.has(id));
    const nextVisible = nextVisibleValues.filter((id) => visibleIds.has(id));
    setSelectedAccessIds([...preservedHidden, ...nextVisible]);
  };

  const patchBundle = (patch: Partial<AccessBundleDraft>) =>
    onBundleDraftChange({ ...bundleDraft, ...patch });
  const columns: TableColumn<ConsoleAccessBundle>[] = [
    {
      key: "name", header: t("名称", "Name"), rowHeader: true, width: "44%", cell: (bundle) => <div title={bundle.id}>
        {formatText(bundle.displayName)}<small className="nt-access-subtext">{bundle.slug}</small>
      </div>
    },
    { key: "status", header: t("状态", "Status"), cell: (bundle) => <Badge tone={accessStatusTone(bundle.status)}>{formatText(bundle.status)}</Badge> },
    { key: "billing", header: t("计费", "Billing"), cell: (bundle) => formatText(bundle.billingMode) },
    { key: "rows", header: t("售卖行", "Access rows"), cell: (bundle) => formatCount(itemCountByBundle.get(bundle.id) ?? 0) },
    ...(onReplaceBundleItems
      ? [
          {
            key: "actions",
            header: t("授权", "Grant"),
            cell: (bundle: ConsoleAccessBundle) => (
              <Button
                compact
                disabled={grantsLocked || selectedBundleId === bundle.id}
                onClick={() => selectBundleForEdit(bundle.id)}
                type="button"
              >
                {selectedBundleId === bundle.id
                  ? t("编辑中", "Editing")
                  : t("配置", "Configure")}
              </Button>
            ),
          },
        ]
      : []),
  ];

  return (
    <Section
      icon={<Layers size={17} />}
      id="bundles"
      onToggle={onToggle}
      open={open}
      title={t("权益包", "Bundles")}
    >
      <Panel className="nt-access-card">
        <h3>{t("新建权益包", "Create a bundle")}</h3>
        <div className="nt-access-fields">
          <Field label={t("Slug", "Slug")}>
            <Input
              onChange={(event) => patchBundle({ slug: event.target.value })}
              value={bundleDraft.slug}
            />
          </Field>
          <Field label={t("显示名", "Display name")}>
            <Input
              onChange={(event) => patchBundle({ displayName: event.target.value })}
              value={bundleDraft.displayName}
            />
          </Field>
          <Field label={t("项目 ID", "Project id")}>
            <Input
              onChange={(event) => patchBundle({ projectId: event.target.value })}
              placeholder={t("留空表示全局", "Blank means global")}
              value={bundleDraft.projectId}
            />
          </Field>
          <Field label={t("计费模式", "Billing mode")}>
            <Input
              onChange={(event) => patchBundle({ billingMode: event.target.value })}
              placeholder="metered / prepaid"
              value={bundleDraft.billingMode}
            />
          </Field>
          <Field label={t("状态", "Status")}>
            <Input
              onChange={(event) => patchBundle({ status: event.target.value })}
              placeholder="active / disabled"
              value={bundleDraft.status}
            />
          </Field>
          <Field label={t("描述", "Description")}>
            <Input
              onChange={(event) => patchBundle({ description: event.target.value })}
              value={bundleDraft.description}
            />
          </Field>
        </div>
        <div className="nt-access-actions">
          <Button variant="primary" loading={creatingBundle}
            disabled={editorLocked || creatingBundle || bundleFormIncomplete}
            onClick={onCreateBundle}
            type="button"
          >
            {t("创建", "Create")}
          </Button>
          <Button
            disabled={editorLocked}
            onClick={() => onBundleDraftChange({ ...ACCESS_DEFAULT_BUNDLE_DRAFT })}
            type="button"
          >
            {t("重置", "Reset")}
          </Button>
        </div>
      </Panel>

      <Panel className="nt-access-card">
        <h3>{t("权益包台账", "Bundle ledger")}</h3>
        {catalog.loading && catalogEmpty ? (
          <Notice>
            {t("正在读取…", "Loading…")}
          </Notice>
        ) : bundles.length === 0 ? (
          <div role="status">
            <EmptyState title={t("暂无权益包", "No bundles yet")} />
          </div>
        ) : (
          <div className="nt-access-bundle-ledger">
            <DataTable label={t("权益包台账", "Bundle ledger")} rows={bundles} columns={columns} getRowKey={(bundle) => bundle.id} />
          </div>
        )}
      </Panel>

      {onReplaceBundleItems && selectedBundleId ? (
        <Panel className="nt-access-card">
          <h3>
            {t("授权目录", "Authorized catalog")} ·{" "}
            {bundles.find((b) => b.id === selectedBundleId)?.displayName ?? selectedBundleId}
          </h3>
          <div className="nt-access-fields">
            <Field label={t("筛选", "Filter")}>
              <Input
                disabled={grantsLocked}
                onChange={(event) => {
                  setItemFilter(event.target.value);
                  setVisibleCount(PAGE_SIZE);
                }}
                placeholder={t("服务商 / 模型 / 协议", "Provider / model / endpoint")}
                value={itemFilter}
              />
            </Field>
          </div>
          <Notice>{t(
            "OpenAI 兼容模型保存时会自动补齐关联协议。要撤销授权，请取消该服务商下此模型的全部关联协议。",
            "Saving an OpenAI-compatible model adds related endpoints. To revoke access, deselect all related endpoints for that provider and model.",
          )}</Notice>
          <CheckboxGroup
            disabled={grantsLocked}
            label={`${t("模型与服务商", "Models & providers")} (${selectedAccessIds.length})`}
            orientation="vertical"
            options={options}
            values={selectedAccessIds}
            onValuesChange={handleVisibleAccessChange}
          />
          <div className="nt-access-actions">
            {total > options.length && (
              <Button disabled={grantsLocked} onClick={() => setVisibleCount((count) => count + PAGE_SIZE)} type="button">
                {t("显示更多", "Show more")} ({options.length}/{total})
              </Button>
            )}
            <Button
              variant="primary"
              loading={savingBundleItems}
              disabled={editorLocked || savingBundleItems}
              onClick={() => {
                void onReplaceBundleItems(selectedBundleId, selectedAccessIds).then((ok) => {
                  if (ok) setSelectedBundleId("");
                });
              }}
              type="button"
            >
              {t("保存授权", "Save grants")}
            </Button>
            <Button
              disabled={savingBundleItems}
              onClick={() => setSelectedBundleId("")}
              type="button"
            >
              {t("取消", "Cancel")}
            </Button>
          </div>
        </Panel>
      ) : null}
    </Section>
  );
}
