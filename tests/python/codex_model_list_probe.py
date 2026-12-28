"""Isolated app-server fixture. The model/list entry point never starts a turn."""
import json
import os
from pathlib import Path
import queue
import re
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request


def probe(base, home, *, mock=None):
    if not re.fullmatch(r"http://127\.0\.0\.1:[0-9]+/v1", base):
        raise ValueError("Expected the isolated Gateway loopback fixture")
    binary = Path(os.environ["GATEWAY_TEST_CODEX"])
    if not binary.is_absolute() or not binary.is_file():
        raise ValueError("GATEWAY_TEST_CODEX must point to a local Codex executable")
    keep = {"SYSTEMROOT", "WINDIR", "SYSTEMDRIVE", "COMSPEC", "PATH", "PATHEXT", "PROCESSOR_ARCHITECTURE"}
    env = {k: v for k, v in os.environ.items() if k.upper() in keep}
    for key in ("HOME", "USERPROFILE", "CODEX_HOME", "APPDATA", "LOCALAPPDATA"):
        env[key] = str(home)
    temp = home / "tmp"
    temp.mkdir()
    env.update(TEMP=str(temp), TMP=str(temp), NO_PROXY="127.0.0.1", HTTPS_PROXY="http://127.0.0.1:1",
               HTTP_PROXY="http://127.0.0.1:1", GATEWAY_FIXTURE_KEY=os.environ["GATEWAY_FIXTURE_KEY"])
    version = subprocess.check_output([binary, "--version"], env=env, cwd=home, text=True, timeout=8).strip()
    config = 'model_provider="loopback"\ncheck_for_update_on_startup=false\n'
    legacy = version == "codex-cli 0.155.1"
    if mock is not None and legacy:
        raise ValueError("Persistent turn budgets require a newer Desktop app-server")
    # Only the separate opt-in turn probe supplies a mock. Its POSTs must never
    # reach the Rust server, even if more routes are added there in the future.
    responses_base = base if mock is None else f"http://127.0.0.1:{mock.server_port}/v1"
    if legacy:
        # 0.155.1 doesn't fetch model_catalog_url for this provider. No merging,
        # repairs, cached templates, hard-coded capability data or local defaults.
        request = urllib.request.Request(base + "/models?client_version=0.155.1",
                                         headers={"Authorization": "Bearer " + env["GATEWAY_FIXTURE_KEY"]})
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request, timeout=8) as response:
            (home / "catalog.json").write_bytes(response.read())
        config += 'model_catalog_json="catalog.json"\n'
    config += f'''[model_providers.loopback]
name="OpenAI"
base_url="{responses_base}"
env_key="GATEWAY_FIXTURE_KEY"
wire_api="responses"
'''
    if not legacy:
        config += f'model_catalog_url="{base}/models"\n'
    if mock is not None:
        config += 'stream_max_retries=0\nrequest_max_retries=0\n'
    (home / "config.toml").write_text(config, encoding="utf-8")
    proc = subprocess.Popen([binary, "app-server", "--listen", "stdio://"], cwd=home, env=env,
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                            text=True, encoding="utf-8")
    pending = queue.Queue()

    def read():
        for line in proc.stdout:
            pending.put(json.loads(line))
        pending.put(None)

    def call(number, method, params):
        msg = dict(method=method, params=params)
        if number:
            msg["id"] = number
        proc.stdin.write(json.dumps(msg) + "\n")
        proc.stdin.flush()
        deadline = time.monotonic() + 20
        while number and time.monotonic() < deadline:
            result = pending.get(timeout=max(.1, deadline - time.monotonic()))
            if result is None:
                raise RuntimeError("app-server exited")
            if result.get("id") == number:
                return result["result"]
        if number:
            raise TimeoutError(method)

    threading.Thread(target=read, daemon=True).start()
    try:
        call(1, "initialize", {"clientInfo": {"name": "gateway_fixture", "version": "1.0.0"},
                               "capabilities": {"experimentalApi": True}})
        call(None, "initialized", {})
        rows = call(2, "model/list", {"includeHidden": False})["data"]
        astra = next(r for r in rows if r["model"] == "gpt-6.3-astra")
        assert any(r["model"] == "future-exact" for r in rows), "must be the Gateway fixture, not a bundled catalog"
        assert [r["reasoningEffort"] for r in astra["supportedReasoningEfforts"]] == [
            "low", "medium", "high", "xhigh", "max", "ultra", "persistent"]
        assert astra["additionalSpeedTiers"] == ["fast"]
        assert [r["id"] for r in astra["serviceTiers"]] == ["priority"]
        assert astra.get("defaultServiceTier") is None
        sol = next(r for r in rows if r["model"] == "gpt-6.1-sol")
        assert [r["id"] for r in sol["serviceTiers"]] == ["priority", "ultrafast"], sol.get("serviceTiers")
        assert sol.get("defaultServiceTier") is None
        print(version, "model/list: Gateway, seven efforts, Fast, Ultrafast, no default service tier")
        if mock is not None:
            mock.check_turns(home, call, pending)
    finally:
        proc.stdin.close()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="gateway-model-list-") as folder:
        probe(sys.argv[1], Path(folder))
