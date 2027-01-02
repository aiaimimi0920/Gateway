import { useMemo, type ReactNode } from "react";
import { configuredStorageSecrets } from "./providerStorageConnection";
import { configuredHealthSecrets } from "./siteHealthSecretDraft";
import { ProviderSiteHealthSettings } from "./ProviderSiteHealthSettings";
import { QwenProviderEndpointSettings } from "./QwenProviderEndpointSettings";
import { ProviderConnectionSettings } from "./ProviderConnectionSettings";
import { providerConnectionEditable, providerConnectionValue } from "./providerConnectionDraft";
import { isRecord } from "./routeDocument";
import type { ProviderPoolView } from "./providerPoolView";
import type { useConsoleController } from "./useConsoleController";
import { ConsoleModelWorkspace } from "./ConsoleModelWorkspace";
import { ModelAvailabilityProvider } from "./ModelAvailability";
import {
  AccountsLedgerWorkspace,
  type AccountsLedgerPilotAccount,
} from "./AccountsLedgerWorkspace";
import { CredentialGroupsWorkspace } from "./CredentialGroupsWorkspace";
import { CredentialRemoveDialog } from "./ProviderAccountCard";

export type ConsoleRouteWorkspaceProps = {
  activeWorkspace: "accounts" | "groups" | "models";
  controller: ReturnType<typeof useConsoleController>;
  poolView: ProviderPoolView;
  onPoolViewChange?: (next: ProviderPoolView) => void;
  groupPoolView: ProviderPoolView;
  modelPoolView: ProviderPoolView;
  onModelPoolViewChange?: (next: ProviderPoolView) => void;
  draftStructureNotice: ReactNode;
};

/**
 * Render only the active route-backed workspace so inactive account, group, and
 * model trees do not construct JSX or compute secret projections on every render.
 */
export function ConsoleRouteWorkspace({
  activeWorkspace,
  controller,
  poolView,
  onPoolViewChange,
  groupPoolView,
  modelPoolView,
  onModelPoolViewChange,
  draftStructureNotice,
}: ConsoleRouteWorkspaceProps) {
  const {
    actionBusy,
    accountGroupDraftRows,
    accountLedgerGroupOptions,
    accountPilotSections,
    unfilteredAccountPilotSections,
    addAccountGroupRow,
    createEntitlementPoolInline,
    toggleGroupWholeCredentialPool,
    toggleGroupSingleAccount,
    toggleGroupCredentialPoolEnabled,
    removeGroupCredentialPool,
    toggleGroupAccountEnabled,
    removeGroupAccount,
    toggleGroupModelEnabled,
    updateGroupModelRule,
    updateGroupPreModelMapping,
    autosavePending,
    closePilotActionDialog,
    credentialArchivePurgeBusy,
    credentialPoolAutomationByProvider,
    credentialPoolAutomationError,
    credentialPoolPruneBusy,
    credentialRefillBusy,
    credentialRefillByProvider,
    credentialRefillError,
    deleteModelPoolModel,
    displayedAccountCatalog,
    draftDirty,
    draftDocumentState,
    editorLocked,
    effectiveSelectedAccountGroupRowId,
    error,
    filteredAccountLedgerRows,
    groupDirectory,
    groupMemberMode,
    groupMemberQuery,
    handleAddIdentityCategory,
    handlePruneCredentialPool,
    handlePurgeCredentialArchive,
    handleRequestCredentialRefill,
    modelMappingCountByProvider,
    modelPoolDialog,
    modelPoolDialogProviderOptions,
    modelPoolDirectory,
    modelPoolModelNames,
    mutationSupported,
    openAddCredentialDialog,
    openAddModelDialog,
    openDuplicateCredentialDialog,
    openEditCredentialDialog,
    openEditModelDialog,
    openGeminiManualAddDialog,
    openPilotProbeDialog,
    openPilotStatsDialog,
    openProviderProbeDialog,
    openProviderScheduleDialog,
    pendingGroupAccountRemoval,
    pendingModelPoolRemoval,
    pilotAccountsById,
    providerCredentialInventoryError,
    removeAccountGroupRow,
    removeCredential,
    removeModelPoolProvider,
    removeProvider,
    renameModelPoolModel,
    reorderModelPoolChain,
    resetModelPoolChain,
    routeConfig,
    selectedAccountGroupDraft,
    selectedGroupBillingInvalid,
    selectedGroupIdInvalid,
    selectedGroupMemberCandidates,
    selectedGroupMembers,
    setAccountRoutingGroup,
    setGroupMemberMode,
    setGroupMemberQuery,
    setModelPoolDialog,
    setPendingGroupAccountRemoval,
    setPendingModelPoolRemoval,
    setProviderModelMappingProviderId,
    setSelectedAccountGroupRowId,
    submitModelPoolDialog,
    t,
    telemetryError,
    toggleAccountGroupMember,
    toggleModelPoolEnabled,
    togglePilotCredentialDispatch,
    updateAccountGroupEnabled,
    updateAccountGroupRow,
    updateIdentityCategoryAutomationToggle,
    updateModelPoolFallback,
    updatePilotIdentityCategoryPolicy,
    updatePilotProviderPolicy,
    updateProviderAutomationToggle,
    updateProviderStorageConnection,
    updateProviderStoragePassword,
    updateProviderStoragePath,
  } = controller;

  const healthSecrets = useMemo(() => configuredHealthSecrets(routeConfig), [routeConfig]);
  const storageSecrets = useMemo(() => configuredStorageSecrets(routeConfig), [routeConfig]);

  const draftAutosaveStatus =
    actionBusy === "save" || autosavePending || draftDirty ? (
      <span className="nt-console-autosave" role="status">
        {actionBusy === "save"
          ? t("自动保存中...", "Autosaving...")
          : autosavePending
            ? t("待自动保存", "Autosave pending")
            : t("更改未应用", "Changes not applied")}
      </span>
    ) : null;

  if (activeWorkspace === "accounts") {
    return (
      <AccountsLedgerWorkspace
        t={t}
        autosaveStatus={draftAutosaveStatus}
        poolView={poolView}
        onPoolViewChange={onPoolViewChange}
        onOpenProviderCatalog={() => controller.setProviderCatalogDialogOpen(true)}
        onOpenAddAccount={() => openAddCredentialDialog()}
        addAccountDisabled={editorLocked || controller.accountLedgerProviderOptions.length <= 1}
        onRenameProvider={(providerId, nextLabel) => {
          const provider = draftDocumentState.document?.providers.find(
            (p) => isRecord(p) && p.id === providerId,
          );
          if (!isRecord(provider) || !providerConnectionEditable(provider)) return;
          const current = providerConnectionValue(provider);
          controller.applyProviderConnectionDraft(providerId, JSON.stringify(provider), {
            ...current,
            label: nextLabel,
          });
        }}
        onInspectCredential={(providerId, accountId) =>
          openEditCredentialDialog(providerId, accountId, "traffic")
        }
        renderProviderDetails={(section) => (
          <ProviderConnectionSettings
            key={section.providerId}
            providerId={section.providerId}
            document={draftDocumentState.document}
            locked={editorLocked}
            pending={draftDirty || autosavePending}
            error={error}
            onApply={controller.applyProviderConnectionDraft}
            onRetry={() => void controller.retrySave()}
            t={t}
          />
        )}
        renderProviderSettings={(section) => (
          <>
            <QwenProviderEndpointSettings
              providerId={section.providerId}
              providerLabel={section.providerLabel}
              document={draftDocumentState.document}
              activeConfig={routeConfig}
              locked={editorLocked}
              onApply={controller.applyQwenProviderEndpointDraft}
              t={t}
            />
            <ProviderSiteHealthSettings
              providerId={section.providerId}
              providerLabel={section.providerLabel}
              document={draftDocumentState.document}
              client={controller.client}
              managementToken={controller.session.managementToken}
              locked={editorLocked}
              draftDirty={draftDirty}
              onSave={controller.applySiteHealth}
              t={t}
              hasSecretAccess={controller.hasSecretAccess}
              secretAccess={{ busy: controller.session.busy, error: controller.session.error }}
              requestSecretAccess={() => {
                controller.setSecretDialogOpen(true);
                if (controller.session.managementToken) {
                  void controller.session
                    .confirmSecretAccess(controller.session.managementToken)
                    .catch(() => {});
                }
              }}
              configuredSecrets={healthSecrets}
              pendingSecrets={controller.siteHealthSecretEdits}
            />
          </>
        )}
        notice={null}
        editorLocked={editorLocked}
        totalAccounts={displayedAccountCatalog.accounts.length}
        visibleCount={filteredAccountLedgerRows.length}
        rows={filteredAccountLedgerRows}
        groupOptions={accountLedgerGroupOptions}
        pilotSections={accountPilotSections}
        automationByProvider={credentialPoolAutomationByProvider}
        automationDrivers={controller.providerCatalogDrivers}
        onUpdateProviderDriverId={(providerId, automationDriverId) =>
          updatePilotProviderPolicy(providerId, { automationDriverId })
        }
        pruneBusyProviderId={credentialPoolPruneBusy}
        refillByProvider={credentialRefillByProvider}
        refillBusyProviderId={credentialRefillBusy}
        archivePurgeBusyProviderId={credentialArchivePurgeBusy}
        onAddIdentityCategory={handleAddIdentityCategory}
        onOpenGeminiManualAdd={openGeminiManualAddDialog}
        onEdit={openEditCredentialDialog}
        onRemove={removeCredential}
        onAddExplicit={(providerId) => openAddCredentialDialog(providerId)}
        onToggleDispatch={togglePilotCredentialDispatch}
        onUpdatePoolTargetSize={(providerId, categoryId, nextTargetSize) =>
          updatePilotIdentityCategoryPolicy(providerId, categoryId, { poolTargetSize: nextTargetSize })
        }
        onToggleAutoRefill={(providerId, categoryId, nextEnabled) =>
          updateIdentityCategoryAutomationToggle(providerId, categoryId, "autoRefillEnabled", nextEnabled)
        }
        onToggleAutoPrune={(providerId, categoryId, nextEnabled) =>
          updateIdentityCategoryAutomationToggle(providerId, categoryId, "autoPruneEnabled", nextEnabled)
        }
        onUpdateProviderStorageConnection={updateProviderStorageConnection}
        storageSecretFields={storageSecrets}
        discardLifecycleDrafts={!mutationSupported}
        lifecycleActionsLocked={draftDirty}
        onUpdateProviderPoolMinSize={(providerId, poolMinSize) =>
          updatePilotProviderPolicy(providerId, { poolMinSize })
        }
        onUpdateProviderRequestClientProfile={(providerId, requestClientProfile) =>
          updatePilotProviderPolicy(providerId, { requestClientProfile })
        }
        onUpdateResponsesTransport={(providerId, responsesTransport) =>
          updatePilotProviderPolicy(providerId, { responsesTransport })
        }
        onUpdateProviderPoolTargetSize={(providerId, nextTargetSize) =>
          updatePilotProviderPolicy(providerId, { poolTargetSize: nextTargetSize })
        }
        onToggleProviderAutoRefill={(providerId, nextEnabled) =>
          updateProviderAutomationToggle(providerId, "autoRefillEnabled", nextEnabled)
        }
        onToggleProviderAutoPrune={(providerId, nextEnabled) =>
          updateProviderAutomationToggle(providerId, "autoPruneEnabled", nextEnabled)
        }
        onToggleProviderPermanentDelete={(providerId, nextEnabled) =>
          updatePilotProviderPolicy(providerId, { permanentDeleteEnabled: nextEnabled })
        }
        onUpdateProviderStoragePath={(providerId, path) =>
          updateProviderStoragePath(providerId, "credential_storage_path", path)
        }
        onUpdateProviderArchivePath={(providerId, path) =>
          updateProviderStoragePath(providerId, "credential_archive_path", path)
        }
        onUpdateProviderStoragePassword={updateProviderStoragePassword}
        onRequestProviderRefill={(providerId) => void handleRequestCredentialRefill(providerId)}
        onPruneProviderCredentials={(providerId) => void handlePruneCredentialPool(providerId)}
        onPurgeProviderArchive={(providerId) => void handlePurgeCredentialArchive(providerId)}
        onSetAccountGroup={setAccountRoutingGroup}
        onOpenProbe={openPilotProbeDialog}
        onOpenProviderProbe={openProviderProbeDialog}
        onRemoveProvider={removeProvider}
        onOpenProviderSchedule={(section) => {
          closePilotActionDialog();
          openProviderScheduleDialog(section);
        }}
        modelMappingCountByProvider={modelMappingCountByProvider}
        onOpenModelMapping={(section) => setProviderModelMappingProviderId(section.providerId)}
        onOpenStats={openPilotStatsDialog}
        onDuplicate={openDuplicateCredentialDialog}
        onRefreshDiscovery={controller.refreshAccountDiscovery}
      />
    );
  }

  const entitlementAccountCardBridge = {
    accountsById: pilotAccountsById,
    groupOptions: accountLedgerGroupOptions,
    handlers: {
      onEdit: openEditCredentialDialog,
      onRequestRemoval: (providerId: string, accountId: string, displayName: string) =>
        setPendingGroupAccountRemoval({ providerId, accountId, displayName }),
      onAddExplicit: openAddCredentialDialog,
      onToggleDispatch: togglePilotCredentialDispatch,
      onSetAccountGroup: setAccountRoutingGroup,
      onOpenStats: openPilotStatsDialog,
    },
    onAccountAction: (
      action: string,
      providerId: string,
      account: AccountsLedgerPilotAccount,
    ) => {
      if (action === "probe") {
        openPilotProbeDialog(providerId, account);
        return;
      }
      if (action === "discover") {
        void controller.refreshAccountDiscovery(providerId, account.accountId);
        return;
      }
      if (action === "model-mapping") {
        setProviderModelMappingProviderId(providerId);
        return;
      }
      openDuplicateCredentialDialog(providerId, account);
    },
  };

  const groupAccountRemovalDialog = (
    <CredentialRemoveDialog
      t={t}
      pending={pendingGroupAccountRemoval}
      onCancel={() => setPendingGroupAccountRemoval(null)}
      onConfirm={() => {
        if (!pendingGroupAccountRemoval) {
          return;
        }
        removeCredential(
          pendingGroupAccountRemoval.providerId,
          pendingGroupAccountRemoval.accountId,
          pendingGroupAccountRemoval.displayName,
        );
        setPendingGroupAccountRemoval(null);
      }}
    />
  );

  if (activeWorkspace === "groups") {
    return (
      <>
        <CredentialGroupsWorkspace
          t={t}
          error={error}
          notice={draftStructureNotice}
          editorLocked={editorLocked}
          groups={groupDirectory}
          draftRows={accountGroupDraftRows}
          pilotSections={unfilteredAccountPilotSections}
          accountCatalog={displayedAccountCatalog}
          modelPoolOptions={modelPoolModelNames}
          poolView={groupPoolView}
          selectedGroupRowId={effectiveSelectedAccountGroupRowId}
          selectedGroup={selectedAccountGroupDraft}
          selectedGroupIdInvalid={selectedGroupIdInvalid}
          selectedGroupBillingInvalid={selectedGroupBillingInvalid}
          selectedGroupMembers={selectedGroupMembers}
          memberCandidates={selectedGroupMemberCandidates}
          memberQuery={groupMemberQuery}
          memberMode={groupMemberMode}
          accountCards={entitlementAccountCardBridge}
          onSelectGroup={setSelectedAccountGroupRowId}
          onAddGroup={addAccountGroupRow}
          onCreatePoolInline={createEntitlementPoolInline}
          onUpdateField={updateAccountGroupRow}
          onToggleEnabled={updateAccountGroupEnabled}
          onRemoveGroup={removeAccountGroupRow}
          onMemberQueryChange={setGroupMemberQuery}
          onMemberModeChange={setGroupMemberMode}
          onToggleMember={toggleAccountGroupMember}
          onToggleWholePool={toggleGroupWholeCredentialPool}
          onToggleSingleAccount={toggleGroupSingleAccount}
          onTogglePoolEnabledInGroup={toggleGroupCredentialPoolEnabled}
          onRemovePoolFromGroup={removeGroupCredentialPool}
          onToggleAccountEnabledInGroup={toggleGroupAccountEnabled}
          onRemoveAccountFromGroup={removeGroupAccount}
          onToggleModelEnabledInGroup={toggleGroupModelEnabled}
          onUpdateModelRuleInGroup={updateGroupModelRule}
          onUpdatePreModelMappingInGroup={updateGroupPreModelMapping}
        />
        {groupAccountRemovalDialog}
      </>
    );
  }

  const workspace = (
    <ConsoleModelWorkspace
      t={t}
      draftStructureNotice={draftStructureNotice}
      editorLocked={editorLocked}
      modelPoolDirectory={modelPoolDirectory}
      aliases={draftDocumentState.document?.aliases}
      poolView={modelPoolView}
      onPoolViewChange={onModelPoolViewChange}
      autosaveStatus={draftAutosaveStatus}
      addModelDisabled={
        modelPoolDialogProviderOptions.length === 0 && modelPoolDirectory.length === 0
      }
      openAddModelDialog={openAddModelDialog}
      entitlementAccountCardBridge={entitlementAccountCardBridge}
      reorderModelPoolChain={reorderModelPoolChain}
      removeModelPoolProvider={removeModelPoolProvider}
      toggleModelPoolProvider={controller.toggleModelPoolProvider}
      updateModelPoolFallback={updateModelPoolFallback}
      renameModelPoolModel={renameModelPoolModel}
      resetModelPoolChain={resetModelPoolChain}
      toggleModelPoolEnabled={toggleModelPoolEnabled}
      openEditModelDialog={openEditModelDialog}
      setPendingModelPoolRemoval={setPendingModelPoolRemoval}
      modelPoolDialog={modelPoolDialog}
      modelPoolDialogProviderOptions={modelPoolDialogProviderOptions}
      modelPoolModelNames={modelPoolModelNames}
      setModelPoolDialog={setModelPoolDialog}
      submitModelPoolDialog={submitModelPoolDialog}
      pendingModelPoolRemoval={pendingModelPoolRemoval}
      deleteModelPoolModel={deleteModelPoolModel}
      groupAccountRemovalDialog={groupAccountRemovalDialog}
    />
  );
  return (
    <ModelAvailabilityProvider
      client={controller.client}
      managementToken={controller.session.managementToken}
      secretGrant={controller.session.secretGrant?.grant}
      requestAccess={() => controller.setSecretDialogOpen(true)}
      locked={editorLocked || draftDirty || autosavePending}
      t={t}
    >
      {workspace}
    </ModelAvailabilityProvider>
  );
}
