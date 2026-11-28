"""Qualify disposable Docker-managed Cursor HOME storage (no real login)."""

import argparse
import json
import re
import subprocess
import uuid

DOCKER = (
    r"C:\Program Files\Docker\Docker\resources\bin\docker.exe",
    "--host", "npipe:////./pipe/dockerDesktopLinuxEngine",
)
LABEL = "org.neuro.gateway.cursor-home-probe"
ROOT = "/account"

INIT = """
import os
from pathlib import Path

root = Path('/account')
assert not list(root.iterdir())
home = root / 'home'
home.mkdir(mode=0o700)
os.chown(home, 65532, 65532)
"""

PROBE = """
import json, os, stat, subprocess, sys
from pathlib import Path

mode, marker = sys.argv[1:]
home = Path('/account/home')
st = home.lstat()
assert stat.S_ISDIR(st.st_mode) and stat.S_IMODE(st.st_mode) == 0o700
assert (st.st_uid, st.st_gid) == (65532, 65532) and os.getuid() == 65532
assert os.statvfs('/').f_flag & os.ST_RDONLY
assert set(os.listdir('/sys/class/net')) == {'lo'}
assert not Path('/var/run/docker.sock').exists()

stamp = home / '.synthetic-home-proof'
if mode == 'seed':
    with stamp.open('x') as handle:
        handle.write(marker)
elif mode == 'read':
    assert stamp.read_text() == marker
elif mode == 'different':
    assert not stamp.exists()
else:
    raise RuntimeError('invalid test stage')

cli = '/opt/cursor/dist-package/cursor-agent'
result = subprocess.run([cli, 'status', '--format', 'json'], check=True, timeout=8,
    capture_output=True, env={'HOME': str(home), 'PATH': '/usr/bin:/bin', 'LANG': 'C.UTF-8'})
status = json.loads(result.stdout)
# Report only class and assertions; never relay a raw CLI account record.
assert status['status'] == 'unauthenticated'
assert not any(status[k] for k in ('isAuthenticated', 'hasAccessToken', 'hasRefreshToken'))
print(json.dumps({'stage': mode, 'homePermissionsVerified': True, 'unauthenticated': True}))
"""


def docker(*args: str, timeout: int = 20) -> str:
    result = subprocess.run(
        [*DOCKER, *args], timeout=timeout, capture_output=True,
        encoding="utf-8", errors="replace",
    )
    if result.returncode:
        # Neither arbitrary daemon data nor a future CLI transcript is printable.
        raise RuntimeError(f"Docker {args[0]} failed with status {result.returncode}")
    return result.stdout.strip()


def volume_matches(data: dict, name: str, owner: str) -> bool:
    return (
        data.get("Name") == name
        and data.get("Driver") == "local"
        and data.get("Scope") == "local"
        and data.get("Options") in (None, {})
        and data.get("Labels") == {LABEL: owner}
    )


def verify_volume(name: str, owner: str) -> None:
    facts = json.loads(docker("volume", "inspect", "--format", "{{json .}}", name))
    if not volume_matches(facts, name, owner):
        raise RuntimeError("Probe volume identity does not match")


def make_volume() -> tuple[str, str]:
    owner = uuid.uuid4().hex
    name = f"neuro-cursor-home-probe-{owner}"
    if docker("volume", "create", "--driver", "local", "--label", f"{LABEL}={owner}", name) != name:
        raise RuntimeError("Docker did not return the expected probe volume")
    verify_volume(name, owner)
    return name, owner


def run(image: str, volume: tuple[str, str], mode: str, marker: str) -> dict | None:
    name, owner = volume
    verify_volume(name, owner)
    init = mode == "init"
    receipt = docker(
        "run", "--rm", "--pull", "never", "--network", "none", "--read-only",
        "--cap-drop", "ALL", "--security-opt", "no-new-privileges",
        *(("--cap-add", "CHOWN") if init else ()),
        "--user", "0:0" if init else "65532:65532",
        "--log-driver", "none", "--pids-limit", "64", "--memory", "384m",
        "--mount", f"type=volume,src={name},dst={ROOT},volume-nocopy",
        "--tmpfs", "/tmp:rw,nodev,nosuid,noexec,size=32m,mode=1777",
        "--entrypoint", "/usr/local/bin/python", image, "-I", "-S", "-c",
        *((INIT,) if init else (PROBE, mode, marker)),
    )
    return None if init else json.loads(receipt)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image_id", help="verified local immutable ID from the offline image builder")
    image = parser.parse_args().image_id
    if not re.fullmatch(r"sha256:[0-9a-f]{64}", image):
        parser.error("expected a local immutable image ID")
    config = json.loads(docker("image", "inspect", "--format", "{{json .}}", image))
    if config["Id"] != image or config["Config"].get("Volumes") or config["Config"]["User"] != "65532:65532":
        raise RuntimeError("Unexpected CLI image identity or configuration")
    marker = uuid.uuid4().hex
    first, second = make_volume(), make_volume()
    # The daemon owns the volume paths. Keep synthetic-only volumes for readback
    # rather than delete data outside the workspace's temporary directory.
    print(json.dumps({"retainedSyntheticVolumes": [first[0], second[0]]}), flush=True)
    run(image, first, "init", marker)
    run(image, second, "init", marker)
    reports = [
        run(image, first, "seed", marker),
        run(image, first, "read", marker),
        run(image, second, "different", marker),
    ]
    print(json.dumps({"offlineHomeQualification": reports}))


if __name__ == "__main__":
    main()
