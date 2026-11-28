"""Run the pinned official SDK's public local contracts, not a Gateway executor."""
import ctypes
import os
from pathlib import Path
import resource
import signal
import subprocess
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cursor_offline_root import enter_namespaces, isolated, make_root, public_system_files, seal
from cursor_sdk_public_dist import pinned_archive, sdk_modules

# The second archive is only a source for a public Node executable, not a CLI invocation.
NODE = (84_532_310, "bfff4bf6f4e9dd30c1d0ef0a70b6077b074015dd2948e4c50685d53afdcfce5a",
        "dist-package/node", 129_074_464)


def node_member(path):
    import io
    size, digest, member, member_size = NODE
    archive = pinned_archive(path, size, digest)
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as tgz:
        item = tgz.getmember(member)
        if not item.isfile() or item.size != member_size:
            raise ValueError("unexpected public archive member")
        with tgz.extractfile(item) as src:
            return src.read(member_size)


def main():
    if len(sys.argv) != 4:
        raise SystemExit("usage: python3 -IB probe-cursor-sdk-offline.py <sdk.tgz> <cli.tar.gz> <public-deps-dir>")
    deps = sdk_modules(Path(sys.argv[1]), Path(sys.argv[3]))
    node = node_member(Path(sys.argv[2]))
    contract = Path(__file__).with_name("cursor_sdk_offline_contract.mjs").read_bytes()
    system = public_system_files()
    seccomp = ctypes.CDLL("libseccomp.so.2")
    os.environ.clear()
    os.chdir("/")
    child = enter_namespaces()
    if child:
        try:
            return int(os.waitstatus_to_exitcode(os.waitpid(child, 0)[1]) != 0)
        except BaseException:
            os.kill(child, signal.SIGKILL)
            os.waitpid(child, 0)
            raise

    def stage(dest):
        (dest / "contract.mjs").write_bytes(contract)
        (dest / "node").write_bytes(node)
        (dest / "node").chmod(0o555)
        for relative, payload in deps.items():
            path = dest / "node_modules" / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(payload)

    signal.signal(signal.SIGALRM, lambda *_: os._exit(124))
    signal.alarm(35)
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_FSIZE, (160 << 20, 160 << 20))
    make_root(stage, system)
    seal(seccomp)
    if not isolated() or os.environ:
        raise RuntimeError("SDK has not been started: offline boundary not verified")
    Path("/control/host-only.txt").write_bytes(b"SDK_OUTSIDE_MARKER")
    # The pinned SDK is trusted software; still restrict even its normal state/log reads to this root.
    env = {"HOME": "/home", "PATH": "/usr/bin:/bin", "TMPDIR": "/tmp",
           "GATEWAY_CURSOR_SDK_OFFLINE": "1", "LANG": "C"}
    with Path("/tmp/diagnostic").open("w+b") as err:
        p = subprocess.run(["/opt/node", "/opt/contract.mjs"], cwd="/work", env=env,
                           stdin=subprocess.DEVNULL, stderr=err, close_fds=True, timeout=20)
        if p.returncode:
            # Bundled source lines can be MBs. No identities exist here; omit code and bound output.
            err.seek(max(0, err.tell() - 4096))
            for line in err.read().decode("utf-8", "replace").splitlines():
                if 0 < len(line) <= 300:
                    print(line, file=sys.stderr)
    return p.returncode != 0


if __name__ == "__main__":
    sys.exit(main())
