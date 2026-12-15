import type { RouteAccountCatalog, RouteManagedAccount } from "./accountManagementViewModel";
import { normalizeFallbackModel } from "./modelFallbackChain";
import { compilePoolIds } from "./modelPoolIdentity";
import type { ProviderModelMappingEntry } from "./providerModelMappingDocument";
import { isRecord } from "./routeDocument";
import {
  aggregateProviderMetrics,
  type ProviderAggregateMetrics,
  type ProviderMetricsAccountLike,
  type ProviderMetricsResolver,
} from "./providerCardMetrics";

/**
 * A `model_routes` entry as the console holds it while editing: the parsed
 * pattern plus the raw record, so unknown keys survive a rewrite.
 */
export type ModelRouteRowLike = {
  id: string;
  pattern: string;
  route: Record<string, unknown>;
};

/** A `model_routes` entry reduced to the fields the model pool reasons about. */
export type ModelRouteChain = {
  managed?: boolean;
  disabledProviderIds?: string[];
  members?: string[];
  rowId: string;
  pattern: string;
  providerIds: string[];
  priority: number;
  /**
   * `enabled` as the gateway reads it: absent means on. A disabled rule still
   * matches upstream, so the model it names dispatches nowhere.
   */
  enabled: boolean;
  /** Optional target model tried when all direct provider candidates fail. */
  fallbackModel?: string | null;
};

/** One link of a model's provider fallback chain. */
export type ModelPoolProviderLink = {
  upstreamIds?: string[];
  disabled?: boolean;
  providerId: string;
  providerLabel: string;
  accountCount: number;
  enabledAccountCount: number;
  /** Member account ids, so the expanded panel can mount the pool's cards. */
  accountIds: string[];
  /**
   * True when the model's own route lists this provider but no pooled account
   * serves the model through it. Kept visible rather than dropped so a rewrite
   * of the chain never silently deletes an operator's entry.
   */
  detached: boolean;
  metrics: ProviderAggregateMetrics | null;
};

/** One model card: every provider that can serve it, in dispatch order. */
export type ModelPoolCard = {
  sourceRowIds?: string[];
  members?: string[];
  disabledProviderIds?: string[];
  /** The model name doubles as the row id: it is what the route pattern keys on. */
  rowId: string;
  model: string;
  /** Providers in fallback order — index 0 is tried first. */
  chain: ModelPoolProviderLink[];
  accountCount: number;
  enabledAccountCount: number;
  /** True when an exact-pattern route pins this order rather than inheriting it. */
  pinned: boolean;
  /** True when `chain` differs from `defaultProviderIds` (inherited order). */
  customOrder?: boolean;
  /** Inherited provider order when no exact-pattern route overrides this model. */
  defaultProviderIds?: string[];
  /** Optional custom fallback model invoked when all direct channels fail. */
  fallbackModel?: string | null;
  /**
   * False only when the model's own route is explicitly disabled. Inherited
   * chains are always on, matching the gateway's default.
   */
  enabled: boolean;
  /** Patterns of the routes that decided the order, for the card's own tooltip. */
  routedPatterns: string[];
  metrics: ProviderAggregateMetrics | null;
};

function readStringArray(value: unknown): string[] {
  if (!Array.isArray(value)) {
    return [];
  }
  return value
    .filter((entry): entry is string => typeof entry === "string")
    .map((entry) => entry.trim())
    .filter((entry) => entry.length > 0);
}

export function modelRoutePriority(route: Record<string, unknown>): number {
  const priority = route.priority;
  return typeof priority === "number" && Number.isFinite(priority) ? priority : 0;
}

export function modelRouteChainsFromRows(rows: readonly ModelRouteRowLike[]): ModelRouteChain[] {
  return rows.map((row) => ({
    rowId: row.id,
    pattern: row.pattern.trim(),
    providerIds: readStringArray(row.route.provider_ids),
    priority: modelRoutePriority(row.route),
    enabled: row.route.enabled !== false,
    managed: isRecord(row.route.pool),
    disabledProviderIds: isRecord(row.route.pool) ? readStringArray(row.route.pool.disabled_provider_ids) : [],
    members: isRecord(row.route.pool) ? readStringArray(row.route.pool.members) : [],
    fallbackModel: normalizeFallbackModel(row.route.fallback_model),
  }));
}

/**
 * Mirrors `glob_match` in `src/routing/config.rs`: `"*"` matches everything, a
 * trailing `*` is a prefix match, a leading `*` is a suffix match, and anything
 * else is exact. A single inner literal between stars is a substring.
 */
export function modelPatternMatches(pattern: string, model: string): boolean {
  if (pattern === "*") {
    return true;
  }
  if (pattern.startsWith("*") && pattern.endsWith("*") && !pattern.slice(1, -1).includes("*")) {
    return model.includes(pattern.slice(1, -1));
  }
  if (pattern.endsWith("*")) {
    return model.startsWith(pattern.slice(0, -1));
  }
  if (pattern.startsWith("*")) {
    return model.endsWith(pattern.slice(1));
  }
  return pattern === model;
}

type ResolvedChainOrder = {
  providerIds: string[];
  patterns: string[];
  matchedAny: boolean;
  hasEnabledMatch: boolean;
};

/**
 * The dispatch order the gateway would compute for `model`: matching routes
 * sorted by descending priority, then their provider ids concatenated with an
 * order-preserving dedupe. Same algorithm as `resolve` upstream, so the card
 * shows the chain that actually runs.
 */
function resolveChainOrder(sortedChains: readonly ModelRouteChain[], model: string): ResolvedChainOrder {
  const seen = new Set<string>();
  const providerIds: string[] = [];
  const patterns: string[] = [];
  let matchedAny = false;
  let hasEnabledMatch = false;
  for (const chain of sortedChains) {
    if (chain.pattern.length === 0 || !modelPatternMatches(chain.pattern, model)) {
      continue;
    }
    matchedAny = true;
    if (!chain.enabled) {
      patterns.push(chain.pattern);
      continue;
    }
    hasEnabledMatch = true;
    let contributed = false;
    for (const providerId of chain.providerIds) {
      if (seen.has(providerId)) {
        continue;
      }
      seen.add(providerId);
      providerIds.push(providerId);
      contributed = true;
    }
    if (contributed) {
      patterns.push(chain.pattern);
    }
  }
  return { providerIds, patterns, matchedAny, hasEnabledMatch };
}

type ProviderBucket = {
  native: Set<string>;
  providerLabel: string;
  accounts: RouteManagedAccount[];
};

type LinkContext = {
  /** The card's model, which is what the link's usage has to be scoped to. */
  model: string;
  metricsByAccountId: ReadonlyMap<string, ProviderMetricsAccountLike> | undefined;
  resolver: ProviderMetricsResolver | undefined;
};

function buildLink(
  providerId: string,
  bucket: ProviderBucket | undefined,
  context: LinkContext,
): ModelPoolProviderLink {
  const accounts = bucket?.accounts ?? [];
  const accountIds = accounts.map((account) => account.id);
  // One link is one provider account serving one model, which is exactly what
  // the resolver answers. The per-account map is the fallback for callers that
  // have no telemetry snapshot, and it reads `—` for pooled providers because
  // per-credential attribution is suppressed there.
  const resolved = context.resolver
    ? context.resolver.providerAccountModel(providerId, context.model, {
        credentialRefs: accountIds,
      })
    : null;
  const linkMetrics = resolved
    ? [resolved]
    : context.metricsByAccountId
      ? accounts
          .map((account) => context.metricsByAccountId?.get(account.id))
          .filter((metrics): metrics is ProviderMetricsAccountLike => Boolean(metrics))
      : [];
  return {
    providerId,
    providerLabel: bucket?.providerLabel ?? providerId,
    upstreamIds: [...(bucket?.native ?? [])],
    accountCount: accounts.length,
    enabledAccountCount: accounts.filter((account) => account.enabled).length,
    accountIds,
    detached: bucket == null,
    metrics: linkMetrics.length > 0 ? aggregateProviderMetrics(linkMetrics) : null,
  };
}

/**
 * One card per model the pool can serve, each carrying the ordered provider
 * chain. Models come from the accounts and from the exact-pattern routes, so a
 * provider that supports a model is listed whether or not a route mentions it,
 * and a model an operator added by hand is listed before any account backs it.
 * The routes decide the order.
 *
 * `providerOrder` is the `providers` order of the route document. It matters
 * because when no route matches a model the gateway falls back to every provider
 * that declares support, in document order — so that, not an alphabetical
 * guess, is the default chain an operator is looking at.
 */
export function buildModelPoolDirectory(
  catalog: RouteAccountCatalog,
  chains: readonly ModelRouteChain[],
  metricsByAccountId?: ReadonlyMap<string, ProviderMetricsAccountLike>,
  providerOrder: readonly string[] = [],
  resolver?: ProviderMetricsResolver,
  mappings?: ReadonlyMap<string, ProviderModelMappingEntry[]>,
  aliases?: Readonly<Record<string, string>>,
): ModelPoolCard[] {
  const publicId = compilePoolIds(chains, modelPatternMatches, mappings, aliases);
  const wildcard = chains
    .filter((c) => c.pattern.includes("*"))
    .sort((left, right) => right.priority - left.priority);
  const exact = new Map<string, ModelRouteChain[]>();
  const providerRank = new Map(providerOrder.map((providerId, index) => [providerId, index]));
  const compareUnrouted = (
    left: [string, ProviderBucket],
    right: [string, ProviderBucket],
  ): number => {
    const leftRank = providerRank.get(left[0]) ?? Number.MAX_SAFE_INTEGER;
    const rightRank = providerRank.get(right[0]) ?? Number.MAX_SAFE_INTEGER;
    return leftRank === rightRank
      ? left[1].providerLabel.localeCompare(right[1].providerLabel)
      : leftRank - rightRank;
  };
  const modelIndex = new Map<string, Map<string, ProviderBucket>>();
  for (const account of catalog.accounts) {
    // Dedupe per account: a credential may list the same model twice, which
    // would otherwise double count its accounts and its usage.
    const accountModels = new Set<string>();
    for (const rawModel of account.supportedModels) {
      const raw = rawModel.trim();
      const model = publicId(raw);
      if (model.length === 0) {
        continue;
      }
      let byProvider = modelIndex.get(model);
      if (!byProvider) {
        byProvider = new Map<string, ProviderBucket>();
        modelIndex.set(model, byProvider);
      }
      const bucket = byProvider.get(account.providerId);
      if (bucket) {
        if (!accountModels.has(model)) bucket.accounts.push(account);
        bucket.native.add(raw);
      } else {
        byProvider.set(account.providerId, {
          providerLabel: account.providerLabel,
          native: new Set([raw]),
          accounts: [account],
        });
      }
      accountModels.add(model);
    }
  }

  // A route naming one exact model is itself a declaration that the model
  // exists, so it earns a card even before an account backs it — that is how a
  // freshly added model shows up instead of vanishing until a credential lists
  // it. Wildcard patterns are skipped: they name a family, not a model.
  for (const chain of chains) {
    if (chain.pattern.length === 0 || chain.pattern.includes("*")) {
      continue;
    }
    const id = publicId(chain.pattern);
    if (!modelIndex.has(id)) modelIndex.set(id, new Map());
    const rows = exact.get(id) ?? [];
    rows.push(chain);
    exact.set(id, rows);
  }

  return [...modelIndex.entries()]
    .map(([model, byProvider]) => {
      const pinned = (r: ModelRouteChain) => Number(r.managed === true && r.pattern === model);
      const rows = (exact.get(model) ?? []).sort((a, b) => pinned(b) - pinned(a) || b.priority - a.priority);
      const wildcardOrder = resolveChainOrder(wildcard, model);
      const pinnedChain = rows[0];
      const disabled = new Set(rows.flatMap((r) => r.disabledProviderIds ?? []));
      const managed = rows.some((r) => r.managed || r.pattern !== model)
        || [...byProvider.values()].some((bucket) => [...bucket.native].some((raw) => raw !== model));
      const fallbackOnly = Boolean(pinnedChain?.fallbackModel && !pinnedChain.providerIds.length);
      const allRowsDisabled = rows.length > 0 && rows.every((r) => !r.enabled);
      const explicitSourceRows = allRowsDisabled ? rows : rows.filter((r) => r.enabled);
      const explicit = new Set(
        fallbackOnly ? [] : explicitSourceRows.flatMap((r) => r.providerIds),
      );
      const linkContext: LinkContext = { model, metricsByAccountId, resolver };

      const inheritedSet = new Set<string>();
      const defaultProviderIds: string[] = [];
      for (const providerId of wildcardOrder.providerIds) {
        if (byProvider.has(providerId) && !inheritedSet.has(providerId)) {
          inheritedSet.add(providerId);
          defaultProviderIds.push(providerId);
        }
      }
      if (!wildcardOrder.matchedAny) {
        const unroutedInherited = [...byProvider.entries()]
          .filter(([providerId]) => !inheritedSet.has(providerId))
          .sort(compareUnrouted);
        for (const [providerId] of unroutedInherited) {
          inheritedSet.add(providerId);
          defaultProviderIds.push(providerId);
        }
      }

      // Never silently enable an omitted member of an existing allow-list.
      const placed = new Set(explicit);
      const inherited =
        pinnedChain && managed
          ? [...byProvider.entries()].sort(compareUnrouted).map(([id]) => id)
          : defaultProviderIds;
      if (!pinnedChain || explicit.size > 0) {
        for (const id of inherited) {
          if (pinnedChain && !managed && !explicit.has(id)) disabled.add(id);
          placed.add(id);
        }
      }
      const chainLinks = [...placed].map((id) => {
        const link = buildLink(id, byProvider.get(id), linkContext);
        if (disabled.has(id)) {
          link.disabled = true;
          link.enabledAccountCount = 0;
        }
        return link;
      });

      const activeBuckets = chainLinks
        .map((link) => byProvider.get(link.providerId))
        .filter((bucket): bucket is ProviderBucket => bucket != null);
      const accounts = activeBuckets.flatMap((bucket) => bucket.accounts);
      const customOrder =
        pinnedChain != null &&
        (chainLinks.length !== defaultProviderIds.length ||
          chainLinks.some((link, index) => link.providerId !== defaultProviderIds[index]));
      // The card totals the chain it renders. Each link is already one provider
      // account's traffic for this model, so the links add up without the
      // double counting that summing account cards would introduce — and a
      // detached link still contributes, because a route pinning a provider for
      // this model means upstream may have served it there.
      const cardMetrics = resolver
        ? chainLinks
            .map((link) => link.metrics)
            .filter((metrics): metrics is ProviderAggregateMetrics => metrics !== null)
            .map(
              (metrics): ProviderMetricsAccountLike => ({
                concurrencyUsed: metrics.concurrency?.used ?? null,
                concurrencyTotal: metrics.concurrency?.total ?? null,
                requestCount: metrics.requests,
                upstreamCost: metrics.upstreamCost,
                userCost: metrics.platformRevenue,
                successWindows: metrics.successWindows,
              }),
            )
        : metricsByAccountId
          ? accounts
              .map((account) => metricsByAccountId.get(account.id))
              .filter((metrics): metrics is ProviderMetricsAccountLike => Boolean(metrics))
          : [];
      return {
        rowId: model,
        model,
        chain: chainLinks,
        accountCount: accounts.length,
        enabledAccountCount: chainLinks.reduce((sum, link) => sum + link.enabledAccountCount, 0),
        sourceRowIds: rows.map((r) => r.rowId),
        disabledProviderIds: [...disabled],
        members: rows.flatMap((r) => r.members ?? []),
        pinned: pinnedChain != null,
        customOrder,
        defaultProviderIds,
        fallbackModel: rows.find((r) => r.fallbackModel)?.fallbackModel ?? null,
        enabled:
          rows.length > 0
            ? managed
              ? rows.every((r) => r.enabled)
              : pinnedChain?.enabled ?? true
            : !wildcardOrder.matchedAny || wildcardOrder.hasEnabledMatch,
        routedPatterns: [...rows.map((r) => r.pattern), ...wildcardOrder.patterns],
        metrics: cardMetrics.length > 0 ? aggregateProviderMetrics(cardMetrics) : null,
      };
    })
    .sort((left, right) => left.model.localeCompare(right.model));
}

/**
 * The chain with `providerId` moved one slot toward the front or the back.
 * Returns the input array when the move would fall off either end, so callers
 * can skip a no-op write.
 */
export function moveChainProvider(
  providerIds: readonly string[],
  providerId: string,
  direction: "up" | "down",
): string[] {
  const index = providerIds.indexOf(providerId);
  if (index < 0) {
    return [...providerIds];
  }
  const target = direction === "up" ? index - 1 : index + 1;
  if (target < 0 || target >= providerIds.length) {
    return [...providerIds];
  }
  const next = [...providerIds];
  next[index] = next[target];
  next[target] = providerId;
  return next;
}
