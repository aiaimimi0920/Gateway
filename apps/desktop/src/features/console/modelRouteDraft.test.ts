import { describe, expect, it } from "vitest";
import type { ConsoleRouteDocument } from "../../api/contracts";
import { buildModelFallbackEdges, detectModelFallbackCycle } from "./modelFallbackChain";
import { rewriteModelReferences } from "./modelRouteDraft";

it("rewrites pre-route mapping targets without renaming caller-facing sources", () => {
  const group = {
    id: "default",
    pre_model_mappings: { external: "old", new: "old", old: "other" },
  };
  const document = { providers: [], aliases: {}, model_routes: [], account_groups: [group] };
  rewriteModelReferences(document, "old", "new");
  expect(group.pre_model_mappings).toEqual({ external: "new", old: "other" });
  rewriteModelReferences(document, "new", null);
  expect(group.pre_model_mappings).toEqual({ old: "other" });
});

describe("model reference renaming", () => {
  it("keeps both old and destination entitlement restrictions when renaming", () => {
    const group = { disabled_models: ["old", "new"], model_rules: {
      old: { disabled_provider_ids: ["a"] }, new: { disabled_provider_ids: ["b"] },
    } };
    rewriteModelReferences({providers: [], aliases: {}, model_routes: [], account_groups: [group]}, "old", "new");
    expect(group).toEqual({disabled_models: ["new"], model_rules: {new: {disabled_provider_ids: ["a", "b"]}}});
  });
  it("preserves a prototype-named model as an own mapping without changing object prototypes", () => {
    const provider = {
      id: "configured-provider",
      supported_models: ["source"],
      credentials: [{ supported_models: ["source", "other"] }],
      model_map: { source: "upstream-model", other: "other-upstream" },
    };
    const document: ConsoleRouteDocument = {
      providers: [provider], model_routes: [], aliases: { answer: "source" },
    };
    const prototype = Object.getPrototypeOf(provider.model_map);

    rewriteModelReferences(document, "source", "__proto__");

    expect(Object.getOwnPropertyDescriptor(provider.model_map, "__proto__")?.value).toBe("upstream-model");
    expect(Object.getPrototypeOf(provider.model_map)).toBe(prototype);
    expect(Object.keys(provider.model_map)).toEqual(["other", "__proto__"]);
    expect(provider.supported_models).toEqual(["__proto__"]);
    expect(provider.credentials[0]?.supported_models).toEqual(["__proto__", "other"]);
    expect(document.aliases.answer).toBe("__proto__");
    expect(JSON.parse(JSON.stringify(provider.model_map))).toEqual({
      other: "other-upstream", ["__proto__"]: "upstream-model",
    });
  });

  it("rewrites or cleans up fallback_model references and detects direct, multi-hop, and alias cycles", () => {
    const document: ConsoleRouteDocument = {
      providers: [{ id: "p1" }],
      model_routes: [
        { pattern: "gpt-6.1-sol", provider_ids: ["p1"], fallback_model: "gpt-5.4" },
        { pattern: "virtual-sol", provider_ids: [], fallback_model: "gpt-5.4" },
      ],
      aliases: {},
    };
    rewriteModelReferences(document, "gpt-5.4", "gpt-5.5");
    expect(document.model_routes[0]).toMatchObject({ fallback_model: "gpt-5.5" });
    expect(document.model_routes[1]).toMatchObject({ fallback_model: "gpt-5.5" });

    rewriteModelReferences(document, "gpt-5.5", null);
    expect(document.model_routes).toHaveLength(1);
    expect(document.model_routes[0]).toEqual({ pattern: "gpt-6.1-sol", provider_ids: ["p1"] });

    const edges = buildModelFallbackEdges(
      [
        { model: "gpt-6.1-sol", fallbackModel: "gpt-5.4" },
        { model: "gpt-5.4", fallbackModel: "sol-alias" },
      ],
      { "sol-alias": "gpt-5.3-codex" },
    );
    expect(detectModelFallbackCycle(edges, "gpt-6.1-sol", "gpt-6.1-sol")).toEqual([
      "gpt-6.1-sol",
      "gpt-6.1-sol",
    ]);
    expect(
      detectModelFallbackCycle(edges, "gpt-5.3-codex", "gpt-6.1-sol", {
        "sol-alias": "gpt-5.3-codex",
      }),
    ).toEqual(["gpt-5.3-codex", "gpt-6.1-sol", "gpt-5.4", "sol-alias"]);
    expect(detectModelFallbackCycle(edges, "gpt-5.3-codex", "o4-mini")).toBeNull();
  });
});
