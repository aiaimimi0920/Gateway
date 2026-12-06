import { useEffect, useState } from "react";
import { Notice, Switch } from "@neuro/ui";
import type {
  ConsoleCredentialPoolAutomationDriver,
  ConsoleCredentialPoolAutomationProvider,
  ConsoleCredentialRefillDemand,
} from "../../api/contracts";
import type { AccountsLedgerPilotSection, TranslateFn } from "./accountsLedgerTypes";
import { ProviderStorageEndpoints } from "./ProviderStorageEndpoints";

type Props = {
  section: AccountsLedgerPilotSection;
  availableCount: number;
  disabled: boolean;
  lifecycleActionsLocked?: boolean;
  discardEdits: boolean;
  automation?: ConsoleCredentialPoolAutomationProvider;
  refill?: ConsoleCredentialRefillDemand;
  automationDrivers?: readonly ConsoleCredentialPoolAutomationDriver[];
  refillBusyProviderId: string | null;
  storageSummary: string;
  cloudStorage: boolean;
  onEditStorage?: () => void;
  onUpdateProviderDriverId?: (providerId: string, driverId: string) => void;
  onUpdateProviderPoolMinSize?: (providerId: string, nextMinSize: number) => void;
  onUpdateProviderPoolTargetSize: (providerId: string, nextTargetSize: number) => void;
  onToggleProviderAutoRefill: (providerId: string, nextEnabled: boolean) => void;
  onRequestProviderRefill: (providerId: string) => void;
  onUpdateProviderStoragePassword: (providerId: string, password: string) => boolean | void;
  t: TranslateFn;
};

/** V2 Pool Settings Card 2: Driver selector, Min/Max capacity capsules, and Auto-Refill + Storage row. */
export function ProviderRefillCard({
  section,
  availableCount,
  disabled,
  lifecycleActionsLocked,
  discardEdits,
  automation,
  refill,
  automationDrivers,
  refillBusyProviderId,
  storageSummary,
  cloudStorage,
  onEditStorage,
  onUpdateProviderDriverId,
  onUpdateProviderPoolMinSize,
  onUpdateProviderPoolTargetSize,
  onToggleProviderAutoRefill,
  onRequestProviderRefill,
  onUpdateProviderStoragePassword,
  t,
}: Props) {
  const { providerId, providerLabel } = section;
  const currentMin = section.poolMinSize ?? 1;
  const currentMax = section.poolTargetSize;
  const [minDraft, setMinDraft] = useState(String(currentMin));
  const [maxDraft, setMaxDraft] = useState(String(currentMax));
  const [boundsError, setBoundsError] = useState("");
  const [passwordOpen, setPasswordOpen] = useState(false);
  const [passwordDraft, setPasswordDraft] = useState("");
  const [savedLocalSecret, setSavedLocalSecret] = useState(false);

  useEffect(() => {
    setMinDraft(String(currentMin));
    setBoundsError("");
  }, [currentMin, providerId]);

  useEffect(() => {
    setMaxDraft(String(currentMax));
    setBoundsError("");
  }, [currentMax, providerId]);

  useEffect(() => {
    if (discardEdits) {
      setPasswordOpen(false);
      setPasswordDraft("");
      setMinDraft(String(currentMin));
      setMaxDraft(String(currentMax));
      setBoundsError("");
    }
  }, [discardEdits, currentMin, currentMax]);

  const commitMin = () => {
    if (disabled || !onUpdateProviderPoolMinSize) return;
    const text = minDraft.trim();
    if (!/^\d+$/.test(text) || !Number.isSafeInteger(Number(text)) || Number(text) > currentMax) {
      setBoundsError(t(`最小池须为 0–${currentMax} 的整数。`, `Minimum must be an integer in 0–${currentMax}.`));
      return;
    }
    setBoundsError("");
    if (Number(text) !== currentMin) onUpdateProviderPoolMinSize(providerId, Number(text));
  };

  const commitMax = () => {
    if (disabled) return;
    const text = maxDraft.trim();
    const minFloor = Math.max(1, currentMin);
    if (!/^\d+$/.test(text) || !Number.isSafeInteger(Number(text)) || Number(text) < minFloor) {
      setBoundsError(t(`最大池须 ≥ ${minFloor}。`, `Maximum must be ≥ ${minFloor}.`));
      return;
    }
    setBoundsError("");
    if (Number(text) !== currentMax) onUpdateProviderPoolTargetSize(providerId, Number(text));
  };

  const storageAuthConfigured = cloudStorage
    ? Boolean(refill?.storageAuthConfigured)
    : Boolean(refill?.storagePasswordConfigured || savedLocalSecret);

  const compatibleDrivers = (automationDrivers ?? []).filter((d) =>
    d.providerIds.includes(providerId.trim()),
  );
  const activeDriverId = section.automationDriverId ?? automation?.driverId ?? "";

  const saveLocalPassword = () => {
    if (disabled || !passwordDraft) return;
    if (onUpdateProviderStoragePassword(providerId, passwordDraft) !== false) {
      setSavedLocalSecret(true);
      setPasswordOpen(false);
      setPasswordDraft("");
    }
  };

  return (
    <section
      className="nt-provider-lifecycle__group nt-pool-card"
      aria-label={t("补号与存储", "Refill and storage")}
    >
      <div className="nt-pool-row">
        <label className="u-prefix-field nt-pool-capsule--26 nt-pool-driver-capsule">
          <span className="u-prefix-field__label">{t("号池驱动", "Pool driver")}</span>
          {compatibleDrivers.length > 0 && onUpdateProviderDriverId ? (
            <select
              aria-label={t("号池驱动", "Pool driver")}
              value={activeDriverId}
              disabled={disabled}
              onChange={(event) => onUpdateProviderDriverId(providerId, event.currentTarget.value)}
            >
              <option value="">{t("未配驱动", "None")}</option>
              {compatibleDrivers.map((driver) => (
                <option key={driver.id} value={driver.id}>
                  {driver.id}
                </option>
              ))}
            </select>
          ) : (
            <span className="nt-pool-capsule-val">
              {activeDriverId ||
                (automation?.driverConfigured ? t("驱动就绪", "Ready") : t("未配驱动", "No driver"))}
            </span>
          )}
        </label>

        <div className="nt-pool-minmax">
          <label className="u-prefix-field nt-pool-capsule--26 nt-pool-num-capsule">
            <span className="u-prefix-field__label">{t("最小", "Min")}</span>
            <input
              type="number"
              min={0}
              max={currentMax}
              step={1}
              inputMode="numeric"
              aria-label={t(`${providerLabel} 最小可用池`, `${providerLabel} minimum pool`)}
              value={minDraft}
              disabled={disabled || !onUpdateProviderPoolMinSize}
              onChange={(event) => {
                setMinDraft(event.currentTarget.value);
                setBoundsError("");
              }}
              onBlur={commitMin}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  commitMin();
                } else if (event.key === "Escape") {
                  event.preventDefault();
                  event.stopPropagation();
                  setMinDraft(String(currentMin));
                  setBoundsError("");
                }
              }}
            />
          </label>
          <label className="u-prefix-field nt-pool-capsule--26 nt-pool-num-capsule">
            <span className="u-prefix-field__label">{t("最大", "Max")}</span>
            <input
              type="number"
              min={Math.max(1, currentMin)}
              step={1}
              inputMode="numeric"
              aria-label={t(`${providerLabel} 最大可用池`, `${providerLabel} maximum pool`)}
              value={maxDraft}
              disabled={disabled}
              onChange={(event) => {
                setMaxDraft(event.currentTarget.value);
                setBoundsError("");
              }}
              onBlur={commitMax}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  commitMax();
                } else if (event.key === "Escape") {
                  event.preventDefault();
                  event.stopPropagation();
                  setMaxDraft(String(currentMax));
                  setBoundsError("");
                }
              }}
            />
          </label>
        </div>
      </div>

      {boundsError ? <Notice tone="danger">{boundsError}</Notice> : null}

      <div className="nt-pool-row">
        <span className="nt-pool-row__label">
          <span>{t("自动补号", "Auto refill")}</span>
          <code className="nt-pool-row__meta" title={storageSummary}>
            {storageSummary}
          </code>
        </span>
        <div className="nt-pool-row__actions">
          {onEditStorage ? (
            <button type="button" className="u-row-btn" disabled={disabled} onClick={onEditStorage}>
              {t("存储", "Storage")}
            </button>
          ) : null}
          <button
            type="button"
            className="u-row-btn"
            data-active={storageAuthConfigured ? "true" : undefined}
            aria-label={t(`编辑 ${providerLabel} 存储密码`, `Edit ${providerLabel} storage password`)}
            disabled={disabled}
            onClick={() => {
              if (cloudStorage && onEditStorage) {
                onEditStorage();
              } else {
                setPasswordOpen((current) => !current);
                setPasswordDraft("");
              }
            }}
          >
            {t("密码", "Pass")}
          </button>
          <button
            type="button"
            className="u-row-btn"
            aria-label={t(`${providerLabel} 手动补号`, `Manually refill ${providerLabel}`)}
            disabled={
              disabled ||
              lifecycleActionsLocked ||
              !refill?.userRequestEnabled ||
              refillBusyProviderId === providerId ||
              availableCount >= section.poolTargetSize ||
              Boolean(refill?.outstandingTaskId)
            }
            onClick={() => onRequestProviderRefill(providerId)}
          >
            {refillBusyProviderId === providerId ? t("补号中", "Refilling") : t("补号", "Refill")}
          </button>
          <Switch
            checked={section.autoRefillEnabled}
            aria-label={t(`${providerLabel} 自动补号`, `${providerLabel} auto refill`)}
            disabled={disabled}
            onChange={() => onToggleProviderAutoRefill(providerId, !section.autoRefillEnabled)}
          />
        </div>
      </div>

      {passwordOpen && !cloudStorage ? (
        <div className="u-prefix-field nt-pool-capsule--28 nt-pool-pass-bar">
          <span className="u-prefix-field__label">{t("密码", "Pass")}</span>
          <input
            type="password"
            autoFocus
            autoComplete="new-password"
            aria-label={`${providerLabel} ${t("存储密码", "Storage password")}`}
            placeholder={
              storageAuthConfigured
                ? t("已配置；输入新密码覆盖", "Configured; enter new to replace")
                : t("输入补号包解密密码", "Enter decryption password")
            }
            value={passwordDraft}
            disabled={disabled}
            onChange={(event) => setPasswordDraft(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                saveLocalPassword();
              } else if (event.key === "Escape") {
                event.preventDefault();
                event.stopPropagation();
                setPasswordOpen(false);
                setPasswordDraft("");
              }
            }}
          />
          <button
            type="button"
            aria-label={t(`保存 ${providerLabel} 存储密码`, `Save ${providerLabel} storage password`)}
            disabled={disabled || !passwordDraft}
            onClick={saveLocalPassword}
          >
            {t("保存", "Save")}
          </button>
          <button
            type="button"
            onClick={() => {
              setPasswordOpen(false);
              setPasswordDraft("");
            }}
          >
            {t("取消", "Cancel")}
          </button>
        </div>
      ) : null}

      {(refill?.notificationApi || refill?.inquiryApi) && (
        <div className="nt-pool-endpoints">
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
  );
}
