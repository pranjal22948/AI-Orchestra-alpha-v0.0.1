#!/usr/bin/env python3
"""Bounded, opt-in Linux hardware benchmark; no privileged operations."""
import argparse, concurrent.futures as cf, hashlib, json, os, pathlib, shutil, subprocess, tempfile, threading, time, urllib.request
from preflight import assess
from host import gpu_command, physical_free_gib

def cpu(seconds):
    data=b'x'*1048576; end=time.monotonic()+seconds; n=0
    while time.monotonic()<end:
        hashlib.sha256(data).digest(); n+=len(data)
    return n

def timed_cpu(n, seconds):
    t=time.monotonic()
    with cf.ThreadPoolExecutor(n) as pool: total=sum(pool.map(cpu,[seconds]*n))
    return total/(time.monotonic()-t)/2**20

def memory():
    a=bytearray(32*2**20); b=bytearray(a); t=time.monotonic()
    for _ in range(32): b[:]=a
    return 32*len(a)/(time.monotonic()-t)/2**20

def disk(directory):
    block=os.urandom(2**20); size=128; t=time.monotonic()
    with tempfile.TemporaryFile(dir=directory) as f:
        for _ in range(size): f.write(block)
        f.flush(); os.fsync(f.fileno()); write=size/(time.monotonic()-t)
        f.seek(0); t=time.monotonic()
        while f.read(2**20): pass
        return {'write_fsync_mib_s':write,'cached_read_mib_s':size/(time.monotonic()-t)}

def sample():
    fields='temperature.gpu,power.draw,utilization.gpu,memory.used,clocks.sm'
    try:
        r=subprocess.run(gpu_command(['-i','0','--query-gpu='+fields,'--format=csv,noheader,nounits']),capture_output=True,text=True,timeout=3,check=True)
        return dict(zip(fields.split(','),[x.strip() for x in r.stdout.strip().split(',')]))
    except (OSError,subprocess.SubprocessError): return {}

def inference(i,model):
    body=json.dumps({'model':model,'messages':[{'role':'user','content':f'List 100 numbered facts about basic arithmetic. Trial {i}.'}],'max_tokens':128,'temperature':0,'stream':True}).encode()
    req=urllib.request.Request('http://127.0.0.1:8080/v1/chat/completions',data=body,headers={'Content-Type':'application/json'})
    t=time.monotonic(); first=None; chunks=0; usage=None
    with urllib.request.urlopen(req,timeout=60) as response:
        for line in response:
            if not line.startswith(b'data: '): continue
            raw=line[6:].strip()
            if raw==b'[DONE]': break
            obj=json.loads(raw); usage=obj.get('usage') or usage
            if any(c.get('delta',{}).get('content') for c in obj.get('choices',[])):
                if first is None: first=time.monotonic()-t
                chunks+=1
    elapsed=time.monotonic()-t
    return {'seconds':elapsed,'ttft_seconds':first,'content_chunks':chunks,'completion_tokens':(usage or {}).get('completion_tokens')}

def main():
    p=argparse.ArgumentParser(); p.add_argument('--run',action='store_true'); p.add_argument('--gpu',action='store_true',help='benchmark an already running local inference server'); p.add_argument('--model',default='local-main'); p.add_argument('--directory',default='.'); p.add_argument('--report',default='machine-benchmark.json'); a=p.parse_args()
    r=assess(); out={'preflight':r,'measurements':{},'errors':{},'recommendation':r['profile'],'samples':[]}; m=out['measurements']
    def test(name,fn):
        try: m[name]=fn()
        except Exception as e: out['errors'][name]=str(e)
    if a.run and not r['blockers'] and r['power_memory']['external_power_online'] is not False:
        stop=threading.Event()
        def monitor():
            while not stop.is_set():
                s=sample(); out['samples'].append({'time':time.time(),**s}); stop.wait(2)
        thread=threading.Thread(target=monitor,daemon=True); thread.start()
        try:
            test('cpu_single_sha256_mib_s',lambda:timed_cpu(1,2))
            test('cpu_parallel_sha256_mib_s',lambda:timed_cpu(min(16,r['hardware']['cpu_threads']),2))
            test('memory_copy_mib_s',memory)
            if physical_free_gib(a.directory)>1: test('storage',lambda:disk(a.directory))
            if a.gpu:
                for n in (1,2,4):
                    if n>r['slots']: break
                    s=sample()
                    try: hot=float(s.get('temperature.gpu','unknown'))>=80
                    except ValueError: hot=True
                    if hot: out['errors']['gpu']='Temperature limit or unavailable reading'; break
                    def batch():
                        t=time.monotonic()
                        with cf.ThreadPoolExecutor(n) as pool: rows=list(pool.map(lambda i:inference(i,a.model),range(n)))
                        elapsed=time.monotonic()-t; counts=[x['completion_tokens'] for x in rows]
                        return {'seconds':elapsed,'requests':rows,'aggregate_tokens_s':sum(counts)/elapsed if all(x is not None for x in counts) else None}
                    test('inference_'+str(n),batch)
                    if 'inference_'+str(n) in out['errors']:
                        out['recommendation']='eco'; break
                candidates=[(int(k.split('_')[-1]),v['aggregate_tokens_s']) for k,v in m.items() if k.startswith('inference_') and v['aggregate_tokens_s'] is not None]
                if candidates: out['recommendation']={1:'eco',2:'balanced',4:'performance'}[max(candidates,key=lambda x:x[1])[0]]
        finally: stop.set(); thread.join(4)
    else: out['note']='Inventory only, or workload blocked by preflight/battery; no benchmark executed.'
    pathlib.Path(a.report).write_text(json.dumps(out,indent=2)+'\n'); print(json.dumps(out,indent=2))
if __name__=='__main__': main()
