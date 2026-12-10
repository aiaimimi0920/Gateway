"""Use the same exclusive Windows file handle as the PowerShell build runner."""
from contextlib import contextmanager
import ctypes
from ctypes import wintypes
import os
from pathlib import Path


@contextmanager
def exclusive_workspace(root: Path):
    if os.name != "nt":
        raise RuntimeError("The remote build receiver requires Windows")
    create = ctypes.WinDLL("kernel32", use_last_error=True).CreateFileW
    create.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID,
                       wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE]
    create.restype = wintypes.HANDLE
    handle = create(str(root / ".build-tools/build.lock"), 0xC0000000, 0,
                    None, 4, 0x80, None)  # OPEN_ALWAYS, no sharing.
    if handle == wintypes.HANDLE(-1).value:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        yield
    finally:
        close = ctypes.WinDLL("kernel32", use_last_error=True).CloseHandle
        close.argtypes = [wintypes.HANDLE]
        close.restype = wintypes.BOOL
        if not close(handle):
            raise ctypes.WinError(ctypes.get_last_error())
