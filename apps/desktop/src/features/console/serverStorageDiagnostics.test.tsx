import { describe, expect, it } from "vitest";
import type { ConsoleRequestAudit } from "../../api/contracts";
import {
  compactFailureSummary,
  rejectionReason,
  rejectionStageLabel,
  requestOrigin,
} from "./operationsRequestOrigin";

const t = (_zh: string, en: string) => en;

function auditFixture(routeTrace: Record<string, unknown>, errorSummary: string | null = null): ConsoleRequestAudit {
  return {
    id: "audit-1",
    createdAt: "2027-01-01T05:36:06Z",
    status: "failed",
    endpointKind: "responses",
    requestedModel: "gpt-6.3-astra",
    resolvedModel: null,
    providerAccountId: null,
    upstreamStatus: null,
    durationMs: 12,
    promptTokens: 0,
    completionTokens: 0,
    totalTokens: 0,
    cacheReadInputTokens: 0,
    cacheCreationInputTokens: 0,
    costMicros: null,
    sessionId: null,
    errorSummary,
    routeTrace,
  } as unknown as ConsoleRequestAudit;
}

describe("Server storage & access route failure diagnostics", () => {
  it("distinguishes unauthorized key, unsynced catalog, expired token, cooling, and protocol mismatch", () => {
    const cases: [string, string][] = [
      ["access_key_not_authorized", "Not sent · Model not authorized for key"],
      ["provider_catalog_not_synced", "Not sent · Capability catalog unsynced"],
      ["access_balance_exhausted", "Not sent · Access balance exhausted"],
      ["credential_token_expired", "Not sent · Credential expired"],
      ["authorized_candidates_disabled", "Not sent · Authorized accounts disabled"],
      ["authorized_candidates_cooling", "Not sent · Authorized accounts cooling"],
      ["protocol_not_supported", "Not sent · Protocol unsupported"],
      ["upstream_client_restricted", "Not sent · Upstream client restricted"],
      ["config_publication_inconsistent", "Not sent · Config version mismatch"],
    ];

    for (const [errorCode, expected] of cases) {
      const row = auditFixture({
        routeAttemptCount: 0,
        candidateCount: 0,
        errorCode,
        authoritySource: "postgres_access_catalog",
        routeRevision: "r4-deadbeef",
        projectionVersion: "2027-01-01T05:36:00Z",
        rejectedCandidates: [
          {
            providerAccountId: "chatgpt",
            providerLabel: "ChatGPT / vmjcv222",
            realCredentialRef: "cred-uuid-1",
            stage: "credential_pool",
            reason: "credential_token_expired",
          },
        ],
      });
      const origin = requestOrigin(row);
      expect(origin.authoritySource).toBe("postgres_access_catalog");
      expect(origin.routeRevision).toBe("r4-deadbeef");
      expect(origin.projectionVersion).toBe("2027-01-01T05:36:00Z");
      expect(origin.rejected[0]).toEqual({
        provider: "ChatGPT / vmjcv222",
        account: "cred-uuid-1",
        stage: "credential_pool",
        reason: "credential_token_expired",
      });
      expect(compactFailureSummary(row, origin, t)).toBe(expected);
    }
  });

  it("maps every rejection stage and reason cleanly", () => {
    expect(rejectionStageLabel("credential_pool", t)).toBe("Credential pool");
    expect(rejectionStageLabel("protocol_resolution", t)).toBe("Protocol");
    expect(rejectionReason("credential_token_expired", t)).toBe("Credential token expired");
    expect(rejectionReason("provider_cooling", t)).toBe("Provider cooling");
    expect(rejectionReason("account_group_restricted", t)).toBe("Excluded by entitlement group");
  });
});
