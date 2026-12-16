#!/usr/bin/env python3
"""Syntax-check the Gateway Nginx example without using live Nginx state."""

import argparse
from pathlib import Path
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument(
        "--njs-module",
        default="/usr/lib/nginx/modules/ngx_http_js_module.so",
        help="Absolute path of the installed njs HTTP module.",
    )
    args = parser.parse_args()
    module = Path(args.njs_module).resolve(strict=True)
    source = Path(__file__).resolve().parent

    # Use a private, fresh prefix even when this runs as root. The compiled-in
    # temp paths are not necessarily relative to -p, and nginx -t can chown them.
    with tempfile.TemporaryDirectory(prefix="gateway-nginx-example-") as directory:
        root = Path(directory).resolve()
        cert, key = root / "example-cert.pem", root / "example-key.pem"
        subprocess.run(
            [
                "openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                "-days", "1", "-subj", "/CN=gateway.example.com",
                "-keyout", str(key), "-out", str(cert),
            ],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        for filename in (
            "gateway-vps.conf", "gateway-api-headers.conf", "gateway-commandcode-zdr.js"
        ):
            conf = (source / filename).read_text(encoding="utf-8")
            conf = conf.replace("/etc/nginx/snippets/", f"{root}/")
            conf = conf.replace(
                "/etc/letsencrypt/live/gateway.example.com/fullchain.pem", str(cert)
            ).replace(
                "/etc/letsencrypt/live/gateway.example.com/privkey.pem", str(key)
            )
            (root / filename).write_text(conf, encoding="utf-8")
        temp_paths = "\n".join(
            f'    {name}_temp_path "{root / name}";'
            for name in ("client_body", "proxy", "fastcgi", "scgi", "uwsgi")
        )
        config = root / "nginx.conf"
        config.write_text(
            f'load_module "{module}";\n'
            f'pid "{root / "nginx.pid"}";\n'
            'error_log stderr;\n'
            'events {}\n'
            'http {\n'
            f'{temp_paths}\n'
            f'    include "{root / "gateway-vps.conf"}";\n'
            '}\n',
            encoding="utf-8",
        )
        subprocess.run(
            [args.nginx, "-t", "-p", str(root), "-c", str(config)], check=True
        )


if __name__ == "__main__":
    main()
