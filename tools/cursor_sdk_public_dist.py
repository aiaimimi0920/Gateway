"""Pinned public Node ESM package files for the two operator fixtures. No npm install."""
import base64
import hashlib
import io
from pathlib import Path, PurePosixPath
import tarfile


SDK_DIGEST = "38baf2ec3d11c5567b4b885f02146e89b697a4656d462b1c8731e6caba2a12a5"
DEPS = (
    ("@bufbuild/protobuf", "1.10.0", "QDdVFLoN93Zjg36NoQPZfsVH9tZew7wKDKyV5qRdj8ntT4wQCOradQjRaTdwMhWUYsgKsvCINKKm87FdEk96Ag=="),
    ("@connectrpc/connect", "1.6.1", "KchMDNtU4CDTdkyf0qG7ugJ6qHTOR/aI7XebYn3OTCNagaDYWiZUVKgRgwH79yeMkpNgvEUaXSK7wKjaBK9b/Q=="),
    ("@connectrpc/connect-web", "1.6.1", "GVfxQOmt3TtgTaKeXLS/EA2IHa3nHxwe2BCHT7X0Q/0hohM+nP5DDnIItGEjGrGdt3LTTqWqE4s70N4h+qIMlQ=="),
    ("@statsig/js-client", "3.31.0", "LFa5E0LjT6sTfZv3sNGoyRLSZ1078+agdgOA+Vm1ecjG+KbSOfBLTW7hMwimrJ29slRwbYDzbtKaPJo/R37N2g=="),
    ("@statsig/client-core", "3.31.0", "SuxQD6TmVszPG7FoMKwTk/uyBuVFk7XnxI3T/E0uyb7PL7GNjONtfsoh+NqBBVUJVse0CUeSFfgJPoZy1ZOslQ=="),
    ("zod", "4.6.6", "4UmzQUF5fxvfcYHlbjBmejU+w+hbDnWFx4aS8kBx7nPBHcO2SqPbpAG8snbdg+Xse4pRefR98hgjFgIMCI/UhA=="),
)


def pinned_archive(path, size, digest):
    with path.open("rb") as source:
        data = source.read(size + 1)
    if len(data) != size or hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("public archive pin mismatch")
    return data


def members(name, data, sdk=False):
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        for item in archive:
            path = PurePosixPath(item.name)
            if not item.isfile() or path.suffix not in {".js", ".mjs", ".cjs", ".json"}:
                continue
            if sdk and item.name != "package/package.json" and path.parts[:3] != ("package", "dist", "esm"):
                continue
            if (path.parts[:1] != ("package",) or ".." in path.parts or
                    any(c in item.name for c in "\\:") or item.size > 8 << 20):
                raise ValueError("unexpected public archive member")
            with archive.extractfile(item) as src:
                yield Path(name, *path.parts[1:]), src.read()


def sdk_modules(sdk, folder):
    result = dict(members("@cursor/sdk", pinned_archive(sdk, 4_943_696, SDK_DIGEST), sdk=True))
    for name, version, sri in DEPS:
        with (folder / f"{name.rsplit('/', 1)[-1]}-{version}.tgz").open("rb") as src:
            data = src.read((6 << 20) + 1)
        if len(data) > 6 << 20 or hashlib.sha512(data).digest() != base64.b64decode(sri):
            raise ValueError(f"public dependency pin mismatch: {name}")
        result.update(members(name, data))
    return result
