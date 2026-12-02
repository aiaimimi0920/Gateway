import { z } from "zod";
import { createGatewayApiClient } from "../../api/client";
import type { GatewayHostAdapter } from "../../platform/types";

export const NACCOUNT_ISSUER = "https://naccount-auth.aiaimimi.com";
export const DEFAULT_ACCOUNT_CENTER_URL = "https://naccount-auth.aiaimimi.com/account";

export type NAccountAction = "status" | "start" | "refresh" | "logout";

export type NAccountView =
  | {
      status: "signed_out";
      configured: boolean;
      remoteRevoked?: boolean;
      accountCenterUrl?: string;
    }
  | {
      status: "pending";
      requestId: string;
      authorizationUrl: string;
    }
  | {
      status: "signed_in";
      principal: string;
      name: string;
      email?: string;
      avatarUrl?: string;
      accountCenterUrl?: string;
    };

export function parseNAccountView(value: unknown): NAccountView {
  if (!value || typeof value !== "object") {
    throw new Error("naccount_response_invalid");
  }
  const v = value as Record<string, unknown>;
  if (v.status === "signed_out" && typeof v.configured === "boolean") {
    return {
      status: "signed_out",
      configured: v.configured,
      remoteRevoked: v.remoteRevoked === false ? false : undefined,
      ...(typeof v.accountCenterUrl === "string" && v.accountCenterUrl
        ? { accountCenterUrl: v.accountCenterUrl }
        : {}),
    };
  }
  if (
    v.status === "signed_in" &&
    typeof v.principal === "string" &&
    v.principal.length > 0 &&
    v.principal.length <= 200 &&
    typeof v.name === "string" &&
    v.name.length <= 400
  ) {
    return {
      status: "signed_in",
      principal: v.principal,
      name: v.name,
      ...(typeof v.email === "string" && v.email && v.email.length <= 256
        ? { email: v.email }
        : {}),
      ...(typeof v.avatarUrl === "string" &&
      v.avatarUrl &&
      v.avatarUrl.length <= 65536
        ? { avatarUrl: v.avatarUrl }
        : {}),
      ...(typeof v.accountCenterUrl === "string" && v.accountCenterUrl
        ? { accountCenterUrl: v.accountCenterUrl }
        : {}),
    };
  }
  if (
    v.status === "pending" &&
    typeof v.requestId === "string" &&
    /^[A-Za-z0-9_-]{43}$/.test(v.requestId) &&
    typeof v.authorizationUrl === "string" &&
    v.authorizationUrl.length <= 4096
  ) {
    const url = new URL(v.authorizationUrl);
    if (
      url.origin === NACCOUNT_ISSUER &&
      (url.pathname === "/oauth2/v1/authorize" || url.pathname === "/login") &&
      !url.username &&
      !url.password &&
      !url.hash &&
      url.searchParams.getAll("state").length === 1 &&
      url.searchParams.get("state") === v.requestId
    ) {
      return {
        status: "pending",
        requestId: v.requestId,
        authorizationUrl: url.href,
      };
    }
  }
  throw new Error("naccount_response_invalid");
}

const rawNAccountSchema = z.unknown().transform((val, ctx) => {
  try {
    return parseNAccountView(val);
  } catch {
    ctx.addIssue({ code: z.ZodIssueCode.custom, message: "naccount_response_invalid" });
    return z.NEVER;
  }
});

export function gatewayNAccountApi(host: GatewayHostAdapter) {
  const client = createGatewayApiClient({ host });
  return {
    act: (
      managementToken: string,
      action: NAccountAction,
      signal?: AbortSignal,
    ) =>
      client.request(
        `/v1/internal/gateway/console/naccount/${action}`,
        rawNAccountSchema,
        {
          method: "POST",
          managementToken,
          signal,
          body: {},
        },
      ),
  };
}
