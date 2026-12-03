import type { ConsoleRouteDocument } from "../../api/contracts";
import type { RouteAccountGroup } from "./routeAccountCatalog";
import { isRecord } from "./routeDocument";

function collectProviderAccountIds(document: ConsoleRouteDocument): {
  ordered: string[];
  byProvider: Map<string, string[]>;
} {
  const ordered: string[] = [];
  const byProvider = new Map<string, string[]>();
  for (const provider of document.providers) {
    if (!isRecord(provider) || typeof provider.id !== "string" || !provider.id.trim()) continue;
    const providerId = provider.id.trim();
    const credentials = Array.isArray(provider.credentials) ? provider.credentials.filter(isRecord) : [];
    const ids = credentials.length
      ? credentials.map((credential, index) =>
          typeof credential.id === "string" && credential.id.trim()
            ? credential.id.trim()
            : `${providerId}-cred-${index}`,
        )
      : provider.explicit_credentials_only === true
        ? []
        : [`${providerId}::default`];
    ordered.push(...ids);
    const existing = byProvider.get(providerId) ?? [];
    existing.push(...ids);
    byProvider.set(providerId, existing);
  }
  return { ordered, byProvider };
}

function expandGroupCredentialIds(
  group: RouteAccountGroup,
  byProvider: ReadonlyMap<string, string[]>,
  includeExplicitCredentials: boolean,
): string[] {
  const excluded = new Set(group.excludedCredentialIds ?? []);
  const seen = new Set<string>();
  const result: string[] = [];
  if (includeExplicitCredentials) {
    for (const id of group.providerCredentialIds) {
      if (id && !seen.has(id)) {
        seen.add(id);
        result.push(id);
      }
    }
  }
  for (const providerId of group.providerIds ?? []) {
    for (const accountId of byProvider.get(providerId) ?? []) {
      if (!excluded.has(accountId) && !seen.has(accountId)) {
        seen.add(accountId);
        result.push(accountId);
      }
    }
  }
  return result;
}

/** Derive the same whole-pool and fallback membership as the server without modifying a saved revision. */
export function withDefaultAccountGroup(
  document: ConsoleRouteDocument,
  groups: RouteAccountGroup[],
): RouteAccountGroup[] {
  const { ordered, byProvider } = collectProviderAccountIds(document);
  const assigned = new Set<string>();
  const expandedGroups = groups.map((group) => {
    if (group.id === "default") return group;
    const expandedIds = expandGroupCredentialIds(group, byProvider, true);
    for (const id of expandedIds) assigned.add(id);
    return { ...group, providerCredentialIds: expandedIds };
  });

  const existing = expandedGroups.find((group) => group.id === "default");
  const defaultExcluded = new Set(existing?.excludedCredentialIds ?? []);
  const members = new Set<string>();
  for (const id of ordered) {
    if (!assigned.has(id) && !defaultExcluded.has(id)) {
      members.add(id);
    }
  }
  if (existing) {
    for (const id of expandGroupCredentialIds(existing, byProvider, false)) {
      members.add(id);
    }
  }
  const fallback: RouteAccountGroup = {
    id: "default",
    name: "default",
    description: null,
    billingMultiplier: 1,
    enabled: true,
    notes: null,
    providerIds: [],
    excludedCredentialIds: [],
    disabledProviderIds: [],
    disabledCredentialIds: [],
    disabledModels: [],
    modelRules: {},
    preModelMappingEnabled: false,
    preModelMappings: {},
    ...existing,
    providerCredentialIds: [...members],
  };
  return existing
    ? expandedGroups.map((group) => (group.id === "default" ? fallback : group))
    : [...expandedGroups, fallback];
}
