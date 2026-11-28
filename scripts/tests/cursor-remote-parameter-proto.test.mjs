import test from "node:test";
import assert from "node:assert/strict";
import { field } from "../../tools/cursor_remote/protobuf_wire.mjs";
import { parameterModelsResponse, readParameterModels } from "../../tools/cursor_remote/parameter_models_wire.mjs";
import { parameterSelectionSummary } from "../../tools/cursor_remote/model_selection.mjs";
import { ProbeError } from "../../tools/cursor_remote/transport.mjs";

const concat = (...items) => Buffer.concat(items);
const response = (body) => ({ status: 200, contentType: "application/proto", body });
const available = (...items) => response(field(2, concat(...items)));

test("official AvailableModels proto tags preserve default variant and optional presence", () => {
  const result = parameterModelsResponse(available(field(1, "default"), field(5, 1),
    field(30, Buffer.alloc(0)), field(8, field(1, "never-retain-tooltip"))));
  assert.deepEqual(result, { models: [{ name: "default", supportsAgent: true,
    legacySlugs: [], parameterDefinitions: [], variants: [{ isMaxMode: false, parameterValues: [] }] }] });
  const summary = parameterSelectionSummary(result, "default");
  assert.equal(summary.defaultVariants, 1);
  assert.equal(summary.defaultSupportsAgent, true);
  assert.equal(summary.defaultRequiresDataRetention, null);
  assert.ok(!JSON.stringify(result).includes("never-retain"));
});

test("proto preserves alias, parameter, retention and Max Mode blockers without rewriting", () => {
  const result = parameterModelsResponse(available(field(1, "default"), field(36, "auto"),
    field(29, field(1, "cost-control")), field(46, 1), field(5, 0),
    field(30, concat(field(3, 1), field(1, concat(field(1, "effort"), field(2, "high")))))));
  const summary = parameterSelectionSummary(result, "default");
  assert.equal(summary.defaultParameterDefinitions, 1);
  assert.equal(summary.defaultVariantParameterValues, 1);
  assert.equal(summary.defaultVariantMaxMode, true);
  assert.equal(summary.defaultRequiresDataRetention, true);
  assert.equal(summary.defaultSupportsAgent, false);
  assert.equal(parameterSelectionSummary(result, "auto").defaultNeedsMapping, true);
});

test("malformed or duplicate selected protobuf fields never become qualifying defaults", () => {
  for (const body of [
    field(1, 1), concat(field(1, "default"), field(1, "default")), field(5, 2),
    concat(field(5, 0), field(5, 1)), field(46, "false"), field(36, 1),
    field(1, Buffer.from([0xff])), field(29, Buffer.from([0xff])),
    field(30, field(1, concat(field(1, "id"), field(1, "other")))),
    field(30, concat(field(3, 0), field(3, 1))), field(30, field(1, field(2, 1))),
  ]) assert.throws(() => parameterModelsResponse(response(field(2, body))), ProbeError);
  const bytes = field(2, concat(field(1, "default"), field(30, field(3, 0))));
  assert.throws(() => parameterModelsResponse(response(bytes.subarray(0, -1))), ProbeError);
  assert.throws(() => parameterModelsResponse(response(field(2, 1))), ProbeError);
});

test("only complete successful unary protobuf is parsed; errors have fixed safe labels", async () => {
  for (const result of [
    { ...response(Buffer.alloc(0)), status: 403 },
    { ...response(Buffer.from('{"models":[')), contentType: "application/json" },
    response(Buffer.alloc(512 * 1024 + 1)), response(Buffer.from([0xff])),
  ]) {
    let calls = 0;
    await assert.rejects(readParameterModels("synthetic", {}, async () => { calls++; return result; }),
      (error) => error instanceof ProbeError && error.operation === "parameter_models");
    assert.equal(calls, 1);
  }
  assert.deepEqual(parameterModelsResponse(response(Buffer.alloc(0))), { models: [] });
});
