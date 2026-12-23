"""Native Responses benchmark. Linux/cgroup v2 or separate Windows control, see full-ingress.md."""
import argparse
import concurrent.futures
import contextlib
import json
import os
import re
import threading
import time
from pathlib import Path

from ingress_http import load, upstream
from ingress_instance import SCRATCH_ROOT, binary, instance
from responses_fixture import Native, body, usage, wave


def linux_process(pid):
    proc = Path(f"/proc/{pid}")
    status = dict(line.split(":", 1) for line in (proc/"status").read_text().splitlines())
    ticks = (proc/"stat").read_text().rsplit(") ", 1)[1].split()
    group = Path("/sys/fs/cgroup")
    memory = dict(line.split() for line in (group/"memory.stat").read_text().splitlines())
    io = dict(line.split(": ") for line in (proc/"io").read_text().splitlines())
    return {**{k: int(status[k].split()[0]) for k in ("VmRSS", "VmHWM", "RssAnon")},
            "cpu_ms": (int(ticks[11])+int(ticks[12]))*1000/os.sysconf("SC_CLK_TCK"),
            "fd": len(list((proc/"fd").iterdir())),
            "cgroup_bytes": int((group/"memory.current").read_text()),
            "anon": int(memory["anon"]), "file": int(memory["file"]),
            "write_bytes": int(io["write_bytes"]), "syscw": int(io["syscw"])}


def windows_process(pid):
    # 64-bit PROCESS_MEMORY_COUNTERS_EX: two DWORDs followed by nine SIZE_Ts.
    import ctypes as c
    if c.sizeof(c.c_void_p) != 8:
        raise RuntimeError("64-bit Python required")
    kernel = c.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.restype = c.c_void_p
    handle = c.c_void_p(kernel.OpenProcess(0x0410, False, pid))  # QUERY_INFORMATION | VM_READ
    if not handle:
        raise c.WinError(c.get_last_error())
    try:
        mem = (c.c_uint64 * 10)()
        handles = c.c_uint32()
        affinity, system = c.c_size_t(), c.c_size_t()
        times = [c.c_uint64() for _ in range(4)]
        if not (kernel.K32GetProcessMemoryInfo(handle, c.byref(mem), c.sizeof(mem))
                and kernel.GetProcessAffinityMask(handle, c.byref(affinity), c.byref(system))
                and kernel.GetProcessTimes(handle, *(c.byref(t) for t in times))
                and kernel.GetProcessHandleCount(handle, c.byref(handles))):
            raise c.WinError(c.get_last_error())
        return {"VmHWM": mem[1]//1024, "VmRSS": mem[2]//1024, "private_kib": mem[9]//1024,
                "handles": handles.value, "affinity": affinity.value,
                "cpu_ms": (times[2].value+times[3].value)/10000}
    finally:
        kernel.CloseHandle(handle)


def snapshot(gw):
    sample = windows_process(gw.pid) if os.name == "nt" else linux_process(gw.pid)
    db = gw.root/"local/state/runtime.sqlite3"
    wal = db.with_name("runtime.sqlite3-wal")
    return {**sample, "db_bytes": db.stat().st_size, "wal_bytes": wal.stat().st_size if wal.exists() else 0}


def stages(gw, expected):
    deadline = time.monotonic()+20
    while True:
        text = gw.api("GET", "/metrics").decode()
        if f'gateway_perf_stage_us_count{{stage="async_finalize"}} {expected}\n' in text:
            break
        if time.monotonic() > deadline:
            raise RuntimeError("missing finalizations")
        time.sleep(.025)
    hist = {}
    for name, limit, n in re.findall(r'gateway_perf_stage_us_bucket\{stage="(\w+)",le="([^"]+)"\} (\d+)', text):
        hist.setdefault(name, {})[limit] = int(n)
    for name in ("native_json_decode", "auth", "quota_reserve", "route_select", "admission_permit",
                 "pipeline_to_send", "outbound_connect_send", "first_header", "first_content", "eof",
                 "async_finalize", "audit_finalize_pool_and_lock", "audit_finalize_commit"):
        if hist.get(name, {}).get("+Inf") != expected:
            raise RuntimeError(f"missing {name} samples: {hist.get(name, {}).get('+Inf')}")
    return hist


def reconcile(gw, n, chat, size, counters):
    receipt = gw.reconcile(n+chat, True, counters)
    u = usage(size)
    with contextlib.closing(gw.db()) as db:
        counts = dict(db.execute("SELECT json_extract(payload, '$.promptTokens', '$.completionTokens', "
                                 "'$.totalTokens', '$.cacheReadInputTokens'), count(*) "
                                 "FROM request_audits GROUP BY 1"))
    expected = {json.dumps([u['input_tokens'], 3, u['total_tokens'],
                            u['input_tokens_details']['cached_tokens']], separators=(',', ':')): n}
    if chat:
        expected['[2,3,5,null]'] = chat
    if counts != expected:
        raise RuntimeError(f"audit usage mismatch: {counts}")
    return {**receipt, "usage_counts": counts}


def run(exe, workers=8, count=256, size=840000, rate=0, frames=1, slow=False,
        hold=False, timing=False, counters=False, mixed=False, repeats=1, trigger=False):
    with upstream(Native) as mock, instance(exe, mock.server_port, timing, SCRATCH_ROOT, desktop=False) as gw:
        mock.payload, mock.frames, mock.ports = body(size, trigger), frames, set()
        key = gw.key(True)
        if counters:
            gw.counters()
        held, samples, results = [], [], []
        mock.hold = threading.Barrier(workers, lambda: held.append(snapshot(gw)), timeout=15) if hold else None
        start = snapshot(gw)
        stop = threading.Event()
        def monitor():
            while not stop.wait(.05):
                samples.append(snapshot(gw))
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            sampler = pool.submit(monitor)
            try:
                chat = pool.submit(load, gw.port, key, False, 4, count) if mixed else None
                for _ in range(repeats):
                    results.append(wave(gw, mock, key, workers, count, rate, slow))
                    samples.append(snapshot(gw))
                other = chat.result() if chat else None
            finally:
                stop.set()
            sampler.result()
        n = (count+workers)*repeats
        extra = count+4 if mixed else 0
        if mock.calls != n+extra:
            raise RuntimeError("upstream attempts mismatch")
        hist = stages(gw, n) if timing else None
        # Let deferred settlement finish; CPU and WAL endpoints include this quiet interval.
        time.sleep(.2)
        end = snapshot(gw)
        checkpoint = None
        if counters:
            # Only in the disposable diagnostic database, outside measured intervals.
            with contextlib.closing(gw.db()) as db:
                checkpoint = db.execute("PRAGMA wal_checkpoint(PASSIVE)").fetchone()
        gw.drain()
        receipt = reconcile(gw, n, extra, size, counters)
        return {"bytes": size, "workers": workers, "rate": rate, "frames": frames, "slow": slow,
                "waves": results, "chat": other, "receipt": receipt, "calls": mock.calls,
                "checkpoint": checkpoint, "platform": os.name,
                "cpu_max": None if os.name == "nt" else Path("/sys/fs/cgroup/cpu.max").read_text().strip(),
                "start": start, "end": end, "held": held, "stage_us": hist,
                "cpu_ms_per_success": (end["cpu_ms"]-start["cpu_ms"])/mock.calls,
                "peak": {k: max(s[k] for s in [start, *held, *samples, end]) for k in end},
                "trend": samples[::max(1, len(samples)//40)]}


def scenarios(mode, count):
    if mode == "pairs":
        for i, order in enumerate(["AA", "AB", "BA", "AB", "BA", "AB"]):
            for side in order:
                yield i, side, dict(count=count, hold=True)
    if mode == "matrix":
        for side in "AB":
            for workers in (1, 4, 8, 16, 32):
                for size in (512, 640000, 840000):
                    yield "closed", side, dict(workers=workers, count=count, size=size)
            yield "boundary", side, dict(workers=1, count=2, size=50*1024*1024-256)
            yield "open", side, dict(count=count, rate=40)
            yield "long_slow", side, dict(workers=4, count=8, frames=2048, slow=True)
            yield "mixed", side, dict(count=count, mixed=True)
            yield "trigger", side, dict(count=4, workers=1, trigger=True)
    if mode == "diagnose":
        for side in "AB":
            yield "timing", side, dict(count=count, timing=True)
            yield "writes", side, dict(workers=1, count=15, counters=True)
    if mode == "soak":
        yield "soak", "B", dict(count=count, repeats=32)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("mode", choices=("pairs", "matrix", "diagnose", "soak"))
    p.add_argument("baseline", type=Path)
    p.add_argument("candidate", type=Path)
    p.add_argument("--samples", type=int, default=256)
    p.add_argument("--windows-affinity", type=lambda s: int(s, 0), help="pin this driver and its children")
    args = p.parse_args()
    if args.windows_affinity is not None:
        if os.name != "nt" or not 0 < args.windows_affinity < 2**64:
            p.error("expected a valid Windows CPU mask")
        import ctypes as c
        kernel = c.WinDLL("kernel32", use_last_error=True)
        if not kernel.SetProcessAffinityMask(c.c_void_p(-1), c.c_size_t(args.windows_affinity)):
            raise c.WinError(c.get_last_error())
    if not 1 <= args.samples <= 2048:
        p.error("samples outside bounded range")
    bins = {"A": binary(args.baseline), "B": binary(args.candidate)}
    for group, side, options in scenarios(args.mode, args.samples):
        exe, digest = bins[side]
        record = run(exe, **options)
        if args.windows_affinity and record["start"]["affinity"] != args.windows_affinity:
            raise RuntimeError("Gateway did not inherit driver CPU affinity")
        print(json.dumps(dict(group=group, side=side, sha256=digest, **record)), flush=True)


if __name__ == "__main__":
    main()
