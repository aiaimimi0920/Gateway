import { Button, Dialog, Input } from "@neuro/ui";
import { Plus, Search, X } from "lucide-react";
import { useMemo, useState, type ReactNode } from "react";
import type {
  AccountsLedgerPilotAccount,
  AccountsLedgerPilotSection,
  AccountsLedgerWorkspaceProps,
} from "./accountsLedgerTypes";
import { CredentialPoolParentRow } from "./CredentialPoolParentRow";
import { ModelTrafficSheet } from "./ModelTrafficSheet";
import { ProviderBrandIcon } from "./ProviderBrandIcon";
import {
  PROVIDER_ACCESS_KINDS,
  providerAccessKind,
  providerAccessKindLabel,
  type ProviderAccessKind,
} from "./providerAccessKind";
import { providerCardVisual } from "./providerCardVisual";
import { classifyAccountPoolState } from "./providerCardMetrics";
import type { providerPoolEntries } from "./providerPoolView";
import "./EntitlementPoolWorkspace.css";
import "./ModelPoolWorkspace.css";
import "./CredentialPoolWorkspace.css";
import "./CredentialPoolDialogs.css";

type Entry = ReturnType<typeof providerPoolEntries>[number];
type StatusFilter = "all" | "available" | "issue" | "disabled";

type Props = {
  entries: Entry[];
  allEntries?: Entry[];
  props: AccountsLedgerWorkspaceProps;
  renderSettings(entry: Entry): ReactNode;
  renderAccount(section: AccountsLedgerPilotSection, account: AccountsLedgerPilotAccount): ReactNode;
  onRemove(section: AccountsLedgerPilotSection): void;
  onRequestAccountRemoval?(providerId: string, accountId: string, displayName: string): void;
};

type TrafficModalTarget =
  | { kind: "provider"; section: AccountsLedgerPilotSection; models: readonly string[] }
  | { kind: "account"; section: AccountsLedgerPilotSection; account: AccountsLedgerPilotAccount };

function entryStats(entry: Entry) {
  const total = entry.snapshot.accounts.length;
  const enabledList = entry.snapshot.accounts.filter((a) => a.enabled);
  const cooling = entry.snapshot.poolSegments.rateLimited;
  const invalid = entry.snapshot.poolSegments.invalid;
  const active = enabledList.filter((a) => {
    const st = classifyAccountPoolState(a);
    return st === "available" || st === "unknown";
  }).length;
  const hasIssue = cooling > 0 || invalid > 0;
  const allDisabled = total > 0 && enabledList.length === 0;
  return { total, active, hasIssue, allDisabled };
}

export function CredentialDirectory({
  entries,
  allEntries = entries,
  props,
  renderSettings,
  renderAccount,
  onRemove,
  onRequestAccountRemoval,
}: Props) {
  const { t, editorLocked } = props;
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [kindFilter, setKindFilter] = useState<ProviderAccessKind | "all">("all");
  const [localQuery, setLocalQuery] = useState("");
  const [expandedIds, setExpandedIds] = useState<ReadonlySet<string>>(() => new Set());
  const [settingsId, setSettingsId] = useState<string | null>(null);
  const [trafficTarget, setTrafficTarget] = useState<TrafficModalTarget | null>(null);
  const [accountDetailTab, setAccountDetailTab] = useState<"traffic" | "config">("traffic");

  const query = props.onPoolViewChange ? (props.poolView?.query ?? "") : localQuery;
  const setQuery = (next: string) => {
    if (props.onPoolViewChange) {
      props.onPoolViewChange({ ...(props.poolView ?? { query: "", sort: "default" }), query: next });
    } else {
      setLocalQuery(next);
    }
  };

  const counts = useMemo(() => {
    let available = 0;
    let issue = 0;
    let disabled = 0;
    for (const entry of allEntries) {
      const st = entryStats(entry);
      if (st.active > 0) available += 1;
      if (st.hasIssue) issue += 1;
      if (st.allDisabled) disabled += 1;
    }
    return { available, issue, disabled };
  }, [allEntries]);

  const normalizedQuery = query.trim().toLowerCase();
  const visibleEntries = useMemo(() => {
    return entries.filter((entry) => {
      const st = entryStats(entry);
      if (statusFilter === "available" && st.active === 0) return false;
      if (statusFilter === "issue" && !st.hasIssue) return false;
      if (statusFilter === "disabled" && !st.allDisabled) return false;
      if (kindFilter !== "all" && providerAccessKind(entry.section) !== kindFilter) return false;
      if (!normalizedQuery) return true;
      const haystack = [
        entry.section.providerLabel,
        entry.section.providerId,
        entry.section.hostLabel ?? "",
        ...entry.snapshot.accounts.map((a) => `${a.displayName} ${a.accountId} ${a.statusLabel}`),
      ]
        .join(" ")
        .toLowerCase();
      return haystack.includes(normalizedQuery);
    });
  }, [entries, kindFilter, normalizedQuery, statusFilter]);

  const settingsEntry = allEntries.find((e) => e.section.providerId === settingsId) ?? null;

  const toggleExpand = (providerId: string) => {
    setExpandedIds((current) => {
      const next = new Set(current);
      if (next.has(providerId)) next.delete(providerId);
      else next.add(providerId);
      return next;
    });
  };

  const openAccountTraffic = (
    section: AccountsLedgerPilotSection,
    account: AccountsLedgerPilotAccount,
  ) => {
    if (
      props.onInspectCredential &&
      !account.previewOnly &&
      account.mode === "credential" &&
      props.onInspectCredential(account.providerId, account.accountId)
    ) {
      return;
    }
    setAccountDetailTab("traffic");
    setTrafficTarget({ kind: "account", section, account });
  };

  const trafficVisual = trafficTarget
    ? providerCardVisual({
        providerId: trafficTarget.section.providerId,
        providerLabel: trafficTarget.section.providerLabel,
        providerPreset: trafficTarget.section.providerPreset,
        adapter: trafficTarget.section.adapter,
        protocolProfile: trafficTarget.section.protocolProfile,
      })
    : null;

  const settingsVisual = settingsEntry
    ? providerCardVisual({
        providerId: settingsEntry.section.providerId,
        providerLabel: settingsEntry.section.providerLabel,
        providerPreset: settingsEntry.section.providerPreset,
        adapter: settingsEntry.section.adapter,
        protocolProfile: settingsEntry.section.protocolProfile,
      })
    : null;

  return (
    <div className="nt-cp-workspace">
      <div className="nt-cp-toolbar">
        <div className="nt-cp-toolbar__left">
          <div
            className="nt-ep-view-switch"
            role="group"
            aria-label={t("凭据状态筛选", "Filter by status")}
          >
            <button
              type="button"
              aria-pressed={statusFilter === "all"}
              onClick={() => setStatusFilter("all")}
            >
              <span>{t("全部", "All")}</span>
            </button>
            <button
              type="button"
              aria-pressed={statusFilter === "available"}
              onClick={() => setStatusFilter("available")}
            >
              <span>{t("可用", "Active")}</span>
              <span className="nt-ep-view-switch__count">{counts.available}</span>
            </button>
            <button
              type="button"
              aria-pressed={statusFilter === "issue"}
              onClick={() => setStatusFilter("issue")}
            >
              <span>{t("异常", "Issues")}</span>
              <span className="nt-ep-view-switch__count">{counts.issue}</span>
            </button>
            <button
              type="button"
              aria-pressed={statusFilter === "disabled"}
              onClick={() => setStatusFilter("disabled")}
            >
              <span>{t("停用", "Disabled")}</span>
              <span className="nt-ep-view-switch__count">{counts.disabled}</span>
            </button>
          </div>

          <select
            className="nt-mp-select"
            aria-label={t("接入形式", "Access type")}
            value={kindFilter}
            onChange={(event) =>
              setKindFilter(event.currentTarget.value as ProviderAccessKind | "all")
            }
          >
            <option value="all">{t("全部接入", "All types")}</option>
            {PROVIDER_ACCESS_KINDS.map((kind) => (
              <option key={kind} value={kind}>
                {providerAccessKindLabel(kind, t)}
              </option>
            ))}
          </select>

          <div className="nt-mp-search">
            <Search size={14} aria-hidden="true" />
            <Input
              compact
              type="search"
              aria-label={t("搜索凭据", "Search credentials")}
              placeholder={t("搜索服务商、账号或地址…", "Search providers, accounts, or URLs…")}
              value={query}
              onChange={(event) => setQuery(event.currentTarget.value)}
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

        {(props.autosaveStatus || props.onOpenAddAccount || props.onOpenProviderCatalog) && (
          <div className="nt-cp-toolbar__right">
            {props.autosaveStatus}
            {props.onOpenAddAccount ? (
              <Button
                compact
                aria-label={t("添加账号", "Add account")}
                disabled={editorLocked || props.addAccountDisabled}
                onClick={props.onOpenAddAccount}
              >
                <Plus size={14} aria-hidden="true" />
                <span>{t("添加账号", "Add account")}</span>
              </Button>
            ) : null}
            {props.onOpenProviderCatalog ? (
              <Button
                compact
                variant="primary"
                aria-label={t("添加服务商", "Add provider")}
                disabled={editorLocked}
                onClick={props.onOpenProviderCatalog}
              >
                <Plus size={14} aria-hidden="true" />
                <span>{t("添加服务商", "Add provider")}</span>
              </Button>
            ) : null}
          </div>
        )}
      </div>

      {visibleEntries.length > 0 ? (
        <div className="nt-ep-surface">
          <table className="nt-ep-table" aria-label={t("凭据池列表", "Credential pools")}>
            <colgroup>
              <col style={{ width: "28%" }} />
              <col style={{ width: "42%" }} />
              <col style={{ width: "10%" }} />
              <col style={{ width: "8%" }} />
              <col style={{ width: "12%" }} />
            </colgroup>
            <thead>
              <tr>
                <th>{t("凭据", "Credential")}</th>
                <th>{t("状态", "Status")}</th>
                <th className="nt-ep-col-right">{t("请求数", "Requests")}</th>
                <th className="nt-ep-col-right">{t("模型", "Models")}</th>
                <th className="nt-ep-col-right">{t("操作", "Actions")}</th>
              </tr>
            </thead>
            <tbody>
              {visibleEntries.map((entry) => {
                const { section, snapshot } = entry;
                const expanded =
                  expandedIds.has(section.providerId) ||
                  Boolean(
                    normalizedQuery &&
                      snapshot.accounts.some((a) =>
                        `${a.displayName} ${a.accountId}`.toLowerCase().includes(normalizedQuery),
                      ),
                  );
                const mapCount = props.modelMappingCountByProvider.get(section.providerId) ?? 0;
                const scheduledAcc = snapshot.accounts.find((a) => a.scheduledProbeEnabled);
                const scheduleMins = scheduledAcc?.scheduledProbeIntervalMinutes ?? null;

                return (
                  <CredentialPoolParentRow
                    key={section.providerId}
                    section={section}
                    snapshot={snapshot}
                    expanded={expanded}
                    query={query}
                    editorLocked={editorLocked}
                    mapCount={mapCount}
                    scheduleMinutes={scheduleMins}
                    canRename={Boolean(props.onRenameProvider)}
                    t={t}
                    onToggleExpand={() => toggleExpand(section.providerId)}
                    onRenameProvider={
                      props.onRenameProvider
                        ? (nextLabel) => props.onRenameProvider?.(section.providerId, nextLabel)
                        : undefined
                    }
                    onAddAccount={() =>
                      section.manualAddFamily
                        ? props.onOpenGeminiManualAdd(section.manualAddFamily, section.providerId)
                        : props.onAddExplicit(section.providerId)
                    }
                    onOpenMapping={() => props.onOpenModelMapping(section)}
                    onOpenTest={() => props.onOpenProviderSchedule(section)}
                    onOpenSettings={() => setSettingsId(section.providerId)}
                    onInspectProviderModels={() =>
                      setTrafficTarget({
                        kind: "provider",
                        section,
                        models: snapshot.supportedModels,
                      })
                    }
                    onRemoveProvider={() => onRemove(section)}
                    onToggleProviderDispatch={(checked) => {
                      for (const acc of snapshot.actionableAccounts) {
                        props.onToggleDispatch(acc.providerId, acc.accountId, checked);
                      }
                    }}
                    onInspectAccount={(acc) => openAccountTraffic(section, acc)}
                    onEditAccount={(acc) => props.onEdit(acc.providerId, acc.accountId)}
                    onProbeAccount={(acc) => props.onOpenProbe(acc.providerId, acc)}
                    onDuplicateAccount={(acc) => props.onDuplicate(acc.providerId, acc)}
                    onToggleAccountDispatch={props.onToggleDispatch}
                    onRequestAccountRemoval={(providerId, accountId, displayName) => {
                      if (onRequestAccountRemoval) {
                        onRequestAccountRemoval(providerId, accountId, displayName);
                      } else {
                        props.onRemove(providerId, accountId, displayName);
                      }
                    }}
                  />
                );
              })}
            </tbody>
          </table>
        </div>
      ) : allEntries.length > 0 ? (
        <div className="nt-ep-surface">
          <div className="nt-ep-empty">
            <span className="n-muted">{t("无匹配项", "No matching items")}</span>
          </div>
        </div>
      ) : null}

      <Dialog
        open={Boolean(settingsEntry)}
        onOpenChange={(open) => {
          if (!open) setSettingsId(null);
        }}
        title={t("服务商设置", "Provider settings")}
        closeLabel={t("关闭", "Close")}
        className="nt-credential-settings-dialog"
      >
        {settingsEntry && (
          <>
            {settingsVisual ? (
              <div className="nt-dlg-head-badge" style={{ marginBottom: 8 }}>
                <ProviderBrandIcon
                  size="xs"
                  iconKey={settingsVisual.iconKey}
                  fallback={settingsVisual.iconLabel}
                />
                <strong>{settingsEntry.section.providerLabel}</strong>
              </div>
            ) : null}
            {renderSettings(settingsEntry)}
          </>
        )}
      </Dialog>

      <Dialog
        open={Boolean(trafficTarget)}
        onOpenChange={(open) => {
          if (!open) setTrafficTarget(null);
        }}
        title={
          trafficTarget?.kind === "account"
            ? trafficTarget.account.displayName
            : (trafficTarget?.section.providerLabel ?? t("模型调用", "Model traffic"))
        }
        closeLabel={t("关闭", "Close")}
        className="nt-credential-traffic-dialog"
      >
        {trafficTarget && (
          <div className="nt-stack">
            {trafficVisual ? (
              <div className="nt-dlg-head-badge">
                <ProviderBrandIcon
                  size="xs"
                  iconKey={trafficVisual.iconKey}
                  fallback={trafficVisual.iconLabel}
                />
                <span className="nt-cp-pill">{trafficTarget.section.providerLabel}</span>
              </div>
            ) : null}

            {trafficTarget.kind === "provider" ? (
              <ModelTrafficSheet
                models={trafficTarget.models}
                traffic={trafficTarget.section.modelTraffic}
                providerId={trafficTarget.section.providerId}
                label={trafficTarget.section.providerLabel}
                t={t}
              />
            ) : (
              <>
                <div className="nt-dlg-tabs" role="tablist">
                  <button
                    type="button"
                    role="tab"
                    className="nt-dlg-tab"
                    aria-selected={accountDetailTab === "traffic"}
                    onClick={() => setAccountDetailTab("traffic")}
                  >
                    {t("模型调用", "Model traffic")}
                  </button>
                  <button
                    type="button"
                    role="tab"
                    className="nt-dlg-tab"
                    aria-selected={accountDetailTab === "config"}
                    onClick={() => setAccountDetailTab("config")}
                  >
                    {t("账号配置", "Account settings")}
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
              </>
            )}
          </div>
        )}
      </Dialog>
    </div>
  );
}
