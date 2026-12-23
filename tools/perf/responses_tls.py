"""Debian TLS regression. Only in an offline container with a NEW empty cert tmpfs."""
import argparse
import contextlib
import json
import ssl
import subprocess
import tempfile
from pathlib import Path

from ingress_http import connection, upstream
from ingress_instance import SCRATCH_ROOT, binary, instance
from responses_fixture import Native, body, wave
from responses_ingress import reconcile


def private_bundle():
    directory = Path("/etc/ssl/certs")
    mounts = [line for line in Path("/proc/self/mountinfo").read_text().splitlines()
              if line.split()[4] == str(directory)]
    if (not Path("/.dockerenv").is_file() or set(Path("/sys/class/net").iterdir()) != {Path("/sys/class/net/lo")}
            or len(mounts) != 1 or " - tmpfs " not in mounts[0] or mounts[0].split()[3] != "/"
            or directory.resolve() != directory or any(directory.iterdir())):
        raise RuntimeError("requires --network none and an empty --tmpfs /etc/ssl/certs")
    return directory / "ca-certificates.crt"


def identity(root, name, ip):
    cert, key = root / f"{name}.crt", root / f"{name}.key"
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                    "-subj", "/CN=loopback", "-addext", f"subjectAltName=IP:{ip}",
                    "-keyout", key, "-out", cert], check=True, stderr=subprocess.DEVNULL)
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(cert, key)
    ctx.set_alpn_protocols(["h2", "http/1.1"])
    return ctx, cert.read_bytes()


class Peer(Native):
    def setup(self):
        self.request.settimeout(10)
        try:
            self.request = self.server.ctx.wrap_socket(self.request, server_side=True)
        except ssl.SSLError:
            with self.server.lock:
                self.server.rejected += 1
            self.failed = True
            return
        self.failed = False
        with self.server.lock:
            self.server.handshakes.append((self.request.session_reused, self.request.selected_alpn_protocol()))
        super().setup()

    def handle(self):
        if not self.failed:
            super().handle()

    def finish(self):
        if not self.failed:
            super().finish()
            self.request.close()


def verify(exe, ctx, reject, rotate=None):
    with upstream(Peer) as mock, instance(exe, mock.server_port, False, SCRATCH_ROOT,
                                          desktop=False, tls=True) as gw:
        mock.ctx, mock.handshakes, mock.rejected = ctx, [], 0
        mock.payload, mock.frames, mock.buffered, mock.hold = body(512), 1, False, None
        key = gw.key(True)
        successes = 0
        if not reject or rotate:
            # Two owners; each reuses its own upstream connection exactly once.
            for _ in range(2):
                result = wave(gw, mock, key, 1, 1)
                if (result["cold_upstream_connections"], result["new_warm_connections"]) != (1, 0):
                    raise RuntimeError("TLS connection ownership mismatch")
            successes = 4
            if mock.handshakes != [(False, None)] * 2:
                raise RuntimeError("unexpected TLS resumption or ALPN")
        if rotate:
            rotate()
        if reject:
            with contextlib.closing(connection(gw.port)) as conn:
                conn.request("POST", "/v1/responses", mock.payload, {
                    "Content-Type": "application/json", "Authorization": "Bearer " + key})
                with conn.getresponse() as res:
                    if res.status < 400:
                        raise RuntimeError("untrusted TLS peer accepted")
                    res.read()
        gw.drain()
        if mock.calls != successes or mock.rejected != int(reject):
            raise RuntimeError(f"HTTPS requests={mock.calls}, rejected handshakes={mock.rejected}")
        if not reject:
            reconcile(gw, successes, 0, 512, False)
        with contextlib.closing(gw.db()) as db:
            counts = dict(db.execute("SELECT status,count(*) FROM request_audits GROUP BY status"))
            pending = db.execute("SELECT coalesce(sum(pending),0) FROM local_balance_inflight").fetchone()[0]
            left = db.execute("SELECT json_extract(payload,'$.remainingMessages') FROM local_balance_accounts "
                              "WHERE id=?", (gw.key_id,)).fetchone()[0]
            expected = {"completed": successes} if successes else {}
            if reject:
                expected["failed"] = 1
            if counts != expected or pending or left != 100000 - successes:
                raise RuntimeError(f"TLS reconciliation: {counts=} {pending=} {left=}")
        return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    exe, digest = binary(parser.parse_args().binary)
    bundle = private_bundle()
    SCRATCH_ROOT.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=SCRATCH_ROOT) as tmp:
        valid, trusted = identity(Path(tmp), "valid", "127.0.0.1")
        mismatch, other = identity(Path(tmp), "wrong-host", "127.0.0.2")
        with bundle.open("xb") as f:
            f.write(trusted + other)
        if not bundle.samefile("/usr/lib/ssl/cert.pem"):
            raise RuntimeError("expected Debian system bundle layout")
        print(json.dumps({"sha256": digest, "trusted": verify(exe, valid, False),
                          "wrong_host": verify(exe, mismatch, True),
                          "trust_removed": verify(exe, valid, True, lambda: bundle.write_bytes(other)),
                          "untrusted": verify(exe, valid, True)}))


if __name__ == "__main__":
    main()
