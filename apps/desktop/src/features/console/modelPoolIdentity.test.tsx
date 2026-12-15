import { NeuroProvider } from "@neuro/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import type { ConsoleRouteDocument } from "../../api/contracts";
import { automaticPoolId, compilePoolIds } from "./modelPoolIdentity";
import { buildModelPoolDirectory, modelRouteChainsFromRows } from "./modelPoolViewModel";
import { modelRouteDraftRowsFromDocument } from "./modelRouteDraft";
import { editPoolRows, renamePool } from "./modelPoolPolicy";
import { upsertModelDialogToDocument } from "./modelPoolMutations";
import { ModelPoolWorkspace } from "./ModelPoolWorkspace";
import { buildRouteAccountCatalog } from "./routeDocumentAccountCatalog";
import { visibleModelCards } from "./poolCardView";

function document(): ConsoleRouteDocument {
  return {
    providers: [
      { id: "official", supported_models: ["gpt-5.4", "gpt-5.4-mini"] },
      { id: "relay", credentials: [
        { id: "one", supported_models: ["openai/gpt-5.4", "GPT_5.4"] },
        { id: "two", supported_models: ["openai/gpt-5.4"] },
      ] },
      { id: "web", supported_models: ["openai-gpt-5.4"] },
    ],
    model_routes: [
      { pattern: "gpt-5.4", provider_ids: ["relay", "official"], priority: 42,
        pool: { disabled_provider_ids: ["official"] } },
      { pattern: "openai/gpt-5.4", provider_ids: ["relay"], priority: 10 },
    ],
    aliases: {},
  };
}

function directory(doc: ConsoleRouteDocument) {
  const rows = modelRouteDraftRowsFromDocument(doc);
  const cards = buildModelPoolDirectory(buildRouteAccountCatalog(doc), modelRouteChainsFromRows(rows),
    undefined, ["official", "relay", "web"], undefined, undefined, doc.aliases);
  return { cards, rows };
}

it("only groups known names and preserves version and channel qualifiers", () => {
  expect(automaticPoolId("anthropic/claude-opus-4.6")).toBe("claude-opus-4-6");
  expect(automaticPoolId("models/gemini-3.1-pro-preview")).toBe("gemini-3.1-pro-preview");
  expect(automaticPoolId("OPENAI-GPT_5_4")).toBe("gpt-5.4");
  for (const id of ["org/gpt-5.4", "openai/gpt-5.4:free", "gpt-54", "gpt-5.40",
    "gpt-5.4-mini", "gpt-5.4-2026-03-05", "custom_ID", "gemini-web-chat"]) {
    expect(automaticPoolId(id)).toBe(id);
  }
});

it("combines GLM spellings and keeps each DeepSeek revision's routing independent", () => {
  const base = "deepseek-v4.1-flash";
  const doc: ConsoleRouteDocument = {
    providers: [
      { id: "official", supported_models: ["glm-5.2", base, base + "-1017"] },
      { id: "relay", supported_models: ["智谱/GLM-5.2", "z-ai/glm-5.2", "ds-v4.1-flash-1017"] },
      { id: "web", supported_models: ["zai-glm-5-2", "glm-5-2", "deepseek-v4-1-flash-1214"] },
    ],
    aliases: {},
    model_routes: [
      { pattern: "智谱/GLM-5.2", provider_ids: ["relay"], pool: {} },
      { pattern: base + "-1017", provider_ids: ["official", "relay"], pool: { disabled_provider_ids: ["relay"] } },
    ],
  };
  const { cards } = directory(doc);
  expect(cards.map((c) => c.model)).toEqual([base, base + "-1017", base + "-1214", "glm-5.2"]);
  expect(cards.map((c) => c.enabledAccountCount)).toEqual([1, 1, 1, 3]);
  expect(cards[3].chain.map((l) => l.providerId)).toEqual(["relay", "official", "web"]);
  expect(cards[3].chain[0].upstreamIds).toEqual(["智谱/GLM-5.2", "z-ai/glm-5.2"]);
});

it("requires an explicit matching revision before joining six and four digit wire dates", () => {
  const upstreamModel = "deepseek-v4-1-flash-261017";
  const resolve = (model: string) => compilePoolIds([], () => false,
    new Map([["relay", [{ model, upstreamModel }]]]))(upstreamModel);
  expect(resolve("deepseek-v4.1-flash-1017")).toBe("deepseek-v4.1-flash-1017");
  expect(resolve("deepseek-v4.1-flash-1214")).toBe("deepseek-v4.1-flash-261017");
  expect(resolve("deepseek-v4.1-flash")).toBe("deepseek-v4.1-flash-261017");
});

it("limits namespace and version rules to recognized families", () => {
  for (const [raw, id] of [
    ["@cf/openai/gpt-oss-20b", "gpt-oss-20b"],
    ["@cf/zai-org/glm-5.3", "glm-5.3"],
    ["alibaba/qwen-3-14b", "qwen3-14b"],
    ["anthropic/claude-fable-5.1", "claude-fable-5-1"],
    ["minimaxai-minimax-m3-1-flash", "minimax-m3.1-flash"],
    ["bytedance-seed/seed-2-1-turbo", "seed-2.1-turbo"],
    ["mistralai/mistral-medium-3-5", "mistral-medium-3.5"],
    ["amazon/nova-pro-v1", "nova-pro-1.0"],
    ["perplexity/sonar-pro", "perplexity-sonar-pro"],
  ]) expect(automaticPoolId(raw)).toBe(id);
  for (const raw of ["智谱/GLM-5.2-专用", "未知/GLM-5.2", "智谱/DeepSeek-V4.1-Flash",
    "deepseek/deepseek-v4.1-flash:batch", "~deepseek/deepseek-flash-latest",
    "@cf/custom/glm-5.2", "openrouter/auto"]) expect(automaticPoolId(raw)).toBe(raw);
});

it("merges native routes, counts credentials once, and keeps provider switches on reorder and refresh", () => {
  const doc = document();
  const { cards, rows } = directory(doc);
  expect(cards.map((card) => card.model)).toEqual(["gpt-5.4", "gpt-5.4-mini"]);
  expect(cards[0]).toMatchObject({ accountCount: 4, enabledAccountCount: 3 });
  expect(cards[0].chain.map((link) => link.providerId)).toEqual(["relay", "official", "web"]);
  expect(cards[0].chain[0].upstreamIds).toEqual(["openai/gpt-5.4", "GPT_5.4"]);
  expect(visibleModelCards(cards, { sort: "default", query: "openai/gpt-5.4" })).toEqual([cards[0]]);
  const saved = editPoolRows(rows, cards[0], { order: ["web", "relay", "official"] });
  expect(saved).toHaveLength(1);
  doc.model_routes = saved.map((row) => row.route);
  doc.providers.push({ id: "new", supported_models: ["gpt-5.4"] });
  const refreshed = directory(doc).cards[0];
  expect(refreshed.chain.map((link) => link.providerId)).toEqual(["web", "relay", "official", "new"]);
  expect(refreshed.chain[2].disabled).toBe(true);
  expect(directory(doc).cards[1].enabledAccountCount).toBe(1);
});

it("renames a pool without rewriting provider or credential selections", () => {
  const doc = document();
  doc.providers.push({ id: "manual", credentials: [
    { id: "m", model_selection: { manual: ["gpt-5.4"], fetched: [] } },
  ] });
  doc.aliases = { coding: "gpt-5.4" };
  const before = structuredClone(doc.providers);
  const { cards, rows } = directory(doc);
  renamePool(doc, rows, cards[0], "shared");
  expect(doc.providers).toEqual(before);
  expect(doc.aliases.coding).toBe("shared");
  expect(directory(doc).cards.map((card) => card.model)).toEqual(["gpt-5.4-mini", "shared"]);
});

it("merges an existing wire ID into a new pool without inventing an upstream ID", () => {
  const doc = document();
  const before = structuredClone(doc.providers);
  upsertModelDialogToDocument(doc, null, "compact", ["official"], null, ["gpt-5.4-mini"]);
  expect(doc.providers).toEqual(before);
  const { cards, rows } = directory(doc);
  expect(cards[0].model).toBe("compact");
  expect(cards[0].chain[0].upstreamIds).toEqual(["gpt-5.4-mini"]);
  doc.model_routes = editPoolRows(rows, cards[0], { members: [] }).map((r) => r.route);
  expect(directory(doc).cards.some((c) => c.model === "gpt-5.4-mini")).toBe(true);
});

it("exposes each provider, native ID, and independent accessible switch", async () => {
  const user = userEvent.setup();
  const toggle = vi.fn();
  const { cards } = directory(document());
  render(<NeuroProvider><ModelPoolWorkspace t={(_zh, en) => en} models={cards} editorLocked={false}
    onMoveProvider={vi.fn()} onToggleProvider={toggle} onResetChain={vi.fn()} onEditModel={vi.fn()}
    onDeleteModel={vi.fn()} onToggleEnabled={vi.fn()} /></NeuroProvider>);
  await user.click(screen.getByRole("button", { name: "gpt-5.4" }));
  expect(screen.getByText(/openai\/gpt-5\.4, GPT_5\.4/)).toBeVisible();
  const input = screen.getByRole("switch", { name: /Enable .*official.* for gpt-5\.4/i });
  expect(input).not.toBeChecked();
  await user.click(input);
  expect(toggle).toHaveBeenCalledWith("gpt-5.4", "official", true);
});

it("honors manual identity overrides and wildcard boundaries", () => {
  const doc = document();
  doc.model_routes = [{ pattern: "openai/gpt-5.4", provider_ids: ["relay"], pool: { members: ["openai/gpt-5.4"] } }];
  expect(directory(doc).cards.some((card) => card.model === "openai/gpt-5.4")).toBe(true);
  doc.model_routes = [{ pattern: "openai/*", provider_ids: ["relay"] }];
  expect(directory(doc).cards.some((card) => card.model === "openai/gpt-5.4")).toBe(true);
  doc.model_routes = [{ pattern: "gpt-5.4", provider_ids: ["relay"], pool: { members: ["custom"] } }];
  doc.providers.push({ id: "other", supported_models: ["custom"] });
  expect(directory(doc).cards[0].chain.some((link) => link.providerId === "other")).toBe(true);
});
