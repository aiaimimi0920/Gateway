// Keeps one native Run open while the HTTP caller executes each declared function.
import { ToolDecoderState } from "./tool_protocol.mjs";
import { toolRequest } from "./tool_wire.mjs";
import { endpoints, ProbeError } from "./transport.mjs";

export async function executeTools(input, prepared, { authorize, sent, tool, continued, signal }) {
  const { token, model, options, checked } = prepared;
  if (typeof tool !== "function" || typeof continued !== "function") throw new ProbeError("tool_channel_required");
  const decoder = new ToolDecoderState(input.tools);
  const abort = new AbortController();
  const stopped = AbortSignal.any([signal, abort.signal]);
  let send, pending, queued, failure, active = false;
  const start = (call) => {
    active = true;
    pending = Promise.resolve().then(async () => {
      const result = await tool(call);
      stopped.throwIfAborted();
      if (result.command !== "continue" || result.callId !== call.callId) throw new ProbeError("unexpected_tool_result");
      await send(decoder.complete(call.callId, result.output));
      stopped.throwIfAborted();
      active = false;
      continued();
    }).catch((error) => { failure = error; abort.abort(); }).finally(() => {
      pending = undefined;
      // The peer can consume a result before local drain completes. Preserve IPC receipt order.
      if (queued && !failure && !abort.signal.aborted) {
        const next = queued; queued = undefined; start(next);
      }
    });
  };
  try {
    const response = await checked(endpoints.run, {
      ...options, signal: stopped, timeoutMs: 300000, duplex: true,
      headers: { authorization: `Bearer ${token}`, "content-type": "application/connect+proto",
        accept: "application/connect+proto", "connect-protocol-version": "1", "connect-accept-encoding": "identity" },
      body: toolRequest(model, input.prompt, decoder.defs, 2, input.images),
      beforeSend: authorize, onSent: sent, onWritable: (write) => { send = write; },
      onChunk: (chunk) => {
        if (failure) throw failure;
        decoder.push(chunk);
        for (const call of decoder.takeCalls()) {
          const next = { ...call, requestedModel: model };
          if (queued) throw new ProbeError("concurrent_tool_call");
          if (pending) queued = next;
          else start(next);
        }
        return decoder.takeReplies();
      },
    });
    if (active || queued) throw new ProbeError("remote_end_during_tool_wait");
    if (failure) throw failure;
    if (response.status !== 200) throw new ProbeError("inference_http_error", response.status);
    return { ...decoder.finish(), requestedModel: model };
  } catch (error) { throw failure ?? error; }
  finally { abort.abort(); queued = undefined; decoder.close(); }
}
