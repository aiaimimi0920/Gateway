"""Live Windows tool-roundtrip check. Only kilo-auto/free, in isolated client homes."""
import argparse
import json
import os
import secrets
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from unisound_acceptance.verify import TEMP_ROOT, cli_run, request

MODEL = "kilo-auto/free"
REPO = Path(__file__).resolve().parents[1]
FIXTURE = REPO / "tools/unisound_acceptance/fixture.py"


def kilo(cli, root, work, base, token):
    home = root / "home"
    config = home / "config/kilo"
    config.mkdir(parents=True)
    env = {k: v for k, v in os.environ.items() if k.upper() in
           {"PATH", "PATHEXT", "SYSTEMROOT", "WINDIR", "COMSPEC"}}
    env.update(HOME=str(home), USERPROFILE=str(home), APPDATA=str(home / "config"),
               LOCALAPPDATA=str(home / "data"), XDG_CONFIG_HOME=str(home / "config"),
               XDG_DATA_HOME=str(home / "data"), XDG_CACHE_HOME=str(home / "cache"),
               XDG_STATE_HOME=str(home / "state"), TMP=str(root), TEMP=str(root),
               NO_PROXY="127.0.0.1,localhost", DO_NOT_TRACK="1")
    cfg = dict(permission={"*": "deny", "fixture_read_fixture": "allow"},
               mcp={"fixture": dict(type="local", command=[sys.executable, str(FIXTURE), str(work)])})
    provider = "kilo"
    if base:
        provider = "gateway"
        cfg["provider"] = {provider: dict(npm="@ai-sdk/openai-compatible", name="Gateway",
            options=dict(baseURL=base + "/v1", apiKey=token), models={MODEL: dict(name=MODEL)})}
    (config / "kilo.jsonc").write_text(json.dumps(cfg), encoding="utf-8")
    cmd = [cli, "run", "--format", "json", "-m", provider + "/" + MODEL,
           'Call fixture_read_fixture with name first.txt, then call the same tool with the '
           'returned filename. Reply only with the exact second result. Do not use other tools.']
    try:
        run = subprocess.run(cmd, cwd=work, env=env, capture_output=True, timeout=90)
        code, stdout = run.returncode, run.stdout
    except subprocess.TimeoutExpired as exc:
        print("kilo timeout", flush=True)
        code, stdout = 124, exc.stdout or b""
    events = [json.loads(l) for l in stdout.splitlines() if l.startswith(b"{") and l.endswith(b"}")]
    for e in events:
        if e.get("type") == "error":
            print("kilo error:", (e.get("error") or {}).get("name"), (e.get("error", {}).get("data") or {}).get("statusCode"))
    return code, [e.get("part", {}).get("text", "").strip()
                            for e in events if e.get("type") == "text"]


def check(args, parent, lane, base=None, mgmt=None):
    root = parent / lane
    work = root / "fixture"
    work.mkdir(parents=True)
    second, nonce = secrets.token_hex(8) + ".txt", "KILO-" + secrets.token_hex(9)
    (work / "first.txt").write_text(second, encoding="utf-8")
    (work / second).write_text(nonce, encoding="utf-8")
    key = request(base + "/v1/internal/gateway/access/keys", mgmt, dict(
        ownerType="user", ownerId=lane, resolvedProjectId="local", resolvedTenantId="local",
        keyKind="normal", publicKeyPrefix="sk-gw", displayName=lane, bundleIds=[],
        metadata=dict(scopes=["chat.completions", "responses"], models=[MODEL],
                      providerIds=["kilo-free"]))) if base else {}
    if lane == "codex-gateway":
        (root / "home").mkdir()
        code, events = cli_run(args.codex, base, key["token"], root, work, model=MODEL)
        answers = [e["item"]["text"].strip() for e in events if e.get("type") == "item.completed"
                   and e["item"].get("type") == "agent_message"]
    else:
        code, answers = kilo(args.kilo, root, work, base, key.get("token"))
    reads = (root / "reads").read_text().splitlines() if (root / "reads").exists() else []
    rows = request(base + "/v1/internal/gateway/requests?limit=25&accessKeyId=" + key["id"],
                   mgmt)["requests"] if base else []
    audit = [(r.get("providerAccountId"), r.get("upstreamStatus"), r.get("status")) for r in rows]
    ok = code == 0 and reads == ["first.txt", second] and answers[-1:] == [nonce]
    ok &= not base or (len(rows) >= 3 and all(a == ("kilo-free", 200, "completed") for a in audit))
    print(json.dumps(dict(lane=lane, exit=code, orderedReads=reads == ["first.txt", second],
                          exactFinal=answers[-1:] == [nonce], audit=audit, passed=ok)), flush=True)
    return ok


def main(args, root):
    local = root / "data/local"
    local.mkdir(parents=True)
    (local / "routes.yaml").write_bytes((REPO / "docs/providers/examples/kilo-free.routes.sample.json").read_bytes())
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    mgmt = secrets.token_hex(24)
    base = f"http://127.0.0.1:{port}"
    env = {k: v for k, v in os.environ.items() if not k.startswith(("GATEWAY_", "AI_GATEWAY_"))
           and k not in ("DATABASE_URL", "REDIS_URL")}
    env.update(PORT=str(port), GATEWAY_BIND_HOST="127.0.0.1", GATEWAY_STORAGE_MODE="local",
               GATEWAY_RUNTIME_ROLE="standalone", GATEWAY_DATA_DIR=str(local.parent),
               GATEWAY_MANAGEMENT_TOKEN=mgmt, GATEWAY_RELEASE_PAYLOAD_ROOT=str(args.gateway.parent))
    proc = subprocess.Popen([args.gateway], cwd=args.gateway.parent, env=env,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(80):
            if proc.poll() is not None:
                raise RuntimeError("isolated Gateway exited")
            try:
                request(base + "/readyz", mgmt)
                break
            except OSError:
                time.sleep(.25)
        else:
            raise RuntimeError("isolated Gateway not ready")
        results = []
        for lane in args.lanes:
            results.append(check(args, root, lane, *(() if lane == "kilo-direct" else (base, mgmt))))
        return all(results)
    finally:
        proc.terminate()
        proc.wait(timeout=15)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("gateway", "kilo", "codex"):
        p.add_argument("--" + name, required=True, type=lambda s: Path(s).resolve(strict=True))
    lanes = ("kilo-direct", "kilo-gateway", "codex-gateway")
    p.add_argument("--lanes", nargs="+", choices=lanes, default=lanes)
    with tempfile.TemporaryDirectory(dir=TEMP_ROOT, prefix="kilo-tool-") as tmp:
        sys.exit(0 if main(p.parse_args(), Path(tmp)) else 1)
