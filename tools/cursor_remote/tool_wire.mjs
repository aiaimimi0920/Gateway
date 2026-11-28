// Pinned agent.v1 MCP descriptors. Tools belong to the HTTP caller, never this host.
import { randomUUID } from "node:crypto";
import { field, fields, frame } from "./protobuf_wire.mjs";
import { ProbeError } from "./transport.mjs";
import { userMessage } from "./user_message.mjs";

const fail = () => { throw new ProbeError("invalid_mcp_message"); };
export const provider = "gateway";
export function scalar(raw, tag, wire = 2, fallback) {
  const found = raw.filter((v) => v.tag === tag);
  if (!found.length) return fallback;
  if (found.length !== 1 || found[0].wire !== wire) fail();
  return found[0].value;
}
export function utf8(value, max = 65536) {
  if (!Buffer.isBuffer(value) || value.length > max) fail();
  try { return new TextDecoder("utf-8", { fatal: true }).decode(value); }
  catch { fail(); }
}
function valueWire(value, depth = 0) {
  if (depth > 24) fail();
  if (value === null) return field(1, 0);
  if (typeof value === "boolean") return field(4, value ? 1 : 0);
  if (typeof value === "string") return field(3, value);
  if (typeof value === "number" && Number.isFinite(value)) {
    const bytes = Buffer.alloc(9); bytes[0] = 17; bytes.writeDoubleLE(value, 1); return bytes;
  }
  if (Array.isArray(value)) return field(6, Buffer.concat(value.map((v) => field(1, valueWire(v, depth + 1)))));
  if (value && typeof value === "object") return field(5, Buffer.concat(Object.entries(value)
    .map(([k, v]) => field(1, Buffer.concat([field(1, k), field(2, valueWire(v, depth + 1))])))));
  fail();
}
export function decodeValue(bytes, depth = 0) {
  if (depth > 24) fail();
  const list = fields(bytes);
  if (list.length !== 1) fail();
  const v = list[0];
  if (v.tag === 1 && v.wire === 0 && v.value === 0n) return null;
  if (v.tag === 2 && v.wire === 1) {
    const n = v.value.readDoubleLE();
    if (!Number.isFinite(n)) fail();
    return n;
  }
  if (v.tag === 3 && v.wire === 2) return utf8(v.value);
  if (v.tag === 4 && v.wire === 0 && v.value <= 1n) return v.value === 1n;
  if (v.tag === 5 && v.wire === 2) return decodeMap(v.value, 1, depth + 1);
  if (v.tag === 6 && v.wire === 2) return fields(v.value).map((item) => {
    if (item.tag !== 1 || item.wire !== 2) fail();
    return decodeValue(item.value, depth + 1);
  });
  fail();
}
export function decodeMap(bytes, tag = 2, depth = 0) {
  const result = Object.create(null);
  for (const item of fields(bytes).filter((v) => v.tag === tag)) {
    if (item.wire !== 2) fail();
    const pair = fields(item.value);
    if (pair.length !== 2) fail();
    const key = utf8(scalar(pair, 1), 256);
    if (Object.hasOwn(result, key)) fail();
    result[key] = decodeValue(scalar(pair, 2), depth + 1);
  }
  return result;
}
export function definitions(tools) {
  if (!Array.isArray(tools) || !tools.length || tools.length > 64) fail();
  const names = new Set();
  return tools.map((tool) => {
    if (!/^[A-Za-z_][A-Za-z0-9_-]{0,63}$/.test(tool.name) || names.has(tool.name) ||
        typeof tool.description !== "string" || tool.description.length > 32768 ||
        !tool.parameters || typeof tool.parameters !== "object" || Array.isArray(tool.parameters) ||
        Buffer.byteLength(JSON.stringify(tool.parameters)) > 32768) fail();
    names.add(tool.name);
    return Buffer.concat([field(1, wireName(tool.name)), field(2, tool.description),
      field(3, valueWire(tool.parameters)), field(4, provider), field(5, tool.name),
      field(6, JSON.stringify(tool.parameters))]);
  });
}
export const wireName = (name) => `mcp_${provider}_${name}`;
export function toolContext(defs) {
  return Buffer.concat([field(17, 0), field(24, 0), field(32, 0), field(35, 0),
    field(36, 1), ...defs.map((d) => field(7, d))]);
}
export function toolRequest(model, prompt, defs, mode = 2, images) {
  if (!/^[A-Za-z0-9][A-Za-z0-9._:/+-]{0,159}$/.test(model) || ![1, 2].includes(mode) ||
      typeof prompt !== "string" || Buffer.byteLength(prompt) > 65536) fail();
  const conversation = randomUUID();
  const user = userMessage(prompt, mode, images);
  const action = field(1, Buffer.concat([field(1, user), field(2, toolContext(defs))]));
  return frame(field(1, Buffer.concat([field(1, Buffer.alloc(0)), field(2, action),
    field(4, Buffer.concat(defs.map((d) => field(1, d)))), field(5, conversation),
    field(9, field(1, model)), field(16, conversation), field(25, randomUUID()), field(34, 0)])));
}
export function execIdentity(raw) {
  const id = scalar(raw, 1, 0, 0n), exec = scalar(raw, 15);
  if (id > 0xffffffffn) fail();
  return Buffer.concat([field(1, Number(id)), ...(exec ? [field(15, utf8(exec, 256))] : [])]);
}
export function resultFrame(identity, output) {
  if (typeof output !== "string" || Buffer.byteLength(output) > 65536) fail();
  // ExecClientMessage.mcp_result.success.content.text.text
  return frame(field(2, Buffer.concat([identity, field(11, field(1, field(1, field(1, field(1, output)))))])));
}
