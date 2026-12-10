import { normalizeDotsAccessToken, normalizeDotsAccountId } from "./dotsCatalog";

export const DOTS_AUTH_MAX_BYTES = 128 * 1024;
export type DotsAuthMaterial = { accessToken: string; accountId?: string };
const invalid = () => new Error("Dots 认证材料格式无效；请提供含 access_token 的 auth JSON。");
const own = (value: Record<string, unknown>, key: string) => Object.prototype.hasOwnProperty.call(value, key);
const record = (value: unknown): value is Record<string, unknown> =>
  value !== null && typeof value === "object" && !Array.isArray(value);

/**
 * Validate bounded JSON before JSON.parse loses duplicate keys. Names are decoded, so
 * escaped duplicates cannot silently replace an identity. No input enters error text.
 */
function parseBoundedAuthJson(input: string): unknown {
  if (input.length > DOTS_AUTH_MAX_BYTES || new TextEncoder().encode(input).length > DOTS_AUTH_MAX_BYTES) {
    throw new Error("Dots 认证材料不能超过 128 KiB。");
  }
  const source = input.startsWith("\uFEFF") ? input.slice(1) : input;
  let position = 0, nodes = 0;
  const whitespace = () => {
    while (position < source.length && /[\x20\t\r\n]/.test(source[position])) position += 1;
  };
  const punctuation = (character: string) => {
    whitespace();
    if (source[position++] !== character) throw invalid();
  };
  const stringToken = (): string => {
    const start = position;
    if (source[position++] !== '"') throw invalid();
    while (position < source.length) {
      const character = source[position++];
      if (character === '"') return source.slice(start, position);
      if (character === "\\") position += 1;
    }
    throw invalid();
  };
  const primitive = /(?:true|false|null|-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?)/y;
  const value = (depth: number): void => {
    if (depth > 16 || ++nodes > 2048) throw invalid();
    whitespace();
    if (source[position] === "{") {
      position += 1;
      whitespace();
      const names = new Set<string>();
      if (source[position] === "}") { position += 1; return; }
      while (true) {
        whitespace();
        const key: unknown = JSON.parse(stringToken());
        if (typeof key !== "string" || names.has(key)) throw invalid();
        names.add(key);
        punctuation(":");
        value(depth + 1);
        whitespace();
        if (source[position] === "}") { position += 1; return; }
        punctuation(",");
      }
    }
    if (source[position] === "[") {
      position += 1;
      whitespace();
      if (source[position] === "]") { position += 1; return; }
      while (true) {
        value(depth + 1);
        whitespace();
        if (source[position] === "]") { position += 1; return; }
        punctuation(",");
      }
    }
    if (source[position] === '"') { stringToken(); return; }
    primitive.lastIndex = position;
    const match = primitive.exec(source);
    if (!match) throw invalid();
    position = primitive.lastIndex;
  };
  try {
    value(0);
    whitespace();
    if (position !== source.length) throw invalid();
    return JSON.parse(source);
  } catch {
    throw invalid();
  }
}

function field(value: Record<string, unknown>, key: string): string | undefined {
  if (!own(value, key)) return undefined;
  if (typeof value[key] !== "string") throw invalid();
  return value[key].trim();
}

function consistent(values: (string | undefined)[]): string | undefined {
  const present = values.filter((value): value is string => value !== undefined);
  if (present.some((value) => value !== present[0])) {
    throw new Error("Dots 认证材料包含冲突的 Token 或 Account ID，请只导入一个账号。");
  }
  return present[0];
}

/** Project only these two fields. Never retain raw JSON, refresh/id tokens or infer JWT identity. */
export function parseDotsAuthImport(source: string): DotsAuthMaterial {
  const root = parseBoundedAuthJson(source);
  if (!record(root)) throw invalid();
  const nested = own(root, "tokens");
  if (nested && !record(root.tokens)) throw invalid();
  const envelope = nested ? root.tokens as Record<string, unknown> : root;
  // `access` is the documented Magpie alias, not a generic API key or recursive search.
  const selected = consistent([field(envelope, "access_token"), field(envelope, "access")]);
  if (selected === undefined) throw invalid();
  const accessToken = normalizeDotsAccessToken(consistent([
    selected, ...(nested ? [field(root, "access_token"), field(root, "access")] : []),
  ])!);
  const accountId = normalizeDotsAccountId(consistent([
    field(envelope, "account_id"), ...(nested ? [field(root, "account_id")] : []),
  ]) ?? "");
  return { accessToken, ...(accountId ? { accountId } : {}) };
}
