import { useEffect, useRef } from "react";
import type { ConsoleApi } from "../../api/console";
import type { ConsoleRouteConfigResponse } from "../../api/contracts";
import { isDocumentVisible, subscribeDocumentVisible } from "../../utils/documentVisibility";

type Options = {
  api: ConsoleApi;
  managementToken: string | null;
  routeConfig: ConsoleRouteConfigResponse | null;
  editorText: string;
  blocked: boolean;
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
    if (!pending || !options?.managementToken) return;
    let disposed = false;
    let active = false;
    let timer: number | undefined;
    const sseController = new AbortController();
    const stopTimer = () => {
      if (timer !== undefined) {
        window.clearInterval(timer);
        timer = undefined;
      }
    };
    const runPoll = async () => {
      if (!isDocumentVisible()) {
        stopTimer();
        return;
      }
      const before = current.current;
      if (active || !before || before.blocked || document.querySelector('[role="dialog"]')) return;
      active = true;
      try {
        const result = await before.api.getRouteConfig(before.managementToken!);
        const after = current.current;
        if (!disposed && after && !after.blocked && !document.querySelector('[role="dialog"]') && after.editorText === before.editorText &&
          after.api === before.api && after.managementToken === before.managementToken &&
          after.routeConfig === before.routeConfig &&
          result.routeConfig.revision.id !== before.routeConfig?.routeConfig.revision.id) {
          after.setRouteConfig(result);
        }
      } catch { /* A temporary read failure does not cancel the server-owned job. */ }
      finally { active = false; }
    };
    const startTimer = () => {
      if (timer === undefined && isDocumentVisible()) {
        timer = window.setInterval(() => void runPoll(), 3000);
      }
    };
    startTimer();
    if (typeof options.api.subscribeToConsoleEvents === "function") {
      void options.api
        .subscribeToConsoleEvents(options.managementToken, {
          signal: sseController.signal,
          onEvent: (event) => {
            if (event.kind === "ping" || event.kind === "heartbeat") return;
            void runPoll();
          },
        })
        .catch(() => {
          /* Polling fallback remains active when SSE is unavailable. */
        });
    }
    const unsubscribeVisible = subscribeDocumentVisible(() => {
      startTimer();
      void runPoll();
    });
    return () => {
      disposed = true;
      sseController.abort();
      stopTimer();
      unsubscribeVisible();
    };
  }, [options?.api, options?.managementToken, pending]);
}
