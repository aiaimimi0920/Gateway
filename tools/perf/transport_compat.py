#!/usr/bin/env python3
"""Verify unrelated HTTP adapters against disposable loopback upstreams."""
import argparse
import asyncio
import contextlib
from datetime import datetime, timezone
import gzip
import hashlib
import json
import os
from pathlib import Path
import time
import uuid
import zlib

import aiohttp
from aiohttp import web
import brotli
import zstandard as zstd

from ingress_http import HOST, ephemeral
from ingress_instance import SCRATCH_ROOT, binary, instance
from responses_transport import audit, headers, turns
from transport_fixture import CREATE, MODEL, body, dump, endpoint, message, result, sse

CHAT = "/v1/chat/completions"
MESSAGES = "/v1/messages"
CLAUDE = "claude-sonnet-4-6"
TEXT = next(turns(1, 42000))[1][0]["content"][0]["text"]
ENCODE = {
    "identity": lambda data: data,
    "gzip": lambda data: gzip.compress(data, mtime=0),
    "deflate": zlib.compress,
    "br": brotli.compress,
    "zstd": zstd.ZstdCompressor(level=1).compress,
}


def cases_for(path):
    for stream in (False, True):
        for encoding in ENCODE:
            for chunked in (False, True):
                yield path, stream, encoding, chunked


def header_order(request, client_stream):
    names = tuple(k for k, _ in request.raw_headers)
    if request.path != MESSAGES or client_stream:
        return names, ()
    # Buffered Messages on stock V0.1.30 combines three optional fields from
    # an unordered map. Preserve exact names and multiplicities for those
    # three, and compare the order of every other field as received.
    variable = (b"accept-encoding", b"x-claude-code-session-id", b"x-request-id")
    return tuple(k for k in names if k not in variable), tuple(sorted(k for k in names if k in variable))


def answer(path, model, stream, index):
    if path == CREATE:
        return dump(result(index, [message(index)]))
    if path == MESSAGES:
        start = dict(id=f"msg_test_{index}", type="message", role="assistant", model=model,
                     usage=dict(input_tokens=23, output_tokens=0), content=[], stop_reason=None)
        if not stream:
            return dump({**start, "content": [{"type": "text", "text": "好"}], "stop_reason": "end_turn",
                         "usage": {"input_tokens": 23, "output_tokens": 1}})
        return b"".join(sse(event) for event in [
            dict(type="message_start", message=start),
            dict(type="content_block_start", index=0, content_block={"type": "text", "text": ""}),
            dict(type="content_block_delta", index=0, delta={"type": "text_delta", "text": "好"}),
            dict(type="content_block_stop", index=0),
            dict(type="message_delta", delta={"stop_reason": "end_turn"}, usage={"output_tokens": 1}),
            dict(type="message_stop"),
        ])
    assert path == CHAT
    meta = dict(id=f"chatcmpl-test-{index}", model=model, created=1700000000)
    if not stream:
        return dump(dict(**meta, object="chat.completion",
                         choices=[dict(index=0, message={"role": "assistant", "content": "好"},
                                       finish_reason="stop")],
                         usage=dict(prompt_tokens=23, completion_tokens=1, total_tokens=24)))
    return b"".join(
        b"data: " + dump(dict(**meta, object="chat.completion.chunk",
                               choices=[dict(index=0, delta=delta, finish_reason=reason)])) + b"\n\n"
        for delta, reason in [({"role": "assistant", "content": "好"}, None), ({}, "stop")]
    ) + b"data: [DONE]\n\n"


class Fixture:
    def __init__(self):
        self.port = ephemeral()
        self.calls = []
        self.encoding = "identity"
        self.chunked = False
        self.client_stream = False
        self.observed = []

    def configure(self, gw):
        provider = dict(id="fixture", base_url=f"http://{HOST}:{self.port}", api_key="fixture-only",
                        supported_models=[self.model])
        if self.model == CLAUDE:
            provider.update(adapter="anthropic_compatible", protocol_family="anthropic",
                            request_client_profile="claude_cli")
        (gw.root/"local/routes.yaml").write_bytes(dump(dict(providers=[provider], model_routes=[])))

    async def post(self, request):
        received = await request.read()
        assert not request.headers.get("Content-Encoding")
        assert "Cookie" not in request.headers and "x-management-token" not in request.headers
        assert (request.headers.get("x-api-key") == "fixture-only"
                or request.headers.get("Authorization") == "Bearer fixture-only")
        doc = json.loads(received)
        assert doc["model"] == self.model
        assert doc["input" if request.path == CREATE else "messages"][0]["content"] == TEXT
        stream = bool(doc.get("stream"))
        raw = answer(request.path, self.model, stream, len(self.calls))
        wire = ENCODE[self.encoding](raw)
        self.calls.append((request.path, stream, len(received), len(raw), len(wire)))
        self.observed.append((request.path, stream, request.headers.get("Accept-Encoding"),
                              header_order(request, self.client_stream), request.headers.get("Content-Length"),
                              hashlib.sha256(received).digest(), hashlib.sha256(wire).digest()))
        reply = {"Content-Type": "text/event-stream" if stream else "application/json"}
        if self.encoding != "identity":
            reply["Content-Encoding"] = self.encoding
        if not self.chunked:
            return web.Response(body=wire, headers=reply)
        response = web.StreamResponse(headers=reply)
        response.enable_chunked_encoding()
        await response.prepare(request)
        await response.write(wire[:2])
        await asyncio.sleep(.005)
        await response.write(wire[2:])
        await response.write_eof()
        return response


async def probe(client, fixture, gw, base, tls, token, stock, path, stream, encoding, chunked):
    index = len(fixture.calls)
    fixture.encoding = encoding
    fixture.chunked = chunked
    fixture.client_stream = stream
    messages = [{"role": "user", "content": TEXT}]
    if path == CREATE:
        doc = body(messages, stream=False)
    else:
        doc = dict(model=fixture.model, messages=messages, stream=stream, max_tokens=16)
    raw = dump(doc)
    h = headers(token)
    upload = raw
    if path == MESSAGES:
        h["Anthropic-Version"] = "2023-06-01"
    if path == CREATE and not stock:
        h["Content-Encoding"] = "zstd"
        upload = zstd.ZstdCompressor(level=1).compress(raw)
    async with client.post(base+path, data=upload, headers=h, ssl=tls, allow_redirects=False) as response:
        received = await response.read()
        assert response.status == 200 and not response.headers.get("Content-Encoding"), (path, response.status)
        if stream:
            assert response.content_type == "text/event-stream"
            assert "好" in received.decode()
            assert (b"message_stop" if path == MESSAGES else b"[DONE]") in received
        else:
            result_doc = json.loads(received)
            if path == CREATE:
                assert result_doc["output"] == [message(index)]
            elif path == MESSAGES:
                assert result_doc["content"][0]["text"] == "好"
            else:
                assert result_doc["choices"][0]["message"]["content"] == "好"
    assert len(fixture.calls) == index+1
    actual, streaming, sent, uncompressed, reply = fixture.calls[-1]
    # The existing Claude CLI route aggregates an upstream stream even for
    # buffered downstream Messages requests.
    assert (actual, streaming) == (path, stream or path == MESSAGES)
    # The existing Chat/Messages adapters generate a fresh relay UUID and
    # creation time. Validate these, then compare every other output field.
    # Never normalize an upstream response ID or alter the measured bytes.
    comparable = received
    if not stream and path != CREATE:
        relay = result_doc.pop("id")
        assert relay.startswith("relay-") and uuid.UUID(relay[6:]).version == 4
        if path == CHAT:
            assert abs(result_doc.pop("created")-int(time.time())) < 60
        comparable = dump(result_doc)
    fixture.observed.append((response.content_type, hashlib.sha256(comparable).digest()))
    if stock:
        return
    rows = await audit(gw, index+1)
    status, r = rows[-1]
    assert status == "completed" and r["clientRequestWireBytes"] == len(upload)
    assert r["clientRequestDecodedBytes"] == len(raw) and r["clientResponseWireBytes"] == len(received)
    assert r["upstreamAttempts"] == 1 and r["upstreamRequestWireBytes"] == sent
    hop, = r["attempts"]
    assert hop["zstd"] == 0 and hop["requestEncoding"] == "identity"
    assert hop["responseObservedBytes"] == uncompressed
    assert hop["responseEncoding"] == encoding
    assert not r["incomplete"] and r["upstreamResponseWireBytes"] == reply
    assert hop["responseWireBytes"] == reply
    return dict(path=path, stream=stream, upstreamStream=streaming,
                clientUpload=len(upload), clientDecoded=len(raw),
                upstreamUpload=sent, upstreamEncoding="identity", originSent=reply,
                responseEncoding=encoding, chunked=chunked, wireReceived=hop["responseWireBytes"],
                upstreamObserved=uncompressed, wireUnknown=r["incomplete"], clientDownload=len(received))


async def run(args, binary_path, stock=False):
    results = {}
    observed = {}
    async with aiohttp.ClientSession(auto_decompress=False, trust_env=False,
                                     timeout=aiohttp.ClientTimeout(total=30)) as client:
        for proxy in (False, True):
            samples = []
            captures = []
            for model, cases in [
                (MODEL, [*cases_for(CHAT), (CREATE, False, "identity", False)]),
                (CLAUDE, list(cases_for(MESSAGES))),
            ]:
                fixture = Fixture()
                fixture.model = model
                app = web.Application()
                for path in (CREATE, MESSAGES, CHAT):
                    app.router.add_post(path, fixture.post)
                runner = web.AppRunner(app, access_log=None, auto_decompress=False)
                await runner.setup()
                try:
                    await web.TCPSite(runner, HOST, fixture.port).start()
                    env = {"GATEWAY_RESPONSES_ZSTD_TARGETS": "openai,codex",
                           "GATEWAY_RESPONSES_WS_DELTA_TARGETS": "openai,codex"}
                    with contextlib.ExitStack() as stack:
                        gw = stack.enter_context(instance(binary_path, fixture.port, False, SCRATCH_ROOT,
                            prepare=fixture.configure, desktop=False, responses_transport=env))
                        base, tls, _, _ = stack.enter_context(endpoint(args, gw, proxy))
                        token = gw.key(True, model)
                        for case in cases:
                            samples.append(await probe(client, fixture, gw, base, tls, token, stock, *case))
                            print("nginx" if proxy else "direct", *case, "passed", flush=True)
                        gw.drain()
                        gw.reconcile(len(cases), True, False)
                        captures.extend(fixture.observed)
                finally:
                    await runner.cleanup()
            results["nginx" if proxy else "direct"] = samples
            observed["nginx" if proxy else "direct"] = captures
    assert results["direct"] == results["nginx"]
    return results, observed


def main():
    if not __debug__ or os.getuid() == 0:
        raise RuntimeError("requires normal Python as a non-root user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    parser.add_argument("--baseline", help="V0.1.30 binary for byte-for-byte regression checks")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.gateway, current = binary(args.gateway)
    rows, captured = asyncio.run(run(args, args.gateway))
    results = dict(utc=datetime.now(timezone.utc).isoformat(), gatewaySha256=current,
                   origin="loopback synthetic only", checks=rows)
    if args.baseline:
        old, previous = binary(args.baseline)
        assert previous != current
        _, before = asyncio.run(run(args, old, stock=True))
        for path, observations in captured.items():
            for i, (new, original) in enumerate(zip(observations, before[path], strict=True)):
                assert new == original, (path, i, [x == y for x, y in zip(new, original)])
        results.update(baselineSha256=previous, sameUpstreamRequestAndReply=True,
                       sameSseAndResponsesBytes=True, sameChatAndMessagesExceptRelayUuidAndTimestamp=True,
                       sameHeaderNamesAndStableOrder=True, sameAcceptEncoding=True, prepaidSettled=True)
    args.output.write_text(json.dumps(results, indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
