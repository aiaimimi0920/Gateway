import { useEffect, useRef } from "react";
import type { ConsoleApi } from "../../api/console";
import type { ConsoleWorkspaceId } from "./consoleNavigation";
import { isDocumentVisible, subscribeDocumentVisible } from "../../utils/documentVisibility";

const EVENT_SYNC_DEBOUNCE_MS = 250;

export type ConsoleEventSyncOptions = {
  api: ConsoleApi;
  managementToken: string | null;
  activeWorkspace: ConsoleWorkspaceId;
  blocked: boolean;
  refreshRouteData: () => Promise<void>;
  refreshOperations?: () => void;
  refreshAccess?: () => void;
};

/**
 * Subscribe to the console SSE stream when supported by `api`, coalescing rapid
 * server notifications and deferring refreshes while hidden or editing.
 */
export function useConsoleEventSync(options: ConsoleEventSyncOptions) {
  const latestRef = useRef(options);
  latestRef.current = options;

  useEffect(() => {
    const { api, managementToken } = options;
    if (!managementToken || typeof api.subscribeToConsoleEvents !== "function") {
      return;
    }
    const controller = new AbortController();
    let debounceTimer: ReturnType<typeof setTimeout> | undefined;
    let deferredWhileHidden = false;

    const clearPendingTimer = () => {
      if (debounceTimer !== undefined) {
        clearTimeout(debounceTimer);
        debounceTimer = undefined;
      }
    };

    const flushSync = () => {
      const latest = latestRef.current;
      if (controller.signal.aborted || !isDocumentVisible()) {
        deferredWhileHidden = true;
        return;
      }
      if (latest.blocked || document.querySelector('[role="dialog"]')) {
        return;
      }
      deferredWhileHidden = false;
      void latest.refreshRouteData();
      if (latest.activeWorkspace === "operations") {
        latest.refreshOperations?.();
      } else if (latest.activeWorkspace === "access") {
        latest.refreshAccess?.();
      }
    };

    const scheduleSync = () => {
      if (!isDocumentVisible()) {
        deferredWhileHidden = true;
        return;
      }
      if (debounceTimer !== undefined) {
        return;
      }
      debounceTimer = setTimeout(() => {
        debounceTimer = undefined;
        flushSync();
      }, EVENT_SYNC_DEBOUNCE_MS);
    };

    void api
      .subscribeToConsoleEvents(managementToken, {
        signal: controller.signal,
        onEvent: (event) => {
          if (event.kind === "ping" || event.kind === "heartbeat" || event.kind === "connected") {
            return;
          }
          scheduleSync();
        },
      })
      .catch(() => {
        /* Stream is optional across standalone/mocked environments; polling and manual refresh remain intact. */
      });

    const unsubscribeVisible = subscribeDocumentVisible(() => {
      if (deferredWhileHidden) {
        clearPendingTimer();
        flushSync();
      }
    });

    return () => {
      controller.abort();
      clearPendingTimer();
      unsubscribeVisible();
    };
  }, [options.api, options.managementToken]);
}
