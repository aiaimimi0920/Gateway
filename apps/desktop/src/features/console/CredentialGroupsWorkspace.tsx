import { useEffect, useMemo, useState } from "react";
import { Button, ConfirmDialog, EmptyState, Switch } from "@neuro/ui";
import { Plus } from "lucide-react";
import {
  ConsoleTitlebarPortal,
  TitlebarSearchInput,
} from "./ConsoleTitlebarSlots";
import type { CredentialGroupsWorkspaceProps } from "./credentialGroupsWorkspaceTypes";
import {
  buildAllEntitlementPoolDetails,
  buildEntitlementCredentialPools,
  fallbackPoolsFromLegacyProps,
} from "./entitlementPoolViewModel";
import { EntitlementMultiplierControl } from "./EntitlementMultiplierControl";
import { EntitlementPoolTabsBar } from "./EntitlementPoolTabsBar";
import { EntitlementResourcesTable } from "./EntitlementResourcesTable";
import { EntitlementModelsTable } from "./EntitlementModelsTable";
import { EntitlementAddCredentialsDialog } from "./EntitlementAddCredentialsDialog";
import { EntitlementModelRuleDialog } from "./EntitlementModelRuleDialog";
import { EntitlementPreModelMappingControl } from "./EntitlementPreModelMappingDialog";
import { PagerA } from "./OperationsPaginationBar";
import "./EntitlementPoolWorkspace.css";

const ENTITLEMENT_PAGE_SIZE = 24;

export type {
  CredentialGroupsWorkspaceProps,
  EntitlementAccountCardBridge,
} from "./credentialGroupsWorkspaceTypes";

export function CredentialGroupsWorkspace(props: CredentialGroupsWorkspaceProps) {
  const {
    t,
    notice,
    editorLocked,
    selectedGroupRowId,
    onSelectGroup,
    onAddGroup,
    onCreatePoolInline,
    onUpdateField,
    onToggleEnabled,
    onRemoveGroup,
  } = props;

  const [view, setView] = useState<"resources" | "models">("resources");
  const [query, setQuery] = useState("");
  const [page, setPage] = useState(1);
  const [expandedPoolIds, setExpandedPoolIds] = useState<Set<string>>(() => new Set());
  const [addOpen, setAddOpen] = useState(false);
  const [advancedModel, setAdvancedModel] = useState<string | null>(null);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);

  const [renamingRowId, setRenamingRowId] = useState<string | null>(null);
  const [creatingNew, setCreatingNew] = useState(false);
  const [renameDraft, setRenameDraft] = useState("");

  const fallback = useMemo(
    () =>
      props.draftRows
        ? null
        : fallbackPoolsFromLegacyProps(
            props.groups,
            props.selectedGroup,
            props.selectedGroupMembers,
            props.memberCandidates,
          ),
    [
      props.draftRows,
      props.groups,
      props.memberCandidates,
      props.selectedGroup,
      props.selectedGroupMembers,
    ],
  );
  const draftRows = props.draftRows ?? fallback!.rows;
  const credentialPools = useMemo(
    () =>
      props.draftRows
        ? buildEntitlementCredentialPools(props.pilotSections, props.accountCatalog)
        : fallback!.credentialPools,
    [props.draftRows, props.pilotSections, props.accountCatalog, fallback],
  );

  const poolDetailsList = useMemo(
    () => buildAllEntitlementPoolDetails(draftRows, credentialPools),
    [draftRows, credentialPools],
  );

  const activePool =
    poolDetailsList.find((p) => p.rowId === selectedGroupRowId) ?? poolDetailsList[0] ?? null;
  const activeDraft =
    (activePool ? draftRows.find((r) => r.id === activePool.rowId) : null) ?? null;

  useEffect(() => {
    if (activePool && selectedGroupRowId !== activePool.rowId) {
      onSelectGroup(activePool.rowId);
    }
  }, [activePool, selectedGroupRowId, onSelectGroup]);

  useEffect(() => {
    setPage(1);
  }, [activePool?.rowId, query, view]);

  const normalizedQuery = query.trim().toLowerCase();
  const filteredItemCount = useMemo(() => {
    if (!activePool) return 0;
    if (view === "resources") {
      return activePool.bindings.filter((b) => {
        if (!normalizedQuery) return true;
        if (b.pool.label.toLowerCase().includes(normalizedQuery)) return true;
        return b.rows.some((r) =>
          `${r.displayName} ${r.supportedModels.join(" ")}`
            .toLowerCase()
            .includes(normalizedQuery),
        );
      }).length;
    }
    return activePool.models.filter((item) => {
      if (!normalizedQuery) return true;
      const sourcesText = item.sources.map((s) => s.poolName).join(" ");
      return `${item.model} ${sourcesText}`.toLowerCase().includes(normalizedQuery);
    }).length;
  }, [activePool, normalizedQuery, view]);

  const pageCount = Math.max(1, Math.ceil(filteredItemCount / ENTITLEMENT_PAGE_SIZE));
  const currentPage = Math.min(page, pageCount);

  const handleCreateNew = () => {
    if (onCreatePoolInline) {
      setRenamingRowId(null);
      setRenameDraft(t("新权益池", "New pool"));
      setCreatingNew(true);
      return;
    }
    onAddGroup();
  };

  const commitRename = (rowId: string) => {
    if (rowId === "__new__") {
      setCreatingNew(false);
      const createdName = renameDraft.trim() || t("新权益池", "New pool");
      setView("resources");
      onCreatePoolInline?.(createdName);
      return;
    }
    const trimmed = renameDraft.trim();
    if (trimmed) {
      onUpdateField(rowId, "name", trimmed);
    }
    setRenamingRowId(null);
  };

  const cancelRename = (rowId: string) => {
    if (rowId === "__new__") {
      setCreatingNew(false);
      return;
    }
    setRenamingRowId(null);
  };

  const toggleExpandPool = (poolId: string) => {
    setExpandedPoolIds((current) => {
      const next = new Set(current);
      if (next.has(poolId)) next.delete(poolId);
      else next.add(poolId);
      return next;
    });
  };

  return (
    <div className="nt-ep-workspace">
      {notice}

      {!activePool || !activeDraft ? (
        <EmptyState title={t("暂无权益池", "No entitlement pools")}>
          <Button disabled={editorLocked} onClick={handleCreateNew}>
            {t("+ 新建", "+ New")}
          </Button>
        </EmptyState>
      ) : (
        <>
          <ConsoleTitlebarPortal
            leading={
              <EntitlementPoolTabsBar
                t={t}
                pools={poolDetailsList}
                activeRowId={activePool.rowId}
                renamingRowId={renamingRowId}
                creatingNew={creatingNew}
                renameDraft={renameDraft}
                locked={editorLocked}
                onSelect={onSelectGroup}
                onStartRename={(rowId, currentName) => {
                  setCreatingNew(false);
                  onSelectGroup(rowId);
                  setRenameDraft(currentName);
                  setRenamingRowId(rowId);
                }}
                onRenameDraftChange={setRenameDraft}
                onCommitRename={commitRename}
                onCancelRename={cancelRename}
                onCreateNew={handleCreateNew}
              />
            }
            search={
              <TitlebarSearchInput
                value={query}
                onChange={setQuery}
                ariaLabel={
                  view === "resources"
                    ? t("搜索凭据", "Search credentials")
                    : t("搜索模型", "Search models")
                }
                clearLabel={t("清除搜索", "Clear search")}
                placeholder={
                  view === "resources"
                    ? t("搜索凭据…", "Search credentials…")
                    : t("搜索模型…", "Search models…")
                }
              />
            }
          />

          <div className="u-stage-bar nt-ep-toolbar">
            <div className="u-stage-bar__left nt-ep-toolbar__left">
              <div
                className="u-segments"
                role="group"
                aria-label={t("视图切换", "View switch")}
              >
                <button
                  type="button"
                  aria-pressed={view === "resources"}
                  onClick={() => setView("resources")}
                >
                  <span>{t("凭据", "Credentials")}</span>{" "}
                  <span className="nt-ep-view-switch__count">
                    {t(
                      `${activePool.totalPools}池·${activePool.totalAccounts}号`,
                      `${activePool.totalPools}P·${activePool.totalAccounts}A`,
                    )}
                  </span>
                </button>
                <button
                  type="button"
                  aria-pressed={view === "models"}
                  onClick={() => setView("models")}
                >
                  <span>{t("模型", "Models")}</span>{" "}
                  <span className="nt-ep-view-switch__count">
                    {activePool.activeModelCount}
                  </span>
                </button>
              </div>

              <EntitlementPreModelMappingControl
                visible={view === "models"}
                poolName={activePool.name}
                locked={editorLocked}
                groupDraft={activeDraft}
                poolModelOptions={activePool.models.map((item) => item.model)}
                modelPoolOptions={props.modelPoolOptions}
                t={t}
                onUpdate={(patch) =>
                  props.onUpdatePreModelMappingInGroup?.(activePool.rowId, patch)
                }
              />
            </div>

            <div className="u-stage-bar__right nt-ep-toolbar__right">
              <EntitlementMultiplierControl
                poolName={activePool.name}
                billingMultiplier={activePool.billingMultiplier}
                locked={editorLocked}
                t={t}
                onConfirmMultiplier={(nextVal) =>
                  onUpdateField(activePool.rowId, "billingMultiplier", nextVal)
                }
              />

              <Switch
                aria-label={t(`${activePool.name} 启用状态`, `${activePool.name} enabled`)}
                checked={activePool.enabled}
                disabled={editorLocked}
                onChange={(e) => onToggleEnabled(activePool.rowId, e.target.checked)}
              />

              <span className="nt-ep-sep" aria-hidden="true" />

              <PagerA
                currentPage={currentPage}
                pageCount={pageCount}
                navLabel={t("权益池分页", "Entitlement pool pagination")}
                onPageChange={setPage}
                t={t}
              />

              <Button
                compact
                variant="primary"
                aria-label={t("添加凭据", "Add")}
                disabled={editorLocked}
                onClick={() => setAddOpen(true)}
              >
                <Plus size={14} aria-hidden="true" />
                <span>{t("添加凭据", "Add")}</span>
              </Button>

              {!activePool.isDefault ? (
                <button
                  type="button"
                  className="u-row-btn u-btn-52 u-row-btn--danger"
                  aria-label={t(`删除 ${activePool.name}`, `Delete ${activePool.name}`)}
                  disabled={editorLocked}
                  onClick={() => setDeleteConfirmOpen(true)}
                >
                  {t("删除", "Delete")}
                </button>
              ) : null}
            </div>
          </div>

          <div
            className="nt-ep-surface"
            data-pool-disabled={!activePool.enabled ? "true" : undefined}
          >
            {view === "resources" ? (
              <EntitlementResourcesTable
                t={t}
                bindings={activePool.bindings}
                query={query}
                page={currentPage}
                pageSize={ENTITLEMENT_PAGE_SIZE}
                expandedPoolIds={expandedPoolIds}
                locked={editorLocked}
                onToggleExpand={toggleExpandPool}
                onOpenAdd={() => setAddOpen(true)}
                onJumpToModels={(poolLabel) => {
                  setView("models");
                  setQuery(poolLabel);
                }}
                onTogglePoolEnabled={(pids, enabled) =>
                  props.onTogglePoolEnabledInGroup?.(activePool.rowId, pids, enabled)
                }
                onRemovePool={(pids, accIds) =>
                  props.onRemovePoolFromGroup?.(activePool.rowId, pids, accIds)
                }
                onToggleAccountEnabled={(accId, enabled) =>
                  props.onToggleAccountEnabledInGroup?.(activePool.rowId, accId, enabled)
                }
                onRemoveAccount={(pids, poolAccIds, accId) => {
                  if (props.onRemoveAccountFromGroup) {
                    props.onRemoveAccountFromGroup(
                      activePool.rowId,
                      pids,
                      poolAccIds,
                      accId,
                    );
                  } else {
                    props.onToggleMember(activePool.rowId, accId);
                  }
                }}
              />
            ) : (
              <EntitlementModelsTable
                t={t}
                models={activePool.models}
                query={query}
                page={currentPage}
                pageSize={ENTITLEMENT_PAGE_SIZE}
                locked={editorLocked}
                onToggleModelEnabled={(model, enabled) =>
                  props.onToggleModelEnabledInGroup?.(activePool.rowId, model, enabled)
                }
                onOpenAdvanced={(model) => setAdvancedModel(model)}
              />
            )}
          </div>

          <EntitlementAddCredentialsDialog
            open={addOpen}
            t={t}
            locked={editorLocked}
            groupDraft={activeDraft}
            credentialPools={credentialPools}
            totalPools={activePool.totalPools}
            totalAccounts={activePool.totalAccounts}
            onClose={() => setAddOpen(false)}
            onToggleWholePool={(pids, accIds) => {
              props.onToggleWholePool?.(activePool.rowId, pids, accIds);
              for (const cp of credentialPools) {
                if (cp.providerIds.some((id) => pids.includes(id))) {
                  setExpandedPoolIds((prev) => new Set(prev).add(cp.poolId));
                }
              }
            }}
            onToggleSingleAccount={(pids, poolAccIds, accId) => {
              if (props.onToggleSingleAccount) {
                props.onToggleSingleAccount(activePool.rowId, pids, poolAccIds, accId);
              } else {
                props.onToggleMember(activePool.rowId, accId);
              }
            }}
          />

          <EntitlementModelRuleDialog
            model={advancedModel}
            t={t}
            locked={editorLocked}
            groupDraft={activeDraft}
            bindings={activePool.bindings}
            onClose={() => setAdvancedModel(null)}
            onUpdateRule={(model, patch) =>
              props.onUpdateModelRuleInGroup?.(activePool.rowId, model, patch)
            }
          />

          <ConfirmDialog
            open={deleteConfirmOpen}
            danger
            onOpenChange={setDeleteConfirmOpen}
            title={t("删除权益池", "Delete entitlement pool")}
            description=""
            confirmLabel={t("删除", "Delete")}
            cancelLabel={t("取消", "Cancel")}
            confirmDisabled={editorLocked}
            onConfirm={() => {
              setDeleteConfirmOpen(false);
              onRemoveGroup(activePool.rowId);
            }}
          >
            <div className="u-confirm-strip">
              <strong>{activePool.name}</strong>
              <span>
                {t(
                  `${activePool.totalPools}池 · ${activePool.totalAccounts}号`,
                  `${activePool.totalPools}P · ${activePool.totalAccounts}A`,
                )}
              </span>
            </div>
          </ConfirmDialog>
        </>
      )}
    </div>
  );
}
