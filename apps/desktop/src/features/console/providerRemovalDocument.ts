import type { ConsoleRouteDocument } from "../../api/contracts";
import { isRecord } from "./routeDocument";

function pruneStringArrayField(record: Record<string, unknown>, key: string, removeSet: ReadonlySet<string>, keepEmpty = false): void {
  if (!Array.isArray(record[key])) return;
  const remaining = record[key].filter((id) => !removeSet.has(String(id)));
  if (keepEmpty || remaining.length > 0) record[key] = remaining;
  else delete record[key];
}

/** Remove one pool atomically, retaining unrelated accounts, routes and files. */
export function removeProviderDocument(document: ConsoleRouteDocument, providerId: string): ConsoleRouteDocument {
  const next = structuredClone(document);
  const provider = next.providers.find((entry) => isRecord(entry) && entry.id === providerId);
  if (!isRecord(provider)) throw new Error(`Provider '${providerId}' was not found.`);
  const ids = new Set([`${providerId}::default`]);
  const providerSet = new Set([providerId]);
  if (Array.isArray(provider.credentials)) {
    for (const credential of provider.credentials) {
      if (isRecord(credential) && typeof credential.id === "string") ids.add(credential.id);
    }
  }
  next.providers = next.providers.filter((entry) => !isRecord(entry) || entry.id !== providerId);
  next.model_routes = next.model_routes.filter((route) => {
    if (!isRecord(route) || !Array.isArray(route.provider_ids)) return true;
    if (isRecord(route.pool)) pruneStringArrayField(route.pool, "disabled_provider_ids", providerSet);
    if (!route.provider_ids.includes(providerId)) return true;
    const remaining = route.provider_ids.filter((id) => id !== providerId);
    route.provider_ids = remaining;
    return remaining.length > 0 || (typeof route.fallback_model === "string" && route.fallback_model.trim() !== "");
  });
  if (Array.isArray(next.account_groups)) {
    for (const group of next.account_groups) {
      if (!isRecord(group)) continue;
      pruneStringArrayField(group, "provider_credential_ids", ids, true);
      pruneStringArrayField(group, "excluded_credential_ids", ids);
      pruneStringArrayField(group, "disabled_credential_ids", ids);
      pruneStringArrayField(group, "provider_ids", providerSet);
      pruneStringArrayField(group, "disabled_provider_ids", providerSet);
      if (isRecord(group.model_rules)) {
        for (const [modelKey, rule] of Object.entries(group.model_rules)) {
          if (!isRecord(rule)) continue;
          pruneStringArrayField(rule, "disabled_provider_ids", providerSet);
          pruneStringArrayField(rule, "disabled_credential_ids", ids);
          if (!Array.isArray(rule.disabled_provider_ids) && !Array.isArray(rule.disabled_credential_ids)) {
            delete group.model_rules[modelKey];
          }
        }
        if (Object.keys(group.model_rules).length === 0) delete group.model_rules;
      }
    }
  }
  return next;
}
