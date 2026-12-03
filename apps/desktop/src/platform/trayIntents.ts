declare global {
  interface Window {
    __GATEWAY_RECOVERY__?: boolean;
    __gatewayRecoveryCategory?: string;
    __gatewayPendingSettings?: string | null;
  }
}

// A freshly rebuilt WebView may finish navigation before React installs its listener.
export function listenForTraySettings(handle: (event: Event) => void) {
  const accept = (event: Event) => {
    delete window.__gatewayPendingSettings;
    handle(event);
  };
  window.addEventListener("gateway:open-settings", accept);
  if (window.__gatewayPendingSettings !== undefined) {
    accept(new CustomEvent("gateway:open-settings", { detail: window.__gatewayPendingSettings }));
  }
  return () => window.removeEventListener("gateway:open-settings", accept);
}
