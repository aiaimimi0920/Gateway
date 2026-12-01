"""Isolated loopback benchmark runner for sse_pipeline_bench.exe."""
import ctypes
from ctypes import wintypes
import json
import os
import statistics
import subprocess
import sys
import threading
import time
import urllib.request


class Counters(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
        (key, ctypes.c_size_t)
        for key in (
            "peak_ws",
            "ws",
            "peak_paged",
            "paged",
            "peak_nonpaged",
            "nonpaged",
            "page",
            "peak_page",
        )
    ]


def mem_info(handle):
    mem = Counters()
    mem.cb = ctypes.sizeof(mem)
    if not ctypes.windll.psapi.GetProcessMemoryInfo(handle, ctypes.byref(mem), mem.cb):
        raise ctypes.WinError()
    return mem.ws, mem.peak_ws


def cpu_ms(handle):
    times = [ctypes.c_ulonglong() for _ in range(4)]
    if not ctypes.windll.kernel32.GetProcessTimes(handle, *(ctypes.byref(t) for t in times)):
        raise ctypes.WinError()
    return sum(t.value for t in times[2:]) / 10000.0


def read_port(proc):
    line = proc.stdout.readline().strip()
    assert line.startswith("PORT "), f"unexpected startup line: {line!r}"
    port = int(line.split()[1])
    assert port != 4200
    return port


def post_shutdown(port):
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    req = urllib.request.Request(f"http://127.0.0.1:{port}/__shutdown", data=b"", method="POST")
    with opener.open(req, timeout=5) as resp:
        assert resp.status == 200


def run_once(exe, mode):
    env = os.environ.copy()
    env["NO_PROXY"] = "127.0.0.1,localhost,::1"
    env["no_proxy"] = "127.0.0.1,localhost,::1"
    up = subprocess.Popen([exe, "upstream"], stdout=subprocess.PIPE, text=True, env=env)
    gw = None
    try:
        up_port = read_port(up)
        gw = subprocess.Popen([exe, "server", str(up_port)], stdout=subprocess.PIPE, text=True, env=env)
        gw_port = read_port(gw)
        gw_handle = wintypes.HANDLE(int(gw._handle))
        samples = []
        stop_sample = threading.Event()

        def sampler():
            while not stop_sample.is_set():
                try:
                    ws, peak = mem_info(gw_handle)
                    samples.append((time.perf_counter_ns(), ws, peak))
                except OSError:
                    break
                time.sleep(0.01)

        th = threading.Thread(target=sampler, daemon=True)
        th.start()
        t0 = time.perf_counter_ns()
        client = subprocess.run(
            [exe, "client", str(gw_port), mode],
            capture_output=True,
            text=True,
            env=env,
            timeout=120,
            check=True,
        )
        wall_ns = time.perf_counter_ns() - t0
        stop_sample.set()
        th.join(timeout=2)
        ws_after, peak_after = mem_info(gw_handle)
        gw_cpu = cpu_ms(gw_handle)
        post_shutdown(gw_port)
        post_shutdown(up_port)
        assert gw.wait(timeout=10) == 0
        assert up.wait(timeout=10) == 0
        return parse_output(client.stdout, wall_ns, gw_cpu, samples, ws_after, peak_after)
    finally:
        for p in (gw, up):
            if p is not None and p.poll() is None:
                p.kill()
                p.wait()


def parse_output(stdout, wall_ns, gw_cpu, samples, ws_after, peak_after):
    reqs, waves, creqs, cancel = [], [], [], None
    for line in stdout.splitlines():
        parts = line.split()
        if not parts:
            continue
        if parts[0] == "REQ":
            reqs.append(dict(i=int(parts[1]), cold=bool(int(parts[2])), first_ns=int(parts[3]), total_ns=int(parts[4]), bytes=int(parts[5])))
        elif parts[0] == "CREQ":
            creqs.append(dict(wave=int(parts[1]), first_ns=int(parts[2]), total_ns=int(parts[3]), bytes=int(parts[4])))
        elif parts[0] == "WAVE":
            waves.append(dict(wave=int(parts[1]), elapsed_ns=int(parts[2]), ok=int(parts[3])))
        elif parts[0] == "CANCEL_STATS":
            cancel = dict(active_count=int(parts[1]), consecutive_successes=int(parts[2]))
    tail_ws = statistics.median(s[1] for s in samples[max(0, len(samples) - len(samples) // 4):]) if samples else ws_after
    return dict(
        wall_ns=wall_ns,
        cpu_ms=gw_cpu,
        peak_ws=max([peak_after] + [s[2] for s in samples]),
        tail_ws=tail_ws,
        end_ws=ws_after,
        reqs=reqs,
        creqs=creqs,
        waves=waves,
        cancel=cancel,
    )


def pct(vals, p):
    s = sorted(vals)
    idx = min(len(s) - 1, max(0, int(round((len(s) - 1) * p))))
    return s[idx]


def summarize(serial_runs, conc_runs):
    cold_first = [r["first_ns"] for run in serial_runs for r in run["reqs"] if r["cold"]]
    warm_first = [r["first_ns"] for run in serial_runs for r in run["reqs"] if not r["cold"]]
    warm_total = [r["total_ns"] for run in serial_runs for r in run["reqs"] if not r["cold"]]
    all_total = [r["total_ns"] for run in serial_runs for r in run["reqs"]]
    serial_rps = [len(run["reqs"]) / (run["wall_ns"] / 1e9) for run in serial_runs]
    conc_wave_normal = [w["elapsed_ns"] for run in conc_runs for w in run["waves"] if 2 <= w["wave"] <= 6]
    return dict(
        serial_cold_first_p50_ms=pct(cold_first, 0.5) / 1e6,
        serial_warm_first_p50_ms=pct(warm_first, 0.5) / 1e6,
        serial_warm_first_p95_ms=pct(warm_first, 0.95) / 1e6,
        serial_warm_total_p50_ms=pct(warm_total, 0.5) / 1e6,
        serial_warm_total_p95_ms=pct(warm_total, 0.95) / 1e6,
        serial_all_total_p50_ms=pct(all_total, 0.5) / 1e6,
        serial_all_total_p95_ms=pct(all_total, 0.95) / 1e6,
        serial_rps_median=statistics.median(serial_rps),
        serial_cpu_ms_median=statistics.median(r["cpu_ms"] for r in serial_runs),
        serial_peak_ws_mb=max(r["peak_ws"] for r in serial_runs) / (1024 * 1024),
        serial_tail_ws_mb=statistics.median(r["tail_ws"] for r in serial_runs) / (1024 * 1024),
        conc_wave_normal_p50_ms=pct(conc_wave_normal, 0.5) / 1e6,
        conc_cpu_ms_median=statistics.median(r["cpu_ms"] for r in conc_runs),
        conc_peak_ws_mb=max(r["peak_ws"] for r in conc_runs) / (1024 * 1024),
        conc_end_ws_mb=statistics.median(r["end_ws"] for r in conc_runs) / (1024 * 1024),
        cancel_active_counts=[r["cancel"]["active_count"] for r in conc_runs],
    )


if __name__ == "__main__":
    exe = sys.argv[1]
    serial_runs = [run_once(exe, "serial") for _ in range(3)]
    conc_runs = [run_once(exe, "concurrent") for _ in range(2)]
    print(json.dumps(dict(summary=summarize(serial_runs, conc_runs), serial_runs=serial_runs, concurrent_runs=conc_runs)))
