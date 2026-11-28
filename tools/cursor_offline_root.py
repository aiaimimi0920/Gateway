"""Disposable Linux x86-64 root for the fixed offline CLI probe, not an executor."""

import ctypes as c
import errno
import os
from pathlib import Path
import signal
import socket
import stat


LIBC = c.CDLL(None, use_errno=True)
RO, NOSUID, NODEV, NOEXEC, BIND, REC, PRIVATE = 1, 2, 4, 8, 4096, 16384, 1 << 18
NEWUSER, NEWNS, NEWNET, NEWIPC, NEWUTS, NEWPID = (
    0x10000000, 0x20000, 0x40000000, 0x08000000, 0x04000000, 0x20000000,
)


def checked(ret):
    if ret < 0:
        e = c.get_errno()
        raise OSError(e, os.strerror(e))
    return ret


def mount(src, dest, kind, flags, options=None):
    args = [os.fsencode(x) if x is not None else None for x in (src, dest, kind)]
    checked(LIBC.mount(*args, c.c_ulong(flags), options))


def enter_namespaces():
    uid, gid = os.getuid(), os.getgid()
    if not uid or not gid or os.uname().machine != "x86_64":
        raise RuntimeError("ordinary x86_64 Linux user required")
    # No sudo, host mappings for other users, or shared mount propagation.
    checked(LIBC.prctl(38, 1, 0, 0, 0))  # PR_SET_NO_NEW_PRIVS
    checked(LIBC.unshare(NEWUSER))
    Path("/proc/self/setgroups").write_text("deny\n")
    Path("/proc/self/uid_map").write_text(f"65532 {uid} 1\n")
    Path("/proc/self/gid_map").write_text(f"65532 {gid} 1\n")
    checked(LIBC.unshare(NEWNS | NEWNET | NEWIPC | NEWUTS | NEWPID))
    mount(None, "/", None, PRIVATE | REC)
    # PID 1 supervises only this probe. Its exit reaps the whole probe namespace.
    child = os.fork()
    if child:
        return child
    checked(LIBC.prctl(1, signal.SIGKILL, 0, 0, 0))
    return 0


def public_system_files():
    # Verify ownership before the UID mapping makes unrelated owners indistinguishable.
    files = {}
    paths = ["/usr/bin/" + name for name in (
        "bash", "cat", "env", "basename", "dirname", "readlink", "realpath", "touch", "echo")]
    paths.append("/lib64/ld-linux-x86-64.so.2")
    paths.extend("/lib/x86_64-linux-gnu/" + name for name in (
        "libc.so.6", "libm.so.6", "libgcc_s.so.1", "libstdc++.so.6", "libpthread.so.0",
        "libdl.so.2", "librt.so.1", "libtinfo.so.6", "libz.so.1"))
    for src in paths:
        resolved = Path(src).resolve(strict=True)
        for entry in (resolved, *resolved.parents, *Path(src).parents):
            meta = entry.stat()
            if meta.st_uid != 0 or meta.st_mode & 0o022:
                raise RuntimeError("untrusted system dependency")
        if not stat.S_ISREG(resolved.stat().st_mode):
            raise RuntimeError("unexpected system file type")
        files[src] = resolved.read_bytes()
    return files


def mount_pid_proc(target):
    # This is the new PID namespace's own procfs. Nested user namespaces need
    # their own per-process uid_map/gid_map. No host procfs is bind-mounted.
    flags = NOSUID | NODEV | NOEXEC
    mount("proc", target, "proc", flags)
    for entry in target.iterdir():
        if entry.name.isdecimal() or entry.name in ("self", "thread-self"):
            continue
        if entry.is_symlink():
            # /proc/net, mounts etc. must resolve through the current process.
            if not os.readlink(entry).startswith("self/"):
                raise RuntimeError("unexpected procfs link")
            continue
        mount(entry, entry, None, BIND)
        mount(None, entry, None, 32 | BIND | RO | flags)


def make_root(unpack, system_files):
    # All filesystem writes below are to private tmpfs, never an existing /tmp.
    if Path("/tmp").resolve(strict=True) != Path("/tmp"):
        raise RuntimeError("unexpected mount point")
    mount("tmpfs", "/tmp", "tmpfs", NOSUID | NODEV, b"size=512m,mode=0700")
    root = Path("/tmp")
    for name in ("dev", "etc", "work", "home", "tmp", "control", "proc", "opt"):
        (root / name).mkdir()
    for name in ("null", "zero", "random", "urandom"):
        dest = root / "dev" / name
        dest.touch()
        mount(f"/dev/{name}", dest, None, BIND)
    for src, data in system_files.items():
        dest = root / src.lstrip("/")
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
        dest.chmod(0o555)
    (root / "bin").symlink_to("usr/bin")
    (root / "usr/bin/sh").symlink_to("bash")
    (root / "etc/ssl/certs").mkdir(parents=True)
    (root / "etc/passwd").write_text("probe:x:65532:65532:probe:/home:/bin/bash\n")
    (root / "etc/group").write_text("probe:x:65532:\n")
    unpack(root / "opt")
    for name, size in (("tmp", "96m"), ("home", "96m"), ("work", "4m"), ("control", "4m")):
        mount("tmpfs", root / name, "tmpfs", NOSUID | NODEV, f"size={size},mode=0700".encode())
    mount_pid_proc(root / "proc")
    os.chdir(root)
    checked(LIBC.syscall(155, b".", b"."))  # pivot_root on x86-64, not just chroot
    checked(LIBC.umount2(b".", 2))  # detach the stacked old root while cwd is still here
    os.chdir("/")
    mount(None, "/", None, 32 | RO | NOSUID | NODEV)  # MS_REMOUNT
    os.chdir("/work")


def seal(seccomp):
    # A WSL network namespace is not by itself a restriction on AF_VSOCK.
    # libseccomp also rejects non-native syscall architectures by default.
    class Cmp(c.Structure):
        _fields_ = [("arg", c.c_uint), ("op", c.c_uint),
                    ("a", c.c_uint64), ("b", c.c_uint64)]

    seccomp.seccomp_init.restype = c.c_void_p
    ctx = c.c_void_p(seccomp.seccomp_init(0x7FFF0000))  # SCMP_ACT_ALLOW
    if not ctx.value:
        raise RuntimeError("seccomp init failed")
    deny = 0x00050000 | errno.EPERM
    try:
        def rule(name, cmp=None):
            nr = seccomp.seccomp_syscall_resolve_name(name.encode())
            if nr < 0 or seccomp.seccomp_rule_add_array(
                ctx, deny, nr, int(cmp is not None), c.byref(cmp) if cmp else None
            ) != 0:
                raise RuntimeError("seccomp rule failed: " + name)

        # Only local Unix, isolated IP, and namespace-local netlink sockets.
        for name in ("socket", "socketpair"):
            for family in set(range(17)) - {1, 2, 10, 16}:
                rule(name, Cmp(0, 4, family, 0))  # SCMP_CMP_EQ
            rule(name, Cmp(0, 5, 17, 0))  # SCMP_CMP_GE
        rule("io_uring_setup")
        if seccomp.seccomp_load(ctx) != 0:
            raise RuntimeError("seccomp load failed")
    finally:
        seccomp.seccomp_release(ctx)
    last = int(Path("/proc/sys/kernel/cap_last_cap").read_text())
    for cap in range(last + 1):
        checked(LIBC.prctl(24, cap, 0, 0, 0))  # PR_CAPBSET_DROP
    header = (c.c_uint32 * 2)(0x20080522, 0)
    checked(LIBC.capset(header, (c.c_uint32 * 6)()))
    checked(LIBC.prctl(4, 0, 0, 0, 0))  # PR_SET_DUMPABLE


def isolated():
    status = dict(line.split(":", 1) for line in Path("/proc/self/status").read_text().splitlines())
    routes = Path("/proc/net/route").read_text().splitlines()[1:]
    try:
        with socket.socket(40, socket.SOCK_STREAM):  # AF_VSOCK; never connect
            return False
    except OSError as exc:
        if exc.errno != errno.EPERM:
            return False
    return (
        os.getpid() == 1 and os.getuid() == os.getgid() == 65532
        and not any(int(status[k], 16) for k in ("CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb"))
        and int(status["NoNewPrivs"]) == 1 and int(status["Seccomp"]) == 2
        and bool(os.statvfs("/").f_flag & os.ST_RDONLY)
        and all(os.statvfs(p).f_flag & os.ST_RDONLY for p in ("/proc/sys", "/proc/sysrq-trigger"))
        and socket.if_nameindex() == [(1, "lo")] and not routes
        and not any(Path(p).exists() for p in ("/mnt", "/run", "/old", "/init", "/sys", "/var"))
        and not list(Path("/home").iterdir()) and not list(Path("/work").iterdir())
    )
