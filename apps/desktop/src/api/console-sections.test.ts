import { describe, expect, it } from "vitest";

import type { GatewayApiClient, GatewayApiRequestOptions } from "./client";
import { createConsoleApi } from "./console";

type RecordedRequest = {
  path: string;
  options: GatewayApiRequestOptions | undefined;
};

function createRecordingClient(): {
  client: GatewayApiClient;
  requests: RecordedRequest[];
} {
  const requests: RecordedRequest[] = [];
  return {
    requests,
    client: {
      async request<T>(
        path: string,
        _schema: unknown,
        options?: GatewayApiRequestOptions,
      ) {
        requests.push({ path, options });
        return undefined as T;
      },
    },
  };
}

describe("console API sections", () => {
  it("preserves the public method insertion order", () => {
    const { client } = createRecordingClient();

    expect(Object.keys(createConsoleApi(client))).toEqual([
      "getBootstrapStatus",
      "bootstrap",
      "verifySession",
      "confirmSecretAccess",
      "rotateSession",
      "logout",
      "getRouteConfig",
      "getAccountGroupSummary",
      "getProviderCredentialInventory",
      "getCredentialPoolAutomation",
      "runCredentialPoolAutomation",
      "pruneCredentialPool",
      "previewCredentialPrune",
      "applyCredentialPrune",
      "purgeCredentialArchive",
      "getCredentialRefill",
      "requestCredentialRefill",
      "createGeminiAuthSession",
      "completeGeminiAuthSession",
      "getGeminiAuthSession",
      "probeCredential",
      "probeProvider",
      "readProviderProbeResults",
      "getCredentialUsage",
      "listUsageAggregates",
      "getRuntimePressure",
      "getCostOverview",
      "listProviderCredentialModelStates",
      "getRequestAuditSummary",
      "validateRouteConfig",
      "commitRouteConfig",
      "listRouteConfigRevisions",
      "getRouteConfigRevision",
      "getGatewayReadiness",
      "getOperatorSummary",
      "listRequestAudits",
      "listAnalysisSamples",
      "getRequestAuditFullSummary",
      "getUsageAggregateSummary",
      "getPromptCacheSummary",
      "getRateLimitHotspots",
      "listAnomalyIncidents",
      "getAnomalyIncidentSummary",
      "getAnomalyAlertQueue",
      "listAnomalyIncidentHistory",
      "acknowledgeAnomalyIncident",
      "resolveAnomalyIncident",
      "updateAnomalyIncidentFollowUp",
      "listAnomalyPolicies",
      "listRemediationQueue",
      "listRemediationRuns",
      "getRemediationEffectiveness",
      "listPersistedAnalysisExports",
      "getAnalysisExportInventorySummary",
      "getAnalysisExportDiff",
      "getAccessCatalog",
      "createAccessKey",
      "rotateAccessKey",
      "updateAccessKey",
      "patchAccessKey",
      "copyAccessKey",
      "revokeAccessKey",
      "setAccessKeyEnabled",
      "deleteAccessKey",
      "getAccessKeyBalance",
      "createAccessBundle",
      "replaceAccessBundleItems",
      "inspectAccessAffinity",
      "resetAccessAffinity",
      "rotateApiAccess",
      "issueUserCredential",
      "verifyUserCredential",
      "revokeUserCredential",
    ]);
  });

  it("uses management-only encoded paths for reversible state and deletion", async () => {
    const { client, requests } = createRecordingClient();
    const api = createConsoleApi(client);
    await api.setAccessKeyEnabled!("management-token", "key/one", false);
    await api.deleteAccessKey!("management-token", "key/one");
    expect(requests).toEqual([
      {
        path: "/v1/internal/gateway/access/keys/key%2Fone/enabled",
        options: {
          method: "POST",
          managementToken: "management-token",
          body: { enabled: false },
        },
      },
      {
        path: "/v1/internal/gateway/access/keys/key%2Fone",
        options: {
          method: "DELETE",
          managementToken: "management-token",
        },
      },
    ]);
  });

  it("replaces bundle items through the encoded management path", async () => {
    const { client, requests } = createRecordingClient();
    const api = createConsoleApi(client);

    await api.replaceAccessBundleItems!("management-token", "bundle/one", ["access-1"]);

    expect(requests).toEqual([
      {
        path: "/v1/internal/gateway/access/bundles/bundle%2Fone/items/replace",
        options: {
          method: "POST",
          managementToken: "management-token",
          body: { platformAccessIds: ["access-1"] },
        },
      },
    ]);
  });

  it("preserves query defaults while serializing false and zero", async () => {
    const { client, requests } = createRecordingClient();
    const api = createConsoleApi(client);

    await api.listRequestAudits?.("management-token", {
      limit: 0,
      stream: false,
      status: "",
    });
    await api.listAnalysisSamples?.("management-token", {
      createdFrom: "2026-09-04T00:00:00Z",
      limit: undefined,
    });

    expect(requests).toEqual([
      {
        path: "/v1/internal/gateway/requests?limit=0&stream=false",
        options: { managementToken: "management-token" },
      },
      {
        path: "/v1/internal/gateway/analysis/samples?limit=100&createdFrom=2026-09-04T00%3A00%3A00Z",
        options: { managementToken: "management-token" },
      },
    ]);
  });

  it("preserves encoded access paths and nullable mutation bodies", async () => {
    const { client, requests } = createRecordingClient();
    const api = createConsoleApi(client);

    await api.rotateAccessKey?.("management-token", "key/one");
    await api.revokeAccessKey?.("management-token", "key/one");
    await api.inspectAccessAffinity?.("management-token", {
      accessKeyId: "key/one",
      model: "model one",
    });
    await api.verifyUserCredential?.("management-token", "credential-one");

    expect(requests.map(({ path }) => path)).toEqual([
      "/v1/internal/gateway/access/keys/key%2Fone/rotate",
      "/v1/internal/gateway/access/keys/key%2Fone/revoke",
      "/v1/internal/gateway/access/affinity?accessKeyId=key%2Fone&model=model+one",
      "/v1/internal/gateway/user-credentials/verify",
    ]);
    expect(requests[1]?.options).toEqual({
      method: "POST",
      managementToken: "management-token",
      body: { reason: null },
    });
    expect(requests[3]?.options).toEqual({
      method: "POST",
      managementToken: "management-token",
      body: { credentialKey: "credential-one", scope: null },
    });
  });
});
