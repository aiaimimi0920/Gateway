import { useEffect, useRef, useState } from "react";
import type { ConsoleApi } from "../../api/console";
import type { ConsoleWorkspaceId } from "./consoleNavigation";
import { isDocumentVisible, subscribeDocumentVisible } from "../../utils/documentVisibility";

const EVENT_SYNC_DEBOUNCE_MS = 250;

export type ConsoleEventSyncOptions = {
  api: ConsoleApi;
  managementToken: string | null;
  activeWorkspace: ConsoleWorkspaceId;
  blocked: boolean;
  discoveryPending?: boolean;
  refreshRouteData: (onPublicationDeferred: () => void) => Promise<void>;
  refreshOperations?: () => void;
  refreshAccess?: () => void;
};

/**
 * Subscribe to the console SSE stream when supported by `api`, coalescing rapid
 * server notifications and deferring refreshes while hidden or editing.
 */
export function useConsoleEventSync(options: ConsoleEventSyncOptions) {
  const latestRef = useRef(options);
  const resumeRef = useRef<(() => void) | null>(null);
  const notifyRef = useRef<(() => void) | null>(null);
  const [connection, setConnection] = useState<{ api: ConsoleApi; token: string } | null>(null);
  latestRef.current = options;
  useEffect(() => {
    if (!options.blocked) resumeRef.current?.();
  }, [options.blocked]);
  // A job can finish between fetching its pending revision and opening SSE.
  // Catch up once per transition; no periodic GET while the stream is healthy.
  useEffect(() => {
    if (options.discoveryPending && connection?.api === options.api && connection.token === options.managementToken)
      notifyRef.current?.();
  }, [options.discoveryPending, connection, options.api, options.managementToken]);

  useEffect(() => {
    const { api, managementToken } = options;
    setConnection(null);
    if (!managementToken || typeof api.subscribeToConsoleEvents !== "function") {
      return;
    }
    const controller = new AbortController();
    let debounceTimer: ReturnType<typeof setTimeout> | undefined;
    let deferredWhileHidden = false;
    let interrupted = false;
    let deferredWhileEditing = false;
    let dialogs: MutationObserver | undefined;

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
        deferredWhileEditing = true;
        if (!dialogs && document.querySelector('[role="dialog"]')) {
          dialogs = new MutationObserver(() => {
            if (!document.querySelector('[role="dialog"]')) {
              dialogs?.disconnect(); dialogs = undefined;
              resumeRef.current?.();
            }
          });
          dialogs.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["role"] });
        }
        return;
      }
      deferredWhileEditing = false;
      deferredWhileHidden = false;
      void latest.refreshRouteData(() => {
        // The visibility/edit fence can close while the GET is in flight.
        if (!controller.signal.aborted) scheduleSync();
      });
      if (latest.activeWorkspace === "operations") {
        latest.refreshOperations?.();
      } else if (latest.activeWorkspace === "access") {
        latest.refreshAccess?.();
      }
    };

    resumeRef.current = () => { if (deferredWhileEditing) scheduleSync(); };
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
    notifyRef.current = scheduleSync;

    void api
      .subscribeToConsoleEvents(managementToken, {
        signal: controller.signal,
        onOpen: () => {
          if (controller.signal.aborted) return;
          setConnection({ api, token: managementToken });
          if (interrupted) scheduleSync();
          interrupted = false;
        },
        onError: () => {
          if (!controller.signal.aborted) { interrupted = true; setConnection(null); }
        },
        onEvent: (event) => {
          if (event.kind === "ping" || event.kind === "heartbeat" || event.kind === "connected") {
            return;
          }
          scheduleSync();
        },
      })
      .catch(() => {
        /* Stream is optional across standalone/mocked environments; polling and manual refresh remain intact. */
      }).finally(() => { if (!controller.signal.aborted) setConnection(null); });

    const unsubscribeVisible = subscribeDocumentVisible(() => {
      if (deferredWhileHidden) {
        clearPendingTimer();
        flushSync();
      }
    });

    return () => {
      controller.abort();
      resumeRef.current = null;
      notifyRef.current = null;
      dialogs?.disconnect();
      clearPendingTimer();
      unsubscribeVisible();
    };
  }, [options.api, options.managementToken]);
  return connection !== null && connection.api === options.api && connection.token === options.managementToken;
}
