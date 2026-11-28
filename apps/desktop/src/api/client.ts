import { z, type ZodType } from "zod";
import type { GatewayHostAdapter } from "../platform/types";
import { GatewayApiError, GatewayResponseValidationError } from "./errors";

const gatewayErrorEnvelopeSchema = z.object({
  error: z.object({
    message: z.string().optional(),
    type: z.string().optional(),
    code: z.string().nullable().optional(),
  }),
});

export type GatewayApiRequestOptions = Omit<RequestInit, "body" | "headers"> & {
  body?: unknown;
  headers?: HeadersInit;
  managementToken?: string | null;
  secretGrant?: string | null;
  // Candidate verification may suppress session invalidation, never the request error.
  notifyAuthenticationFailure?: boolean;
};

export type GatewayApiClient = {
  readonly host?: GatewayHostAdapter;
  request<T>(path: string, schema: ZodType<T>, options?: GatewayApiRequestOptions): Promise<T>;
};

const MAX_ETAG_CACHE_ENTRIES = 64;

type CachedEtagEntry = {
  etag: string;
  data: unknown;
};

export type CreateGatewayApiClientOptions = {
  host: GatewayHostAdapter;
  fetchImplementation?: typeof fetch;
  onAuthenticationFailure?: (status: 401 | 403, token?: string | null) => void;
};

function buildApiUrl(origin: string, path: string): string {
  if (!path.startsWith("/") || path.startsWith("//")) {
    throw new Error("Gateway API paths must be absolute same-origin paths.");
  }
  const url = new URL(path, `${origin}/`);
  if (url.origin !== origin) {
    throw new Error("Gateway API requests cannot leave the selected host origin.");
  }
  return url.toString();
}

async function decodeJson(response: Response, path: string): Promise<unknown> {
  const text = await response.text();
  if (text.trim().length === 0) {
    return null;
  }
  try {
    return JSON.parse(text) as unknown;
  } catch {
    throw new GatewayResponseValidationError(path, ["Response body is not valid JSON."]);
  }
}

async function decodeGatewayError(response: Response): Promise<unknown> {
  const text = await response.text();
  if (text.trim().length === 0) {
    return null;
  }
  try {
    return JSON.parse(text) as unknown;
  } catch {
    return null;
  }
}

function parseGatewayError(payload: unknown, status: number): GatewayApiError {
  const parsed = gatewayErrorEnvelopeSchema.safeParse(payload);
  if (!parsed.success) {
    return new GatewayApiError(`Gateway request failed with HTTP ${status}.`, status);
  }
  return new GatewayApiError(
    parsed.data.error.message ?? `Gateway request failed with HTTP ${status}.`,
    status,
    parsed.data.error.code ?? undefined,
    parsed.data.error.type,
  );
}

export function createGatewayApiClient({
  host,
  fetchImplementation = fetch,
  onAuthenticationFailure,
}: CreateGatewayApiClientOptions): GatewayApiClient {
  const etagCache = new Map<string, CachedEtagEntry>();

  return {
    host,
    async request<T>(
      path: string,
      schema: ZodType<T>,
      options: GatewayApiRequestOptions = {},
    ): Promise<T> {
      const {
        body,
        headers: suppliedHeaders,
        managementToken,
        secretGrant,
        notifyAuthenticationFailure = true,
        ...requestInit
      } = options;
      const method = (requestInit.method ?? "GET").toUpperCase();
      const isGet = method === "GET" && body === undefined;
      const cacheKey = isGet ? `${path}\u0000${managementToken ?? ""}` : null;
      const cachedEntry = cacheKey !== null ? etagCache.get(cacheKey) : undefined;

      const headers = new Headers(suppliedHeaders);
      headers.set("Accept", "application/json");
      if (body instanceof FormData) {
        headers.delete("Content-Type"); // The browser supplies the matching multipart boundary.
      } else if (body !== undefined) {
        headers.set("Content-Type", "application/json");
      }
      if (managementToken) {
        headers.set("x-management-token", managementToken);
      }
      if (secretGrant) {
        headers.set("x-secret-grant", secretGrant);
      }
      if (cachedEntry && !headers.has("If-None-Match")) {
        headers.set("If-None-Match", cachedEntry.etag);
      }

      const response = await fetchImplementation(buildApiUrl(host.apiOrigin, path), {
        ...requestInit,
        body: body instanceof FormData ? body : body === undefined ? undefined : JSON.stringify(body),
        cache: "no-store",
        credentials: "omit",
        headers,
        // Custom credential headers must never follow redirects to another host.
        redirect: "error",
        referrerPolicy: "no-referrer",
      });
      if (response.status === 304 && cacheKey !== null && cachedEntry !== undefined) {
        etagCache.delete(cacheKey);
        etagCache.set(cacheKey, cachedEntry);
        return cachedEntry.data as T;
      }
      if (!response.ok) {
        const payload = await decodeGatewayError(response);
        const gatewayError = parseGatewayError(payload, response.status);
        if (
          response.status === 401 ||
          (response.status === 403 && gatewayError.code !== "console_secret_access_required")
        ) {
          etagCache.clear();
          if (notifyAuthenticationFailure) {
            onAuthenticationFailure?.(response.status, managementToken);
          }
        }
        throw gatewayError;
      }

      const payload = await decodeJson(response, path);
      const parsed = schema.safeParse(payload);
      if (!parsed.success) {
        throw new GatewayResponseValidationError(
          path,
          parsed.error.issues.map((issue) => issue.message),
        );
      }
      if (cacheKey !== null) {
        const responseEtag = response.headers.get("etag")?.trim();
        if (responseEtag) {
          etagCache.delete(cacheKey);
          etagCache.set(cacheKey, { etag: responseEtag, data: parsed.data });
          if (etagCache.size > MAX_ETAG_CACHE_ENTRIES) {
            const oldestKey = etagCache.keys().next().value;
            if (oldestKey !== undefined) {
              etagCache.delete(oldestKey);
            }
          }
        } else {
          etagCache.delete(cacheKey);
        }
      } else if (path.endsWith("/session/logout") || path.endsWith("/session/rotate")) {
        etagCache.clear();
      }
      return parsed.data;
    },
  };
}
