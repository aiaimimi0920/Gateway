/**
 * Focused repo-side helper.
 *
 * Opens a persistent Gemini browser profile so the user can manually log in and
 * trigger one real image generation. The script captures the actual upstream
 * requests/responses made by the page and prints a compact JSON summary.
 */

import { chromium } from "playwright-core";
import { existsSync, mkdirSync } from "node:fs";
import path from "node:path";
import { isUnderHost, tryWebUrl } from "./gemini-canvas-google-url.mjs";
import { diagnosticUrl } from "./gemini-canvas-browserless-response.mjs";

const WINDOWS_BROWSER_PATHS = [
  process.env.GEMINI_CANVAS_BROWSER_EXECUTABLE_PATH,
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
].filter(Boolean);

const executablePath = WINDOWS_BROWSER_PATHS.find((candidate) => existsSync(candidate));
if (!executablePath) {
  console.error(JSON.stringify({ ok: false, message: "No Chromium-compatible browser found." }));
  process.exit(1);
}

const now = new Date();
const stamp = [
  now.getFullYear(),
  String(now.getMonth() + 1).padStart(2, "0"),
  String(now.getDate()).padStart(2, "0"),
  "-",
  String(now.getHours()).padStart(2, "0"),
  String(now.getMinutes()).padStart(2, "0"),
  String(now.getSeconds()).padStart(2, "0"),
].join("");

const relativeKey = `credential-runtime/gemini-canvas-profile/live-probe-${stamp}/user-data`;
const storageRoot = path.resolve(
  process.cwd(),
  process.env.AI_GATEWAY_OBJECT_STORAGE_LOCAL_DIR ?? ".runtime/ai-gateway-objects",
);
const userDataDir = path.join(storageRoot, ...relativeKey.split("/"));
mkdirSync(userDataDir, { recursive: true });

const interestingRequests = [];
const interestingResponses = [];

const matchesInterestingUrl = (value) => {
  const url = tryWebUrl(value);
  return url?.protocol === "https:" && !url.port &&
    (url.hostname === "geminiweb-pa.clients6.google.com" || isUnderHost(url.hostname, "googleapis.com"));
};

const isInterestingMutation = (url, method) => {
  const lowered = tryWebUrl(url)?.pathname.toLowerCase() ?? "";
  return (
    method === "POST" &&
    (lowered.includes("generatecontent") ||
      lowered.includes("streamgeneratecontent") ||
      lowered.includes(":predict") ||
      lowered.includes("/predict") ||
      lowered.includes("imagen"))
  );
};

const remember = (items, item) => {
  if (items.length === 200) items.shift();
  items.push(item);
};

console.log("[live-probe] Opening persistent Gemini browser profile.");
console.log(`[live-probe] Profile dir: ${userDataDir}`);
console.log("[live-probe] Please log in if needed, then manually generate one image in Gemini.");
console.log("[live-probe] The script will capture the first real upstream generation request and stop.");

const context = await chromium.launchPersistentContext(userDataDir, {
  executablePath,
  headless: false,
  locale: "zh-CN",
  args: [
    "--disable-blink-features=AutomationControlled",
    "--disable-dev-shm-usage",
    "--no-first-run",
    "--no-default-browser-check",
  ],
});

const page = context.pages()[0] ?? (await context.newPage());
let resolveDone;
const done = new Promise((resolve) => {
  resolveDone = resolve;
});
let settled = false;
const finish = (payload) => {
  if (settled) return;
  settled = true;
  resolveDone(payload);
};

page.on("request", (request) => {
  const url = request.url();
  if (!matchesInterestingUrl(url)) return;
  const item = {
    method: request.method(),
    url: diagnosticUrl(url),
  };
  remember(interestingRequests, item);
  if (isInterestingMutation(url, request.method())) {
    finish({
      type: "request",
      item,
    });
  }
});

page.on("response", (response) => {
  const url = response.url();
  if (!matchesInterestingUrl(url)) return;
  const request = response.request();
  const item = {
    method: request.method(),
    url: diagnosticUrl(url),
    status: response.status(),
  };
  remember(interestingResponses, item);
  if (isInterestingMutation(url, request.method())) {
    finish({
      type: "response",
      item,
    });
  }
});

await page.goto("https://gemini.google.com/app", {
  waitUntil: "domcontentloaded",
  timeout: 60_000,
});

const timeoutId = setTimeout(() => {
  finish({
    type: "timeout",
  });
}, 20 * 60 * 1000);

const result = await done;
clearTimeout(timeoutId);

console.log(
  JSON.stringify(
    {
      ok: true,
      runtimeStateObjectKey: relativeKey,
      absolutePath: userDataDir,
      currentUrl: diagnosticUrl(page.url()),
      trigger: result,
      interestingRequests,
      interestingResponses,
      note: "Focused persistent-profile network probe only.",
    },
    null,
    2,
  ),
);

await context.close().catch(() => undefined);
