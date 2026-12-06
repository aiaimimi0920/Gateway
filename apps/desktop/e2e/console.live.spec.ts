import { expect, test, type APIRequestContext, type Page } from "@playwright/test";
import { signIntoLiveConsole } from "./console.live.helpers";

const routeConfigPath = "/v1/internal/gateway/console/route-config";
const revisionsPath = "/v1/internal/gateway/console/revisions";

type RouteDocument = {
  providers: Array<{ id: string; base_url?: string }>;
  model_routes: Array<{ pattern: string; provider_ids: string[] }>;
};

type RouteConfig = {
  revision: { id: string };
  document: RouteDocument;
  secrets: Array<{ path: string; configured: boolean }>;
};

function requiredEnvironment(name: string): string {
  const value = process.env[name];
  if (!value?.trim()) throw new Error(`Missing fixture environment variable: ${name}`);
  return value;
}

function loopbackOrigin(value: string): string {
  const url = new URL(value);
  if (url.protocol !== "http:" || url.hostname !== "127.0.0.1" || !url.port ||
      url.username || url.password || url.pathname !== "/" || url.search || url.hash) {
    throw new Error("The mutating test requires a dedicated HTTP loopback fixture origin");
  }
  return url.origin;
}

async function readJson<T>(
  request: APIRequestContext,
  url: string,
  headers: Record<string, string>,
): Promise<T> {
  const response = await request.get(url, { headers });
  expect(response.ok(), `GET ${new URL(url).pathname}: HTTP ${response.status()}`).toBe(true);
  return await response.json() as T;
}

async function addProvider(page: Page, id: string, upstreamBaseUrl: string) {
  await page.getByRole("button", { name: "添加服务商", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "添加服务商" });
  await dialog.getByRole("button", { name: "自定义", exact: true }).click();
  await dialog.getByRole("button", { name: "custom-api", exact: true }).click();
  await dialog.getByLabel("Provider ID", { exact: true }).fill(id);
  await dialog.getByLabel("名称", { exact: true }).fill(id);
  await dialog.getByLabel("Base URL", { exact: true }).fill(upstreamBaseUrl);
  await dialog.getByRole("checkbox", { name: "同时添加首个账号" }).check();
  await dialog.getByLabel("API Key", { exact: true }).fill(requiredEnvironment("GATEWAY_LIVE_UPSTREAM_TOKEN"));
  await dialog.getByRole("button", { name: "添加", exact: true }).click();
  await expect(dialog).toBeHidden();
}

async function addModel(page: Page, provider: string, model: string) {
  await page.getByRole("navigation", { name: "Gateway console navigation" })
    .getByRole("button", { name: "模型池", exact: true }).click();
  await page.getByRole("button", { name: "添加模型", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "添加模型" });
  await dialog.getByRole("textbox", { name: "模型名称" }).fill(model);
  await dialog.getByRole("button", { name: `添加 ${provider}`, exact: true }).click();
  await dialog.getByRole("button", { name: "添加", exact: true }).click();
  await expect(dialog).toBeHidden();
}

test("persists browser provider and model changes, routes a fixture request and reapplies the archived configuration", async ({
  page, request, baseURL,
}) => {
  test.skip(process.env.GATEWAY_LIVE_DISPOSABLE_FIXTURE !== "1", "Use the isolated Gateway console runner");
  const apiBase = loopbackOrigin(requiredEnvironment("GATEWAY_LIVE_API_BASE_URL"));
  expect(new URL(baseURL ?? "").origin).toBe(apiBase);
  const managementToken = requiredEnvironment("GATEWAY_LIVE_MANAGEMENT_TOKEN");
  const auth = { "x-management-token": managementToken };
  const apiAuth = { Authorization: `Bearer ${requiredEnvironment("GATEWAY_LIVE_API_TOKEN")}` };
  const seedProvider = requiredEnvironment("GATEWAY_LIVE_EXPECT_PROVIDER_ID");
  const seedModel = requiredEnvironment("GATEWAY_LIVE_EXPECT_MODEL");
  const addedProvider = requiredEnvironment("GATEWAY_LIVE_EXPECT_ADDED_PROVIDER_ID");
  const model = requiredEnvironment("GATEWAY_LIVE_CHAT_MODEL");
  const expectedText = requiredEnvironment("GATEWAY_LIVE_CHAT_EXPECT_TEXT");
  const upstreamBaseUrl = loopbackOrigin(requiredEnvironment("GATEWAY_LIVE_UPSTREAM_BASE_URL"));
  expect(upstreamBaseUrl).not.toBe(apiBase);
  const routeConfigUrl = apiBase + routeConfigPath;
  const getActive = async () =>
    (await readJson<{ routeConfig: RouteConfig }>(request, routeConfigUrl, auth)).routeConfig;
  const getModelIds = async () => {
    const models = await readJson<{ data: Array<{ id: string }> }>(request, `${apiBase}/v1/models`, apiAuth);
    return models.data.map(({ id }) => id);
  };

  const seed = await getActive();
  expect(seed.document.providers.map(({ id }) => id)).toContain(seedProvider);
  const initialModels = await getModelIds();
  expect(initialModels).toContain(seedModel);
  expect(initialModels).not.toContain(model);

  await test.step("create a provider and add its model through the current console", async () => {
    await signIntoLiveConsole(page, managementToken);
    await page.getByRole("navigation", { name: "Gateway console navigation" })
      .getByRole("button", { name: "凭据池", exact: true }).click();
    await expect(page.getByRole("table", { name: "凭据池列表" })).toContainText(seedProvider);
    await addProvider(page, addedProvider, upstreamBaseUrl);
    await expect.poll(async () => (await getActive()).document.providers, { timeout: 12_000 }).toContainEqual(
      expect.objectContaining({ id: addedProvider, base_url: upstreamBaseUrl }),
    );
    await addModel(page, addedProvider, model);
    await expect.poll(async () => (await getActive()).document.model_routes, { timeout: 12_000 }).toContainEqual(
      expect.objectContaining({ pattern: model, provider_ids: [addedProvider] }),
    );
    await expect.poll(getModelIds).toContain(model);
  });

  await test.step("complete a real Gateway request against the loopback upstream", async () => {
    const response = await request.post(`${apiBase}/v1/chat/completions`, {
      headers: apiAuth,
      data: { model, messages: [{ role: "user", content: "Say fixture" }], stream: false },
    });
    expect(response.ok(), `Chat fixture returned HTTP ${response.status()}`).toBe(true);
    expect(await response.json()).toMatchObject({
      model,
      choices: [{ message: { content: expect.stringContaining(expectedText) }, finish_reason: "stop" }],
    });
  });

  // The runner disposes the whole fixture on failure; archive replay is a test
  // assertion, not teardown that could mask the original browser failure.
  await test.step("read the original archive and reapply it through the route-config API", async () => {
    const active = await getActive();
    expect(active.revision.id).not.toBe(seed.revision.id);
    const revisions = await readJson<{ revisions: unknown[] }>(request, apiBase + revisionsPath, auth);
    expect(revisions.revisions).toContainEqual(expect.objectContaining({
      revision: expect.objectContaining({ id: seed.revision.id }),
      active: false, hasArchive: true,
    }));
    const archive = await readJson<{ routeConfig: RouteConfig; active: boolean; hasArchive: boolean }>(
      request, `${apiBase}${revisionsPath}/${encodeURIComponent(seed.revision.id)}`, auth,
    );
    expect(archive).toMatchObject({ active: false, hasArchive: true });
    expect(archive.routeConfig.revision.id).toBe(seed.revision.id);
    expect(archive.routeConfig.document).toEqual(seed.document);
    const restored = await request.put(routeConfigUrl, {
      headers: auth,
      data: {
        expectedRevision: active.revision.id,
        document: archive.routeConfig.document,
        secretPatches: seed.secrets.filter(({ configured }) => configured)
          .map(({ path }) => ({ path, operation: "keep" })),
      },
    });
    expect(restored.ok(), `Archive reapply returned HTTP ${restored.status()}`).toBe(true);
    const current = await getActive();
    expect(current.revision.id).not.toBe(active.revision.id);
    expect(current.document).toEqual(seed.document);
    const models = await getModelIds();
    expect(models).toContain(seedModel);
    expect(models).not.toContain(model);
  });
});
