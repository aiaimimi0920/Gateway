import { useEffect, useRef } from "react";
import type { ConsoleApi } from "../../api/console";
import type { ConsoleRouteConfigResponse } from "../../api/contracts";
import { isDocumentVisible, pollWhileVisible } from "../../utils/documentVisibility";

type Options = {
  api: ConsoleApi;
  managementToken: string | null;
  routeConfig: ConsoleRouteConfigResponse | null;
  editorText: string;
  blocked: boolean;
  connected?: boolean;
  readRouteConfig?: () => Promise<ConsoleRouteConfigResponse>;
  setRouteConfig(value: ConsoleRouteConfigResponse): void;
};

export function hasPendingDiscovery(config: ConsoleRouteConfigResponse | null): boolean {
  return !!config?.routeConfig.document.providers.some((raw) => {
    const provider = raw as { credentials?: { discovery_job?: { status?: string } }[] } | null;
    return provider?.credentials?.some((c) => c.discovery_job?.status === "pending");
  });
}

/** Sync only saved discovery intents via SSE + fallback poll, without replacing in-progress edits. */
export function useBackgroundDiscoverySync(options: Options | null) {
  const current = useRef(options); current.current = options;
  const pending = hasPendingDiscovery(options?.routeConfig ?? null);
  useEffect(() => {
    if (!pending || !options?.managementToken || options.connected) return;
    let disposed = false;
    let active = false;
    const runPoll = async () => {
      if (!isDocumentVisible()) return;
      const before = current.current;
      if (active || !before || before.blocked || document.querySelector('[role="dialog"]')) return;
      active = true;
      try {
        const result = await (before.readRouteConfig?.() ?? before.api.getRouteConfig(before.managementToken!));
        const after = current.current;
        if (!disposed && isDocumentVisible() && after && !after.blocked && !document.querySelector('[role="dialog"]') && after.editorText === before.editorText &&
          after.api === before.api && after.managementToken === before.managementToken &&
          after.routeConfig === before.routeConfig &&
          result.routeConfig.revision.id !== before.routeConfig?.routeConfig.revision.id) {
          after.setRouteConfig(result);
        }
      } catch { /* A temporary read failure does not cancel the server-owned job. */ }
      finally { active = false; }
    };
    const stop = pollWhileVisible(() => void runPoll(), 3000, false);
    return () => {
      disposed = true;
      stop();
    };
  }, [options?.api, options?.managementToken, options?.connected, pending]);
}
