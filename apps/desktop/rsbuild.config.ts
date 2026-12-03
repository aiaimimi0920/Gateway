import { defineConfig } from "@rsbuild/core";
import { pluginReact } from "@rsbuild/plugin-react";
import { randomUUID } from "node:crypto";
import { existsSync } from "node:fs";
import { rm } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { publishWebDist } from "./tools/publish-web-dist.mjs";

const target = process.env.GATEWAY_UI_TARGET === "web" ? "web" : "tauri";
const isWeb = target === "web";
const stagedPublish = isWeb;
const desktopRoot = path.dirname(fileURLToPath(import.meta.url));
const webStagingRoot = `dist/web-staging-${process.pid}-${randomUUID()}`;
const webStagingPath = path.join(desktopRoot, webStagingRoot);
const webDistRoot = stagedPublish ? webStagingRoot : "dist/web";
const pruneLive =
  isWeb &&
  (process.env.GATEWAY_WEB_PRUNE_LIVE === "1" ||
    !process.argv.includes("--watch"));
// Bind-mounted sources (dev Docker on Windows/macOS) deliver no inotify events,
// so the watcher has to poll inside containers or when explicitly requested.
// Native host dev uses OS file events to avoid 1s full-tree polling churn.
const rawWatchPollEnv = process.env.GATEWAY_WEB_WATCH_POLL_MS?.trim();
const watchPollEnv = Number.parseInt(rawWatchPollEnv ?? "", 10);
const useWatchPolling = Boolean(rawWatchPollEnv) || existsSync("/.dockerenv");
const watchPollInterval =
  Number.isFinite(watchPollEnv) && watchPollEnv > 0 ? watchPollEnv : 1000;

const plugins = [pluginReact()];
if (stagedPublish) {
  plugins.push({
    name: "gateway-web-staged-publish",
    setup(api) {
      api.onAfterBuild(async ({ stats }) => {
        if (!stats || stats.hasErrors()) {
          return;
        }
        await publishWebDist({
          stagingDir: webStagingPath,
          liveDir: path.join(desktopRoot, "dist", "web"),
          readyFile: path.join(desktopRoot, "dist", ".gateway-web-ready"),
          pruneLive,
        });
      });
      api.onCloseBuild(async () => {
        await rm(webStagingPath, {
          recursive: true,
          force: true,
          maxRetries: 5,
          retryDelay: 100,
        });
      });
    },
  });
}

export default defineConfig({
  plugins,
  performance: isWeb ? {
    chunkSplit: {
      strategy: "split-by-size", minSize: 32_000, maxSize: 220_000,
      forceSplitting: { "vendor-react": /[\\/]node_modules[\\/](?:react|react-dom|scheduler)[\\/]/ },
    },
  } : undefined,
  source: {
    entry: {
      index: isWeb ? "./src/main.tsx" : "./src/main-tauri.tsx",
    },
    define: {
      __GATEWAY_UI_TARGET__: JSON.stringify(target),
      __GATEWAY_LOCAL_PORT__: "4200",
      __GATEWAY_MANAGEMENT_LOGIN_REQUIRED__: JSON.stringify(
        process.env.GATEWAY_DEVTEST_ISOLATED !== "1",
      ),
    },
  },
  html: {
    title: "Neuro Gateway",
    favicon: "./public/favicon.svg",
    mountId: "root",
  },
  output: {
    assetPrefix: isWeb ? "/ui/" : "./",
    cleanDistPath: true,
    distPath: {
      root: isWeb ? webDistRoot : "dist/tauri",
    },
  },
  server: {
    port: 1425,
    strictPort: true,
  },
  tools: {
    rspack: {
      watchOptions: {
        ...(useWatchPolling ? { poll: watchPollInterval } : {}),
        ignored: ["**/node_modules/**", "**/dist/**", "**/target/**"],
      },
    },
  },
});
