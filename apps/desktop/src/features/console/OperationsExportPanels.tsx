import { Badge, DataTable, EmptyState, Notice } from "@neuro/ui";
import type { ConsoleSummaryBucket } from "../../api/contracts";
import type { OperationsWorkspaceProps, TranslateFn } from "./operations-contracts";
import {
  PLACEHOLDER,
  formatCount,
  formatTimeShort,
  formatTimestampFull,
  formatText,
  statusTone,
} from "./OperationsPrimitives";

type Props = Pick<
  OperationsWorkspaceProps,
  "t" | "hotspots" | "exportInventory" | "exports"
>;

function HotspotCard({
  title,
  meta,
  buckets,
  t,
}: {
  title: string;
  meta?: string | null;
  buckets: ConsoleSummaryBucket[];
  t: TranslateFn;
}) {
  return (
    <div className="nt-ops-hotspot-card">
      <div className="nt-ops-hotspot-card__head">
        <span>{title}</span>
        {meta ? <strong>{meta}</strong> : null}
      </div>
      {buckets.length === 0 ? (
        <small className="n-muted">{t("暂无热点", "No hotspots")}</small>
      ) : (
        <dl className="nt-ops-hotspot-list">
          {buckets.slice(0, 4).map((bucket) => (
            <div key={bucket.key}>
              <dt title={bucket.key}>{formatText(bucket.key)}</dt>
              <dd>{formatCount(bucket.count)}</dd>
            </div>
          ))}
        </dl>
      )}
    </div>
  );
}

export function OperationsExportPanels({
  t,
  hotspots,
  exportInventory,
  exports,
}: Props) {
  const errors = [hotspots.error, exportInventory.error, exports.error].filter(
    (err): err is string => Boolean(err),
  );

  const hotspotData = hotspots.data;
  const inv = exportInventory.data;
  const exportRows = exports.data ?? [];
  const modelBuckets =
    hotspotData?.byResolvedModel.length
      ? hotspotData.byResolvedModel
      : (hotspotData?.byRequestedModel ?? []);

  return (
    <div className="nt-ops-drawer-tab">
      {errors.map((err, index) => (
        <Notice key={index} tone="warning">
          {err}
        </Notice>
      ))}

      <section
        className="nt-ops-hotspot-grid"
        aria-label={t("限流热点", "Rate-limit hotspots")}
      >
        <HotspotCard
          title={t("按错误码", "By code")}
          meta={
            hotspotData
              ? t(
                  `${formatCount(hotspotData.totalRateLimitedRequests)} 次限流`,
                  `${formatCount(hotspotData.totalRateLimitedRequests)} rate-limited`,
                )
              : null
          }
          buckets={hotspotData?.byCode ?? []}
          t={t}
        />
        <HotspotCard
          title={t("按受影响模型", "By model")}
          buckets={modelBuckets}
          t={t}
        />
        <HotspotCard
          title={t("按受影响项目", "By project")}
          buckets={hotspotData?.byProject ?? []}
          t={t}
        />
        <HotspotCard
          title={t("按路由策略", "By route policy")}
          buckets={hotspotData?.byRoutePolicyId ?? []}
          t={t}
        />
      </section>

      <section
        className="nt-ops-export-strip"
        aria-label={t("导出台账", "Export inventory")}
      >
        <span>
          {t("有效", "Active")} <strong>{formatCount(inv?.activeExports)}</strong>
        </span>
        <span data-tone={inv && inv.expiringWithin24Hours > 0 ? "warn" : undefined}>
          {t("24h内过期", "Expiring in 24h")}{" "}
          <strong>{formatCount(inv?.expiringWithin24Hours)}</strong>
        </span>
        <span>
          {t("已固定", "Pinned")} <strong>{formatCount(inv?.pinnedExports)}</strong>
        </span>
        <span>
          {t("样本与工件数", "Samples / artifacts")}{" "}
          <strong>
            {inv
              ? `${formatCount(inv.totalSampleCount)} / ${formatCount(inv.totalRequestArtifactCount + inv.totalResponseArtifactCount)}`
              : PLACEHOLDER}
          </strong>
        </span>
      </section>

      {exports.loading && exports.data === null ? (
        <Notice>{t("正在读取…", "Loading…")}</Notice>
      ) : exportRows.length === 0 ? (
        <div role="status">
          <EmptyState compact title={t("暂无导出记录", "No exports yet")} />
        </div>
      ) : (
        <div className="nt-operations-table nt-operations-table--exports">
          <DataTable
            label={t("导出记录", "Exports")}
            rows={exportRows.slice(0, 20)}
            getRowKey={(entry) => entry.exportId}
            columns={[
              {
                key: "label",
                header: t("导出标签", "Label"),
                width: "36%",
                rowHeader: true,
                cell: (entry) => (
                  <span
                    className="nt-request-cell-truncate"
                    title={entry.exportId}
                  >
                    {formatText(entry.label ?? entry.exportId)}
                  </span>
                ),
              },
              {
                key: "status",
                header: t("状态", "Status"),
                width: "22%",
                cell: (entry) => (
                  <Badge tone={statusTone(entry.status)}>
                    {formatText(entry.status)}
                  </Badge>
                ),
              },
              {
                key: "samples",
                header: t("样本数", "Samples"),
                width: "18%",
                cell: (entry) => (
                  <span className="nt-request-cell-num">
                    {formatCount(entry.sampleCount)}
                  </span>
                ),
              },
              {
                key: "createdAt",
                header: t("生成时间", "Created at"),
                width: "24%",
                cell: (entry) => (
                  <span
                    className="nt-request-cell-num n-muted"
                    title={formatText(entry.retentionExpiresAt)}
                  >
                    {formatTimeShort(entry.createdAt)}
                  </span>
                ),
              },
            ]}
          />
        </div>
      )}
    </div>
  );
}
