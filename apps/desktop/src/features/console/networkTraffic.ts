import { useEffect, useMemo, useState } from "react";
import { z } from "zod";
import { createGatewayApiClient } from "../../api/client";
import { useGatewayHost } from "../../platform/HostProvider";
import { useManagementSession } from "../../session/useManagementSession";

const count = z.number().int().min(0).max(Number.MAX_SAFE_INTEGER);
const counters = z.object({
  requests: count,
  attempts: count,
  failed: count,
  cancelled: count,
  partial: count,
  incomplete: count,
  unmeasured: count,
  responses: count,
  incremental: count,
  automatic: count,
  zstd: count,
  compressionUs: count,
  clientRequestWireBytes: count,
  clientRequestDecodedBytes: count,
  upstreamRequestWireBytes: count,
  upstreamRequestDecodedBytes: count,
  upstreamResponseWireBytes: count,
  clientResponseWireBytes: count,
});
const row = counters.extend({
  bucket: count.max(8_640_000_000_000),
  provider: z.string().max(160),
  model: z.string().max(160),
  transport: z.string().max(24),
  upstreamTransport: z.string().max(24),
});
const summary = z.object({
  hours: count.min(1).max(744),
  bucketSeconds: count.min(1),
  truncated: z.boolean(),
  rows: z.array(row).max(2048),
});

export type Totals = z.infer<typeof counters>;
export type TrafficRow = z.infer<typeof row>;
export type Summary = z.infer<typeof summary>;
export type Dimension = "provider" | "model" | "protocol";
export type Filters = Record<Dimension, string>;
const fields = Object.keys(counters.shape) as (keyof Totals)[];

export function total(rows: TrafficRow[]) {
  const result = {} as Totals;
  for (const k of fields) result[k] = rows.reduce((sum, item) => sum + item[k], 0);
  return result;
}

export function label(row: TrafficRow, key: Dimension) {
  return key === "protocol" ? [row.transport, row.upstreamTransport].join(" → ").toUpperCase() : row[key];
}

export function selectTraffic(rows: TrafficRow[], filters: Filters, group: Dimension | "time") {
  const selected = rows.filter(r => (Object.keys(filters) as Dimension[])
    .every(k => !filters[k] || filters[k] === label(r, k)));
  const groups = new Map<string, TrafficRow[]>();
  for (const item of selected) {
    const name = group === "time" ? String(item.bucket) : label(item, group);
    const entries = groups.get(name);
    if (entries) entries.push(item);
    else groups.set(name, [item]);
  }
  const breakdown = Array.from(groups, ([name, items]) => ({ name, ...total(items) }));
  breakdown.sort((a, b) => group === "time" ? Number(b.name) - Number(a.name)
    : b.upstreamRequestWireBytes - a.upstreamRequestWireBytes || a.name.localeCompare(b.name));
  return { breakdown, sum: total(selected) };
}

export function bytes(n: number) {
  const i = Math.min(5, Math.floor(Math.log(Math.max(n, 1)) / Math.log(1024)));
  return (n / 1024 ** i).toLocaleString(undefined, { maximumFractionDigits: 2 })
    + " " + ["B", "KiB", "MiB", "GiB", "TiB", "PiB"][i];
}

export function percent(numerator: number, denominator: number) {
  return denominator ? (100 * numerator / denominator).toFixed(1) + "%" : "—";
}

export function ratio(row: Totals) {
  return percent(row.upstreamRequestDecodedBytes - row.upstreamRequestWireBytes, row.upstreamRequestDecodedBytes);
}

export function clientRatio(row: Totals) {
  return percent(row.clientRequestDecodedBytes - row.clientRequestWireBytes, row.clientRequestDecodedBytes);
}

// Loaded on demand for the current host and management identity only. No
// background polling, request-list sampling, secret grant or persistent cache.
export function useTraffic(hours: string, revision: number) {
  const host = useGatewayHost();
  const session = useManagementSession();
  const token = session.phase === "authenticated" ? session.managementToken : null;
  // Keep the response keyed to this exact selection without retaining a
  // management token or host adapter in cached component state after logout.
  const viewer = useMemo(() => Symbol(), [host, token]);
  const request = useMemo(() => Symbol(), [viewer, hours, revision]);
  const [reply, setReply] = useState<{ request: typeof request; data?: Summary }>();
  useEffect(() => {
    if (!token) return;
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 20_000);
    let active = true;
    const client = createGatewayApiClient({ host });
    void client.request("/v1/internal/gateway/analysis/traffic?hours=" + hours, summary, {
      managementToken: token, signal: controller.signal,
    }).then(data => {
      if (active) setReply({ request, data });
    }).catch(() => {
      if (active) setReply({ request });
    }).finally(() => clearTimeout(timer));
    return () => {
      active = false;
      controller.abort();
      clearTimeout(timer);
    };
  }, [request, host, token, hours]);
  return { viewer, loading: !!token && reply?.request !== request, data: reply?.request === request ? reply.data : undefined };
}
