import { Input, Select, Switch } from "@neuro/ui";
import { useState, type Dispatch, type SetStateAction } from "react";
import type { ConsoleCredentialPoolAutomationDriver } from "../../api/contracts";
import type { ProviderCatalogDraft } from "./providerCatalog";
import { compatibleCatalogDrivers } from "./providerCatalogWorkflow";
import { storageConnectionLabel, type StorageTarget } from "./providerStorageConnection";
import { CatalogField, type CatalogFieldsProps } from "./ProviderCatalogFields";
import { ProviderCatalogStorageFields } from "./ProviderCatalogStorageFields";

export function ProviderCatalogPoolFields(
  props: CatalogFieldsProps & {
    draft: ProviderCatalogDraft;
    setDraft: Dispatch<SetStateAction<ProviderCatalogDraft>>;
    drivers: readonly ConsoleCredentialPoolAutomationDriver[];
  },
) {
  const { t, workflow, update, locked, draft, drivers, setDraft } = props;
  const [target, setTarget] = useState<StorageTarget | null>(null);
  const [passwordOpen, setPasswordOpen] = useState(
    Boolean(draft.secrets?.credential_storage_password),
  );
  const compatible = compatibleCatalogDrivers(drivers, draft.providerId);
  const driver =
    compatible.length === 1
      ? compatible[0].id
      : (compatible.find((entry) => entry.id === workflow.driverId)?.id ?? "");

  if (target) {
    return <ProviderCatalogStorageFields {...props} target={target} onBack={() => setTarget(null)} />;
  }

  const storageLabel = storageConnectionLabel(workflow.storage, t("默认目录", "Default"));
  const archiveLabel = storageConnectionLabel(workflow.archive, t("默认归档", "Default"));
  const hasPassword = Boolean(draft.secrets?.credential_storage_password);

  return (
    <div className="nt-dlg-sheet">
      {compatible.length > 1 ? (
        <CatalogField name={t("号池驱动", "Pool driver")} wide>
          <Select
            compact
            value={driver}
            disabled={locked}
            onChange={(event) => update({ driverId: event.target.value })}
          >
            <option value="">{t("请选择", "Select")}</option>
            {compatible.map((entry) => (
              <option key={entry.id} value={entry.id}>
                {entry.id}
              </option>
            ))}
          </Select>
        </CatalogField>
      ) : (
        <div className="nt-catalog-inline-bar">
          <span className="nt-catalog-inline-bar__prefix">{t("号池驱动", "Pool driver")}</span>
          <div className="nt-catalog-inline-bar__ctrl">
            <span className="nt-ep-truncate n-muted" style={{ fontFamily: "var(--nt-font-mono)" }}>
              {driver || t("无兼容驱动", "No compatible driver")}
            </span>
          </div>
        </div>
      )}

      <div className="nt-catalog-grid-2">
        <CatalogField name={t("最小", "Min")} mono>
          <Input
            compact
            type="number"
            min={0}
            aria-label={t("最小可用池", "Minimum pool size")}
            value={workflow.poolMin}
            disabled={locked}
            onChange={(event) => update({ poolMin: Number(event.target.value) })}
          />
        </CatalogField>
        <CatalogField name={t("最大", "Max")} mono>
          <Input
            compact
            type="number"
            min={1}
            aria-label={t("最大可用池", "Maximum pool size")}
            value={workflow.poolMax}
            disabled={locked}
            onChange={(event) => update({ poolMax: Number(event.target.value) })}
          />
        </CatalogField>
      </div>

      <div className="nt-catalog-inline-bar">
        <span className="nt-catalog-inline-bar__prefix">{t("自动补号", "Auto refill")}</span>
        <div className="nt-catalog-inline-bar__ctrl">
          <span className="nt-ep-truncate n-muted" title={storageLabel}>
            {storageLabel}
          </span>
          <span style={{ display: "inline-flex", alignItems: "center", gap: 6, flexShrink: 0 }}>
            <button
              type="button"
              className="u-row-btn"
              disabled={locked}
              onClick={() => setTarget("storage")}
            >
              {t("存储", "Storage")}
            </button>
            <button
              type="button"
              className="u-row-btn"
              data-active={hasPassword ? "true" : undefined}
              disabled={locked}
              onClick={() => setPasswordOpen((current) => !current)}
            >
              {t("密码", "Pass")}
            </button>
            <Switch
              aria-label={t("自动补号", "Automatic refill")}
              checked={workflow.autoRefill && Boolean(driver)}
              disabled={locked || !driver}
              onChange={(event) => update({ autoRefill: event.target.checked })}
            />
          </span>
        </div>
      </div>

      {passwordOpen || hasPassword ? (
        <CatalogField name={t("补号存储密码", "Refill storage password")} mono>
          <Input
            compact
            type="password"
            autoComplete="new-password"
            disabled={locked}
            placeholder={t("选填", "Optional")}
            value={draft.secrets?.credential_storage_password ?? ""}
            onChange={(event) =>
              setDraft((current) => ({
                ...current,
                secrets: { ...current.secrets, credential_storage_password: event.target.value },
              }))
            }
          />
        </CatalogField>
      ) : null}

      <div className="nt-catalog-inline-bar">
        <span className="nt-catalog-inline-bar__prefix">{t("失效清理", "Invalid cleanup")}</span>
        <div className="nt-catalog-inline-bar__ctrl">
          <span className="nt-ep-truncate n-muted" title={archiveLabel}>
            {workflow.permanentDelete ? t("直接删除（不归档）", "Delete without archive") : archiveLabel}
          </span>
          <span style={{ display: "inline-flex", alignItems: "center", gap: 6, flexShrink: 0 }}>
            {!workflow.permanentDelete ? (
              <button
                type="button"
                className="u-row-btn"
                disabled={locked}
                onClick={() => setTarget("archive")}
              >
                {t("归档", "Archive")}
              </button>
            ) : null}
            <Switch
              aria-label={t("自动清理失效号", "Prune invalid credentials")}
              checked={workflow.autoPrune && Boolean(driver)}
              disabled={locked || !driver}
              onChange={(event) => update({ autoPrune: event.target.checked })}
            />
          </span>
        </div>
      </div>

      <CatalogField name={t("彻底删除", "Permanent deletion")}>
        <Switch
          checked={workflow.permanentDelete}
          disabled={locked}
          onChange={(event) => update({ permanentDelete: event.target.checked })}
        />
      </CatalogField>
    </div>
  );
}
