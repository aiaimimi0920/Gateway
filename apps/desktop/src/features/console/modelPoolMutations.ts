import type { ConsoleRouteDocument } from "../../api/contracts";
import {
  buildModelFallbackEdges,
  detectModelFallbackCycle,
  normalizeFallbackModel,
} from "./modelFallbackChain";
import {
  createModelRouteDraftRow,
  declareModelOnProviders,
  findModelRoute,
  highestModelRoutePriority,
  rewriteModelReferences,
  type ModelRouteDraftRow,
} from "./modelRouteDraft";
import { type ModelPoolCard, modelRoutePriority } from "./modelPoolViewModel";
import { isRecord } from "./routeDocument";

export function buildNextPriority(rows: readonly ModelRouteDraftRow[]): number {
  return rows.reduce((highest, row) => Math.max(highest, modelRoutePriority(row.route)), 0) + 1;
}

export function extractDocumentAliases(
  document: ConsoleRouteDocument | null | undefined,
): Record<string, string> {
  if (!document || !isRecord(document.aliases)) {
    return {};
  }
  const aliases: Record<string, string> = {};
  for (const [key, target] of Object.entries(document.aliases)) {
    if (typeof target === "string" && target.trim().length > 0) {
      Object.defineProperty(aliases, key, {
        value: target.trim(),
        enumerable: true,
        writable: true,
        configurable: true,
      });
    }
  }
  return aliases;
}

export function validateFallbackAssignment(
  directory: readonly ModelPoolCard[],
  sourceModel: string,
  fallbackModel: string | null | undefined,
  aliases: Readonly<Record<string, string>>,
  t: (zh: string, en: string) => string,
): string | null {
  const normalized = normalizeFallbackModel(fallbackModel);
  if (!normalized) {
    return null;
  }
  const edges = buildModelFallbackEdges(directory, aliases);
  const cyclePath = detectModelFallbackCycle(edges, sourceModel, normalized, aliases);
  if (!cyclePath) {
    return null;
  }
  const joined = cyclePath.join(" ↪ ");
  return t(
    `无法设置兜底模型：会形成循环回退（${joined}）。`,
    `Cannot set fallback model: creates a fallback cycle (${joined}).`,
  );
}

export function updateExactRouteFallbackRows(
  rows: readonly ModelRouteDraftRow[],
  card: ModelPoolCard | undefined,
  model: string,
  fallbackModel: string | null,
): { rows: ModelRouteDraftRow[]; errorKind: "empty_without_fallback" | null } {
  const normalizedFallback = normalizeFallbackModel(fallbackModel);
  const pinnedRow = rows.find((row) => row.pattern.trim() === model);
  const currentProviders = pinnedRow
    ? Array.isArray(pinnedRow.route.provider_ids)
      ? pinnedRow.route.provider_ids.filter(
          (id): id is string => typeof id === "string" && id.trim().length > 0,
        )
      : []
    : (card?.chain.map((link) => link.providerId) ?? []);

  if (!normalizedFallback && currentProviders.length === 0) {
    return { rows: [...rows], errorKind: "empty_without_fallback" };
  }

  if (pinnedRow) {
    const route: Record<string, unknown> = { ...pinnedRow.route, provider_ids: currentProviders };
    if (normalizedFallback) {
      route.fallback_model = normalizedFallback;
    } else {
      delete route.fallback_model;
    }
    const inherited = card?.defaultProviderIds ?? [];
    const sameAsInherited =
      currentProviders.length === inherited.length &&
      currentProviders.every((id, idx) => id === inherited[idx]);
    if (!normalizedFallback && route.enabled !== false && sameAsInherited && Object.keys(route).every((k) => k === "pattern" || k === "provider_ids" || k === "priority")) {
      return {
        rows: rows.filter((row) => row.id !== pinnedRow.id),
        errorKind: null,
      };
    }
    return {
      rows: rows.map((row) => (row.id === pinnedRow.id ? { ...row, route } : row)),
      errorKind: null,
    };
  }

  if (!normalizedFallback) {
    return { rows: [...rows], errorKind: null };
  }

  return {
    rows: [
      ...rows,
      createModelRouteDraftRow(model, {
        pattern: model,
        provider_ids: currentProviders,
        priority: buildNextPriority(rows),
        fallback_model: normalizedFallback,
      }),
    ],
    errorKind: null,
  };
}

export function upsertModelDialogToDocument(
  document: ConsoleRouteDocument,
  previousModel: string | null,
  nextModel: string,
  providerIds: readonly string[],
  fallbackModel?: string | null,
): void {
  const carried = previousModel ? findModelRoute(document, previousModel) : null;
  const carriedPriority = carried ? modelRoutePriority(carried) : 0;
  if (previousModel && previousModel !== nextModel) {
    rewriteModelReferences(document, previousModel, nextModel);
  }
  const kept = document.model_routes.filter((route) => {
    if (!isRecord(route) || typeof route.pattern !== "string") {
      return true;
    }
    const pattern = route.pattern.trim();
    return pattern !== nextModel && pattern !== previousModel;
  });
  const priority = carriedPriority > 0 ? carriedPriority : highestModelRoutePriority(document) + 1;
  const nextRoute: Record<string, unknown> = {
    ...(carried ?? {}),
    pattern: nextModel,
    provider_ids: [...providerIds],
    priority,
  };
  const normalizedFallback = normalizeFallbackModel(fallbackModel);
  if (normalizedFallback) {
    nextRoute.fallback_model = normalizedFallback;
  } else if (fallbackModel !== undefined) {
    delete nextRoute.fallback_model;
  }
  document.model_routes = [...kept, nextRoute];
  if (providerIds.length > 0) {
    declareModelOnProviders(document, nextModel, providerIds);
  }
}
