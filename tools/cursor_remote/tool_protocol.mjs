// Only native MCP execution requests produce caller tool calls; text is never parsed as a call.
import { TextDecoderState, oneof } from "./protocol.mjs";
import { TextSession } from "./text_session.mjs";
import { field, fields, frame } from "./protobuf_wire.mjs";
import { ProbeError } from "./transport.mjs";
import { decodeMap, definitions, execIdentity, provider, resultFrame, scalar, toolContext, utf8, wireName } from "./tool_wire.mjs";

export class ToolDecoderState extends TextDecoderState {
  constructor(tools) {
    super();
    this.defs = definitions(tools);
    this.tools = new Map(tools.map((t) => [t.name, t]));
    this.session = new TextSession(toolContext(this.defs));
  }
  pending = null;
  calls = [];
  used = new Set();
  usedExec = new Set();
  controlCount = 0;
  lastExecTags = [];
  lastMcpShape = null;

  message(bytes) {
    const envelope = oneof(bytes, [[8, 2]], (tags) => { this.lastServerTags = tags; });
    if (!envelope) return;
    if (envelope.tag === 2) {
      const raw = fields(envelope.value);
      this.lastExecTags = raw.map((v) => v.tag).slice(0, 24);
      const action = oneof(envelope.value, [[1, 0], [15, 2], [19, 2], [55, 0], [57, 2], [58, 0], [59, 0]]);
      if ([11, 36, 42].includes(action?.tag)) {
        if (this.turnEnded || ++this.controlCount > 128) throw new ProbeError("invalid_mcp_lifecycle");
        this.events.add(`exec:${action.tag}`);
        const args = fields(action.value), identity = execIdentity(raw);
        if (action.tag === 36) {
          if (args.some((v) => ![1, 2, 3].includes(v.tag)) ||
              args.filter((v) => v.tag === 1).some((v) => v.wire !== 2 || utf8(v.value, 256) !== provider) ||
              scalar(args, 2, 0, 0n) > 1n || scalar(args, 3, 0, 0n) > 2n) {
            throw new ProbeError("unsupported_mcp_state_request");
          }
          const server = Buffer.concat([field(1, provider), field(2, provider), ...this.defs.map((d) => field(5, d))]);
          this.replies.push(frame(field(2, Buffer.concat([identity, field(36, field(1, field(1, server)))]))));
          return;
        }
        if (action.tag === 42) {
          const allowed = utf8(scalar(args, 1)) === provider && this.tools.has(utf8(scalar(args, 2)));
          this.replies.push(frame(field(2, Buffer.concat([identity, field(42, field(1, allowed ? 1 : 0))]))));
          return;
        }
        const name = utf8(scalar(args, 5), 64), callId = utf8(scalar(args, 3), 256);
        const suppliedName = utf8(scalar(args, 1)), suppliedProvider = utf8(scalar(args, 4));
        const server = utf8(scalar(args, 9, 2, Buffer.alloc(0)), 256) || suppliedProvider;
        const alias = [...this.tools.keys()].find((key) => wireName(key) === suppliedName);
        const execution = identity.toString("hex");
        this.lastMcpShape = { tags: args.map((v) => v.tag), declaredName: this.tools.has(name),
          wireNameMatch: suppliedName === wireName(name), bareNameMatch: suppliedName === name,
          providerMatch: suppliedProvider === provider, providerEmpty: suppliedProvider === "",
          callIdPresent: !!callId.trim(), pending: !!this.pending, duplicate: this.used.has(callId),
          serverMatch: server === provider, approvalOnly: scalar(args, 7, 0, 0n) !== 0n };
        // Official SDK 1.4.2 cjs/977.js resolves (serverIdentifier || providerIdentifier,
        // toolName) first; name is only a conflict check when it matches a declared alias.
        if (!this.tools.has(name) || suppliedProvider !== provider || server !== provider ||
            (alias !== undefined && alias !== name) || !callId.trim() ||
            this.pending || this.used.has(callId) || this.used.size >= 64 ||
            this.usedExec.has(execution) ||
            args.some((v) => ![1, 2, 3, 4, 5, 7, 8, 9, 11, 12].includes(v.tag)) ||
            scalar(args, 7, 0, 0n) !== 0n) throw new ProbeError("undeclared_or_duplicate_tool");
        const argumentsJson = JSON.stringify(decodeMap(action.value));
        if (Buffer.byteLength(argumentsJson) > 65536) throw new ProbeError("tool_arguments_too_large");
        const call = { callId, name, arguments: argumentsJson };
        this.used.add(callId);
        this.usedExec.add(execution);
        this.pending = { call, identity };
        // Snapshot at the protobuf handoff, not after the transport chunk. Later
        // frames in the same chunk belong to the next phase, even under backpressure.
        this.calls.push({ ...call, ...this.takePhase() });
        return;
      }
    }
    if (envelope.tag === 1) {
      const update = oneof(envelope.value, [[25, 0]]);
      // UI progress is not authority to execute. Only exec.mcp_args above can emit a call.
      if ([2, 3, 7, 15, 27].includes(update?.tag)) {
        if (this.turnEnded) throw new ProbeError("invalid_mcp_lifecycle");
        this.events.add(`update:${update.tag}`);
        return;
      }
      if (update?.tag === 14 && this.pending) throw new ProbeError("tool_pending_at_turn_end");
    }
    super.message(bytes);
  }
  takeCalls() { return this.calls.splice(0); }
  receipt() { return { ...super.receipt(), lastExecTags: this.lastExecTags, lastMcpShape: this.lastMcpShape }; }
  complete(callId, output) {
    if (!this.pending || this.pending.call.callId !== callId || this.endStream) {
      throw new ProbeError("unexpected_tool_result");
    }
    const reply = resultFrame(this.pending.identity, output);
    this.pending = null;
    return reply;
  }
  close() {
    super.close();
    this.pending = null;
    this.calls.length = 0;
  }
}
