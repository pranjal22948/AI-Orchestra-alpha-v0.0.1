import argparse, concurrent.futures, json, time
from orchestra import settings, request, telemetry
p=argparse.ArgumentParser(); p.add_argument('--streams',type=int,nargs='+',default=[1,2,4]); a=p.parse_args(); c=settings()
for n in a.streams:
    if not 1<=n<=8: p.error('streams must be 1–8')
    start=time.monotonic(); before=telemetry()
    with concurrent.futures.ThreadPoolExecutor(n) as ex:
        rows=list(ex.map(lambda i:request(c,'docs',f'Write a concise explanation of Python lists, example {i}.','','',c['main']),range(n)))
    elapsed=time.monotonic()-start; tokens=sum(r['usage'].get('completion_tokens',0) for r in rows)
    print(json.dumps(dict(streams=n,seconds=elapsed,aggregate_end_to_end_tps=tokens/elapsed,before=before,after=telemetry(),requests=rows)))
