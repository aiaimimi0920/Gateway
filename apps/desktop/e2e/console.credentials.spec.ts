import { expect, test, type Page } from "@playwright/test";
import { installConsoleApiMocks } from "./console.e2e.mocks";

async function openCredentialDirectory(page: Page) {
  await page.goto("/ui/");
  await page.getByLabel("管理密钥", { exact: true }).fill("gateway-admin-token");
  await page.getByRole("button", { name: "登录", exact: true }).click();
  await page.getByRole("navigation", { name: "Gateway console navigation" })
    .getByRole("button", { name: "凭据池", exact: true }).click();
}

test("opens provider pool settings from the credential table and restores focus", async ({ page }, testInfo) => {
  await page.clock.install();
  const state = await installConsoleApiMocks(page);
  const fixture = state.routeConfig.routeConfig.document.providers[0];
  if (!fixture || typeof fixture !== "object") throw new Error("Provider fixture is missing");
  Object.assign(fixture, { label: "NVIDIA", preset: "nvidia-openai", pool_target_size: 100 });
  await openCredentialDirectory(page);

  const table = page.getByRole("table", { name: "凭据池列表" });
  const expand = table.getByRole("button", { name: "NVIDIA API", exact: true });
  const opener = table.getByRole("button", { name: "服务商设置 · NVIDIA" });
  const dialog = page.getByRole("dialog", { name: "服务商设置" });
  await expect(expand).toHaveAttribute("aria-expanded", "false");
  await expand.press("Enter");
  await expect(expand).toHaveAttribute("aria-expanded", "true");
  await expand.press("Space");
  await expect(expand).toHaveAttribute("aria-expanded", "false");
  await expect(dialog).toBeHidden();
  await opener.press("Enter");
  await expect(dialog).toBeVisible();
  for (const name of ["连接与适配器", "补号与存储", "删除与归档"]) {
    await expect(dialog.getByRole("region", { name })).toBeVisible();
  }
  await expect(dialog.getByText("4 归档", { exact: true })).toBeVisible();
  if (process.env.GATEWAY_E2E_CAPTURE_CARDS === "1") {
    await dialog.screenshot({
      animations: "disabled",
      path: `output/playwright/provider-settings-${testInfo.project.name}.png`,
    });
  }

  const storageOpener = dialog.getByRole("button", { name: "存储", exact: true });
  await storageOpener.click();
  const storage = page.getByRole("dialog", { name: "补号存储连接" });
  await storage.getByRole("tab", { name: "WebDAV" }).click();
  await storage.getByLabel("服务地址").fill("http://localhost:9999/dav");
  await storage.getByRole("button", { name: "保存", exact: true }).click();
  await expect(storage.getByRole("alert")).toContainText("HTTP 会明文");
  await storage.getByLabel("服务地址").fill("https://storage.example.invalid/dav");
  await storage.getByLabel("相对目录").fill("gateway");
  await storage.getByLabel("WebDAV 用户名").fill("fixture-user");
  await storage.getByLabel("WebDAV 密码", { exact: true }).fill("synthetic-fixture-secret");
  if (process.env.GATEWAY_E2E_CAPTURE_CARDS === "1") {
    await storage.screenshot({ animations: "disabled", path: `output/playwright/provider-cloud-webdav-${testInfo.project.name}.png` });
  }
  await storage.getByRole("button", { name: "取消", exact: true }).click();
  await expect(storage).toHaveCount(0);
  await expect(storageOpener).toBeFocused();

  const archiveOpener = dialog.getByRole("button", { name: "归档", exact: true });
  await archiveOpener.click();
  const archive = page.getByRole("dialog", { name: "归档连接" });
  await archive.getByRole("tab", { name: "S3" }).click();
  await archive.getByLabel("服务地址").fill("https://storage.example.invalid");
  await archive.getByLabel("Bucket", { exact: true }).fill("fixture-bucket");
  await archive.getByLabel("Access Key ID", { exact: true }).fill("synthetic-id");
  await archive.getByLabel("Secret Access Key", { exact: true }).fill("synthetic-secret");
  if (process.env.GATEWAY_E2E_CAPTURE_CARDS === "1") {
    await archive.screenshot({ animations: "disabled", path: `output/playwright/provider-cloud-s3-${testInfo.project.name}.png` });
  }
  await archive.getByRole("button", { name: "取消", exact: true }).click();
  await expect(archive).toHaveCount(0);
  await expect(archiveOpener).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();
  // Run past the route draft's 1,200 ms autosave, not just until the dialog closes.
  await page.clock.runFor(1_500);
  expect(state.commitRequests).toEqual([]);
});

test("bounds provider rows, preserves expansion across pages and finds providers outside the current page", async ({ page }) => {
  await page.clock.install();
  const state = await installConsoleApiMocks(page);
  const providersFixture = Array.from({ length: 49 }, (_, index) => {
    const serial = String(index + 1).padStart(2, "0");
    return {
      id: `site-${serial}`, label: `Fixture Site ${serial}`, preset: "openai",
      base_url: `https://site-${serial}.example.invalid`, supported_models: ["gpt-5.4"],
      credentials: [{ id: `credential-${serial}`, account_name: `Fixture Credential ${serial}`, api_key: "synthetic-key" }],
    };
  });
  state.routeConfig.routeConfig.document.providers = providersFixture;
  // Catalog inventory is a separate read API, not derived from the route draft by the browser.
  const accounts = providersFixture.flatMap((provider) => provider.credentials.map((credential) => ({
    id: `${provider.id}:${credential.id}`, displayName: credential.account_name,
    providerId: provider.id, providerLabel: provider.label, providerPreset: provider.preset,
    credentialId: credential.id, baseUrl: provider.base_url, mode: "credential",
    enabled: true, supportedModels: provider.supported_models, groupIds: [],
  })));
  await page.route("**/v1/internal/gateway/account-groups", (route) => route.fulfill({
    json: { summary: {
      routeConfigRevision: state.routeConfig.routeConfig.revision.id,
      source: "e2e", accountGroups: [], accounts,
      providers: providersFixture.map((provider) => ({
        id: provider.id, label: provider.label, preset: provider.preset, baseUrl: provider.base_url,
        accountIds: provider.credentials.map(({ id }) => `${provider.id}:${id}`),
        supportedModels: provider.supported_models,
      })),
    } },
  }));
  await openCredentialDirectory(page);

  const table = page.getByRole("table", { name: "凭据池列表" });
  const providers = table.locator("[data-provider-row]");
  const first = table.getByRole("button", { name: "Fixture Site 01 API", exact: true });
  const firstCredential = table.getByRole("button", { name: "Fixture Credential 01", exact: true });
  await expect(providers).toHaveCount(24);
  await expect(firstCredential).toHaveCount(0);
  await first.click();
  await expect(firstCredential).toBeVisible();

  const next = page.getByRole("button", { name: "下一页", exact: true });
  await next.click();
  await expect(providers).toHaveCount(24);
  await expect(table.getByRole("button", { name: "Fixture Site 25 API" })).toBeVisible();
  await expect(firstCredential).toHaveCount(0);
  await next.click();
  await expect(providers).toHaveCount(1);
  await expect(table.getByRole("button", { name: "Fixture Site 49 API" })).toBeVisible();
  await expect(next).toBeDisabled();

  const search = page.getByRole("searchbox", { name: "搜索凭据" });
  await search.fill("Fixture Site 25");
  await expect(providers).toHaveCount(1);
  await table.getByRole("button", { name: "Fixture Site 25 API", exact: true }).click();
  await expect(table.getByRole("button", { name: "Fixture Credential 25", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "清除搜索" }).click();
  await expect(search).toHaveValue("");
  await expect(providers).toHaveCount(24);
  await expect(first).toHaveAttribute("aria-expanded", "true");
  await expect(firstCredential).toBeVisible();
  await expect(page.getByRole("button", { name: "1", exact: true })).toHaveAttribute("aria-current", "page");
  await page.clock.runFor(1_500);
  expect(state.commitRequests).toEqual([]);
});
