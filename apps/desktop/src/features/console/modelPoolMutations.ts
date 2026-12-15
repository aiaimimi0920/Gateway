import type { ConsoleRouteDocument } from "../../api/contracts";
import {
  buildModelFallbackEdges,
  detectModelFallbackCycle,
  normalizeFallbackModel,
} from "./modelFallbackChain";
import { automaticPoolId } from "./modelPoolIdentity";
import {
  declareModelOnProviders,
  findModelRoute,
  highestModelRoutePriority,
  rewriteModelReferences,
} from "./modelRouteDraft";
import { type ModelPoolCard, modelRoutePriority } from "./modelPoolViewModel";
import { isRecord } from "./routeDocument";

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

export function projectRenamedAliases(
  aliases: Readonly<Record<string, string>>,
  previousModel: string | null | undefined,
  nextModel: string,
): Record<string, string> {
  if (!previousModel || previousModel === nextModel) {
    return { ...aliases };
  }
  const projected: Record<string, string> = {};
  for (const [key, target] of Object.entries(aliases)) {
    Object.defineProperty(projected, key, {
      value: target === previousModel ? nextModel : target,
      enumerable: true,
      writable: true,
      configurable: true,
    });
  }
  return projected;
}

export function computeDeselectedPoolProviders(
  document: ConsoleRouteDocument,
  nextModel: string,
  members: readonly string[] | undefined,
  selectedProviderIds: readonly string[],
  baseDisabled: readonly string[] = [],
): string[] {
  const selectedSet = new Set(selectedProviderIds);
  const disabledSet = new Set(baseDisabled.filter((id) => !selectedSet.has(id)));
  const targetNames = new Set([nextModel, ...(members ?? [])]);
  for (const rawProvider of document.providers) {
    if (!isRecord(rawProvider) || typeof rawProvider.id !== "string") continue;
    const pid = rawProvider.id.trim();
    if (!pid || selectedSet.has(pid)) continue;
    const providerModels = Array.isArray(rawProvider.supported_models)
      ? rawProvider.supported_models
      : [];
    const mappedKeys = [
      ...(isRecord(rawProvider.model_map) ? Object.keys(rawProvider.model_map) : []),
      ...(isRecord(rawProvider.model_map_targets) ? Object.keys(rawProvider.model_map_targets) : []),
    ];
    const credModels = Array.isArray(rawProvider.credentials)
      ? rawProvider.credentials.flatMap((c) => {
          if (!isRecord(c)) return [];
          const direct = Array.isArray(c.supported_models) ? c.supported_models : [];
          const sel = isRecord(c.model_selection)
            ? [
                ...(Array.isArray(c.model_selection.manual) ? c.model_selection.manual : []),
                ...(Array.isArray(c.model_selection.fetched) ? c.model_selection.fetched : []),
              ]
            : [];
          return [...direct, ...sel];
        })
      : [];
    const declaresTarget = [...providerModels, ...mappedKeys, ...credModels].some(
      (entry) =>
        typeof entry === "string" &&
        (targetNames.has(entry.trim()) || automaticPoolId(entry.trim()) === nextModel),
    );
    if (declaresTarget) {
      disabledSet.add(pid);
    }
  }
  return [...disabledSet];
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

export function upsertModelDialogToDocument(
  document: ConsoleRouteDocument,
  previousModel: string | null,
  nextModel: string,
  providerIds: readonly string[],
  fallbackModel?: string | null,
  members?: readonly string[],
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
  const disabledProviders = computeDeselectedPoolProviders(
    document,
    nextModel,
    members,
    providerIds,
  );
  const poolPolicy: Record<string, unknown> = {
    ...(disabledProviders.length > 0 ? { disabled_provider_ids: disabledProviders } : {}),
    ...(members?.length ? { members: [...members] } : {}),
  };
  const priority = carriedPriority > 0 ? carriedPriority : highestModelRoutePriority(document) + 1;
  const nextRoute: Record<string, unknown> = {
    ...(carried ?? {}),
    pattern: nextModel,
    provider_ids: [...providerIds],
    pool: poolPolicy,
    priority,
  };
  const normalizedFallback = normalizeFallbackModel(fallbackModel);
  if (normalizedFallback) {
    nextRoute.fallback_model = normalizedFallback;
  } else if (fallbackModel !== undefined) {
    delete nextRoute.fallback_model;
  }
  document.model_routes = [...kept, nextRoute];
  if (providerIds.length > 0 && !members?.length) {
    declareModelOnProviders(document, nextModel, providerIds);
  }
}
