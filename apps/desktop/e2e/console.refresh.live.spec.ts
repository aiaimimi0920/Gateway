import { expect, test } from "@playwright/test";
import { signIntoLiveConsole } from "./console.live.helpers";

test("refresh discards an entitlement pool edit without committing to the live runtime", async ({
  page,
}) => {
  test.skip(process.env.GATEWAY_LIVE_DISPOSABLE_FIXTURE !== "1", "Use the isolated Gateway console runner");
  const token = process.env.GATEWAY_LIVE_MANAGEMENT_TOKEN;
  if (!token) throw new Error("GATEWAY_LIVE_MANAGEMENT_TOKEN is required");
  const configPath = "/v1/internal/gateway/console/route-config";
  let commits = 0;
  await page.route(`**${configPath}`, (route) => {
    if (route.request().method() !== "PUT") return route.continue();
    commits++;
    // Even if autosave regresses, this read-only scenario must never persist its draft.
    return route.abort();
  });
  const routeRead = () => page.waitForResponse((response) =>
    new URL(response.url()).pathname === configPath && response.request().method() === "GET",
  );
  const initial = routeRead();
  await signIntoLiveConsole(page, token);
  const first = await initial;
  expect(first.ok()).toBe(true);
  const etag = first.headers().etag;
  expect(etag).toBeTruthy();
  await page.getByRole("navigation", { name: "Gateway console navigation" })
    .getByRole("button", { name: "权益池", exact: true }).click();
  const enabled = page.getByRole("switch", { name: "default 启用状态" });
  await expect(enabled).toBeChecked();
  // Freeze autosave until refresh completes. Keyboard activation does not need
  // animation frames to pass Playwright's pointer stability check.
  const now = new Date();
  await page.clock.install({ time: now });
  await page.clock.pauseAt(new Date(now.getTime() + 1_000));
  await expect(enabled).toBeVisible();
  await expect(enabled).toBeEnabled();
  await enabled.press("Space");
  await expect(enabled).not.toBeChecked();
  const refresh = routeRead();
  const refreshButton = page.getByRole("button", { name: "刷新", exact: true });
  await expect(refreshButton).toBeVisible();
  await expect(refreshButton).toBeEnabled();
  await refreshButton.press("Enter");
  const latest = await refresh;
  expect([200, 304]).toContain(latest.status());
  expect(latest.headers().etag).toBe(etag);
  await expect(enabled).toBeChecked();
  await page.clock.runFor(1_500);
  expect(commits).toBe(0);
});
