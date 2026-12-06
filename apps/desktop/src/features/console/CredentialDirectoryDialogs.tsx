import { Dialog } from "@neuro/ui";
import { useEffect, useState, type ReactNode } from "react";
import type {
  AccountsLedgerPilotAccount,
  AccountsLedgerPilotSection,
  TranslateFn,
} from "./accountsLedgerTypes";
import { ModelTrafficSheet } from "./ModelTrafficSheet";
import {
  ProviderSettingsTabContext,
  type ProviderSettingsTab,
} from "./ProviderSiteHealthSettings";
import type { providerPoolEntries } from "./providerPoolView";

type Entry = ReturnType<typeof providerPoolEntries>[number];

export type TrafficModalTarget =
  | { kind: "provider"; section: AccountsLedgerPilotSection; models: readonly string[] }
  | { kind: "account-models"; section: AccountsLedgerPilotSection; account: AccountsLedgerPilotAccount }
  | { kind: "account"; section: AccountsLedgerPilotSection; account: AccountsLedgerPilotAccount };

export function CredentialDirectoryDialogs({
  settingsEntry,
  onCloseSettings,
  renderSettings,
  trafficTarget,
  onCloseTraffic,
  accountDetailTab,
  setAccountDetailTab,
  renderAccount,
  t,
}: {
  settingsEntry: Entry | null;
  onCloseSettings(): void;
  renderSettings(entry: Entry): ReactNode;
  trafficTarget: TrafficModalTarget | null;
  onCloseTraffic(): void;
  accountDetailTab: "traffic" | "config";
  setAccountDetailTab(next: "traffic" | "config"): void;
  renderAccount(
    section: AccountsLedgerPilotSection,
    account: AccountsLedgerPilotAccount,
  ): ReactNode;
  t: TranslateFn;
}) {
  const [settingsTab, setSettingsTab] = useState<ProviderSettingsTab>("pool");

  useEffect(() => {
    setSettingsTab("pool");
  }, [settingsEntry?.section.providerId]);

  return (
    <>
      <Dialog
        open={Boolean(settingsEntry)}
        onOpenChange={(open) => {
          if (!open) {
            setSettingsTab("pool");
            onCloseSettings();
          }
        }}
        title={t("服务商设置", "Provider settings")}
        closeLabel={t("关闭", "Close")}
        className="nt-credential-settings-dialog u-modal--480"
      >
        {settingsEntry && (
          <ProviderSettingsTabContext.Provider value={settingsTab}>
            <div
              className="u-modal-head-right u-segments"
              role="tablist"
              aria-label={t("服务商设置页签", "Provider settings tabs")}
            >
              <button
                type="button"
                role="tab"
                aria-selected={settingsTab === "pool"}
                onClick={() => setSettingsTab("pool")}
              >
                {t("连接与号池", "Connection & pool")}
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={settingsTab === "health"}
                onClick={() => setSettingsTab("health")}
              >
                {t("站点健康", "Site health")}
              </button>
            </div>
            {renderSettings(settingsEntry)}
          </ProviderSettingsTabContext.Provider>
        )}
      </Dialog>

      <Dialog
        open={Boolean(trafficTarget)}
        onOpenChange={(open) => {
          if (!open) onCloseTraffic();
        }}
        title={
          trafficTarget?.kind === "account"
            ? trafficTarget.account.displayName
            : t("模型调用", "Model traffic")
        }
        closeLabel={t("关闭", "Close")}
        className={`nt-credential-traffic-dialog ${
          trafficTarget?.kind === "account" ? "u-modal--420" : "u-modal--480"
        }`}
      >
        {trafficTarget &&
          (trafficTarget.kind === "provider" ? (
            <ModelTrafficSheet
              models={trafficTarget.models}
              traffic={trafficTarget.section.modelTraffic}
              providerId={trafficTarget.section.providerId}
              label={trafficTarget.section.providerLabel}
              inHeaderRight
              t={t}
            />
          ) : trafficTarget.kind === "account-models" ? (
            <ModelTrafficSheet
              models={trafficTarget.account.supportedModels ?? []}
              traffic={trafficTarget.account.modelTraffic}
              providerId={trafficTarget.account.providerId}
              label={trafficTarget.account.displayName}
              inHeaderRight
              t={t}
            />
          ) : (
            <div className="nt-stack">
              <div className="u-modal-head-right u-segments" role="tablist">
                <button
                  type="button"
                  role="tab"
                  aria-selected={accountDetailTab === "config"}
                  aria-label={t("账号配置", "Account settings")}
                  onClick={() => setAccountDetailTab("config")}
                >
                  {t("配置", "Config")}
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={accountDetailTab === "traffic"}
                  aria-label={t("模型调用", "Model traffic")}
                  onClick={() => setAccountDetailTab("traffic")}
                >
                  {t("调用", "Traffic")}
                </button>
              </div>
              {accountDetailTab === "traffic" ? (
                <ModelTrafficSheet
                  models={trafficTarget.account.supportedModels ?? []}
                  traffic={trafficTarget.account.modelTraffic}
                  providerId={trafficTarget.account.providerId}
                  label={trafficTarget.account.displayName}
                  t={t}
                />
              ) : (
                <div className="nt-credential-account-settings">
                  {renderAccount(trafficTarget.section, trafficTarget.account)}
                </div>
              )}
            </div>
          ))}
      </Dialog>
    </>
  );
}
