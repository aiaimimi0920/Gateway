"""Full-ingress A/A and balanced AB/BA loopback benchmarking (standard library only)."""
import argparse
import json
import statistics
import time
from pathlib import Path

from ingress_http import load, upstream
from ingress_instance import binary, instance


def run(exe, args, accounting=False):
    results = {}
    with upstream() as mock, instance(exe, mock.server_port, accounting, args.temp_parent) as gw:
        key = gw.key(args.prepaid)
        if accounting:
            gw.counters()
        gateway_calls = direct_calls = 0
        workload = [(c,s,0) for c in args.concurrency for s in (False,True)]
        if accounting:
            workload = [(1,False,0),(1,True,0)]
        else:
            workload += [(8,False,args.rate)]
        for workers,stream,rate in workload:
            for name in (("gateway",) if accounting else ("direct","gateway")):
                is_gateway = name=="gateway"
                k=f"{name}/{'sse' if stream else 'json'}/c{workers}/rate{rate}"
                stats=load(gw.port if is_gateway else mock.server_port,
                           key if is_gateway else "fixture",stream,workers,
                           7 if accounting else args.samples,rate)
                n=stats["requests"]+stats["cold_requests"]
                results[k]=stats
                gateway_calls+=n if is_gateway else 0
                direct_calls+=0 if is_gateway else n
        if accounting:
            deadline=time.monotonic()+15
            while True:
                metrics=gw.api("GET","/metrics").decode()
                counts=[int(line.split()[-1]) for line in metrics.splitlines() if
                        line.startswith('gateway_perf_stage_us_count{stage="async_finalize"}')]
                if not counts or counts==[gateway_calls]:
                    break  # Historic baseline does not expose these counters.
                if time.monotonic()>=deadline:
                    raise RuntimeError(f"incomplete finalize timing: {counts}, expected {gateway_calls}")
                time.sleep(.025)
        else:
            metrics=gw.api("GET","/metrics").decode()
        stages={line.split()[0]:int(line.split()[1]) for line in metrics.splitlines()
                if line.startswith("gateway_perf_stage_us_")}
        if mock.calls != direct_calls+gateway_calls:
            raise RuntimeError("upstream count mismatch")
        # Drain waits for all deferred finalization before inspecting the independent DB.
        gw.drain()
        receipt=gw.reconcile(gateway_calls,args.prepaid,accounting)
        receipt.update(gateway_calls=gateway_calls,direct_calls=direct_calls,upstream_calls=mock.calls)
    return {"results":results,"reconciled":receipt,"stages":stages,"clean_drain":True}


def comparison(pairs):
    result={}
    for k in pairs[0]["A"]["results"]:
        samples=[(p["A"]["results"][k],p["B"]["results"][k]) for p in pairs]
        def summarize(get):
            a,b=zip(*[(get(x),get(y)) for x,y in samples])
            return {"A":statistics.median(a),"B":statistics.median(b),
                    "paired_pct":[round((y/x-1)*100,2) for x,y in zip(a,b)]}
        result[k]={field:summarize(fn) for field,fn in {
            "p50_ms":lambda v:v["total_ms"]["p50"],"p95_ms":lambda v:v["total_ms"]["p95"],
            "content_p95_ms":lambda v:v["content_ms"]["p95"],"rps":lambda v:v["rps"]}.items()}
    return result


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("baseline",type=Path)
    p.add_argument("--candidate",type=Path)
    p.add_argument("--output",type=Path,required=True)
    p.add_argument("--temp-parent",type=Path,default=Path("C:/Users/Public/nas_home/AI/GameEditor/linshi"))
    p.add_argument("--samples",type=int,default=32)
    p.add_argument("--concurrency",type=int,nargs="+",default=[1,4,8,16])
    p.add_argument("--pairs",type=int,default=5)
    p.add_argument("--rate",type=int,default=40)
    p.add_argument("--prepaid",action="store_true")
    args=p.parse_args()
    if not (1<=args.samples<=8192 and 1<=args.rate<=1000 and
            all(1<=n<=32 for n in args.concurrency) and 5<=args.pairs<=20):
        p.error("workload outside bounded range")
    a,ha=binary(args.baseline)
    if not args.output.resolve().is_relative_to((Path(__file__).resolve().parents[2]/"target").resolve()):
        p.error("benchmark output must be under the project target directory")
    evidence={"baseline_sha256":ha,"samples":args.samples,"fixed_rps":args.rate,"prepaid":args.prepaid}
    def save():
        args.output.parent.mkdir(exist_ok=True,parents=True)
        tmp=args.output.with_suffix(".tmp")
        tmp.write_text(json.dumps(evidence,indent=2),encoding="utf-8")
        tmp.replace(args.output)
    pair={}
    for side in "AB":
        pair[side]=run(a,args)
    evidence.update(aa_runs=pair,aa=comparison([pair]),baseline_accounting=run(a,args,True))
    save()
    if args.candidate:
        b,hb=binary(args.candidate)
        evidence.update(candidate_sha256=hb,pairs=[])
        for i in range(args.pairs):
            pair={}
            for side in ("AB" if i%2==0 else "BA"):
                pair[side]=run(a if side=="A" else b,args)
            evidence["pairs"].append(pair)
            save()
        evidence.update(ab=comparison(evidence["pairs"]),candidate_accounting=run(b,args,True))
        accounting=evidence["candidate_accounting"]
        counts=accounting["stages"]
        for stage in ("auth","quota_reserve","audit_create_and_route","admission_permit",
                      "outbound_connect_send","first_header","first_content","eof","async_finalize"):
            expected=accounting["reconciled"]["gateway_calls"]*(2 if stage=="audit_create_and_route" else 1)
            if counts.get(f'gateway_perf_stage_us_count{{stage="{stage}"}}')!=expected:
                raise RuntimeError(f"incomplete {stage} accounting (expected {expected})")
        save()
        from ingress_fairness import verify
        evidence["fairness"]=verify(b,args.temp_parent)
        save()


if __name__=="__main__":
    main()
