import { expect, test } from "@playwright/test";
import { installConsoleApiMocks } from "./console.e2e.mocks";

const storagePath = `C:\\Gateway\\credentials\\${"provider-directory\\".repeat(12)}pool`;
const notification = `https://example.invalid/${"refill/".repeat(40)}tasks/claim`;
const inquiry = `https://example.invalid/${"inquiry/".repeat(40)}provider`;

test("validates pool bounds, keeps secrets out of cancelled drafts and copies complete endpoints", async ({ page }, testInfo) => {
  await page.clock.install();
  await page.setViewportSize({ width: testInfo.project.use.isMobile ? 320 : 1024, height: 900 });
  const state = await installConsoleApiMocks(page);
  const fixture = state.routeConfig.routeConfig.document.providers[0];
  if (!fixture || typeof fixture !== "object") throw new Error("Provider fixture is missing");
  Object.assign(fixture, {
    label: "NVIDIA", preset: "nvidia-openai", pool_target_size: 100,
    credential_storage_path: storagePath,
  });
  await page.route("**/v1/internal/gateway/credential-pool-refill", (route) => route.fulfill({
    json: { refill: {
      enabled: true, streamKey: "synthetic-refill", notificationIntervalSeconds: 60,
      defaultLeaseSeconds: 120, maxLeaseSeconds: 600, revisionId: "r1-deadbeefcafe",
      providers: [{
        providerId: "managed-provider", providerLabel: "NVIDIA", targetSize: 100,
        credentialCount: 1, activeCredentialCount: 1, deficit: 99, needsRefill: true,
        autoRefillEnabled: false, directDriverConfigured: false, notificationEnabled: true,
        inquiryEnabled: true, userRequestEnabled: true, outstandingTaskId: null,
        outstandingTaskState: null, notificationApi: notification, inquiryApi: inquiry,
        credentialStoragePath: storagePath, storagePasswordConfigured: true, archiveStoragePath: null,
        archivedCredentialCount: 4, permanentDeleteEnabled: false, revisionId: "r1-deadbeefcafe",
      }], recentTasks: [],
    } },
  }));
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", { value: {
      writeText: async (value: string) => { (window as unknown as { copied: string }).copied = value; },
    } });
  });
  await page.goto("/ui/");
  await page.getByLabel("管理密钥", { exact: true }).fill("gateway-admin-token");
  await page.getByRole("button", { name: "登录", exact: true }).click();
  await page.getByRole("navigation", { name: "Gateway console navigation" })
    .getByRole("button", { name: "凭据池", exact: true }).click();
  const opener = page.getByRole("button", { name: "服务商设置 · NVIDIA" });
  await opener.click();
  const dialog = page.getByRole("dialog", { name: "服务商设置" });
  const refill = dialog.getByRole("region", { name: "补号与存储" });

  const minimum = refill.getByRole("spinbutton", { name: "NVIDIA 最小可用池" });
  await minimum.fill("-1");
  await minimum.press("Enter");
  await expect(refill.getByRole("alert")).toContainText("最小池须为 0–100 的整数");
  await page.clock.runFor(1_500);
  expect(state.commitRequests).toEqual([]);
  // Long URLs must still fit and the copy buttons must remain usable even with a validation error.
  for (const [label, expected] of [["补号通知", notification], ["信息查询", inquiry]]) {
    const display = refill.getByTitle(expected, { exact: true });
    await expect(display).toHaveText(expected);
    expect(await display.evaluate((element) => element.scrollWidth > element.clientWidth)).toBe(true);
    await refill.getByRole("button", { name: `复制 NVIDIA ${label} API` }).click();
    await expect.poll(() => page.evaluate(() => (window as unknown as { copied: string }).copied)).toBe(expected);
  }
  await expect(refill.getByRole("link")).toHaveCount(0);
  expect(await dialog.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(1);
  if (process.env.GATEWAY_E2E_CAPTURE_CARDS === "1") {
    await dialog.screenshot({ animations: "disabled", path: `output/playwright/inline-edit/${testInfo.project.name}/validation.png` });
  }
  await minimum.fill("0");
  await minimum.press("Enter");
  await expect(refill.getByRole("alert")).toHaveCount(0);
  await expect.poll(() => state.lastCommitRequest?.document.providers[0]).toMatchObject({
    id: "managed-provider", pool_min_size: 0,
  });

  const passwordOpener = refill.getByRole("button", { name: "编辑 NVIDIA 存储密码" });
  const password = refill.getByLabel("NVIDIA 存储密码", { exact: true });
  const syntheticPassword = "discarded-test-secret";
  await passwordOpener.click();
  await expect(password).toHaveAttribute("type", "password");
  await password.fill(syntheticPassword);
  await refill.getByRole("button", { name: "取消", exact: true }).click();
  await expect(password).toHaveCount(0);
  await passwordOpener.click();
  await expect(password).toHaveValue("");
  await refill.getByRole("button", { name: "取消", exact: true }).click();

  const storageOpener = refill.getByRole("button", { name: "存储", exact: true });
  await storageOpener.click();
  const storage = page.getByRole("dialog", { name: "补号存储连接" });
  await expect(storage.getByRole("tab", { name: "本地", selected: true })).toBeFocused();
  const path = storage.getByLabel("目录路径", { exact: true });
  await expect(path).toHaveValue(storagePath);
  await path.fill(`${storagePath}-cancelled`);
  await storage.getByRole("button", { name: "取消", exact: true }).click();
  await expect(storage).toHaveCount(0);
  await expect(storageOpener).toBeFocused();
  await storageOpener.click();
  await expect(path).toHaveValue(storagePath);
  await page.clock.runFor(1_500);
  expect(state.commitRequests).toHaveLength(1);
  await path.fill(`${storagePath}-saved`);
  await storage.getByRole("button", { name: "保存", exact: true }).click();
  await expect(storage).toHaveCount(0);
  await expect(refill.getByTitle(`${storagePath}-saved`, { exact: true })).toBeVisible();
  await expect(storageOpener).toBeFocused();
  await expect.poll(() => state.lastCommitRequest?.document.providers[0]).toMatchObject({
    id: "managed-provider", credential_storage_connection: { type: "local", path: `${storagePath}-saved` },
  });
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();
  await page.clock.runFor(1_500);
  expect(state.commitRequests).toHaveLength(2);
  expect(JSON.stringify(state.commitRequests)).not.toContain(syntheticPassword);
});
