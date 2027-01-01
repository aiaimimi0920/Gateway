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
  const platformAccessRows = catalog.data?.platformAccessRows ?? [];
  const bundleItems = catalog.data?.bundleItems ?? [];

  const selectBundleForEdit = (bundleId: string) => {
    setSelectedBundleId(bundleId);
    setSelectedAccessIds(
      bundleItems
        .filter((item) => item.bundleId === bundleId)
        .map((item) => item.platformAccessId),
    );
  };

  const filteredAccessOptions = useMemo(() => {
    const q = itemFilter.trim().toLowerCase();
    const selectedSet = new Set(selectedAccessIds);
    return platformAccessRows
      .filter((row) => row.status === "active" && row.enabledForSale)
      .filter(
        (row) =>
          !q ||
          row.providerAccountId.toLowerCase().includes(q) ||
          row.modelCode.toLowerCase().includes(q) ||
          row.endpointKind.toLowerCase().includes(q),
      )
      .sort((a, b) => Number(selectedSet.has(b.id)) - Number(selectedSet.has(a.id)))
      .slice(0, 120)
      .map((row) => ({
        value: row.id,
        label: `${row.providerAccountId} · ${row.modelCode} (${row.endpointKind})`,
      }));
  }, [itemFilter, platformAccessRows, selectedAccessIds]);

  const handleVisibleAccessChange = (nextVisibleValues: string[]) => {
    const visibleIds = new Set(filteredAccessOptions.map((option) => option.value));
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
                disabled={editorLocked}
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
                onChange={(event) => setItemFilter(event.target.value)}
                placeholder={t("服务商 / 模型 / 协议", "Provider / model / endpoint")}
                value={itemFilter}
              />
            </Field>
          </div>
          <CheckboxGroup
            label={`${t("模型与服务商", "Models & providers")} (${selectedAccessIds.length})`}
            orientation="vertical"
            options={filteredAccessOptions}
            values={selectedAccessIds}
            onValuesChange={handleVisibleAccessChange}
          />
          <div className="nt-access-actions">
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
