import { useMemo } from "react";
import { Dialog } from "@neuro/ui";
import {
  OPERATIONS_DEFAULT_REQUEST_FILTERS,
  type OperationsWorkspaceProps,
  type OperationsRequestFilterDraft,
} from "./operations-contracts";
import { OperationsRequestPanels } from "./OperationsRequestPanels";
import { DebugAuditDialog } from "./DebugAuditDialog";
import { NetworkTrafficDialog } from "./NetworkTrafficDialog";
import { OperationsAnomalyPanels } from "./OperationsAnomalyPanels";
import {
  OperationsLoadDialog,
  OperationsServerFilterDialog,
} from "./OperationsToolbarDialogs";
import {
  DEFAULT_OPERATIONS_LIST_VIEW,
  requestRowMetadata,
  selectOperationsRows,
} from "./operationsListView";
import { databaseOperationsAvailability } from "./operationsAvailability";
import "./OperationsWorkspace.css";

export { OPERATIONS_DEFAULT_REQUEST_FILTERS } from "./operations-contracts";
export type {
  OperationsWorkspaceProps,
  OperationsSectionId,
  OperationsPanelState,
  OperationsRequestFilterDraft,
} from "./operations-contracts";

function computeLoadAlertCount(
  readiness: OperationsWorkspaceProps["readiness"],
  pressure: OperationsWorkspaceProps["pressure"],
): number {
  let count = 0;
  const rData = readiness.data;
  if (rData) {
    if (rData.draining) count += 1;
    const deps = rData.dependencies;
    const depList = [
      deps.sqlite,
      deps.postgresql.configured || deps.postgresql.required ? deps.postgresql : null,
      deps.redis.configured || deps.redis.required ? deps.redis : null,
      deps.objectStorage,
    ];
    let unready = 0;
    for (const dep of depList) {
      if (dep && !dep.ready && (dep.configured || dep.required)) {
        unready += 1;
      }
    }
    count += unready > 0 ? unready : !rData.ok ? 1 : 0;
  }
  const openBreakers = (pressure.data?.providers ?? []).filter((p) => p.breakerOpen).length;
  return count + openBreakers;
}

/**
 * Task-based views share the existing telemetry owner. Changing views never
 * applies a filter or performs an incident mutation.
 */
export function OperationsWorkspace({
  t,
  notice,
  editorLocked,
  listView = DEFAULT_OPERATIONS_LIST_VIEW,
  pressure,
  readiness,
  operatorSummary,
  requests,
  requestSummary,
  usageSummary,
  promptCache,
  incidents,
  incidentSummary,
  alertQueue,
  policies,
  remediationQueue,
  remediationRuns,
  remediationEffectiveness,
  hotspots,
  exports,
  exportInventory,
  requestFilters,
  appliedRequestFilters = requestFilters,
  onRequestFiltersChange,
  onApplyRequestFilters,
  requestsTotalCount,
  requestPageLoading,
  onLoadRequestRange,
  incidentBusyId,
  onAcknowledgeIncident,
  onResolveIncident,
}: OperationsWorkspaceProps) {
  const patchFilters = (patch: Partial<OperationsRequestFilterDraft>) => {
    onRequestFiltersChange({ ...requestFilters, ...patch });
  };
  const sortedRequestData = useMemo(
    () =>
      requests.data === null
        ? null
        : selectOperationsRows(
            requests.data,
            { ...listView, sort: listView.sort === "default" ? "newest" : listView.sort },
            requestRowMetadata,
          ),
    [listView, requests.data],
  );

  const activeServerFilters = useMemo(() => {
    const filters = appliedRequestFilters;
    let n = 0;
    if (filters.status.trim()) n += 1;
    if (filters.projectId.trim()) n += 1;
    if (filters.providerAccountId.trim()) n += 1;
    if (filters.endpointKind.trim()) n += 1;
    if (filters.errorCode.trim()) n += 1;
    if (
      filters.limit.trim() &&
      filters.limit.trim() !== OPERATIONS_DEFAULT_REQUEST_FILTERS.limit
    ) {
      n += 1;
    }
    return n;
  }, [appliedRequestFilters]);

  const loadAlertCount = useMemo(
    () => computeLoadAlertCount(readiness, pressure),
    [readiness, pressure],
  );
  const openIncidents = incidentSummary.error ? null : incidentSummary.data?.openIncidents ?? null;
  const dbAvailable = databaseOperationsAvailability(operatorSummary) === "available";
  const inFlightCount =
    pressure.data?.totalRunningRequests ??
    operatorSummary.data?.requestMetrics.requestInFlight ??
    null;

  return (
    <div className="nt-operations">
      {notice}

      <div className="nt-operations-panel">
        <OperationsRequestPanels
          t={t}
          operatorSummary={operatorSummary}
          editorLocked={editorLocked}
          requests={{ ...requests, data: sortedRequestData }}
          requestSummary={requestSummary}
          usageSummary={usageSummary}
          promptCache={promptCache}
          requestFilters={requestFilters}
          onRequestFiltersChange={onRequestFiltersChange}
          onApplyRequestFilters={onApplyRequestFilters}
          requestsTotalCount={requestsTotalCount}
          requestPageLoading={requestPageLoading}
          onLoadRequestRange={onLoadRequestRange}
          listView={listView}
          patchFilters={patchFilters}
          inFlightCount={inFlightCount}
          activeServerFilters={activeServerFilters}
          serverFilterTrigger={
            <OperationsServerFilterDialog
              t={t}
              editorLocked={editorLocked}
              requests={requests}
              requestFilters={requestFilters}
              onRequestFiltersChange={onRequestFiltersChange}
              onApplyRequestFilters={onApplyRequestFilters}
              activeCount={activeServerFilters}
              patchFilters={patchFilters}
            />
          }
          toolbarTrailing={
            <>
              <NetworkTrafficDialog t={t} />
              <DebugAuditDialog t={t} locked={editorLocked} />
              <OperationsLoadDialog
                t={t}
                pressure={pressure}
                readiness={readiness}
                operatorSummary={operatorSummary}
                listView={listView}
                alertCount={loadAlertCount}
              />
              {dbAvailable ? (
                <Dialog
                  className="nt-operations-drawer"
                  title={t("事件记录", "Incident records")}
                  closeLabel={t("关闭", "Close")}
                  trigger={
                    <button
                      type="button"
                      className="u-dot-btn u-dot-btn--bar"
                      data-dot={openIncidents === 0 ? "ok" : undefined}
                      data-alert={openIncidents != null && openIncidents > 0 ? "true" : undefined}
                      aria-label={t("事件记录", "Incident records")}
                    >
                      <span className="u-dot-btn__dot" aria-hidden="true" />
                      <span>
                        {openIncidents == null
                          ? t("事件 —", "Incidents —")
                          : openIncidents > 0
                          ? t(`事件 ${openIncidents}`, `Incidents ${openIncidents}`)
                          : t("事件", "Incidents")}
                      </span>
                    </button>
                  }
                >
                  <OperationsAnomalyPanels
                    t={t}
                    listView={listView}
                    operatorSummary={operatorSummary}
                    incidentSummary={incidentSummary}
                    alertQueue={alertQueue}
                    incidents={incidents}
                    policies={policies}
                    editorLocked={editorLocked}
                    incidentBusyId={incidentBusyId}
                    onAcknowledgeIncident={onAcknowledgeIncident}
                    onResolveIncident={onResolveIncident}
                    remediationEffectiveness={remediationEffectiveness}
                    remediationQueue={remediationQueue}
                    remediationRuns={remediationRuns}
                    hotspots={hotspots}
                    exportInventory={exportInventory}
                    exports={exports}
                  />
                </Dialog>
              ) : null}
            </>
          }
        />
      </div>
    </div>
  );
}
