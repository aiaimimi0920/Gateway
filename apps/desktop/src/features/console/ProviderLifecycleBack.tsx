import { useEffect, useState, type ReactNode } from "react";
import { Button, Switch } from "@neuro/ui";
import type { ConsoleCredentialPoolAutomationProvider, ConsoleCredentialRefillDemand } from "../../api/contracts";
import type { AccountsLedgerPilotSection, AccountsLedgerWorkspaceProps } from "./accountsLedgerTypes";
import type { PendingProviderLifecycleAction } from "./ProviderLifecycleActionDialog";
import { ProviderLifecycleField } from "./ProviderLifecycleField";
import { ProviderStorageConnectionDialog } from "./ProviderStorageConnectionDialog";
import { storageConnectionLabel, storageSecretIdentity, type StorageTarget } from "./providerStorageConnection";
import { ProviderStorageEndpoints } from "./ProviderStorageEndpoints";
import { RequestClientProfileSelect } from "./RequestClientProfileSelect";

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
  onUpdateProviderStoragePath,
  onUpdateProviderArchivePath,
  onToggleProviderAutoRefill,
  onToggleProviderAutoPrune,
  pruneBusyProviderId,
  refillBusyProviderId,
  archivePurgeBusyProviderId,
  onToggleProviderPermanentDelete,
  onRequestProviderRefill,
  onUpdateProviderStoragePassword,
  requestProviderLifecycleAction,
  settings,
  t,
}: Props) {
  const { section, automation, refill } = options;
  const { providerId, providerLabel } = section;
  const archivedCount = refill?.archivedCredentialCount ?? 0;
  const archivePurgeUnsupported = refill?.archivePurgeSupported === false;
  const archiveUnavailable =
    refill?.archivedCredentialCount === null || Boolean(refill?.archiveStorageError);
  const [editingStorage, setEditingStorage] = useState<StorageTarget | null>(null);
  useEffect(() => {
    if (options.active === false || options.discardEdits) setEditingStorage(null);
  }, [options.active, options.discardEdits]);

  const editStorage = (target: StorageTarget) =>
    onUpdateProviderStorageConnection ? () => setEditingStorage(target) : undefined;
  const storagePath = section.credentialStoragePath ?? refill?.credentialStoragePath ?? "";
  const archivePath = section.credentialArchivePath ?? refill?.archiveStoragePath ?? "";
  const lifecycleAction = (kind: PendingProviderLifecycleAction["kind"]) =>
    requestProviderLifecycleAction({
      kind,
      providerId,
      providerLabel,
      permanentDeleteEnabled: section.permanentDeleteEnabled,
      archivedCredentialCount: archivedCount,
    });

  const field = {
    providerLabel,
    disabled: editorLocked || options.active === false,
    discardDraft: options.active === false || options.discardEdits === true,
    t,
  };

  return (
    <>
      <div
        className="nt-provider-lifecycle"
        aria-label={t(`${providerLabel} 账号生命周期`, `${providerLabel} credential lifecycle`)}
      >
        <section
          className="nt-provider-lifecycle__group nt-dlg-sheet"
          aria-label={t("号池容量", "Pool capacity")}
        >
          {(onUpdateProviderRequestClientProfile || settings) && (
            <div className="nt-dlg-row nt-provider-lifecycle__client-row">
              <div>
                {onUpdateProviderRequestClientProfile && (
                  <RequestClientProfileSelect
                    t={t}
                    value={section.requestClientProfile}
                    disabled={editorLocked || options.active === false}
                    onChange={(profile) => onUpdateProviderRequestClientProfile(providerId, profile)}
                  />
                )}
              </div>
              <div className="nt-provider-lifecycle__site-health">{settings}</div>
            </div>
          )}
          <div className="nt-dlg-row">
            <span className="nt-dlg-label">{t("池状态", "Pool status")}</span>
            <div className="nt-dlg-ctrl" style={{ gap: 12 }}>
              <span className="nt-provider-lifecycle__metric--available">
                <span>{t("可用池", "Available")}</span>{" "}
                <strong>{options.availableCount}</strong>
              </span>
              <span className="nt-provider-lifecycle__metric--cooling">
                <span>{t("冷却池", "Cooling")}</span>{" "}
                <strong>{options.coolingCount}</strong>
              </span>
              <span className="nt-provider-lifecycle__metric--danger">
                <span>{t("失效池", "Invalid")}</span>{" "}
                <strong>{options.invalidCount}</strong>
              </span>
            </div>
          </div>
          <div className="nt-provider-lifecycle__pair">
            <ProviderLifecycleField
              {...field}
              label={t("最小可用池", "Minimum pool")}
              numeric
              value={String(section.poolMinSize ?? 1)}
              maximum={section.poolTargetSize}
              onSave={
                onUpdateProviderPoolMinSize
                  ? (value) => onUpdateProviderPoolMinSize(providerId, Number(value))
                  : undefined
              }
            />
            <ProviderLifecycleField
              {...field}
              label={t("最大可用池", "Maximum pool")}
              numeric
              value={String(section.poolTargetSize)}
              minimum={Math.max(1, section.poolMinSize ?? 1)}
              onSave={(value) => onUpdateProviderPoolTargetSize(providerId, Number(value))}
            />
          </div>
        </section>

        <section
          className="nt-provider-lifecycle__group nt-dlg-sheet"
          aria-label={t("补号与存储", "Refill and storage")}
        >
          <div className="nt-dlg-row">
            <span className="nt-dlg-label">{t("自动补号", "Auto refill")}</span>
            <div className="nt-dlg-ctrl">
              <Button
                compact
                aria-label={t(`${providerLabel} 手动补号`, `Manually refill ${providerLabel}`)}
                disabled={
                  editorLocked ||
                  lifecycleActionsLocked ||
                  !refill?.userRequestEnabled ||
                  refillBusyProviderId === providerId ||
                  options.availableCount >= section.poolTargetSize ||
                  Boolean(refill?.outstandingTaskId)
                }
                onClick={() => onRequestProviderRefill(providerId)}
              >
                {refillBusyProviderId === providerId ? t("补号中", "Refilling") : t("补号", "Refill")}
              </Button>
              <Switch
                checked={section.autoRefillEnabled}
                aria-label={t(`${providerLabel} 自动补号`, `${providerLabel} auto refill`)}
                disabled={editorLocked}
                onChange={() => onToggleProviderAutoRefill(providerId, !section.autoRefillEnabled)}
              />
            </div>
          </div>
          <div className="nt-provider-lifecycle__pair">
            <ProviderLifecycleField
              {...field}
              label={t("存储路径", "Storage path")}
              value={storageConnectionLabel(section.credentialStorageConnection, storagePath)}
              onEdit={editStorage("storage")}
              onSave={
                onUpdateProviderStoragePath
                  ? (value) => onUpdateProviderStoragePath(providerId, value)
                  : undefined
              }
            />
            <ProviderLifecycleField
              {...field}
              label={t("存储密码", "Storage password")}
              secret
              value=""
              configured={
                section.credentialStorageConnection?.type &&
                section.credentialStorageConnection.type !== "local"
                  ? refill?.storageAuthConfigured
                  : refill?.storagePasswordConfigured
              }
              onEdit={
                section.credentialStorageConnection &&
                section.credentialStorageConnection.type !== "local"
                  ? editStorage("storage")
                  : undefined
              }
              onSave={(value) => onUpdateProviderStoragePassword(providerId, value)}
            />
          </div>
          {(refill?.notificationApi || refill?.inquiryApi) && (
            <div className="nt-provider-lifecycle__pair">
              <ProviderStorageEndpoints
                providerLabel={providerLabel}
                label={t("补号通知", "Refill notification")}
                value={refill?.notificationApi}
                t={t}
              />
              <ProviderStorageEndpoints
                providerLabel={providerLabel}
                label={t("信息查询", "Pool inquiry")}
                value={refill?.inquiryApi}
                t={t}
              />
            </div>
          )}
        </section>

        <section
          className="nt-provider-lifecycle__group nt-dlg-sheet"
          aria-label={t("删除与归档", "Deletion and archive")}
        >
          <div className="nt-dlg-row">
            <span className="nt-dlg-label">{t("自动删除", "Auto delete")}</span>
            <div className="nt-dlg-ctrl">
              <Button
                compact
                variant="danger"
                aria-label={t(
                  `${providerLabel} 手动删除失效号`,
                  `Manually delete invalid ${providerLabel} credentials`,
                )}
                disabled={
                  editorLocked ||
                  lifecycleActionsLocked ||
                  !automation?.driverConfigured ||
                  pruneBusyProviderId === providerId
                }
                onClick={() => lifecycleAction("prune")}
              >
                {pruneBusyProviderId === providerId
                  ? t("删除中", "Deleting")
                  : t(`删除（${options.invalidCount}）`, `Delete (${options.invalidCount})`)}
              </Button>
              <Switch
                checked={section.autoPruneEnabled}
                aria-label={t(
                  `${providerLabel} 自动删除失效号`,
                  `${providerLabel} auto delete invalid credentials`,
                )}
                disabled={editorLocked}
                onChange={() => onToggleProviderAutoPrune(providerId, !section.autoPruneEnabled)}
              />
            </div>
          </div>

          <div className="nt-dlg-row">
            <span className="nt-dlg-label">{t("彻底删除", "Permanent delete")}</span>
            <div className="nt-dlg-ctrl">
              <Button
                compact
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
                  editorLocked ||
                  lifecycleActionsLocked ||
                  archivePurgeUnsupported ||
                  archiveUnavailable ||
                  archivedCount === 0 ||
                  archivePurgeBusyProviderId === providerId
                }
                onClick={() => lifecycleAction("purge-archive")}
              >
                {archivePurgeBusyProviderId === providerId
                  ? t("清理中", "Purging")
                  : archiveUnavailable
                    ? t("清空（不可用）", "Purge (unavailable)")
                    : archivePurgeUnsupported
                      ? t(`清空（${archivedCount}，受限）`, `Purge (${archivedCount}, restricted)`)
                      : t(`清空（${archivedCount}）`, `Purge (${archivedCount})`)}
              </Button>
              <Switch
                checked={section.permanentDeleteEnabled}
                aria-label={t(
                  `${providerLabel} 彻底删除模式`,
                  `${providerLabel} permanent deletion mode`,
                )}
                disabled={editorLocked}
                onChange={() =>
                  section.permanentDeleteEnabled
                    ? onToggleProviderPermanentDelete(providerId, false)
                    : lifecycleAction("enable-permanent-delete")
                }
              />
            </div>
          </div>

          <div className="nt-provider-lifecycle__pair">
            <ProviderLifecycleField
              {...field}
              label={t("归档路径", "Archive path")}
              value={storageConnectionLabel(section.credentialArchiveConnection, archivePath)}
              onEdit={editStorage("archive")}
              onSave={
                onUpdateProviderArchivePath
                  ? (value) => onUpdateProviderArchivePath(providerId, value)
                  : undefined
              }
            />
            <ProviderLifecycleField
              {...field}
              label={t("归档密码", "Archive password")}
              secret
              value=""
              configured={refill?.archiveAuthConfigured}
              onEdit={editStorage("archive")}
              unavailableReason={
                onUpdateProviderStorageConnection
                  ? undefined
                  : t("未配置云存储认证", "Cloud auth not configured")
              }
            />
          </div>
        </section>
      </div>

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
