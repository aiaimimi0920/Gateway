import { z } from "zod";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createGatewayApiClient } from "../../api/client";
import { useGatewayHost } from "../../platform/HostProvider";
import { useManagementSession } from "../../session/useManagementSession";

const settings = z.object({
  enabled: z.boolean(), model: z.string(), provider: z.string(), protocol: z.string(),
  keyId: z.string(), session: z.string(), startMs: z.number().nullable(), endMs: z.number().nullable(),
  maxMib: z.number(), reserveMib: z.number(), retentionHours: z.number(),
});
export const statusSchema = z.object({
  settings, active: z.boolean(), count: z.number(), bytes: z.number(), pending: z.number(),
  generation: z.number(), lastClearMs: z.number().nullable(), warning: z.string().nullable(),
  dropped: z.number(), directory: z.string(),
});
export type Status = z.infer<typeof statusSchema>;
export const detailSchema = z.object({
  state: z.enum(["retained", "partial", "not_retained", "expired", "cleared"]),
  auditId: z.string().optional(), traceId: z.string().optional(), issues: z.array(z.string()).optional(),
  previous: z.string().nullish(), next: z.string().nullish(), baseline: z.string().nullish(),
  comparison: z.object({ candidates: z.array(z.string()), firstChangedStage: z.string().nullish() }).passthrough().optional(),
  attachments: z.array(z.object({
    stage: z.string(), bytes: z.number(), at: z.number(), sha256: z.string(), state: z.string(),
    attempt: z.number(), text: z.string().optional(), base64: z.string().optional(),
  })).optional(),
}).passthrough();

// Never hand diagnostics to the console query cache, local storage or telemetry.
export function useDebugRequest<T>(schema: z.ZodType<T>) {
  const host = useGatewayHost();
  const client = useMemo(() => createGatewayApiClient({ host }), [host]);
  const session = useManagementSession();
  const token = session.phase === "authenticated" ? session.managementToken : null;
  const expires = Date.parse(session.secretGrant?.expiresAt ?? "");
  const [expired, setExpired] = useState<string>();
  const grant = expires > Date.now() && expired !== session.secretGrant?.grant ? session.secretGrant?.grant : undefined;
  useEffect(() => {
    if (!grant || expires - Date.now() > 2_147_483_647) return;
    const timer = setTimeout(() => setExpired(grant), Math.max(0, expires - Date.now()));
    return () => clearTimeout(timer);
  }, [expires, grant]);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const identity = useMemo(() => ({}), [client, token, grant]);
  const [reply, setReply] = useState<{ identity: object; data: T }>();
  const active = useRef<AbortController | null>(null);
  const send = useCallback(async (body: { action: string; [key: string]: unknown }) => {
    active.current?.abort();
    const attempt = new AbortController();
    active.current = attempt;
    setBusy(true);
    setFailed(false);
    setReply(undefined);
    const timer = setTimeout(() => attempt.abort(), 60_000);
    try {
      if (!token || (body.action !== "status" && !grant)) throw new Error("Access required");
      const data = await client.request("/v1/internal/gateway/console/debug-audit", schema, {
        method: "POST", managementToken: token, secretGrant: grant, body, signal: attempt.signal,
      });
      if (active.current === attempt && !attempt.signal.aborted) setReply({ identity, data });
    } catch {
      if (active.current === attempt) setFailed(true);
    } finally {
      clearTimeout(timer);
      if (active.current === attempt) {
        active.current = null;
        setBusy(false);
      }
    }
  }, [client, token, grant, schema, identity]);
  useEffect(() => () => {
    active.current?.abort();
    active.current = null;
  }, [send]);
  return { result: reply?.identity === identity ? reply.data : undefined, send, busy, failed, authorized: Boolean(token && grant) };
}
