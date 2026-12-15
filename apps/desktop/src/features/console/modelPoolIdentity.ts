import identities from "../../../../../src/routing/config/model_pool/identities.json";
import type { ModelRouteChain } from "./modelPoolViewModel";
import type { ProviderModelMappingEntry } from "./providerModelMappingDocument";

const families = identities.families.map((pattern) => new RegExp(pattern));
const versions = identities.versions.map(([pattern, value]) => [new RegExp(pattern), value] as const);
const utf8 = new TextEncoder();

export function isValidPoolModelStructure(id: string): boolean {
  return id.length > 0 && id.trim() === id && !/[*?\p{Cc}]/u.test(id) && utf8.encode(id).length <= 2048;
}

// Same allowlist as the snapshot compiler. Never take an arbitrary path basename.
export function automaticPoolId(raw: string): string {
  if (raw.length > 256 || utf8.encode(raw).length > 256) return raw;
  const lower = raw.replace(/[A-Z]/g, (c) => c.toLowerCase()).replaceAll("_", "-");
  for (const rule of families) {
    const id = rule.exec(lower)?.[1];
    if (!id) continue;
    if (/[^a-z0-9._-]/.test(id)) return raw;
    for (const [pattern, replacement] of versions) {
      if (pattern.test(id)) return id.replace(pattern, replacement);
    }
    return id;
  }
  return raw;
}

export function compilePoolIds(
  chains: readonly ModelRouteChain[],
  matches: (pattern: string, model: string) => boolean,
  mappings?: ReadonlyMap<string, ProviderModelMappingEntry[]>,
  aliases?: Readonly<Record<string, string>>,
) {
  const fixed = new Set(Object.keys(aliases ?? {}));
  const revisions = new Map<string, string>();
  for (const entries of mappings?.values() ?? []) {
    const single = new Map<string, string | null>();
    for (const { model, upstreamModel } of entries) {
      fixed.add(model);
      single.set(model, single.has(model) ? null : upstreamModel);
    }
    for (const [model, native] of single) {
      // Only shorten a wire date when a single-target mapping confirms the same revision.
      const match = /^(deepseek-v.+)-([0-9]{4})$/.exec(model);
      if (!match || !native) continue;
      const wire = /^(.*)-[0-9]{2}([0-9]{4})$/.exec(automaticPoolId(native));
      if (wire && wire[1] === match[1] && wire[2] === match[2]) revisions.set(native, model);
    }
  }
  const members = new Map<string, string>();
  for (const chain of chains) {
    for (const raw of chain.members ?? []) {
      members.set(raw, chain.pattern);
      fixed.add(chain.pattern);
    }
  }
  const wildcards = chains.filter((chain) => chain.pattern.includes("*"));
  const cache = new Map<string, string>();
  return (raw: string): string => {
    const cached = cache.get(raw);
    if (cached !== undefined) return cached;
    const manual = members.get(raw);
    let id = manual ?? (fixed.has(raw) ? raw : revisions.get(raw) ?? automaticPoolId(raw));
    if (
      Object.hasOwn(aliases ?? {}, id) ||
      (manual === undefined &&
        wildcards.some(({ pattern }) => matches(pattern, raw) && !matches(pattern, id)))
    ) {
      id = raw;
    }
    cache.set(raw, id);
    return id;
  };
}
