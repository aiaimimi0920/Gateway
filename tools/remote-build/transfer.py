"""Send hash-bound chunks through an already connected Herdr machine."""
from __future__ import annotations

import argparse
import base64
import json
from pathlib import Path
import subprocess
import zipfile

from bundle import digest, write_json


def put(terminal: str, path: Path) -> str:
    result = subprocess.run(["hc", "put", terminal, str(path)],
                            text=True, capture_output=True, check=True)
    reply = json.loads(result.stdout)
    if reply.get("bytes") != path.stat().st_size or not reply.get("path"):
        raise RuntimeError("Herdr did not confirm the expected uploaded bytes")
    return reply["path"]


def quote(value: str) -> str:
    return "'" + value.replace("'", "''") + "'"


def receiver_archive(directory: Path) -> Path:
    # Herdr preserves existing uploads by suffixing filenames. A Python zipapp keeps
    # its imports together even when the uploaded archive itself gets renamed.
    output = directory / "receiver.zip"
    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as bundle:
        bundle.write(Path(__file__).with_name("receive.py"), "__main__.py")
        bundle.write(Path(__file__).with_name("workspace.py"), "workspace.py")
    return output


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--terminal", required=True)
    parser.add_argument("--root", required=True)
    parser.add_argument("--bundle", type=Path, required=True)
    parser.add_argument("--python", required=True)
    args = parser.parse_args()
    if "/" not in args.terminal:
        raise ValueError("An explicit machine/terminal address is required")
    machine = args.terminal.split("/", 1)[0]
    plan = json.loads((args.bundle / "transfer.json").read_text(encoding="utf-8"))
    for index, part in enumerate(plan["parts"]):
        path = args.bundle / part["name"]
        if digest(path) != part["sha256"]:
            raise ValueError("Local transfer chunk changed")
        part["remotePath"] = put(args.terminal, path)
        print(f"uploaded {index + 1}/{len(plan['parts'])}", flush=True)
    local_plan = args.bundle / ("remote-plan-" + plan["archiveSha256"][:16] + ".json")
    write_json(local_plan, plan)
    remote_plan = put(args.terminal, local_plan)
    remote_receiver = put(args.terminal, receiver_archive(args.bundle))
    script = ("$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; "
              f"& {quote(args.python)} {quote(remote_receiver)} --root {quote(args.root)} "
              f"--plan {quote(remote_plan)} --plan-sha256 {quote(digest(local_plan))}; exit $LASTEXITCODE")
    encoded = base64.b64encode(script.encode("utf-16le")).decode("ascii")
    # Assembly/extraction can exceed hc exec's timeout; the caller owns this named job.
    subprocess.run(["hc", "run", "--bg", "--on", machine, "--name",
                    "gateway-receive-" + plan["archiveSha256"][:12],
                    "--cwd", args.root, "powershell.exe", "-NoProfile",
                    "-EncodedCommand", encoded], check=True)


if __name__ == "__main__":
    main()
