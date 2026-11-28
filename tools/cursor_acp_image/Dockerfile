FROM python@sha256:09f7da3bc104798d0afb40bc08d23ab2da20a76130cec1f2ef170848f5d85217 AS unpack
COPY agent-cli-package.tar.gz /archive.tgz
RUN ["/usr/local/bin/python", "-I", "-c", "import hashlib, pathlib, tarfile; p=pathlib.Path('/archive.tgz'); f=p.open('rb'); assert p.stat().st_size == 84532310 and hashlib.file_digest(f, 'sha256').hexdigest() == 'bfff4bf6f4e9dd30c1d0ef0a70b6077b074015dd2948e4c50685d53afdcfce5a'; f.seek(0); tarfile.open(fileobj=f).extractall('/opt/cursor', filter='data')"]

FROM python@sha256:09f7da3bc104798d0afb40bc08d23ab2da20a76130cec1f2ef170848f5d85217
COPY --from=unpack /opt/cursor /opt/cursor
COPY launcher.py /opt/cursor/launcher.py
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/python", "-I", "-S", "/opt/cursor/launcher.py"]
