"""Personal, operator-only SDK metadata check. No inference, credential input or HTTP listener."""
from pathlib import Path
import hashlib
import json
import os
import queue
import re
import subprocess
import sys
import threading
import time
import uuid
from urllib.parse import urlsplit
from urllib.request import getproxies_registry

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
from cursor_sdk_public_dist import sdk_modules

TEMP = Path("C:/Users/Public/nas_home/AI/GameEditor/linshi")
NODE = Path("C:/Users/vmjcv/scoop/apps/nodejs22/22.22.2/node.exe")
NODE_HASH = "ae1a50511be58e987483fdbc12125407443926d2d394669ade2352776e920dd3"
TERMINALS = {"worker_failed", "isolated_sdk_loaded", "credential_scope_unverified",
             "identity_mismatch", "auto_listed_billing_unverified", "auto_not_listed", "catalog_invalid"}


def checked_browser_url(raw):
    if not isinstance(raw, str) or len(raw) > 2048 or not raw.isascii() or re.search(r'[\x00- \x7f\\"<>]', raw):
        return False
    url = urlsplit(raw)
    return (url.scheme == "https" and url.netloc in {"cursor.com", "www.cursor.com"} and
            url.path == "/loginDeepControl" and bool(url.query) and not url.fragment)


def static_proxy():
    # Use only the local unauthenticated Windows HTTPS proxy; never follow an env URL or PAC here.
    proxy = urlsplit(getproxies_registry().get("https", ""))
    if (proxy.scheme != "http" or proxy.hostname != "127.0.0.1" or not proxy.port or
            proxy.netloc != f"127.0.0.1:{proxy.port}" or proxy.path not in ("", "/") or
            proxy.query or proxy.fragment):
        raise ValueError("expected local proxy")
    return f"http://127.0.0.1:{proxy.port}"


def stage():
    root = TEMP / f"cursor-sdk-user-check-{uuid.uuid4().hex}"
    if TEMP.resolve() != TEMP or NODE.resolve().drive.lower() != "c:" or not NODE.is_file():
        raise ValueError("local paths not available")
    with NODE.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != NODE_HASH:
            raise ValueError("unexpected Node version")
    modules = sdk_modules(TEMP / "cursor-public-schema-20261125/sdk-1.4.2.tgz",
                          TEMP / "cursor-sdk-local-contract-525fbc6e4dd14087ae34e18ac0e02d76")
    root.mkdir()
    for name in ("runtime", "home", "work"):
        (root / name).mkdir()
    for path, data in modules.items():
        dest = root / "runtime/node_modules" / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    for name in ("worker.mjs", "metadata.mjs"):
        (root / "runtime" / name).write_bytes((TOOLS / "cursor_sdk_operator" / name).read_bytes())
    return root


def consume(pipe, events):
    while True:
        line = pipe.readline(4097)
        if not line or len(line) > 4096:
            events.put(None)
            return
        events.put(line)


def run(mode):
    root = stage()
    events = queue.Queue(maxsize=4)
    # Linux-only offline fixture remains separate. The metadata-only process may
    # use HTTPS but has no disk writes, worker, addon or child-process permissions.
    home, cwd, runtime = (root / n for n in ("home", "work", "runtime"))
    env = {"SystemRoot": r"C:\Windows", "USERPROFILE": str(home), "HOME": str(home),
           "APPDATA": str(home), "LOCALAPPDATA": str(home), "TEMP": str(home), "TMP": str(home)}
    if mode == "authorize":
        env["HTTPS_PROXY"] = static_proxy()
    args = [str(NODE), "--permission", "--use-env-proxy", *[f"--allow-fs-read={p}" for p in (runtime, cwd, home)],
            str(runtime / "worker.mjs"), mode]
    receipt = root / "metadata.jsonl"

    def record(label):
        row = json.dumps({"event": label}, ensure_ascii=True)
        with receipt.open("a", encoding="utf-8") as out:
            out.write(row + "\n")
        print(row, flush=True)

    print(f"receipt={receipt}", flush=True)
    with subprocess.Popen(args, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, cwd=cwd, creationflags=subprocess.CREATE_NO_WINDOW) as proc:
        opened = False
        try:
            threading.Thread(target=consume, args=(proc.stdout, events), daemon=True).start()
            deadline = time.monotonic() + (12 * 60 + 5 if mode == "authorize" else 20)
            while True:
                line = events.get(timeout=max(.01, deadline - time.monotonic()))
                if not line:
                    raise ValueError("missing receipt")
                event = json.loads(line)
                kind, value = event["type"], event["value"]
                if kind == "browser" and mode == "authorize" and not opened and checked_browser_url(value):
                    opened = True
                    os.startfile(value)  # Windows URL handler; not cmd.exe / PowerShell.
                    record("official_sdk_browser_dispatched")
                elif kind == "marker" and opened and value == "sdk_user_verified":
                    record(value)
                elif kind == "terminal" and (value in TERMINALS or re.fullmatch(
                        r"(login|identity|catalog)_failed_(400|401|402|403|404|429|unknown)", value)):
                    record(value)
                    return 0 if value in {"isolated_sdk_loaded", "auto_listed_billing_unverified", "auto_not_listed"} else 1
                else:
                    raise ValueError("invalid event")
        except queue.Empty:
            record("local_timeout")
            return 1
        finally:
            if proc.poll() is None:
                proc.kill()
            proc.wait()


if __name__ == "__main__":
    if sys.platform != "win32" or sys.argv[1:] not in (["check"], ["authorize"]):
        sys.exit("Expected Windows and one argument: check | authorize.")
    try:
        result = run(sys.argv[1])
    except (ValueError, OSError, KeyError):
        sys.exit("SDK metadata fixture stopped before a verified result; no model call.")
    sys.exit(result)
