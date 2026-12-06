import { expect, test } from "@playwright/test";
import { installConsoleApiMocks } from "./console.e2e.mocks";

test.describe("Gateway web console", () => {
  test("bootstraps the administrator flow in a real browser", async ({ page }) => {
    const state = await installConsoleApiMocks(page, true);

    await page.goto("/ui/");

    await expect(page.getByRole("heading", { name: "初始化管理员" })).toBeVisible();
    await page.getByLabel(/^管理密钥$/).fill("gateway-admin-token");
    await page.getByLabel("确认管理密钥", { exact: true }).fill("gateway-admin-token");
    await page.getByRole("button", { name: "创建", exact: true }).click();

    await expect(
      page.getByRole("navigation", { name: "Gateway console navigation" }),
    ).toBeVisible();
    await expect.poll(() => state.bootstrappedTokens).toEqual(["gateway-admin-token"]);
    await expect.poll(() => state.verifiedTokens).toEqual(["gateway-admin-token"]);
  });

  test("opens the current settings workspace after management login", async ({
    page,
  }) => {
    await installConsoleApiMocks(page);

    await page.goto("/ui/");
    await page.getByLabel("管理密钥", { exact: true }).fill("gateway-admin-token");
    await page.getByRole("button", { name: "登录" }).click();

    const rail = page.getByRole("navigation", { name: "Gateway console navigation" });
    await expect(rail).toBeVisible();
    const utility = page.getByRole("navigation", { name: /辅助导航/ });
    await utility.getByRole("button", { name: /设置/ }).click();
    await expect(page.getByRole("tablist", { name: "设置分类" })).toBeVisible();
    await expect(page.getByRole("radiogroup", { name: "主题", exact: true })).toBeVisible();
  });
});
