import { Button, Input, Select, Switch } from "@neuro/ui";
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
  const compatible = compatibleCatalogDrivers(drivers, draft.providerId);
  const driver =
    compatible.length === 1
      ? compatible[0].id
      : (compatible.find((entry) => entry.id === workflow.driverId)?.id ?? "");
  const toggle = (
    name: string,
    key: "autoRefill" | "autoPrune" | "permanentDelete",
    disabled = false,
  ) => (
    <CatalogField name={name}>
      <Switch
        checked={workflow[key] && !disabled}
        disabled={locked || disabled}
        onChange={(event) => update({ [key]: event.target.checked })}
      />
    </CatalogField>
  );
  if (target) {
    return <ProviderCatalogStorageFields {...props} target={target} onBack={() => setTarget(null)} />;
  }
  return (
    <div className="nt-dlg-sheet">
      {compatible.length > 1 && (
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
      )}
      <CatalogField name={t("最小可用池", "Minimum pool size")}>
        <Input
          compact
          type="number"
          min={0}
          className="nt-dlg-num-input"
          value={workflow.poolMin}
          disabled={locked}
          onChange={(event) => update({ poolMin: Number(event.target.value) })}
        />
      </CatalogField>
      <CatalogField name={t("最大可用池", "Maximum pool size")}>
        <Input
          compact
          type="number"
          min={1}
          className="nt-dlg-num-input"
          value={workflow.poolMax}
          disabled={locked}
          onChange={(event) => update({ poolMax: Number(event.target.value) })}
        />
      </CatalogField>
      {toggle(t("自动补号", "Automatic refill"), "autoRefill", !driver)}
      <div className="nt-dlg-row nt-dlg-row--sub">
        <span className="nt-dlg-label">
          <span className="nt-ep-tree-branch" aria-hidden="true">
            ├─
          </span>
          {t("存储连接", "Storage connection")}
        </span>
        <div className="nt-dlg-ctrl">
          <span className="nt-ep-truncate n-muted" title={storageConnectionLabel(workflow.storage, "")}>
            {storageConnectionLabel(workflow.storage, t("默认目录", "Default path"))}
          </span>
          <Button compact disabled={locked} onClick={() => setTarget("storage")}>
            {t("配置", "Configure")}
          </Button>
        </div>
      </div>
      <CatalogField
        name={t("补号存储密码", "Refill storage password")}
        sub
        branch="└─"
        mono
      >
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
      {toggle(t("自动清理失效号", "Prune invalid credentials"), "autoPrune", !driver)}
      {toggle(t("彻底删除", "Permanent deletion"), "permanentDelete")}
      {!workflow.permanentDelete && (
        <div className="nt-dlg-row nt-dlg-row--sub">
          <span className="nt-dlg-label">
            <span className="nt-ep-tree-branch" aria-hidden="true">
              └─
            </span>
            {t("归档连接", "Archive connection")}
          </span>
          <div className="nt-dlg-ctrl">
            <span className="nt-ep-truncate n-muted" title={storageConnectionLabel(workflow.archive, "")}>
              {storageConnectionLabel(workflow.archive, t("默认归档", "Default archive"))}
            </span>
            <Button compact disabled={locked} onClick={() => setTarget("archive")}>
              {t("配置", "Configure")}
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}
