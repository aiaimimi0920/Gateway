// Real loopback TLS/HTTP2 peers; no external network, accounts or persistent keys.
import test from "node:test";
import assert from "node:assert/strict";
import net from "node:net";
import tls from "node:tls";
import http2 from "node:http2";
import { once } from "node:events";
import { gzipSync } from "node:zlib";
import selfsigned from "selfsigned";
import { endpoints, parseJson, request } from "../../tools/cursor_remote/transport.mjs";
import { field, frame, textRequest, TextDecoderState } from "../../tools/cursor_remote/protocol.mjs";
import { ToolDecoderState } from "../../tools/cursor_remote/tool_protocol.mjs";
import { toolRequest } from "../../tools/cursor_remote/tool_wire.mjs";

const certificate = selfsigned.generate([{ name: "commonName", value: "api2.cursor.sh" }], {
  algorithm: "sha256", keySize: 2048,
  notBeforeDate: new Date(Date.now() - 60000),
  notAfterDate: new Date(Date.now() + 3600000),
  extensions: [{ name: "subjectAltName", altNames: [{ type: 2, value: "api2.cursor.sh" }] }],
});

async function fixture(t, handler, trusted = true) {
  const generated = await certificate;
  const originalCAs = tls.getCACertificates();
  // Only this isolated test thread trusts the generated CA; no machine trust changes.
  tls.setDefaultCACertificates(trusted ? [...originalCAs, generated.cert] : originalCAs);
  const upstream = http2.createSecureServer({ key: generated.private, cert: generated.cert });
  const sockets = new Set(), sessions = new Set(), closes = [];
  let connections = 0, streams = 0;
  const track = (socket) => {
    sockets.add(socket);
    closes.push(new Promise((resolve) => socket.once("close", () => {
      sockets.delete(socket); resolve();
    })));
    socket.on("error", () => {});
    return socket;
  };
  upstream.on("connection", track);
  upstream.on("session", (session) => {
    sessions.add(session);
    session.on("error", () => {});
    session.on("close", () => sessions.delete(session));
  });
  upstream.on("stream", (stream, headers) => {
    streams++;
    stream.on("error", () => {});
    handler(stream, headers);
  });
  const proxy = net.createServer((client) => {
    connections++;
    track(client);
    client.once("data", (data) => {
      assert.equal(data.toString(),
        "CONNECT api2.cursor.sh:443 HTTP/1.1\r\nHost: api2.cursor.sh:443\r\n\r\n");
      const peer = track(net.connect(upstream.address().port, "127.0.0.1"));
      peer.once("connect", () => {
        client.write("HTTP/1.1 200 Connection Established\r\n\r\n");
        client.pipe(peer).pipe(client);
      });
      client.once("close", () => peer.destroy());
      peer.once("close", () => client.destroy());
    });
  });
  t.after(async () => {
    // Emergency fixture cleanup is after the test's independent transport-close assertion.
    for (const session of sessions) session.destroy();
    for (const socket of sockets) socket.destroy();
    const closed = [once(proxy, "close"), once(upstream, "close")];
    proxy.close(); upstream.close();
    await Promise.all(closed);
    tls.setDefaultCACertificates(originalCAs);
  });
  upstream.listen(0, "127.0.0.1"); await once(upstream, "listening");
  proxy.listen(0, "127.0.0.1"); await once(proxy, "listening");
  return {
    proxyPort: proxy.address().port,
    async assertClosed() {
      await Promise.all(closes);
      assert.equal(sockets.size, 0);
      assert.equal(connections, 1);
    },
    streams: () => streams,
  };
}

test("TLS and HTTP2 preserve exact target and private headers inside the tunnel",
  { timeout: 5000 }, async (t) => {
    const f = await fixture(t, (stream, headers) => {
      assert.equal(headers[":authority"], "api2.cursor.sh");
      assert.equal(headers[":scheme"], "https");
      assert.equal(headers[":path"], "/aiserver.v1.DashboardService/GetMe");
      assert.equal(headers.authorization, "Bearer synthetic-secret");
      assert.equal(headers["user-agent"], "Neuro-Gateway-Cursor-Experimental/0.1");
      stream.respond({ ":status": 200, "content-type": "application/json" });
      stream.end("{}");
    });
    const response = await request(endpoints.me, {
      proxyPort: f.proxyPort, headers: { authorization: "Bearer synthetic-secret" }, body: "{}",
    });
    assert.equal(response.status, 200);
    assert.equal(response.contentType, "application/json");
    assert.deepEqual(parseJson(response), {});
    assert.equal(response.body.toString(), "{}");
    await f.assertClosed();
});

test("real JSON RPC admission rejects successful HTML rather than applying defaults",
  { timeout: 5000 }, async (t) => {
    const f = await fixture(t, (stream) => {
      stream.respond({ ":status": 200, "content-type": "text/html" });
      stream.end("{}");
    });
    const response = await request(endpoints.me, { proxyPort: f.proxyPort, body: "{}" });
    assert.throws(() => parseJson(response), { code: "unexpected_json_content_type" });
    await f.assertClosed();
  });

test("untrusted certificates fail before authentication headers are sent",
  { timeout: 5000 }, async (t) => {
    const f = await fixture(t, () => assert.fail("untrusted TLS reached HTTP"), false);
    await assert.rejects(request(endpoints.me, {
      proxyPort: f.proxyPort, headers: { authorization: "Bearer synthetic-secret" },
    }), (error) => error.code === "transport_failed" && error.transportPhase === "tls_handshake" &&
      ["DEPTH_ZERO_SELF_SIGNED_CERT", "SELF_SIGNED_CERT_IN_CHAIN"].includes(error.transportCode));
    assert.equal(f.streams(), 0);
    await f.assertClosed();
  });

test("send authorization runs after TLS but before HTTP headers; rejection sends nothing",
  { timeout: 5000 }, async (t) => {
    let checked = 0, sent = 0;
    const f = await fixture(t, () => assert.fail("revoked grant reached HTTP"));
    await assert.rejects(request(endpoints.me, {
      proxyPort: f.proxyPort, body: "{}",
      beforeSend: async () => { checked++; throw new Error("private authorization error"); },
      onSent: () => sent++,
    }));
    assert.equal(checked, 1); assert.equal(sent, 0); assert.equal(f.streams(), 0);
    await f.assertClosed();
  });

test("HTTP dispatch has exactly one send receipt even when the peer rejects",
  { timeout: 5000 }, async (t) => {
    const events = [];
    const f = await fixture(t, (stream) => {
      stream.respond({ ":status": 403, "content-type": "application/json" }); stream.end("{}");
    });
    const response = await request(endpoints.me, { proxyPort: f.proxyPort, body: "{}",
      beforeSend: async () => {events.push("authorized");}, onSent: () => events.push("sent") });
    assert.equal(response.status, 403); assert.deepEqual(events, ["authorized","sent"]);
    await f.assertClosed();
  });

test("HTTP 200 with wrong content type never reaches the Connect decoder",
  { timeout: 5000 }, async (t) => {
    const f = await fixture(t, (stream) => {
      stream.respond({ ":status": 200, "content-type": "text/html" });
      stream.end("not a Connect stream");
    });
    await assert.rejects(request(endpoints.me, {
      proxyPort: f.proxyPort, onChunk: () => assert.fail("decoded wrong media type"),
    }), { code: "unexpected_stream_content_type" });
    await f.assertClosed();
  });

for (const duplex of [true, false]) {
test(`peer distinguishes ${duplex ? "open request" : "half-closed control"} before sending typed error`,
  { timeout: 5000 }, async (t) => {
    const body = textRequest("fixture-model"), decoder = new TextDecoderState();
    let received = Buffer.alloc(0), requestEnded = false, responded = false;
    const f = await fixture(t, (stream) => {
      stream.on("end", () => { requestEnded = true; });
      stream.on("data", (bytes) => {
        received = Buffer.concat([received, bytes]);
        if (received.length < body.length) return;
        assert.deepEqual(received, body);
        assert.equal(responded, false);
        responded = true;
        // A ping roundtrip lets preceding client DATA/END_STREAM be processed.
        // The half-closed positive control guards against checking before EOF is delivered.
        stream.session.ping((error) => {
          assert.ifError(error);
          assert.equal(requestEnded, !duplex);
          stream.respond({ ":status": 200, "content-type": "application/connect+proto" });
          stream.end(Buffer.concat([frame(field(1, field(13, Buffer.alloc(0)))),
            frame(Buffer.from(JSON.stringify({ error: { code: "invalid_argument",
              details: [{ type: "aiserver.v1.ErrorDetails", value: "CAU" }] } })), 2)]));
        });
      });
    });
    const response = await request(endpoints.me, {
      proxyPort: f.proxyPort, duplex, body, onChunk: (bytes) => decoder.push(bytes),
    });
    assert.equal(response.status, 200);
    assert.equal(responded, true);
    assert.throws(() => decoder.finish(), { code: "connect_remote_error" });
    assert.equal(decoder.receipt().remoteCursorError, "BAD_MODEL_NAME");
    assert.equal(decoder.receipt().textBytes, 0);
    assert.equal(decoder.receipt().turnEnded, false);
    assert.equal(decoder.receipt().endStream, true);
    assert.equal(decoder.receipt().remoteConnectCode, "invalid_argument");
    assert.deepEqual(decoder.receipt().events, ["server:1", "update:13"]);
    assert.equal(f.streams(), 1);
    await f.assertClosed();
  });
}

for (const cancelled of [true, false]) {
  test(`active HTTP2 stream ${cancelled ? "cancellation" : "timeout"} closes all sockets without replay`,
    { timeout: 5000 }, async (t) => {
      const controller = new AbortController();
      const f = await fixture(t, (stream) => {
        stream.respond({ ":status": 200, "content-type": "application/connect+proto" });
        stream.write("partial");
      });
      let received = 0;
      await assert.rejects(request(endpoints.me, {
        proxyPort: f.proxyPort, signal: controller.signal, timeoutMs: 1500,
        duplex: true, body: "synthetic-request",
        onChunk() { received++; if (cancelled) controller.abort(); },
      }), { code: cancelled ? "cancelled" : "request_timeout" });
      assert.equal(received, 1);
      assert.equal(f.streams(), 1);
      await f.assertClosed();
    });
}

test("one real duplex stream answers context before text and terminal, without another request",
  { timeout: 5000 }, async (t) => {
    const body = textRequest("fixture-model"), decoder = new TextDecoderState({ allowSessionMessages: true });
    const context = frame(field(2, Buffer.concat([field(1, 7), field(15, "fixture"),
      field(10, Buffer.alloc(0))])));
    let phase = 0, buffer = Buffer.alloc(0);
    const f = await fixture(t, (stream) => {
      stream.on("data", (bytes) => {
        buffer = Buffer.concat([buffer, bytes]);
        if (phase === 0 && buffer.length >= body.length) {
          assert.deepEqual(buffer, body);
          buffer = Buffer.alloc(0);
          phase = 1;
          stream.respond({ ":status": 200, "content-type": "application/connect+proto" });
          stream.write(context);
        } else if (phase === 1 && buffer.length >= 5 && buffer.length === 5 + buffer.readUInt32BE(1)) {
          assert.deepEqual(buffer, frame(field(2, Buffer.concat([field(1, 7), field(15, "fixture"),
            field(10, field(1, field(1, Buffer.concat([field(17, 0), field(24, 0)]))))]))));
          phase = 2;
          stream.end(Buffer.concat([frame(field(1, field(1, field(1, "fixture-answer")))),
            frame(field(1, field(14, Buffer.alloc(0)))), frame(Buffer.from("{}"), 2)]));
        }
      });
    });
    await request(endpoints.me, { proxyPort: f.proxyPort, duplex: true, body,
      onChunk: (bytes) => { decoder.push(bytes); return decoder.takeReplies(); } });
    assert.equal(phase, 2);
    assert.equal(decoder.finish().text, "fixture-answer");
    assert.equal(f.streams(), 1);
    decoder.close();
    await f.assertClosed();
  });

for (const variant of ["valid", "truncated", "oversize", "unsupported"]) {
  test(`unary gzip ${variant} stays bounded and never falls back to another request`,
    { timeout: 5000 }, async (t) => {
      const f = await fixture(t, (stream, headers) => {
        assert.equal(headers["accept-encoding"], "gzip");
        stream.respond({ ":status": 200, "content-type": "application/json",
          "content-encoding": variant === "unsupported" ? "br" : "gzip" });
        let body = gzipSync(variant === "oversize" ? Buffer.alloc(512 * 1024 + 1) : Buffer.from("{}"));
        if (variant === "truncated") body = body.subarray(0, body.length - 4);
        stream.end(body);
      });
      const operation = request(endpoints.me, { proxyPort: f.proxyPort, body: "{}" });
      if (variant === "valid") assert.deepEqual(parseJson(await operation), {});
      else await assert.rejects(operation, { code: variant === "unsupported"
        ? "unsupported_http_content_encoding" : "invalid_compressed_response" });
      assert.equal(f.streams(), 1);
      await f.assertClosed();
    });
}

test("asynchronous caller tool result stays on the original verified H2 stream",
  { timeout: 5000 }, async (t) => {
    const d = new ToolDecoderState([{ name: "echo", description: "", parameters: { type: "object" } }]);
    const body = toolRequest("default", "hello", d.defs);
    const call = frame(field(2, Buffer.concat([field(15, "exec-1"), field(11, Buffer.concat([
      field(1, "gateway-echo"), field(3, "call-1"), field(4, "gateway"), field(5, "echo"), field(9, "gateway")]))])));
    let phase = 0, buffer = Buffer.alloc(0), send, resultTask;
    const f = await fixture(t, (stream) => {
      stream.on("data", (bytes) => {
        buffer = Buffer.concat([buffer, bytes]);
        if (phase === 0 && buffer.length === body.length) {
          phase = 1; buffer = Buffer.alloc(0);
          stream.respond({ ":status": 200, "content-type": "application/connect+proto" });
          stream.write(call);
        } else if (phase === 1 && buffer.length >= 5 && buffer.length === 5 + buffer.readUInt32BE(1)) {
          phase = 2;
          assert.ok(buffer.includes(Buffer.from("private result")));
          stream.end(Buffer.concat([frame(field(1, field(1, field(1, "done")))),
            frame(field(1, field(14, Buffer.alloc(0)))), frame(Buffer.from("{}"), 2)]));
        }
      });
    });
    await request(endpoints.me, { proxyPort: f.proxyPort, duplex: true, body,
      onWritable: (write) => { send = write; },
      onChunk: (bytes) => {
        d.push(bytes);
        for (const item of d.takeCalls()) {
          resultTask = new Promise((resolve) => setTimeout(resolve, 30))
            .then(() => send(d.complete(item.callId, "private result")));
        }
        return d.takeReplies();
      } });
    await resultTask;
    assert.equal(phase, 2); assert.equal(f.streams(), 1); assert.equal(d.finish().text, "done");
    assert.throws(() => send(Buffer.from("late")), { code: "duplex_write_rejected" });
    d.close(); await f.assertClosed();
  });
