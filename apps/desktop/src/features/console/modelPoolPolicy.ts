import type { ConsoleRouteDocument } from "../../api/contracts";
import { automaticPoolId } from "./modelPoolIdentity";
import { createModelRouteDraftRow, rewriteModelReferences, type ModelRouteDraftRow } from "./modelRouteDraft";
import { modelRoutePriority, type ModelPoolCard } from "./modelPoolViewModel";

type PoolEdit = {
  order?: string[];
  enabled?: boolean;
  disabled?: string[];
  fallback?: string | null;
  members?: string[];
  model?: string;
};

/** Consolidate only the edited pool's exact rows. Never rename credential model IDs. */
export function editPoolRows(rows: ModelRouteDraftRow[], card: ModelPoolCard, edit: PoolEdit) {
  const ids = new Set(card.sourceRowIds);
  const sources = rows.filter((row) => ids.has(row.id) || row.pattern.trim() === card.model);
  const carried = sources.find((row) => row.pattern.trim() === card.model) ??
    sources.sort((a, b) => modelRoutePriority(b.route) - modelRoutePriority(a.route))[0];
  const pattern = edit.model ?? card.model;
  const order = edit.order ?? card.chain.map((link) => link.providerId);
  const members = edit.members ?? card.members ?? [];
  const disabled = edit.disabled ?? card.disabledProviderIds ?? [];
  const policy = {
    ...(disabled.length ? { disabled_provider_ids: disabled } : {}),
    ...(members.length ? { members } : {}),
  };
  const fallback = edit.fallback === undefined ? card.fallbackModel : edit.fallback;
  const route: Record<string, unknown> = {
    ...carried?.route,
    pattern,
    priority: carried ? modelRoutePriority(carried.route)
      : Math.min(2147483647, rows.reduce((max, row) => Math.max(max, modelRoutePriority(row.route)), 0) + 1),
    provider_ids: order,
    pool: policy,
  };
  if (edit.enabled ?? card.enabled) delete route.enabled;
  else route.enabled = false;
  if (fallback) route.fallback_model = fallback;
  else delete route.fallback_model;
  const kept = rows.filter((row) => !sources.includes(row));
  return [...kept, carried ? { ...carried, pattern, route } : createModelRouteDraftRow(pattern, route)];
}

export function nativePoolIds(card: ModelPoolCard) {
  return [...new Set([...(card.members ?? []), ...card.chain.flatMap((link) => link.upstreamIds ?? [])])];
}

function upstreamPoolIds(card: ModelPoolCard) {
  return [...new Set(card.chain.flatMap((link) => link.upstreamIds ?? []))];
}

export function renamePool(
  document: ConsoleRouteDocument,
  rows: ModelRouteDraftRow[],
  card: ModelPoolCard,
  model: string,
  edit: PoolEdit = {},
) {
  const upstreamIds = upstreamPoolIds(card);
  const baseMembers = edit.members !== undefined ? edit.members : (card.members ?? []);
  const migratedAutomatic = upstreamIds.filter(
    (raw) => raw === card.model || automaticPoolId(raw) === card.model,
  );
  const members = new Set([...baseMembers, ...migratedAutomatic]);
  if (
    automaticPoolId(model) !== model &&
    (baseMembers.includes(model) || upstreamIds.includes(model))
  ) {
    members.add(model);
  } else {
    members.delete(model);
  }
  document.model_routes = editPoolRows(rows, card, { ...edit, model, members: [...members] })
    .map((row) => ({ ...row.route, pattern: row.pattern }));
  rewriteModelReferences(document, card.model, model, true);
}
