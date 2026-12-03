import { useEffect, useMemo, useRef, useState } from "react";
import { Button, ConfirmDialog, EmptyState, Input, Switch } from "@neuro/ui";
import { Plus, Search, Trash2, X } from "lucide-react";
import { parseAccountGroupBillingMultiplier } from "./accountGroupDraft";
import type { CredentialGroupsWorkspaceProps } from "./credentialGroupsWorkspaceTypes";
import {
  buildAllEntitlementPoolDetails,
  buildEntitlementCredentialPools,
  fallbackPoolsFromLegacyProps,
} from "./entitlementPoolViewModel";
import { EntitlementPoolTabsBar } from "./EntitlementPoolTabsBar";
import { EntitlementResourcesTable } from "./EntitlementResourcesTable";
import { EntitlementModelsTable } from "./EntitlementModelsTable";
import { EntitlementAddCredentialsDialog } from "./EntitlementAddCredentialsDialog";
import { EntitlementModelRuleDialog } from "./EntitlementModelRuleDialog";
import { EntitlementPreModelMappingControl } from "./EntitlementPreModelMappingDialog";
import "./EntitlementPoolWorkspace.css";

export type { CredentialGroupsWorkspaceProps, EntitlementAccountCardBridge } from "./credentialGroupsWorkspaceTypes";

export function CredentialGroupsWorkspace(props: CredentialGroupsWorkspaceProps) {
  const {
    t,
    notice,
    error,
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
  const [expandedPoolIds, setExpandedPoolIds] = useState<Set<string>>(() => new Set());
  const [addOpen, setAddOpen] = useState(false);
  const [advancedModel, setAdvancedModel] = useState<string | null>(null);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);

  // Inline tab rename / transient creation state
  const [renamingRowId, setRenamingRowId] = useState<string | null>(null);
  const [creatingNew, setCreatingNew] = useState(false);
  const [renameDraft, setRenameDraft] = useState("");

  // Inline multiplier edit + Enter confirmation state
  const [editingMult, setEditingMult] = useState(false);
  const [multInput, setMultInput] = useState("");
  const [multError, setMultError] = useState(false);
  const [pendingMultValue, setPendingMultValue] = useState<string | null>(null);
  const multInputRef = useRef<HTMLInputElement>(null);
  const skipMultBlurRef = useRef(false);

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
    if (editingMult && multInputRef.current) {
      multInputRef.current.focus();
      multInputRef.current.select();
    }
  }, [editingMult]);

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
          <EntitlementPoolTabsBar
            t={t}
            pools={poolDetailsList}
            activeRowId={activePool.rowId}
            renamingRowId={renamingRowId}
            creatingNew={creatingNew}
            renameDraft={renameDraft}
            locked={editorLocked}
            onSelect={(rowId) => {
              setEditingMult(false);
              onSelectGroup(rowId);
            }}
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

          <div className="nt-ep-toolbar">
            <div className="nt-ep-toolbar__left">
              <div
                className="nt-ep-view-switch"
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
                      `${activePool.totalPools}池${activePool.totalAccounts}号`,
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
                  <span className="nt-ep-view-switch__count">{activePool.activeModelCount}</span>
                </button>
              </div>

              <div className="nt-ep-search">
                <Search size={14} aria-hidden="true" />
                <Input
                  compact
                  type="search"
                  aria-label={
                    view === "resources"
                      ? t("搜索凭据", "Search credentials")
                      : t("搜索模型", "Search models")
                  }
                  placeholder={
                    view === "resources"
                      ? t("搜索凭据…", "Search credentials…")
                      : t("搜索模型…", "Search models…")
                  }
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                />
                {query ? (
                  <button
                    type="button"
                    className="nt-ep-search__clear"
                    aria-label={t("清除搜索", "Clear search")}
                    onClick={() => setQuery("")}
                  >
                    <X size={13} aria-hidden="true" />
                  </button>
                ) : null}
              </div>
            </div>

            <div className="nt-ep-toolbar__right">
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

              <div className="nt-ep-mult">
                <span>{t("倍率", "Rate")}</span>
                {editingMult ? (
                  <>
                    <input
                      ref={multInputRef}
                      type="text"
                      inputMode="decimal"
                      className="nt-ep-mult__input"
                      aria-label={t("计费倍率", "Billing multiplier")}
                      aria-invalid={multError}
                      aria-describedby={multError ? "nt-ep-mult-error" : undefined}
                      value={multInput}
                      onChange={(e) => {
                        const next = e.target.value;
                        setMultInput(next);
                        if (multError && parseAccountGroupBillingMultiplier(next) !== null) {
                          setMultError(false);
                        }
                      }}
                      onKeyDown={(e) => {
                        if (e.key === "Escape") {
                          e.preventDefault();
                          skipMultBlurRef.current = true;
                          setMultError(false);
                          setEditingMult(false);
                          return;
                        }
                        if (e.key === "Enter") {
                          e.preventDefault();
                          const parsed = parseAccountGroupBillingMultiplier(multInput);
                          if (parsed === null) {
                            setMultError(true);
                            return;
                          }
                          skipMultBlurRef.current = true;
                          setMultError(false);
                          setEditingMult(false);
                          if (
                            parsed ===
                            parseAccountGroupBillingMultiplier(activePool.billingMultiplier)
                          ) {
                            return;
                          }
                          setPendingMultValue(String(parsed));
                        }
                      }}
                      onBlur={() => {
                        if (skipMultBlurRef.current) {
                          skipMultBlurRef.current = false;
                          return;
                        }
                        if (multError) return;
                        setEditingMult(false);
                      }}
                    />
                    {multError ? (
                      <span id="nt-ep-mult-error" role="alert" className="nt-ep-mult__error">
                        {t(
                          "计费倍率必须是大于等于 0 的数字。",
                          "Billing multiplier must be a number greater than or equal to 0.",
                        )}
                      </span>
                    ) : null}
                  </>
                ) : (
                  <button
                    type="button"
                    className="nt-ep-mult__trigger"
                    disabled={editorLocked}
                    title={t("点击修改倍率（回车确认）", "Click to edit multiplier (Enter to confirm)")}
                    aria-label={t(
                      `计费倍率 ${activePool.billingMultiplier}×`,
                      `Billing multiplier ${activePool.billingMultiplier}x`,
                    )}
                    onClick={() => {
                      skipMultBlurRef.current = false;
                      setMultError(false);
                      setMultInput(activePool.billingMultiplier);
                      setEditingMult(true);
                    }}
                  >
                    {activePool.billingMultiplier}×
                  </button>
                )}
              </div>

              <span className="nt-ep-sep" aria-hidden="true" />

              <Switch
                aria-label={t(`${activePool.name} 启用状态`, `${activePool.name} enabled`)}
                checked={activePool.enabled}
                disabled={editorLocked}
                onChange={(e) => onToggleEnabled(activePool.rowId, e.target.checked)}
              />

              <Button
                compact
                variant="primary"
                disabled={editorLocked}
                onClick={() => setAddOpen(true)}
              >
                <Plus size={14} aria-hidden="true" />
                <span>{t("添加", "Add")}</span>
              </Button>

              {!activePool.isDefault ? (
                <button
                  type="button"
                  className="nt-ep-icon-btn nt-ep-icon-btn--danger"
                  title={t("删除此权益池", "Delete entitlement pool")}
                  aria-label={t(`删除 ${activePool.name}`, `Delete ${activePool.name}`)}
                  disabled={editorLocked}
                  onClick={() => setDeleteConfirmOpen(true)}
                >
                  <Trash2 size={14} aria-hidden="true" />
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
                    props.onRemoveAccountFromGroup(activePool.rowId, pids, poolAccIds, accId);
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
            open={pendingMultValue !== null}
            onOpenChange={(open) => {
              if (!open) setPendingMultValue(null);
            }}
            title={t("确认修改倍率？", "Confirm multiplier change?")}
            description={
              pendingMultValue !== null
                ? t(
                    `确认将「${activePool.name}」的倍率从 ${activePool.billingMultiplier}× 修改为 ${pendingMultValue}×？`,
                    `Change "${activePool.name}" multiplier from ${activePool.billingMultiplier}x to ${pendingMultValue}x?`,
                  )
                : ""
            }
            confirmLabel={t("确认", "Confirm")}
            cancelLabel={t("取消", "Cancel")}
            confirmDisabled={editorLocked}
            onConfirm={() => {
              if (pendingMultValue !== null) {
                onUpdateField(activePool.rowId, "billingMultiplier", pendingMultValue);
              }
              setPendingMultValue(null);
            }}
          />

          <ConfirmDialog
            open={deleteConfirmOpen}
            onOpenChange={setDeleteConfirmOpen}
            title={t(`删除「${activePool.name}」？`, `Delete "${activePool.name}"?`)}
            description={t(
              "仅移除当前池配置，不影响底层凭据。",
              "Only removes this pool configuration; underlying credentials are kept.",
            )}
            confirmLabel={t("删除", "Delete")}
            cancelLabel={t("取消", "Cancel")}
            confirmDisabled={editorLocked}
            onConfirm={() => {
              setDeleteConfirmOpen(false);
              onRemoveGroup(activePool.rowId);
            }}
          />
        </>
      )}
    </div>
  );
}
