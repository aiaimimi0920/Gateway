import { expect, type Page } from "@playwright/test";

export async function signIntoLiveConsole(page: Page, managementToken: string) {
  await page.goto("/ui/");
  await expect(page.getByRole("heading", { name: "登录", exact: true })).toBeVisible();
  await page.getByLabel("管理密钥", { exact: true }).fill(managementToken);
  await page.getByRole("button", { name: "登录", exact: true }).click();
  await expect(page.getByRole("navigation", { name: "Gateway console navigation" })).toBeVisible();
}
