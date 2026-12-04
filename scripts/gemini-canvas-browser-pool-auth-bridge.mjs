export async function installCanvasProxyPreviewAuthIndexBridge(page, authIndex = "0") {
  const normalizedAuthIndex = /^\d+$/.test(String(authIndex ?? "").trim())
    ? String(authIndex).trim()
    : "0";

  const installSource = ({ authIndexValue }) => {
    const appOrigin = "https://gemini.google.com";
    const previewOrigin = (value) => {
      try {
        const url = new URL(value);
        const origin = new URL(url.origin);
        return origin.protocol === "https:" && !origin.port &&
          origin.hostname.endsWith(".scf.usercontent.goog") ? origin.origin : null;
      } catch {
        return null;
      }
    };
    const ownOrigin = location.origin;
    if (ownOrigin !== appOrigin && !previewOrigin(ownOrigin)) {
      return { authIndex: authIndexValue, installedAt: null, eventCount: 0 };
    }

    const installBridge = () => {
      if (window.__NEURO_CANVAS_PROXY_AUTH_BRIDGE__) {
        return window.__NEURO_CANVAS_PROXY_AUTH_BRIDGE__;
      }
      window.__NEURO_CANVAS_PROXY_AUTH_BRIDGE__ = {
        installedAt: Date.now(),
        authIndex: authIndexValue,
        events: [],
      };
      const pushEvent = (event) => {
        try {
          const events = window.__NEURO_CANVAS_PROXY_AUTH_BRIDGE__.events;
          if (events.length >= 64) events.shift();
          events.push({
            t: Date.now(),
            ...event,
          });
        } catch {
          // ignore event capture failures
        }
      };
      if (!window.chrome) {
        window.chrome = {};
      }
      window.chrome._contextId = Number(authIndexValue);
      pushEvent({ kind: "install", authIndex: authIndexValue });

      if (!window.__NEURO_CANVAS_PROXY_WS_REWRITE_INSTALLED__) {
        const NativeWebSocket = window.WebSocket;
        if (typeof NativeWebSocket === "function") {
          const rewriteUrl = (value) => {
            const source = typeof value === "string" ? value : String(value ?? "");
            if (!/^ws:\/\/127\.0\.0\.1:9998(?:\/|\?|$)/i.test(source)) {
              return source;
            }
            try {
              const parsed = new URL(source);
              parsed.protocol = "wss:";
              pushEvent({
                kind: "ws_rewrite",
                from: source,
                to: parsed.toString(),
              });
              return parsed.toString();
            } catch {
              const rewritten = source.replace(/^ws:/i, "wss:");
              pushEvent({
                kind: "ws_rewrite",
                from: source,
                to: rewritten,
              });
              return rewritten;
            }
          };
          const WrappedWebSocket = function(url, protocols) {
            const rewrittenUrl = rewriteUrl(url);
            return protocols === undefined
              ? new NativeWebSocket(rewrittenUrl)
              : new NativeWebSocket(rewrittenUrl, protocols);
          };
          WrappedWebSocket.prototype = NativeWebSocket.prototype;
          Object.setPrototypeOf(WrappedWebSocket, NativeWebSocket);
          window.WebSocket = WrappedWebSocket;
          window.__NEURO_CANVAS_PROXY_WS_REWRITE_INSTALLED__ = true;
        }
      }

      window.addEventListener("message", (event) => {
        // Trust only this document, the enclosing Gemini app, or a declared
        // preview iframe that owns the actual sender window and origin.
        const origin = event.origin;
        const source = event.source;
        if (!source || !(source === window && origin === ownOrigin) &&
          !(ownOrigin !== appOrigin && source === window.parent && origin === appOrigin) &&
          !(ownOrigin === appOrigin && previewOrigin(origin) &&
            Array.from(document.querySelectorAll("iframe")).some((frame) =>
              frame.contentWindow === source && previewOrigin(frame.src) === origin))) return;
        const data = event?.data;
        const field = (value) => typeof value === "string" ? value.slice(0, 256) : null;
        pushEvent({
          kind: "message",
          origin,
          type: field(data?.type) ?? typeof data,
          endpoint: field(data?.endpoint),
          errorMessage: field(data?.message),
          messagePreview: typeof data === "string" ? data.slice(0, 1200) : null,
        });
        if (data && typeof data === "object" && data.type === "requestAuthIndex") {
          try {
            source.postMessage(
              {
                type: "authIndexResponse",
                authIndex: authIndexValue,
              },
              origin,
            );
            pushEvent({
              kind: "reply",
              type: "authIndexResponse",
              authIndex: authIndexValue,
            });
          } catch (error) {
            pushEvent({
              kind: "reply_error",
              errorMessage: error instanceof Error ? error.message : String(error),
            });
          }
        }
      });
      return window.__NEURO_CANVAS_PROXY_AUTH_BRIDGE__;
    };

    const bridge = installBridge();
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", installBridge, { once: true });
    }
    return {
      authIndex: String(window.chrome?._contextId ?? authIndexValue),
      installedAt: bridge?.installedAt ?? null,
      eventCount: Array.isArray(bridge?.events) ? bridge.events.length : 0,
    };
  };

  await page
    .addInitScript(installSource, { authIndexValue: normalizedAuthIndex })
    .catch(() => undefined);

  return await page
    .evaluate(installSource, { authIndexValue: normalizedAuthIndex })
    .catch(() => ({
      authIndex: normalizedAuthIndex,
      installedAt: null,
      eventCount: 0,
    }));
}
