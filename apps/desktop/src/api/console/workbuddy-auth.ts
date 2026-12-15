import { z } from "zod";
import type { GatewayApiClient } from "../client";
import { createManagedAuthApi, type AuthBinding } from "./managed-auth";

const identifier = z.string().min(1).max(256);
const response = z.object({ session: z.object({
  id: identifier, providerId: identifier, expectedRevision: identifier,
  status: z.enum(["waiting_user", "ready", "importing", "succeeded", "save_unconfirmed", "failed", "cancelled", "expired"]),
  authorizationUrl: z.string().max(4096).optional(),
  accountName: z.string().max(128).optional(), modelCount: z.number().int().positive().max(2048).optional(),
  credentialId: identifier.nullable(), targetCredentialId: identifier.nullable(), savedRevision: identifier.nullable(),
  errorCode: identifier.nullish(),
}).strict() });
export type WorkBuddySession = z.infer<typeof response>["session"];

export function createWorkBuddyAuthApi(client: GatewayApiClient, token: string) {
  return createManagedAuthApi<AuthBinding, WorkBuddySession>(
    client, token, "/v1/internal/gateway/console/workbuddy-auth-sessions", response,
  );
}
