import { expect, test } from "@playwright/test";
import { installConsoleApiMocks } from "./console.e2e.mocks";

test("reorders model channels with the keyboard and persists the new routing order", async ({ page }) => {
  const state = await installConsoleApiMocks(page);
  const model = "refactor-model";
  state.routeConfig.routeConfig.document = {
    providers: ["first", "second"].map((id) => ({
      id, label: `Fixture ${id}`, preset: "openai",
      base_url: `https://${id}.example.invalid`, supported_models: [model],
      credentials: [{ id: `${id}-credential`, account_name: `Fixture ${id} account` }],
    })),
    model_routes: [{ pattern: model, provider_ids: ["first", "second"] }],
    aliases: {},
  };
  // The console's account catalog comes from the summary API, independently of drafts.
  await page.route("**/v1/internal/gateway/account-groups", async (route) => {
    await route.fulfill({
      json: {
        summary: {
          routeConfigRevision: "r1-deadbeefcafe", source: "e2e", accountGroups: [],
          accounts: ["first", "second"].map((id) => ({
            id: `${id}:${id}-credential`, displayName: `Fixture ${id} account`,
            providerId: id, providerLabel: `Fixture ${id}`, providerPreset: "openai",
            credentialId: `${id}-credential`, baseUrl: `https://${id}.example.invalid`,
            mode: "credential", enabled: true, supportedModels: [model], groupIds: [],
          })),
          providers: ["first", "second"].map((id) => ({
            id, label: `Fixture ${id}`, preset: "openai",
            baseUrl: `https://${id}.example.invalid`,
            accountIds: [`${id}:${id}-credential`], supportedModels: [model],
          })),
        },
      },
    });
  });
  await page.goto("/ui/");
  await page.getByLabel("管理密钥", { exact: true }).fill("gateway-admin-token");
  await page.getByRole("button", { name: "登录" }).click();
  await page.getByRole("navigation", { name: "Gateway console navigation" })
    .getByRole("button", { name: /模型池/ }).click();

  const table = page.getByRole("table", { name: "模型目录" });
  const expand = table.getByRole("button", { name: model, exact: true });
  const handles = table.getByRole("button", { name: /^拖动调整 Fixture .* 顺序$/ });
  await expect(handles).toHaveCount(0);
  await expand.press("Enter");
  await expect(expand).toHaveAttribute("aria-expanded", "true");
  await expect(handles.first()).toHaveAccessibleName("拖动调整 Fixture first 顺序");
  const second = table.getByRole("button", { name: "拖动调整 Fixture second 顺序" });
  await second.press("ArrowUp");
  await expect(handles.first()).toHaveAccessibleName("拖动调整 Fixture second 顺序");
  await expect(second).toBeFocused();
  await expect.poll(() => state.lastCommitRequest?.document.model_routes).toContainEqual(
    expect.objectContaining({ pattern: model, provider_ids: ["second", "first"] }),
  );
});
