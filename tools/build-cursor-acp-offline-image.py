"""Build and smoke a pinned Cursor CLI image; no authorizations or prompts."""

import argparse
import hashlib
import json
import re
import subprocess
import tarfile
import tempfile
import uuid
from io import BytesIO
from pathlib import Path

DOCKER = (
    r"C:\Program Files\Docker\Docker\resources\bin\docker.exe",
    "--host", "npipe:////./pipe/dockerDesktopLinuxEngine",
)
TEMP_ROOT = Path(__file__).resolve().parents[1] / ".tmp"
BASE = "python@sha256:09f7da3bc104798d0afb40bc08d23ab2da20a76130cec1f2ef170848f5d85217"
BASE_ID = "sha256:72a58063c7563c5c64052da2becebce3f25b60055cb351b668c4e2df9153702c"
ARCHIVE_HASH = "bfff4bf6f4e9dd30c1d0ef0a70b6077b074015dd2948e4c50685d53afdcfce5a"
ARCHIVE_SIZE = 84_532_310
VERSION = "2026.08.11-e8db854"
ENTRYPOINT = ["/usr/local/bin/python", "-I", "-S", "/opt/cursor/launcher.py"]

SMOKE = """
import json, os, subprocess

assert os.getuid() == 65532 and os.getpid() == 1
assert os.statvfs('/').f_flag & os.ST_RDONLY
assert set(os.listdir('/sys/class/net')) == {'lo'}
assert not os.path.exists('/var/run/docker.sock')
cli = '/opt/cursor/dist-package/cursor-agent'
version = subprocess.check_output([cli, '--version'], timeout=8,
    env={'HOME': '/tmp/version', 'PATH': '/usr/bin:/bin', 'LANG': 'C.UTF-8'}).decode().strip()
args = ['/usr/local/bin/python', '-I', '-S', '/opt/cursor/launcher.py']
request = {'jsonrpc': '2.0', 'id': 1, 'method': 'initialize', 'params': {
    'protocolVersion': 1,
    'clientCapabilities': {'fs': {'readTextFile': False, 'writeTextFile': False}, 'terminal': False},
}}
with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as p:
    try:
        p.stdin.write(json.dumps(request).encode() + b'\\n')
        p.stdin.flush()
        line = p.stdout.readline(262145)
        assert line.endswith(b'\\n') and len(line) <= 262144
    finally:
        p.kill()
reply = json.loads(line)
assert reply['jsonrpc'] == '2.0' and reply['id'] == 1
result = reply['result']
print(json.dumps({'version': version, 'protocolVersion': result['protocolVersion'],
    'browserLoginAdvertised': any(x['id'] == 'cursor_login' for x in result['authMethods'])}))
"""


def docker(*args: str, stdin=None, seconds: int = 15) -> str:
    return subprocess.run(
        [*DOCKER, *args], stdin=stdin, check=True, timeout=seconds,
        capture_output=True, encoding="utf-8", errors="replace",
    ).stdout.strip()


def inspect(image: str) -> dict:
    return json.loads(docker("image", "inspect", "--format", "{{json .}}", image))


def build(archive: Path) -> str:
    base = inspect(BASE)
    if (base["Id"], base["Os"], base["Architecture"]) != (BASE_ID, "linux", "amd64"):
        raise RuntimeError("Pinned local Linux base image does not match")
    inputs = Path(__file__).with_name("cursor_acp_image")
    TEMP_ROOT.mkdir(exist_ok=True)
    with archive.open("rb") as source, tempfile.TemporaryFile(dir=TEMP_ROOT) as context:
        if archive.stat().st_size != ARCHIVE_SIZE or hashlib.file_digest(source, "sha256").hexdigest() != ARCHIVE_HASH:
            raise ValueError("Cursor Linux archive length or hash mismatch")
        source.seek(0)
        entry = tarfile.TarInfo("agent-cli-package.tar.gz")
        entry.size = ARCHIVE_SIZE
        with tarfile.open(fileobj=context, mode="w") as stream:
            stream.addfile(entry, source)
            for name in ("Dockerfile", "launcher.py"):
                payload = (inputs / name).read_bytes()
                info = tarfile.TarInfo(name)
                info.size = len(payload)
                stream.addfile(info, BytesIO(payload))
        context.seek(0)
        image = docker(
            "build", "--platform", "linux/amd64", "--network", "none", "--pull=false",
            "--quiet", "-", stdin=context, seconds=180,
        )
    if not re.fullmatch(r"sha256:[0-9a-f]{64}", image):
        raise ValueError("Docker did not return an immutable image ID")
    result = inspect(image)
    base_layers = base["RootFS"]["Layers"]
    if (
        result["Id"] != image
        or (result["Os"], result["Architecture"]) != ("linux", "amd64")
        or result["RootFS"]["Layers"][:len(base_layers)] != base_layers
        or result["Config"]["Entrypoint"] != ENTRYPOINT
        or result["Config"]["User"] != "65532:65532"
        or result["Config"].get("Volumes")
    ):
        raise RuntimeError("Cursor ACP image identity or configuration mismatch")
    return image


def smoke(image: str) -> dict:
    label = f"org.neuro.gateway.cursor-image-smoke={uuid.uuid4().hex}"
    # Create without a network, mounts, host HOME, or logging. Only the tmpfs
    # in this one container is writable. Drop it by its full ID after the probe.
    identifier = docker(
        "container", "create", "--pull", "never", "--network", "none", "--read-only",
        "--user", "65532:65532", "--cap-drop", "ALL", "--security-opt", "no-new-privileges",
        "--pids-limit", "128", "--memory", "768m", "--log-driver", "none", "--label", label,
        "--tmpfs", "/tmp:rw,nodev,nosuid,noexec,size=64m,mode=1777",
        "--entrypoint", "/usr/local/bin/python", image, "-I", "-S", "-c", SMOKE,
    )
    if not re.fullmatch(r"[0-9a-f]{64}", identifier):
        raise RuntimeError("Docker did not return a full probe container ID")
    try:
        result = json.loads(docker("container", "start", "-a", identifier, seconds=30))
    finally:
        docker("container", "rm", "-f", identifier)
    if result != {"version": VERSION, "protocolVersion": 1, "browserLoginAdvertised": True}:
        raise RuntimeError("Cursor ACP smoke did not match the pinned CLI contract")
    return result


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    archive = parser.parse_args().archive.resolve(strict=True)
    if not archive.is_file():
        parser.error("archive must be one regular file")
    image = build(archive)
    print(json.dumps({"imageId": image, "offlineAcp": smoke(image)}))


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as exc:
        raise SystemExit(exc.stderr.strip() or f"Docker failed: {exc.returncode}") from None
