"""Fixed offline Cursor ACP entrypoint; no host credential or argument input."""

import os
import sys
from pathlib import Path

CLI = "/opt/cursor/dist-package/cursor-agent"
WORK = Path("/tmp/work")
HOME = Path("/tmp/home")


def main() -> None:
    if len(sys.argv) != 1 or os.getuid() != 65532:
        raise SystemExit("Cursor ACP launcher requires its fixed non-root execution profile")
    # The offline lease owns a fresh /tmp. Never adopt existing session state.
    os.umask(0o077)
    WORK.mkdir(mode=0o700)
    HOME.mkdir(mode=0o700)
    os.chdir(WORK)
    os.execve(CLI, [CLI, "acp"], {
        "HOME": str(HOME), "PATH": "/usr/bin:/bin", "LANG": "C.UTF-8",
    })


if __name__ == "__main__":
    main()
