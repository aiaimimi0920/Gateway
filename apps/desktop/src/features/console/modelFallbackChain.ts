/**
 * Cycle-safe directed graph helpers for custom per-model fallback chains
 * (`model_routes[*].fallback_model`). Prevents self-loops (`A -> A`) and
 * multi-hop cycles (`A -> B -> ... -> A`), including chains bridged via aliases.
 */

export type FallbackGraphNodeLike = {
  model: string;
  enabled: boolean;
  fallbackModel?: string | null;
  enabledAccountCount?: number;
  accountCount?: number;
};

export type FallbackModelOption = {
  model: string;
  enabled: boolean;
  activeAccountCount: number;
  totalAccountCount: number;
  /** Non-null when selecting this target for `sourceModel` would close a cycle. */
  cyclePath: string[] | null;
};

const MAX_ALIAS_RESOLUTION_HOPS = 16;

export function normalizeFallbackModel(value: unknown): string | null {
  if (typeof value !== "string") {
    return null;
  }
  const trimmed = value.trim();
  if (trimmed.length === 0 || trimmed.includes("*")) {
    return null;
  }
  return trimmed;
}

export function resolveModelAliasTarget(
  model: string,
  aliases?: Readonly<Record<string, string>>,
): string {
  const start = model.trim();
  if (!aliases || start.length === 0) {
    return start;
  }
  let current = start;
  const visited = new Set<string>([current]);
  for (let hop = 0; hop < MAX_ALIAS_RESOLUTION_HOPS; hop += 1) {
    const rawTarget = Object.prototype.hasOwnProperty.call(aliases, current)
      ? aliases[current]
      : undefined;
    const next = typeof rawTarget === "string" ? rawTarget.trim() : "";
    if (!next || visited.has(next)) {
      break;
    }
    visited.add(next);
    current = next;
  }
  return current;
}

export function buildModelFallbackEdges(
  items: readonly { model: string; fallbackModel?: string | null }[],
  aliases?: Readonly<Record<string, string>>,
): Map<string, string> {
  const edges = new Map<string, string>();
  for (const item of items) {
    const model = item.model.trim();
    const fallback = normalizeFallbackModel(item.fallbackModel);
    if (!model || !fallback) {
      continue;
    }
    edges.set(model, fallback);
    const canonical = resolveModelAliasTarget(model, aliases);
    if (canonical && !edges.has(canonical)) {
      edges.set(canonical, fallback);
    }
  }
  return edges;
}

/**
 * Returns the closed cycle path (e.g. `["gpt-5.4", "gpt-6.1-sol", "gpt-5.4"]`)
 * if assigning `sourceModel -> candidateTarget` creates a self-loop or cycle;
 * returns `null` when the assignment is acyclic.
 */
export function detectModelFallbackCycle(
  edges: ReadonlyMap<string, string>,
  sourceModel: string,
  candidateTarget: string,
  aliases?: Readonly<Record<string, string>>,
): string[] | null {
  const source = sourceModel.trim();
  const target = candidateTarget.trim();
  if (!target) {
    return null;
  }
  const sourceCanonical = source ? resolveModelAliasTarget(source, aliases) : "";
  const targetCanonical = resolveModelAliasTarget(target, aliases);
  if (source && (target === source || targetCanonical === sourceCanonical)) {
    return [source, target];
  }

  const path = source ? [source, target] : [target];
  const visited = new Set<string>(
    source ? [sourceCanonical, targetCanonical] : [targetCanonical],
  );
  let cursor = target;
  let cursorCanonical = targetCanonical;

  while (cursor) {
    const nextRaw = edges.get(cursor) ?? edges.get(cursorCanonical);
    if (!nextRaw) {
      return null;
    }
    const next = nextRaw.trim();
    if (!next) {
      return null;
    }
    const nextCanonical = resolveModelAliasTarget(next, aliases);
    path.push(next);
    if (
      (source && (next === source || nextCanonical === sourceCanonical)) ||
      visited.has(nextCanonical)
    ) {
      return path;
    }
    visited.add(nextCanonical);
    cursor = next;
    cursorCanonical = nextCanonical;
  }
  return null;
}

export function buildFallbackModelOptions(
  models: readonly FallbackGraphNodeLike[],
  sourceModel: string,
  aliases?: Readonly<Record<string, string>>,
): FallbackModelOption[] {
  const trimmedSource = sourceModel.trim();
  const edges = buildModelFallbackEdges(models, aliases);
  return models
    .filter((entry) => entry.model.trim().length > 0 && entry.model.trim() !== trimmedSource)
    .map((entry) => ({
      model: entry.model,
      enabled: entry.enabled,
      activeAccountCount: entry.enabledAccountCount ?? 0,
      totalAccountCount: entry.accountCount ?? 0,
      cyclePath: detectModelFallbackCycle(edges, trimmedSource, entry.model, aliases),
    }));
}
