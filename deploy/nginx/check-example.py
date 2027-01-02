#!/usr/bin/env python3
"""Syntax-check the Gateway Nginx example without touching live Nginx temp paths."""

import argparse
import contextlib
from pathlib import Path
import shlex
import subprocess
import tempfile


def nginx_options(nginx):
    result = subprocess.run(
        [nginx, "-V"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, check=True,
    )
    args = result.stdout.partition("configure arguments:")[2]
    options = {}
    for arg in shlex.split(args):
        if arg.startswith("--"):
            name, _, value = arg.partition("=")
            options[name] = value
    return options


def find_module(explicit, options):
    filename = "ngx_http_js_module.so"
    if explicit is not None:
        candidates = [Path(explicit)]
    else:
        prefix = Path(options.get("--prefix", "/usr/local/nginx"))
        candidates = [
            prefix / options.get("--modules-path", "modules") / filename,
            Path("/usr/lib/nginx/modules") / filename,
            Path("/usr/lib64/nginx/modules") / filename,
        ]
    for candidate in candidates:
        if candidate.is_absolute() and candidate.is_file():
            return candidate.resolve(strict=True)
    raise ValueError("Install the matching HTTP njs module or pass --njs-module /absolute/path/to/" + filename)


def quoted(path):
    # Quotes do not suppress escapes, variable expansion or include globs.
    if any(c in str(path) for c in '"\\$\r\n*?['):
        raise ValueError("Unsupported character in Nginx path; check TMPDIR and --njs-module")
    return f'"{path}"'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--nginx", default="nginx")
    parser.add_argument("--codex-smoke", action="store_true", help="Exercise the staged TLS proxy with a loopback fixture")
    parser.add_argument(
        "--njs-module",
        help="Absolute path of the installed HTTP njs module (default: detect from nginx -V).",
    )
    args = parser.parse_args()
    try:
        options = nginx_options(args.nginx)
        module = find_module(args.njs_module, options)
        check_example(args.nginx, module, options, args.codex_smoke)
    except subprocess.CalledProcessError as error:
        detail = (error.stderr or "").strip()
        parser.error(f"{error}: {detail}" if detail else str(error))
    except (OSError, ValueError) as error:
        parser.error(str(error))


def check_example(nginx, module, options, codex_smoke=False):
    with staged(module, options) as (root, config, cert):
        subprocess.run(
            [nginx, "-t", "-e", "stderr", "-p", str(root), "-c", str(config)], check=True
        )
        if codex_smoke:
            from codex_smoke import run
            run(nginx, root, config, cert, loopback_example)


def loopback_example(source, listen_port, gateway_port):
    """Keep disposable listeners and proxy destinations independent."""
    if source.count("listen 443 ssl;") != 1 or source.count("listen ") != 1:
        raise ValueError("Expected one example listener")
    target = "proxy_pass http://127.0.0.1:4200"
    if target not in source or source.count(target) != source.count("proxy_pass "):
        raise ValueError("Expected only the example Gateway target")
    if not all(type(port) is int and 1 <= port <= 65535 for port in (listen_port, gateway_port)):
        raise ValueError("Invalid fixture port")
    # A test listener can itself start with 4200, e.g. 42001. Never run a
    # bare host:port string replacement on the generated listen directive.
    source = source.replace(target, f"proxy_pass http://127.0.0.1:{gateway_port}")
    return source.replace("listen 443 ssl;", f"listen 127.0.0.1:{listen_port} ssl;")


@contextlib.contextmanager
def staged(module, options):
    source = Path(__file__).resolve().parent

    # Use a private, fresh prefix even when run as root. Compiled-in temp paths
    # are not necessarily relative to -p, and `nginx -t` can chown them to root.
    with tempfile.TemporaryDirectory(prefix="gateway-nginx-example-") as directory:
        root = Path(directory).resolve()
        cert, key = root / "example-cert.pem", root / "example-key.pem"
        subprocess.run(
            [
                "openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                "-days", "1", "-subj", "/CN=gateway.example.com", "-batch",
                "-keyout", str(key), "-out", str(cert),
            ],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            text=True,
        )
        template = (source / "gateway-vps.conf").read_text(encoding="utf-8")
        paths = {
            "/etc/letsencrypt/live/gateway.example.com/fullchain.pem": cert,
            "/etc/letsencrypt/live/gateway.example.com/privkey.pem": key,
        }
        for filename in ("gateway-api-headers.conf", "gateway-commandcode-zdr.js"):
            (root / filename).write_bytes((source / filename).read_bytes())
            paths[f"/etc/nginx/snippets/{filename}"] = root / filename
        for original, staged in paths.items():
            if original not in template:
                raise ValueError("Expected the unmodified Gateway example paths")
            template = template.replace(original, quoted(staged))
        (root / "gateway-vps.conf").write_text(template, encoding="utf-8")
        temp_paths = "\n".join(
            f"    {name}_temp_path {quoted(root / name)};"
            for name in ("client_body", "proxy", "fastcgi", "scgi", "uwsgi")
            if f"--without-http_{name}_module" not in options
        )
        config = root / "nginx.conf"
        config.write_text(
            f"load_module {quoted(module)};\n"
            f'pid {quoted(root / "nginx.pid")};\n'
            f'lock_file {quoted(root / "nginx.lock")};\n'
            "error_log stderr;\n"
            "events {}\n"
            "http {\n"
            "    access_log off;\n"
            f"{temp_paths}\n"
            f'    include {quoted(root / "gateway-vps.conf")};\n'
            "}\n",
            encoding="utf-8",
        )
        yield root, config, cert


if __name__ == "__main__":
    main()
