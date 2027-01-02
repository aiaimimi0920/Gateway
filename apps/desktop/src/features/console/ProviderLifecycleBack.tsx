import { useEffect, useState, type ReactNode } from "react";
import { EmptyState, Switch } from "@neuro/ui";
import type { ConsoleCredentialPoolAutomationProvider, ConsoleCredentialRefillDemand } from "../../api/contracts";
import type { AccountsLedgerPilotSection, AccountsLedgerWorkspaceProps } from "./accountsLedgerTypes";
import type { PendingProviderLifecycleAction } from "./ProviderLifecycleActionDialog";
import { ProviderPoolAdapterBar } from "./ProviderPoolAdapterBar";
import { ProviderRefillCard } from "./ProviderRefillCard";
import { useProviderSettingsTab } from "./ProviderSiteHealthSettings";
import { ProviderStorageConnectionDialog } from "./ProviderStorageConnectionDialog";
import { storageConnectionLabel, storageSecretIdentity, type StorageTarget } from "./providerStorageConnection";

export type ProviderLifecycleBackOptions = {
  section: AccountsLedgerPilotSection;
  active?: boolean;
  discardEdits?: boolean;
  availableCount: number;
  coolingCount: number;
  invalidCount: number;
  automation?: ConsoleCredentialPoolAutomationProvider;
  refill?: ConsoleCredentialRefillDemand;
};

type Props = Pick<
  AccountsLedgerWorkspaceProps,
  | "editorLocked"
  | "lifecycleActionsLocked"
  | "pruneBusyProviderId"
  | "storageSecretFields"
  | "onUpdateProviderStorageConnection"
  | "refillBusyProviderId"
  | "archivePurgeBusyProviderId"
  | "onUpdateProviderPoolTargetSize"
  | "onUpdateProviderPoolMinSize"
  | "onUpdateProviderRequestClientProfile"
  | "onUpdateResponsesTransport"
  | "automationDrivers"
  | "onUpdateProviderDriverId"
  | "onUpdateProviderStoragePath"
  | "onUpdateProviderArchivePath"
  | "onToggleProviderAutoRefill"
  | "onToggleProviderAutoPrune"
  | "onToggleProviderPermanentDelete"
  | "onRequestProviderRefill"
  | "onUpdateProviderStoragePassword"
  | "t"
> & {
  options: ProviderLifecycleBackOptions;
  settings?: ReactNode;
  requestProviderLifecycleAction: (action: PendingProviderLifecycleAction) => void;
};

export function ProviderLifecycleBack({
  options,
  editorLocked,
  lifecycleActionsLocked,
  storageSecretFields,
  onUpdateProviderStorageConnection,
  onUpdateProviderPoolTargetSize,
  onUpdateProviderPoolMinSize,
  onUpdateProviderRequestClientProfile,
  onUpdateResponsesTransport,
  automationDrivers,
  onUpdateProviderDriverId,
  pruneBusyProviderId,
  refillBusyProviderId,
  archivePurgeBusyProviderId,
  onToggleProviderAutoRefill,
  onToggleProviderAutoPrune,
  onToggleProviderPermanentDelete,
  onRequestProviderRefill,
  onUpdateProviderStoragePassword,
  requestProviderLifecycleAction,
  settings,
  t,
}: Props) {
  const settingsTab = useProviderSettingsTab();
  const inUnifiedSettings = settingsTab !== null;
  const hidePoolSheets = settingsTab === "health";
  const { section, automation, refill } = options;
  const { providerId, providerLabel } = section;
  const disabled = editorLocked || options.active === false;
  const discardEdits = options.active === false || Boolean(options.discardEdits);

  const [editingStorage, setEditingStorage] = useState<StorageTarget | null>(null);
  useEffect(() => {
    if (discardEdits) setEditingStorage(null);
  }, [discardEdits]);

  const editStorage = (target: StorageTarget) =>
    onUpdateProviderStorageConnection ? () => setEditingStorage(target) : undefined;
  const storagePath = section.credentialStoragePath ?? refill?.credentialStoragePath ?? "";
  const archivePath = section.credentialArchivePath ?? refill?.archiveStoragePath ?? "";
  const storageSummary = storageConnectionLabel(
    section.credentialStorageConnection,
    storagePath || t("本地默认", "Local"),
  );
  const archiveSummary =
    section.credentialArchiveConnection && section.credentialArchiveConnection.type !== "local"
      ? storageConnectionLabel(section.credentialArchiveConnection, "")
      : "";
  const cloudStorage =
    Boolean(section.credentialStorageConnection) && section.credentialStorageConnection?.type !== "local";

  const archivedCount = refill?.archivedCredentialCount ?? 0;
  const archivePurgeUnsupported = refill?.archivePurgeSupported === false;
  const archiveUnavailable =
    refill?.archivedCredentialCount === null || Boolean(refill?.archiveStorageError);

  const lifecycleAction = (kind: PendingProviderLifecycleAction["kind"]) =>
    requestProviderLifecycleAction({
      kind,
      providerId,
      providerLabel,
      permanentDeleteEnabled: section.permanentDeleteEnabled,
      archivedCredentialCount: archivedCount,
    });

  return (
    <>
      <div
        className="nt-provider-lifecycle"
        aria-label={t(`${providerLabel} 账号生命周期`, `${providerLabel} credential lifecycle`)}
        hidden={hidePoolSheets}
        style={hidePoolSheets ? { display: "none" } : undefined}
      >
        <ProviderPoolAdapterBar
          section={section}
          showReadonlyUrl={!inUnifiedSettings}
          disabled={disabled}
          onUpdateClientProfile={onUpdateProviderRequestClientProfile}
          onUpdateResponsesTransport={onUpdateResponsesTransport}
          settings={hidePoolSheets ? undefined : settings}
          t={t}
        />

        <ProviderRefillCard
          section={section}
          availableCount={options.availableCount}
          disabled={disabled}
          lifecycleActionsLocked={lifecycleActionsLocked}
          discardEdits={discardEdits}
          automation={automation}
          refill={refill}
          automationDrivers={automationDrivers}
          refillBusyProviderId={refillBusyProviderId}
          storageSummary={storageSummary}
          cloudStorage={cloudStorage}
          onEditStorage={editStorage("storage")}
          onUpdateProviderDriverId={onUpdateProviderDriverId}
          onUpdateProviderPoolMinSize={onUpdateProviderPoolMinSize}
          onUpdateProviderPoolTargetSize={onUpdateProviderPoolTargetSize}
          onToggleProviderAutoRefill={onToggleProviderAutoRefill}
          onRequestProviderRefill={onRequestProviderRefill}
          onUpdateProviderStoragePassword={onUpdateProviderStoragePassword}
          t={t}
        />

        <section
          className="nt-provider-lifecycle__group nt-pool-card"
          aria-label={t("删除与归档", "Deletion and archive")}
        >
          <div className="nt-pool-row">
            <span className="nt-pool-row__label">
              <span>{t("失效清理", "Invalid cleanup")}</span>
              <code className="nt-pool-row__meta" data-tone={options.invalidCount > 0 ? "warn" : undefined}>
                {t(`${options.invalidCount} 失效`, `${options.invalidCount} invalid`)}
              </code>
              {!section.permanentDeleteEnabled && archiveSummary ? (
                <code className="nt-pool-row__meta" title={archiveSummary}>
                  {archiveSummary}
                </code>
              ) : null}
            </span>
            <div className="nt-pool-row__actions">
              {!section.permanentDeleteEnabled && editStorage("archive") ? (
                <button
                  type="button"
                  className="u-row-btn"
                  disabled={disabled}
                  onClick={editStorage("archive")}
                >
                  {t("归档", "Archive")}
                </button>
              ) : null}
              <button
                type="button"
                className="u-row-btn u-row-btn--danger"
                aria-label={t(
                  `${providerLabel} 手动删除失效号`,
                  `Manually delete invalid ${providerLabel} credentials`,
                )}
                disabled={
                  disabled ||
                  lifecycleActionsLocked ||
                  !automation?.driverConfigured ||
                  pruneBusyProviderId === providerId
                }
                onClick={() => lifecycleAction("prune")}
              >
                {pruneBusyProviderId === providerId ? t("清理中", "Cleaning") : t("清理", "Clean")}
              </button>
              <Switch
                checked={section.autoPruneEnabled}
                aria-label={t(
                  `${providerLabel} 自动删除失效号`,
                  `${providerLabel} auto delete invalid credentials`,
                )}
                disabled={disabled}
                onChange={() => onToggleProviderAutoPrune(providerId, !section.autoPruneEnabled)}
              />
            </div>
          </div>

          <div className="nt-pool-row">
            <span className="nt-pool-row__label">
              <span>{t("彻底删除", "Permanent delete")}</span>
              <code className="nt-pool-row__meta">
                {archiveUnavailable
                  ? t("不可用", "N/A")
                  : archivePurgeUnsupported
                    ? `${archivedCount}·${t("受限", "Ltd")}`
                    : t(`${archivedCount} 归档`, `${archivedCount} archived`)}
              </code>
            </span>
            <div className="nt-pool-row__actions">
              <button
                type="button"
                className="u-row-btn nt-pool-purge-btn"
                aria-label={t(
                  `${providerLabel} 手动清空账号归档`,
                  `Manually purge the ${providerLabel} account archive`,
                )}
                title={
                  [refill?.archiveStorageError, refill?.archivePurgeUnsupportedReason]
                    .filter(Boolean)
                    .join("; ") || undefined
                }
                disabled={
                  disabled ||
                  lifecycleActionsLocked ||
                  archivePurgeUnsupported ||
                  archiveUnavailable ||
                  archivedCount === 0 ||
                  archivePurgeBusyProviderId === providerId
                }
                onClick={() => lifecycleAction("purge-archive")}
              >
                {archiveUnavailable
                  ? t("清空（不可用）", "Purge (unavailable)")
                  : archivePurgeUnsupported
                    ? t("受限", "Restricted")
                    : archivePurgeBusyProviderId === providerId
                      ? t("清理中", "Purging")
                      : t("清空", "Purge")}
              </button>
              <Switch
                checked={section.permanentDeleteEnabled}
                aria-label={t(
                  `${providerLabel} 彻底删除模式`,
                  `${providerLabel} permanent deletion mode`,
                )}
                disabled={disabled}
                onChange={() =>
                  section.permanentDeleteEnabled
                    ? onToggleProviderPermanentDelete(providerId, false)
                    : lifecycleAction("enable-permanent-delete")
                }
              />
            </div>
          </div>
        </section>
      </div>

      {inUnifiedSettings && settingsTab === "health" ? (
        <div className="nt-provider-site-health-host">
          {settings ?? (
            <EmptyState
              compact
              title={t("当前环境未接入站点健康监控", "Site health monitoring is unavailable")}
            />
          )}
        </div>
      ) : null}

      {editingStorage && onUpdateProviderStorageConnection ? (
        <ProviderStorageConnectionDialog
          key={editingStorage}
          providerLabel={providerLabel}
          target={editingStorage}
          connection={
            editingStorage === "storage"
              ? section.credentialStorageConnection
              : section.credentialArchiveConnection
          }
          defaultPath={editingStorage === "storage" ? storagePath : archivePath}
          configuredSecrets={
            storageSecretFields?.get(storageSecretIdentity(providerId, editingStorage)) ?? []
          }
          disabled={editorLocked}
          onCancel={() => setEditingStorage(null)}
          t={t}
          onSave={(connection, secrets) =>
            onUpdateProviderStorageConnection(providerId, editingStorage, connection, secrets)
          }
        />
      ) : null}
    </>
  );
}
