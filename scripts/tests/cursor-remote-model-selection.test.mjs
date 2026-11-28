import test from "node:test";
import assert from "node:assert/strict";
import { inspectModelSelection, parameterSelectionSummary } from "../../tools/cursor_remote/model_selection.mjs";
import { endpoints } from "../../tools/cursor_remote/transport.mjs";
import { projectReceipt } from "../../tools/cursor_remote/receipt.mjs";
import { field } from "../../tools/cursor_remote/protobuf_wire.mjs";

test("parameterized alias evidence is separate from model rewriting and execution eligibility", () => {
  const result = parameterSelectionSummary({ models: [
    { name: "selected-private-name", legacySlugs: ["default"], parameterDefinitions: [{}], variants: [{}, {}] },
    { name: "default", legacy_slugs: [] },
  ] }, "default");
  assert.deepEqual(result, { parameterizedCount: 2, defaultNameMatches: 1, defaultAliasMatches: 1,
    defaultNeedsMapping: true, defaultParameterDefinitions: 1, defaultVariants: 2,
    defaultVariantParameterValues: 0, defaultVariantMaxMode: false,
    defaultSupportsAgent: null, defaultRequiresDataRetention: null });
  assert.ok(!JSON.stringify(result).includes("selected-private-name"));
  assert.equal(projectReceipt("model_selection", { ...result, token: "secret" }).token, undefined);
});

test("malformed mapping metadata cannot silently become empty or a unique alias", () => {
  for (const value of [null, [], { models: null }, { models: {} }, { models: [null] },
    { models: [{ name: "x", legacySlugs: {} }] },
    { models: [{ name: "x", legacySlugs: ["default"], legacy_slugs: [] }] },
    { models: [{ name: "default", parameterDefinitions: "bad" }] },
    { models: [{ name: "default", variants: [null] }] },
    { models: [{ name: "default", variants: [{ isMaxMode: "false" }] }] },
    { models: [{ name: "default", variants: [{ isMaxMode: true }, { isMaxMode: "false" }] }] },
    { models: [{ name: "default", variants: [{ parameterValues: [{}] }] }] },
    { models: [{ name: "default", requiresDataRetention: "false" }] }]) {
    assert.throws(() => parameterSelectionSummary(value, "default"), { code: "invalid_selection_metadata" });
  }
});

test("zero parameter definitions do not conceal nonempty default variant parameters or Max Mode", () => {
  const result = parameterSelectionSummary({ models: [{ name: "default", supportsAgent: false,
    requires_data_retention: true, variants: [{ is_max_mode: true,
      parameter_values: [{ id: "private", value: "private-value" }] }] }] }, "default");
  assert.equal(result.defaultParameterDefinitions, 0);
  assert.equal(result.defaultVariantParameterValues, 1);
  assert.equal(result.defaultVariantMaxMode, true);
  assert.equal(result.defaultSupportsAgent, false);
  assert.equal(result.defaultRequiresDataRetention, true);
  assert.ok(!JSON.stringify(result).includes("private"));
});

test("CLI contract uses AiService rather than silently replacing AgentService endpoints", async () => {
  const calls = [];
  const result = await inspectModelSelection("fixture", { defaultModel: "default" }, {}, async (url, options) => {
    calls.push(url);
    const value = url === endpoints.cliModels ? { models: [{ modelId: "auto" }] }
      : url === endpoints.cliDefaultModel ? { model: { modelId: "auto" } }
        : { models: [{ name: "auto", variants: [] }] };
    if (url === endpoints.parameterModels) {
      assert.equal(options.headers["content-type"], "application/proto");
      assert.deepEqual(options.body, Buffer.from([0x28, 1, 0x38, 1]));
      return { status: 200, contentType: "application/proto", body: field(2, field(1, "auto")) };
    }
    return { status: 200, contentType: "application/json", body: Buffer.from(JSON.stringify(value)) };
  });
  assert.equal(result.sameDefaultSelector, false);
  assert.equal(result.cliSelectorSafe, true);
  assert.equal(result.selectionMappingImplemented, false);
  assert.deepEqual(calls, [endpoints.cliModels, endpoints.cliDefaultModel, endpoints.parameterModels]);
  assert.equal(calls.includes(endpoints.run), false);
});
