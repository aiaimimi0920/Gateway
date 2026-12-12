import { Button } from "@neuro/ui";
import { Plus } from "lucide-react";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import type {
  AccountsLedgerPilotAccount,
  AccountsLedgerPilotSection,
  AccountsLedgerWorkspaceProps,
} from "./accountsLedgerTypes";
import { ConsoleTitlebarPortal, TitlebarSearchInput } from "./ConsoleTitlebarSlots";
import {
  CredentialDirectoryDialogs,
  type TrafficModalTarget,
} from "./CredentialDirectoryDialogs";
import { CredentialPoolParentRow } from "./CredentialPoolParentRow";
import { usesGeminiImportMethodPicker } from "./geminiProviderMode";
import { PagerA } from "./OperationsPaginationBar";
import {
  PROVIDER_ACCESS_KINDS,
  providerAccessKind,
  type ProviderAccessKind,
} from "./providerAccessKind";
import { classifyAccountPoolState } from "./providerCardMetrics";
import type { providerPoolEntries } from "./providerPoolView";
import "./EntitlementPoolWorkspace.css";
import "./ModelPoolWorkspace.css";
import "./CredentialPoolWorkspace.css";
import "./CredentialPoolDialogs.css";

type Entry = ReturnType<typeof providerPoolEntries>[number];
type StatusFilter = "all" | "available" | "issue" | "disabled";

const PAGE_SIZE = 24;

type Props = {
  entries: Entry[];
  allEntries?: Entry[];
  props: AccountsLedgerWorkspaceProps;
  renderSettings(entry: Entry): ReactNode;
  renderAccount(
    section: AccountsLedgerPilotSection,
    account: AccountsLedgerPilotAccount,
  ): ReactNode;
  onRemove(section: AccountsLedgerPilotSection): void;
  onRequestAccountRemoval?(providerId: string, accountId: string, displayName: string): void;
};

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

function compactAccessKindLabel(
  kind: ProviderAccessKind | "all",
  t: (zh: string, en: string) => string,
): string {
  switch (kind) {
    case "all":
      return t("全部", "All");
    case "oauth":
      return "OAuth";
    case "api":
      return "API";
    case "web":
      return t("特殊", "Special");
    case "custom":
      return t("自定义", "Custom");
  }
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
  const [page, setPage] = useState(1);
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

  useEffect(() => {
    setPage(1);
  }, [statusFilter, kindFilter, query]);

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

  const pageCount = Math.max(1, Math.ceil(visibleEntries.length / PAGE_SIZE));
  const safePage = Math.min(page, pageCount);
  const pagedEntries = useMemo(() => {
    const start = (safePage - 1) * PAGE_SIZE;
    return visibleEntries.slice(start, start + PAGE_SIZE);
  }, [safePage, visibleEntries]);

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

  return (
    <div className="nt-cp-workspace">
      <ConsoleTitlebarPortal
        leading={
          <div
            className="u-segments"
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
              <span className="u-segments__count">{counts.available}</span>
            </button>
            <button
              type="button"
              aria-pressed={statusFilter === "issue"}
              onClick={() => setStatusFilter("issue")}
            >
              <span>{t("异常", "Issues")}</span>
              <span className="u-segments__count">{counts.issue}</span>
            </button>
            <button
              type="button"
              aria-pressed={statusFilter === "disabled"}
              onClick={() => setStatusFilter("disabled")}
            >
              <span>{t("停用", "Disabled")}</span>
              <span className="u-segments__count">{counts.disabled}</span>
            </button>
          </div>
        }
        search={
          <TitlebarSearchInput
            value={query}
            onChange={setQuery}
            ariaLabel={t("搜索凭据", "Search credentials")}
            clearLabel={t("清除搜索", "Clear search")}
            placeholder={t("搜索凭据…", "Search credentials…")}
          />
        }
      />

      <div className="u-stage-bar nt-cp-toolbar">
        <div className="u-stage-bar__left nt-cp-toolbar__left">
          <div
            className="u-segments"
            role="group"
            aria-label={t("接入形式", "Access type")}
          >
            {(["all", ...PROVIDER_ACCESS_KINDS] as const).map((kind) => (
              <button
                key={kind}
                type="button"
                aria-pressed={kindFilter === kind}
                onClick={() => setKindFilter(kind)}
              >
                {compactAccessKindLabel(kind, t)}
              </button>
            ))}
          </div>
        </div>

        <div className="u-stage-bar__right nt-cp-toolbar__right">
          {props.autosaveStatus}
          {pageCount > 1 ? (
            <PagerA currentPage={safePage} pageCount={pageCount} onPageChange={setPage} t={t} />
          ) : null}
          {props.onOpenAddAccount ? (
            <Button
              compact
              aria-label={t("添加账号", "Add account")}
              disabled={editorLocked || props.addAccountDisabled}
              onClick={props.onOpenAddAccount}
            >
              <Plus size={13} aria-hidden="true" />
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
              <Plus size={13} aria-hidden="true" />
              <span>{t("添加服务商", "Add provider")}</span>
            </Button>
          ) : null}
        </div>
      </div>

      {pagedEntries.length > 0 ? (
        <div className="nt-ep-surface">
          <table className="nt-ep-table nt-cp-table" aria-label={t("凭据池列表", "Credential pools")}>
            <colgroup>
              <col style={{ width: "calc((100% - 460px) * 0.45)" }} />
              <col style={{ width: "calc((100% - 460px) * 0.55)" }} />
              <col style={{ width: "76px" }} />
              <col style={{ width: "68px" }} />
              <col style={{ width: "316px" }} />
            </colgroup>
            <thead>
              <tr>
                <th>{t("服务商 / 账号", "Provider / Account")}</th>
                <th>{t("健康与配额", "Health & quota")}</th>
                <th>{t("请求", "Requests")}</th>
                <th>{t("模型", "Models")}</th>
                <th>{t("操作", "Actions")}</th>
              </tr>
            </thead>
            <tbody>
              {pagedEntries.map((entry) => {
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
                const scheduleMins =
                  section.scheduledProbeMinutes ??
                  scheduledAcc?.scheduledProbeIntervalMinutes ??
                  null;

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
                      section.manualAddFamily && !usesGeminiImportMethodPicker(section.manualAddFamily)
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
                    onInspectAccountModels={(acc) =>
                      setTrafficTarget({
                        kind: "account-models",
                        section,
                        account: acc,
                      })
                    }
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
      ) : allEntries.length > 0 && entries.length > 0 ? (
        <div className="nt-ep-surface">
          <div className="nt-ep-empty">
            <span className="n-muted">{t("无匹配项", "No matching items")}</span>
          </div>
        </div>
      ) : null}

      <CredentialDirectoryDialogs
        settingsEntry={settingsEntry}
        onCloseSettings={() => setSettingsId(null)}
        renderSettings={renderSettings}
        trafficTarget={trafficTarget}
        onCloseTraffic={() => setTrafficTarget(null)}
        accountDetailTab={accountDetailTab}
        setAccountDetailTab={setAccountDetailTab}
        renderAccount={renderAccount}
        t={t}
      />
    </div>
  );
}
