#!/usr/bin/env python3
"""Rehearse a minimal edge change and rollback on one disposable Nginx master.

The only reload target is the child we launched under the temporary prefix.
There is no service-manager command, external host, live file or PID input.
"""
import argparse
import asyncio
import contextlib
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import runpy
import signal
import ssl
import subprocess

import aiohttp
import zstandard as zstd

from ingress_http import HOST, ephemeral
from ingress_instance import binary
from responses_transport import check_origin, headers, turns
from transport_contract import post, ws_request
from transport_fixture import COMPACT, CREATE, MODEL, NJS, REPORT, body, dump, gateway, origin


@contextlib.contextmanager
def master(args, gw):
    helper = runpy.run_path(str(NJS / "check-example.py"))
    inspect = runpy.run_path(str(NJS / "check-effective.py"))["inspect"]
    options = helper["nginx_options"](args.nginx)
    module = helper["find_module"](args.njs_module, options)
    with helper["staged"](module, options) as (root, config, cert):
        site = root / "gateway-vps.conf"
        shared = root / "gateway-api-headers.conf"
        port = ephemeral()
        source = site.read_text("utf-8")
        assert HOST == "127.0.0.1"
        source = helper["loopback_example"](source, port, gw.port).replace("gateway_vps_", "neuro_")
        shared.write_text(shared.read_text("utf-8").replace("gateway_vps_", "neuro_"), encoding="utf-8")
        # Model only the known coding gap. Keep session, privacy and duplicate
        # guards identical, so they cannot explain a change in delivery.
        coding = 'map $request_method $neuro_request_encoding {\n    default "";\n    POST $http_content_encoding;\n}\n'
        forward = "        proxy_set_header Content-Encoding $neuro_request_encoding;\n"
        assert source.count(coding) == 1 and source.count(forward) == 2
        original = source.replace(coding, "").replace(forward, "")
        prepare = runpy.run_path(str(NJS / "prepare-responses-encoding.py"))["prepare"]
        source = prepare(original, "site")
        assert prepare(source, "site") == source
        assert source.replace(coding, "").replace(forward, "") == original
        command = [args.nginx, "-p", str(root), "-c", str(config), "-e", "stderr"]
        phases = []

        def verify(enabled):
            site.write_text(source if enabled else original, encoding="utf-8")
            subprocess.run(command + ["-t"], check=True, capture_output=True)
            dump = subprocess.run(command + ["-T"], check=True, capture_output=True)
            checks = inspect(dump.stdout.decode(), "gateway.example.com")
            missing = [k for k, v in checks.items() if not v]
            assert missing == ([] if enabled else [CREATE + " postEncoding", COMPACT + " postEncoding"]), missing
            assert all(checks[p + " requestBuffering"] == "on" for p in (CREATE, COMPACT))
            phases.append({"checked": len(checks), "syntax": True, "missing": missing})

        verify(False)
        tls = ssl.create_default_context(cafile=str(cert))
        tls.check_hostname = False
        with subprocess.Popen(command + ["-g", "daemon off;"], stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL) as child:
            def reload_edge(enabled):
                verify(enabled)
                assert child.poll() is None
                assert int((root / "nginx.pid").read_text()) == child.pid
                child.send_signal(signal.SIGHUP)
            try:
                yield f"https://{HOST}:{port}", tls, reload_edge, phases
                assert child.poll() is None and site.read_text("utf-8") == original
            finally:
                child.terminate()
                try:
                    child.wait(10)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait(5)


async def anonymous(client, base, tls, enabled):
    # Inspect the live worker without submitting any authenticated model request.
    # Coding is processed before auth. Old and new worker generations may overlap.
    result = {}
    for path in (CREATE, COMPACT):
        raw = dump({"model": MODEL, "instructions": "retain", "input": [{"role": "user", "content": "test"}]})
        packed = zstd.ZstdCompressor(level=1).compress(raw)
        h = {"Content-Type": "application/json", "Content-Encoding": "zstd"}
        code = None
        for _ in range(120):
            try:
                async with client.post(base + path, data=packed, headers=h, ssl=tls, allow_redirects=False) as res:
                    code = res.status
                    await res.read()
                if code in ((401, 403) if enabled else (400,)):
                    break
            except aiohttp.ClientConnectionError:
                pass
            await asyncio.sleep(.05)
        else:
            raise AssertionError((path, enabled, code))
        async with client.post(base + path, data=raw, headers={"Content-Type": "application/json"},
                               ssl=tls, allow_redirects=False) as plain:
            assert plain.status in (401, 403) and (not enabled or plain.status == code)
            result[path] = {"plain": plain.status, "zstd": code}
    for path in (REPORT, "/ui/", "/metrics", "/readyz", "/__neuro_ws_auth"):
        async with client.get(base + path, ssl=tls, allow_redirects=False) as res:
            assert res.status == 404, (path, res.status)
    result["privatePathsClosed"] = True
    for name, path in [
        ("responsesUpgrade", CREATE),
        ("realtime", "/v1/realtime"),
        ("bidiAlpha", "/ws/google.ai.generativelanguage.v1alpha.GenerativeService/BidiGenerateContent"),
        ("bidiBeta", "/ws/google.ai.generativelanguage.v1beta.GenerativeService/BidiGenerateContent"),
    ]:
        try:
            async with client.ws_connect(base+path, ssl=tls):
                raise AssertionError("an anonymous socket was upgraded")
        except aiohttp.WSServerHandshakeError as err:
            assert err.status in (401, 403), (name, err.status)
            result[name] = err.status
    return result


async def exercise(client, base, tls, key, mock, enabled):
    raw = dump(body(next(turns(1, 32768))[1], stream=False))
    packed = zstd.ZstdCompressor(level=1).compress(raw)
    mock.index = start = mock.calls
    status, _ = await post(client, base + CREATE, tls, key, packed)
    if enabled:
        assert status == 200 and mock.calls == start+1
    else:
        assert status == 400 and mock.calls == start
        assert (await post(client, base + CREATE, tls, key, raw, None))[0] == 200
    assert mock.calls == start+1 and mock.raw == raw and mock.headers.get("Content-Encoding") == "zstd"
    check_origin(mock)
    window = {"model": MODEL, "instructions": "retain", "input": [{"role": "user", "content": "test"}]}
    mock.index += 1
    compressed = zstd.ZstdCompressor(level=1).compress(dump(window))
    compact_status, result = await post(client, base + COMPACT, tls, key, compressed)
    if not enabled:
        assert compact_status == 400 and mock.calls == start+1
        status2, result = await post(client, base + COMPACT, tls, key, dump(window), None)
        assert status2 == 200
    else:
        assert compact_status == 200
    assert json.loads(result)["object"] == "response.compaction"
    assert mock.calls == start+2 and mock.document["input"] == window["input"]
    assert "Content-Encoding" not in mock.headers
    return {"zstdCreate": status, "zstdCompact": compact_status, "upstreamOnlyZstd": True,
            "compactIdentity": True, "originCalls": 2}


async def transition(client, base, tls, key, mock, reload_edge, enabled):
    mock.reset()
    before = mock.calls
    sockets = mock.connections
    mock.index = before
    async with client.ws_connect(base+CREATE, headers=headers(key), ssl=tls) as ws:
        assert (await ws_request(ws, body("first", ws=True)))["type"] == "response.completed"
        mock.scenario = "pause"
        mock.index += 1
        async with client.post(base+CREATE, data=dump(body("stream")), ssl=tls,
                               headers=headers(key), allow_redirects=False) as res:
            assert res.status == 200
            first = await asyncio.wait_for(res.content.readuntil(b"\n\n"), 6)
            second = await asyncio.wait_for(res.content.readuntil(b"\n\n"), 6)
            assert b"response.created" in first and b"response.output_text.delta" in second
            reload_edge(enabled)
            rejection = await anonymous(client, base, tls, enabled)
            assert mock.calls == before+2
            heartbeat = await asyncio.wait_for(res.content.readuntil(b"\n\n"), 10)
            assert heartbeat == b": keepalive\n\n"
            mock.hold.set()
            last = await res.read()
            assert first + second + last == mock.download and b"response.completed" in last
        mock.scenario = "ok"
        mock.index += 1
        delta = body("next", ws=True, previous_response_id=f"resp_test_{before}")
        assert (await ws_request(ws, delta))["type"] == "response.completed"
        assert mock.document == delta and mock.connections == sockets+1 and mock.calls == before+3
    return {"anonymous": rejection, "activeSseCompleted": True, "activeWsContinued": True,
            "sameUpstreamSocket": True, "noReplay": True}


async def run(args):
    async with origin() as mock, aiohttp.ClientSession(connector=aiohttp.TCPConnector(force_close=True),
            timeout=aiohttp.ClientTimeout(total=25), trust_env=False, auto_decompress=False) as client:
        with gateway(args, mock.port) as gw, master(args, gw) as (base, tls, reload_edge, phases):
            key = gw.key(True, MODEL)
            first = await anonymous(client, base, tls, False)
            assert mock.calls == 0
            samples = [await exercise(client, base, tls, key, mock, False)]
            transitions = []
            for enabled in (True, False):
                transitions.append(await transition(client, base, tls, key, mock, reload_edge, enabled))
                samples.append(await exercise(client, base, tls, key, mock, enabled))
            assert phases[0] == phases[2] and transitions[-1]["anonymous"] == first
            assert mock.calls == 12 and mock.connections == 2
            return {"order": ["withoutCoding", "withCoding", "restored"], "syntaxAndEffective": phases,
                    "initialAnonymous": first, "authenticated": samples, "reloads": transitions,
                    "oneMaster": True, "originCreatesOrCompacts": mock.calls}


def main():
    if not __debug__ or os.getuid() == 0:
        raise RuntimeError("requires normal Python as a non-root user")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", default="target/debug/gateway")
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--njs-module")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.gateway, digest = binary(args.gateway)
    report = {"utc": datetime.now(timezone.utc).isoformat(), "gatewaySha256": digest,
              "origin": "loopback synthetic only", "checks": asyncio.run(run(args))}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
