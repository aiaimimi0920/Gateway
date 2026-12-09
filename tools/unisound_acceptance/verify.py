"""Opt-in isolated Windows acceptance for the Unisound U Plan native Responses path."""
import argparse
import hashlib
import json
import os
import secrets
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

BASE = "https://maas-api.unisound.com/v1"
MODEL = "u2-flash"
PROVIDER = "unisound-free-probe"
TEMP_ROOT = Path(__file__).resolve().parents[3] / ".tmp/Gateway"


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def request(url, token, body=None):
    headers = {"Authorization": "Bearer " + token, "Content-Type": "application/json"}
    req = urllib.request.Request(url, None if body is None else json.dumps(body).encode(), headers)
    with urllib.request.build_opener(NoRedirect()).open(req, timeout=30) as res:
        return json.load(res)


def verify_protocol(key):
    # Never construct native-capability evidence from a model listing or an HTTP 200 alone.
    marker = secrets.token_hex(8)
    body = dict(model=MODEL, input="Reply with exactly " + marker, reasoning={"effort": "none"})
    res = request(BASE + "/responses", key, body)
    if not any(t.get("text", "").strip() == marker for m in res.get("output", [])
               for t in m.get("content", []) if t.get("type") == "output_text"):
        raise ValueError("native Responses preflight did not return the marker")
    return dict(protocol="responses", source_url=BASE, api_base=BASE, models=[MODEL],
                verified_models=[MODEL], checked_at=datetime.now(timezone.utc).isoformat(),
                binding=hashlib.sha256((BASE + "\0" + key).encode()).hexdigest())


def cli_run(cli, base, token, root, work, *, model=None):
    env = {k: v for k, v in os.environ.items() if k.upper() in {
        "SYSTEMROOT", "WINDIR", "PATH", "PATHEXT", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "COMSPEC"}}
    env.update(CODEX_HOME=str(root / "home"), TEMP=str(root), TMP=str(root),
               LOCAL_PROBE_TOKEN=token, NO_PROXY="127.0.0.1,localhost")
    args = [cli, "exec", "--ignore-user-config", "--ignore-rules", "--ephemeral", "--skip-git-repo-check",
            "--sandbox", "read-only", "--color", "never", "--json", "--cd", str(work)]
    settings = {"model": model or MODEL, "model_provider": "probe", "project_doc_max_bytes": 0,
                "model_reasoning_effort": "none", "approval_policy": "never", "web_search": "disabled",
                "features.plugins": False, "features.apps": False, "features.shell_tool": False,
                "features.unified_exec": False, "model_providers.probe.name": "Unisound isolated",
                "model_providers.probe.base_url": base + "/v1", "model_providers.probe.wire_api": "responses",
                "model_providers.probe.env_key": "LOCAL_PROBE_TOKEN", "model_providers.probe.supports_websockets": False,
                "model_providers.probe.request_max_retries": 0, "model_providers.probe.stream_max_retries": 0,
                "mcp_servers.fixture.command": sys.executable,
                "mcp_servers.fixture.args": [str(Path(__file__).resolve().with_name("fixture.py")), str(work)]}
    for name, value in settings.items():
        args += ["-c", name + "=" + json.dumps(value)]
    args.append('Invoke read_fixture with {"name":"first.txt"}. Then invoke it again with the returned '
                'filename. Reply only with the exact second result. Do not guess or use other tools.')
    r = subprocess.run(args, env=env, cwd=work, capture_output=True, timeout=100)
    return r.returncode, [json.loads(line) for line in r.stdout.splitlines() if line.startswith(b"{")]


def run(gateway, cli, key, root):
    local = root / "data" / "local"
    work = root / "fixture"
    for path in (local, work, root / "home"):
        path.mkdir(parents=True)
    discovery = verify_protocol(key)
    second, nonce = secrets.token_hex(7) + ".txt", "U2-" + secrets.token_hex(9)
    (work / "first.txt").write_text(second, encoding="utf-8")
    (work / second).write_text(nonce, encoding="utf-8")
    provider = dict(id=PROVIDER, vendor_key="unisound", preset="openai", base_url=BASE,
                    protocol_profile="openai_responses", supported_models=[MODEL],
                    credentials=[dict(id="u2-account", api_key="${U_PLAN_PROBE_KEY}", discovery=discovery)])
    (local / "routes.yaml").write_text(json.dumps(dict(providers=[provider], model_routes=[
        dict(pattern=MODEL, provider_ids=[PROVIDER], priority=1)])), encoding="utf-8")
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    base, mgmt = f"http://127.0.0.1:{port}", secrets.token_hex(24)
    env = {k: v for k, v in os.environ.items() if not k.startswith(("AI_GATEWAY_", "GATEWAY_"))
           and k not in ("DATABASE_URL", "REDIS_URL")}
    env.update(PORT=str(port), GATEWAY_BIND_HOST="127.0.0.1", GATEWAY_STORAGE_MODE="local",
               GATEWAY_DATA_DIR=str(local.parent), GATEWAY_RUNTIME_ROLE="standalone",
               GATEWAY_MANAGEMENT_TOKEN=mgmt, GATEWAY_RELEASE_PAYLOAD_ROOT=str(gateway.parent))
    proc = subprocess.Popen([gateway], cwd=gateway.parent, env=env, stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW)
    try:
        for _ in range(60):
            if proc.poll() is not None:
                raise RuntimeError("isolated Gateway exited")
            try:
                request(base + "/readyz", mgmt)
                break
            except OSError:
                time.sleep(.2)
        else:
            raise RuntimeError("isolated Gateway not ready")
        key_doc = request(base + "/v1/internal/gateway/access/keys", mgmt, dict(
            ownerType="user", ownerId="unisound-test", resolvedProjectId="local", resolvedTenantId="local",
            keyKind="normal", publicKeyPrefix="sk-gw", displayName="Isolated acceptance", bundleIds=[],
            metadata=dict(scopes=["responses"], models=[MODEL], providerIds=[PROVIDER])))
        code, events = cli_run(cli, base, key_doc["token"], root, work)
        rows = request(base + "/v1/internal/gateway/requests?limit=50&accessKeyId=" + key_doc["id"], mgmt)["requests"]
        completed = [e["item"] for e in events if e.get("type") == "item.completed"]
        calls = [i for i in completed if i["type"] == "mcp_tool_call"]
        answers = [i.get("text", "").strip() for i in completed if i["type"] == "agent_message"]
        reads = (root / "reads").read_text(encoding="utf-8").splitlines() if (root / "reads").exists() else []
        checks = dict(cli=code == 0 and any(e["type"] == "turn.completed" for e in events),
                      calls=len(calls) == 2 and all(i.get("server") == "fixture" and i.get("tool") == "read_fixture"
                                                   and i.get("status") == "completed" for i in calls),
                      orderedReads=reads == ["first.txt", second], exactFinal=bool(answers) and answers[-1] == nonce,
                      route=len(rows) == 3 and all(a.get("providerAccountId") == PROVIDER and
                          a.get("status") == "completed" and a.get("upstreamStatus") == 200 for a in rows))
        print(json.dumps(dict(model=MODEL, requests=len(rows), reads=len(reads), checks=checks)))
        return all(checks.values())
    finally:
        proc.terminate()
        proc.wait(timeout=15)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gateway", type=Path, required=True)
    parser.add_argument("--codex", type=Path, required=True)
    parser.add_argument("--allow-remote", action="store_true", required=True)
    args = parser.parse_args()
    TEMP_ROOT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="unisound-e2e-", dir=TEMP_ROOT) as tmp:
        sys.exit(0 if run(args.gateway.resolve(strict=True), args.codex.resolve(strict=True),
                          os.environ["U_PLAN_PROBE_KEY"], Path(tmp)) else 1)
