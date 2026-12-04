import fs from "node:fs/promises";
import https from "node:https";
import path from "node:path";
import { WebSocketServer } from "ws";
import { requireGeminiCanvasOrigin, tryWebUrl } from "./gemini-canvas-google-url.mjs";
import { loadOrCreateTlsCertificate } from "./gemini-canvas-browser-pool-tls.mjs";
import { diagnosticUrl } from "./gemini-canvas-browserless-response.mjs";
import {
  resolveGeminiCanvasManualLiveVendorProfileObjectKey,
  resolveGeminiCanvasStorageRoot,
} from "./gemini-canvas-runtime-paths.mjs";

const DEFAULT_BROWSER_POOL_BASE_URL = process.env.GEMINI_CANVAS_BROWSER_POOL_BASE_URL?.trim() || "http://127.0.0.1:42321";
const DEFAULT_PROGRAM_PAGE_URL = process.env.GEMINI_CANVAS_PROGRAM_PAGE_URL?.trim() || "https://gemini.google.com/canvas";
const DEFAULT_PROGRAM_URL = process.env.GEMINI_CANVAS_PROGRAM_URL?.trim() || "https://gemini.google.com/app/4abc4e7577b6149f";
const DEFAULT_APP_PATH = process.env.GEMINI_CANVAS_PROGRAM_APP_PATH?.trim() || "/app/4abc4e7577b6149f";
const DEFAULT_RUNTIME_STATE_OBJECT_KEY =
  process.env.GEMINI_CANVAS_PROGRAM_RUNTIME_STATE_OBJECT_KEY?.trim()
  || resolveGeminiCanvasManualLiveVendorProfileObjectKey(resolveGeminiCanvasStorageRoot());
const DEFAULT_SHARE_ID = process.env.GEMINI_CANVAS_PROGRAM_SHARE_ID?.trim() || "fe24c455a570";
const DEFAULT_MODEL = process.env.GEMINI_CANVAS_PROGRAM_NO_KEY_MODEL?.trim() || "gemini-3-flash-preview";
const DEFAULT_HOST = "127.0.0.1";
const DEFAULT_PORT = 9998;

function timestampId() {
  return new Date().toISOString().replace(/[:.]/g, "-");
}

async function ensureDir(dir) {
  await fs.mkdir(dir, { recursive: true });
}

async function postJson(url, body, timeoutMs = 120000) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const response = await fetch(url, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
      signal: controller.signal,
      redirect: "error",
    });
    await response.body?.cancel();
    return { status: response.status, ok: response.ok };
  } finally {
    clearTimeout(timer);
  }
}

async function run() {
  const pool = tryWebUrl(DEFAULT_BROWSER_POOL_BASE_URL);
  if (!pool || !["127.0.0.1", "[::1]"].includes(pool.hostname)) {
    throw new Error("The no-key diagnostic requires a loopback browser pool");
  }
  const pageUrl = requireGeminiCanvasOrigin(DEFAULT_PROGRAM_PAGE_URL).href;
  const programUrl = requireGeminiCanvasOrigin(DEFAULT_PROGRAM_URL).href;
  if (!/^[a-zA-Z0-9._-]+$/.test(DEFAULT_MODEL)) throw new Error("Invalid Gemini model");
  const outDir = path.resolve(
    process.cwd(),
    "output",
    `gemini_canvas_program_app_ws_no_key_${timestampId()}`,
  );
  await ensureDir(outDir);

  const summary = {
    ok: false,
    browserPoolBaseUrl: pool.origin,
    shareId: DEFAULT_SHARE_ID,
    pageUrl: diagnosticUrl(pageUrl),
    canvasProgramUrl: diagnosticUrl(programUrl),
    appPath: DEFAULT_APP_PATH,
    model: DEFAULT_MODEL,
    wsEndpoint: `wss://${DEFAULT_HOST}:${DEFAULT_PORT}`,
    bootstrap: null,
    connection: null,
    bodyLength: 0,
    error: null,
    wsEvents: [],
    wsClose: null,
  };

  let requestResolve;
  let requestReject;
  const requestPromise = new Promise((resolve, reject) => {
    requestResolve = resolve;
    requestReject = reject;
  });
  // The socket may fail while the bootstrap POST is still being awaited.
  requestPromise.catch(() => {});

  const { cert, key } = await loadOrCreateTlsCertificate(DEFAULT_HOST);
  const httpsServer = https.createServer({ cert, key });
  const wss = new WebSocketServer({ server: httpsServer, maxPayload: 2 * 1024 * 1024 });

  await new Promise((resolve, reject) => {
    httpsServer.once("error", reject);
    httpsServer.listen(DEFAULT_PORT, DEFAULT_HOST, resolve);
  });

  wss.on("connection", (ws, req) => {
    summary.connection = {
      remoteAddress: req.socket.remoteAddress,
      connectedAt: new Date().toISOString(),
    };

    const requestId = `canvas_no_key_${Date.now()}`;
    const requestSpec = {
      event_type: "proxy_request",
      request_id: requestId,
      request_attempt_id: `${requestId}_attempt_1`,
      request_attempt_number: 1,
      streaming_mode: "fake",
      method: "POST",
      path: `v1beta/models/${DEFAULT_MODEL}:generateContent`,
      url: `https://generativelanguage.googleapis.com/v1beta/models/${DEFAULT_MODEL}:generateContent`,
      headers: {
        "content-type": "application/json",
      },
      body: JSON.stringify({
        contents: [
          {
            role: "user",
            parts: [{ text: "Reply with exactly: ok" }],
          },
        ],
      }),
    };
    ws.send(JSON.stringify(requestSpec));

    let responseStatus = null;
    let bodyLength = 0;
    const pushWsEvent = (event) => {
      summary.wsEvents.push({
        t: new Date().toISOString(),
        ...event,
      });
      if (summary.wsEvents.length > 80) {
        summary.wsEvents.shift();
      }
    };

    ws.on("message", (raw) => {
      let payload;
      try {
        payload = JSON.parse(String(raw));
      } catch {
        requestReject(new Error("invalid_ws_payload"));
        return;
      }
      if (payload?.request_id !== requestId ||
          !["response_headers", "chunk", "stream_close", "error"].includes(payload.event_type)) {
        return;
      }
      const status = Number.isInteger(payload.status) && payload.status >= 100 && payload.status <= 599
        ? payload.status : null;
      pushWsEvent({
        event_type: payload.event_type,
        status,
        chunkLength: typeof payload.data === "string" ? payload.data.length : null,
      });
      switch (payload.event_type) {
        case "response_headers":
          responseStatus = status;
          break;
        case "chunk":
          if (typeof payload.data === "string") {
            bodyLength += Buffer.byteLength(payload.data);
          }
          break;
        case "stream_close":
          requestResolve({
            status: responseStatus ?? 502,
            bodyLength,
          });
          break;
        case "error":
          summary.error = {
            status: status ?? 500,
            message: "proxy_request_failed",
          };
          requestResolve({
            status: status ?? 500,
            bodyLength,
            error: summary.error,
          });
          break;
        default:
          break;
      }
    });

    ws.on("error", () => {
      pushWsEvent({ event_type: "ws_error" });
      requestReject(new Error("diagnostic_websocket_error"));
    });
    ws.on("close", (code) => {
      summary.wsClose = { code };
      pushWsEvent({
        event_type: "ws_close",
        status: code,
      });
    });
  });

  let deadline;
  try {
    const bootstrapBody = {
      operation: "bootstrap_program",
      runtimeStateObjectKey: DEFAULT_RUNTIME_STATE_OBJECT_KEY,
      shareId: DEFAULT_SHARE_ID,
      baseUrl: "https://gemini.google.com",
      canvasProgramUrl: programUrl,
      appPath: DEFAULT_APP_PATH,
      pageUrl,
      discoveryOnly: true,
      launchCanvasProxyPreview: true,
      bootstrapOperation: "text",
    };
    summary.bootstrap = await postJson(new URL("/invoke", pool.origin), bootstrapBody, 180000);
    if (!summary.bootstrap.ok) throw new Error("browser_pool_bootstrap_failed");

    const result = await Promise.race([
      requestPromise,
      new Promise((_, reject) => {
        deadline = setTimeout(
          () => reject(new Error("canvas_app_ws_no_key_timeout")),
          120000,
        );
      }),
    ]);

    summary.ok = !result.error && result.status >= 200 && result.status < 300;
    summary.finalStatus = result.status;
    summary.bodyLength = result.bodyLength;
    if (!summary.error && result.error) {
      summary.error = result.error;
    }
  } catch {
    summary.ok = false;
    summary.error = {
      message: "Gemini Canvas websocket diagnostic failed.",
    };
  } finally {
    clearTimeout(deadline);
    for (const ws of wss.clients) ws.terminate();
    await new Promise((resolve) => wss.close(resolve));
    await new Promise((resolve) => httpsServer.close(resolve));
  }

  await fs.writeFile(
    path.join(outDir, "summary.json"),
    JSON.stringify(summary, null, 2),
    "utf8",
  );
  console.log(JSON.stringify({
    ok: summary.ok,
    outDir,
    finalStatus: summary.finalStatus ?? null,
    error: summary.error ?? null,
    bodyLength: summary.bodyLength,
  }, null, 2));
}

run().catch(() => {
  console.error("Could not start Gemini Canvas websocket diagnostic.");
  process.exit(1);
});
