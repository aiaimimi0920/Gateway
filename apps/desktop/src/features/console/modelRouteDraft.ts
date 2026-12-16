import type { ConsoleRouteDocument } from "../../api/contracts";
import { isRecord } from "./routeDocument";
import { modelRoutePriority } from "./modelPoolViewModel";


export type ModelRouteDraftRow = {
  id: string;
  pattern: string;
  route: Record<string, unknown>;
};


export function createModelRouteDraftRow(
  pattern = "",
  route: Record<string, unknown> = {},
): ModelRouteDraftRow {
  return {
    id: `route-${Math.random().toString(36).slice(2, 10)}`,
    pattern,
    route,
  };
}

export function modelRouteDraftRowsFromDocument(document: ConsoleRouteDocument): ModelRouteDraftRow[] {
  return document.model_routes.map((route) => {
    if (isRecord(route)) {
      return createModelRouteDraftRow(
        typeof route.pattern === "string" ? route.pattern : "",
        route,
      );
    }
    return createModelRouteDraftRow();
  });
}

/**
 * Rewrites — or drops, when `nextModel` is null — one model everywhere the
 * document names it outside `model_routes`: provider and credential
 * `supported_models` lists, each provider's `model_map`, and the alias table.
 * Without this a deleted model would keep its card, because the pool also
 * derives cards from what the accounts declare.
 */
export function rewriteModelReferences(
  document: ConsoleRouteDocument,
  model: string,
  nextModel: string | null,
  preserveNativeIds = false,
): void {
  for (const group of Array.isArray(document.account_groups) ? document.account_groups : []) {
    if (!isRecord(group)) continue;
    if (Array.isArray(group.disabled_models)) {
      group.disabled_models = [...new Set(group.disabled_models.flatMap((id) =>
        id !== model ? [id] : nextModel ? [nextModel] : [],
      ))];
    }
    // The source is the caller's model name, not a reference to the renamed pool.
    const mappings = group.pre_model_mappings;
    if (isRecord(mappings)) {
      for (const [source, target] of Object.entries(mappings)) {
        if (typeof target !== "string" || target.trim() !== model) continue;
        if (!nextModel || source === nextModel) delete mappings[source];
        else mappings[source] = nextModel;
      }
    }
    const rules = group.model_rules;
    if (!isRecord(rules) || !Object.hasOwn(rules, model)) continue;
    const previous = rules[model];
    delete rules[model];
    if (!nextModel || !isRecord(previous)) continue;
    const target = Object.hasOwn(rules, nextModel) ? rules[nextModel] : null;
    const merged = { ...previous, ...(isRecord(target) ? target : {}) };
    for (const field of ["disabled_provider_ids", "disabled_credential_ids"]) {
      if (Array.isArray(previous[field]) && isRecord(target) && Array.isArray(target[field])) {
        merged[field] = [...new Set([...previous[field], ...target[field]])];
      }
    }
    Object.defineProperty(rules, nextModel, {
      value: merged, enumerable: true, writable: true, configurable: true,
    });
  }
  const rewriteSupportedModels = (owner: Record<string, unknown>) => {
    if (preserveNativeIds) return;
    if (!nextModel && isRecord(owner.model_selection)) {
      const selection = owner.model_selection;
      for (const field of ["manual", "fetched"]) {
        if (Array.isArray(selection[field])) {
          selection[field] = selection[field].filter((id) => id !== model);
        }
      }
    }
    const list = owner.supported_models;
    if (!Array.isArray(list)) {
      return;
    }
    const next: string[] = [];
    for (const entry of list) {
      if (typeof entry !== "string") {
        continue;
      }
      if (entry.trim() !== model) {
        next.push(entry);
        continue;
      }
      if (nextModel) {
        next.push(nextModel);
      }
    }
    if (next.length > 0) {
      owner.supported_models = [...new Set(next)];
    } else {
      // An empty list would mean "serves nothing"; an absent one inherits.
      delete owner.supported_models;
    }
  };
  for (const provider of document.providers) {
    if (!isRecord(provider)) {
      continue;
    }
    rewriteSupportedModels(provider);
    for (const field of ["model_map", "model_map_targets"]) {
      const modelMap = provider[field];
      if (isRecord(modelMap) && Object.prototype.hasOwnProperty.call(modelMap, model)) {
        const mapped = modelMap[model];
        delete modelMap[model];
        if (nextModel) {
          // Model IDs are data keys, including names such as __proto__.
          Object.defineProperty(modelMap, nextModel, {
            value: mapped, enumerable: true, writable: true, configurable: true,
          });
        }
        if (Object.keys(modelMap).length === 0) delete provider[field];
      }
    }
    if (Array.isArray(provider.credentials)) {
      for (const credential of provider.credentials) {
        if (isRecord(credential)) {
          rewriteSupportedModels(credential);
        }
      }
    }
  }
  for (const [alias, target] of Object.entries(document.aliases)) {
    if (typeof target !== "string" || target.trim() !== model) {
      continue;
    }
    if (nextModel) {
      document.aliases[alias] = nextModel;
    } else {
      delete document.aliases[alias];
    }
  }
  document.model_routes = document.model_routes.flatMap((route) => {
    if (
      !isRecord(route) ||
      typeof route.fallback_model !== "string" ||
      route.fallback_model.trim() !== model
    ) {
      return [route];
    }
    const updated: Record<string, unknown> = { ...route };
    const ownPattern = typeof updated.pattern === "string" ? updated.pattern.trim() : "";
    if (nextModel && nextModel !== ownPattern) {
      updated.fallback_model = nextModel;
      return [updated];
    }
    delete updated.fallback_model;
    const providerIds = Array.isArray(updated.provider_ids)
      ? updated.provider_ids.filter(
          (entry): entry is string => typeof entry === "string" && entry.trim().length > 0,
        )
      : [];
    return providerIds.length === 0 ? [] : [updated];
  });
}

/** Extend explicit selections without narrowing unrestricted providers or accounts. */
export function declareModelOnProviders(
  document: ConsoleRouteDocument,
  model: string,
  providerIds: readonly string[],
): void {
  const wanted = new Set(providerIds);
  const includes = (list: unknown[]) =>
    list.some((entry) => typeof entry === "string" && entry.trim() === model);
  const extend = (owner: Record<string, unknown>, list: unknown[]) => {
    if (!includes(list)) owner.supported_models = [...list, model];
  };
  for (const provider of document.providers) {
    if (!isRecord(provider)) {
      continue;
    }
    const providerId = typeof provider.id === "string" ? provider.id.trim() : "";
    if (!wanted.has(providerId)) {
      continue;
    }
    // Mapped routes check the upstream ID, never the public name on each account.
    if ([provider.model_map, provider.model_map_targets].some(map => isRecord(map) && Object.hasOwn(map, model))) continue;
    const list = provider.supported_models;
    if (Array.isArray(list) && list.length) extend(provider, list);
    if (!Array.isArray(provider.credentials)) continue;
    for (const credential of provider.credentials) {
      if (!isRecord(credential)) continue;
      const { model_selection: selection, supported_models: supported, discovery } = credential;
      if (isRecord(selection)) {
        const manual = Array.isArray(selection.manual) ? selection.manual : [];
        const fetched = Array.isArray(selection.fetched) ? selection.fetched : [];
        if (includes(manual) || includes(fetched)) continue;
        selection.manual = [...manual, model];
        if (Array.isArray(supported)) extend(credential, supported);
      } else if (Array.isArray(supported) && supported.length) {
        extend(credential, supported);
      } else if (isRecord(discovery) && Array.isArray(discovery.models)) {
        credential.model_selection = {
          fetched: [...discovery.models],
          manual: includes(discovery.models) ? [] : [model],
        };
      }
    }
  }
}

/** The exact-pattern route that pins one model's provider chain, if any. */
export function findModelRoute(document: ConsoleRouteDocument, model: string): Record<string, unknown> | null {
  for (const route of document.model_routes) {
    if (isRecord(route) && typeof route.pattern === "string" && route.pattern.trim() === model) {
      return route;
    }
  }
  return null;
}

export function highestModelRoutePriority(document: ConsoleRouteDocument): number {
  return document.model_routes.reduce<number>(
    (highest, route) => (isRecord(route) ? Math.max(highest, modelRoutePriority(route)) : highest),
    0,
  );
}
