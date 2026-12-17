#!/usr/bin/env python3
"""Opt-in bounded CUDA/CPU tests; never changes hardware power limits."""
import argparse, json, os, pathlib, subprocess, sys, time, tempfile, statistics
from preflight import assess, command, number
from host import HOST, host_live, cpu_temps, ac_status
ROOT=pathlib.Path(__file__).resolve().parent

def read(p):
    try: return float(p.read_text().strip())
    except (OSError, ValueError): return None

def sensors():
    gpu=command(['nvidia-smi','-i','0','--query-gpu=temperature.gpu,power.draw,utilization.gpu','--format=csv,noheader,nounits']).split(',')
    temps=[]
    for p in pathlib.Path('/sys/class/hwmon').glob('hwmon*'):
        try: name=(p/'name').read_text().strip()
        except OSError: continue
        if name not in ('coretemp','k10temp','zenpower'): continue
        temps.extend(v/1000 for f in p.glob('temp*_input') if (v:=read(f)) is not None)
    energy={str(p):[read(p/'energy_uj'),read(p/'max_energy_range_uj')] for p in pathlib.Path('/sys/class/powercap').glob('*') if (p/'energy_uj').exists() and ':' in p.name and p.name.count(':')==1}
    ac=[]
    for p in pathlib.Path('/sys/class/power_supply').glob('*'):
        try: kind=(p/'type').read_text().strip()
        except OSError: continue
        if kind in ('Mains','USB','USB_C','USB_PD') and (v:=read(p/'online')) is not None: ac.append(bool(v))
    if HOST:
        h=host_live(); temps+=cpu_temps(h); online=ac_status(h)
        if online is not None: ac=[online]
    return dict(gpu_c=number(gpu[0]) if len(gpu)==3 else None,gpu_w=number(gpu[1]) if len(gpu)==3 else None,gpu_util=number(gpu[2]) if len(gpu)==3 else None,cpu_c=max(temps,default=None),energy=energy,ac=any(ac) if ac else None)

def guard(s, combined=False):
    if s['ac'] is not True: return 'AC power not confirmed'
    if s['gpu_c'] is None or s['gpu_c']>=82: return 'GPU temperature unavailable or >=82 C'
    if combined and (s['cpu_c'] is None or s['cpu_c']>=90): return 'CPU temperature unavailable or >=90 C'
    if s['cpu_c'] is not None and s['cpu_c']>=90: return 'CPU >=90 C'

def worker(seconds):
    import torch
    if not torch.cuda.is_available(): raise RuntimeError('CUDA unavailable')
    torch.manual_seed(1); torch.backends.cuda.matmul.allow_tf32=False
    a=torch.randn((4096,4096),device='cuda',dtype=torch.float16); b=torch.randn_like(a); c=torch.empty_like(a)
    x=torch.empty(64*1024*1024,device='cuda',dtype=torch.float32); y=torch.empty_like(x); x.fill_(1)
    end=time.monotonic()+seconds; rows=[]
    while time.monotonic()<end:
        for kind in ('compute','copy'):
            start=torch.cuda.Event(enable_timing=True); stop=torch.cuda.Event(enable_timing=True); start.record()
            for _ in range(20):
                if kind=='compute': torch.mm(a,b,out=c)
                else: y.copy_(x)
            stop.record(); stop.synchronize(); elapsed=start.elapsed_time(stop)/1000
            rows.append((kind,(20*2*4096**3/elapsed/1e12 if kind=='compute' else 20*2*x.numel()*x.element_size()/elapsed/1e9)))
    print(json.dumps({'device':torch.cuda.get_device_name(0),'fp16_gemm_tflops':statistics.median(v for k,v in rows if k=='compute'),'device_copy_read_write_gb_s':statistics.median(v for k,v in rows if k=='copy'),'samples':len(rows)}),flush=True)

def phase(seconds,combined):
    rows=[]; result={}; reason=guard(sensors(),combined)
    if reason: return {'status':'blocked','reason':reason}
    children=[]
    with tempfile.TemporaryFile(mode='w+') as log:
        try:
            children.append(subprocess.Popen([sys.executable,__file__,'--worker',str(seconds)],stdout=log,stderr=log,env={**os.environ,'CUDA_VISIBLE_DEVICES':'0'}))
            if combined: children.append(subprocess.Popen(['stress-ng','--cpu',str(min(32,len(os.sched_getaffinity(0)))),'--timeout',str(seconds+10)+'s'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL))
            start=time.monotonic(); previous=None
            while children[0].poll() is None:
                now=time.monotonic(); s=sensors(); reason=guard(s,combined)
                if previous:
                    t,old=previous; watts=[]
                    for k,(v,m) in s['energy'].items():
                        before=old['energy'].get(k,[None,None])[0]
                        if v is not None and before is not None and (v>=before or m): watts.append(((v-before) if v>=before else (m-before+v))/1e6/(now-t))
                    s['cpu_package_w']=sum(watts) if watts else None
                    s['cpu_gpu_sum_w']=s['cpu_package_w']+s['gpu_w'] if s['cpu_package_w'] is not None and s['gpu_w'] is not None else None
                previous=(now,s); rows.append({'seconds':now-start,**s})
                if reason or now-start>seconds+45 or (combined and children[1].poll() is not None):
                    reason=reason or 'Worker timeout or CPU worker exited early'; break
                time.sleep(1)
            if not reason and children[0].returncode==0:
                log.seek(0); result=json.loads(log.read().splitlines()[-1]); status='completed'
            else:
                log.seek(0); result={'worker_log':log.read()[-2000:]}; status='aborted' if reason else 'failed'
        except Exception as e: status='failed'; reason=str(e)
        finally:
            for p in children:
                if p.poll() is None: p.terminate()
            for p in children:
                try: p.wait(timeout=5)
                except subprocess.TimeoutExpired: p.kill(); p.wait()
    return {'status':status,'reason':reason,'metrics':result,'telemetry':rows,'peaks':{k:max((r[k] for r in rows if r.get(k) is not None),default=None) for k in ('gpu_c','cpu_c','gpu_w','cpu_package_w','cpu_gpu_sum_w')}}

def choose(pre, phases, inference):
    cap=pre['slots']; reason='preflight cap'
    if pre['blockers'] or any(p['status']!='completed' for p in phases): return 0,'stress or preflight not passed'
    candidates=[]
    for n in (1,2,4):
        v=inference.get('measurements',{}).get('inference_'+str(n),{}); speed=v.get('aggregate_tokens_s'); req=v.get('requests',[])
        if n<=cap and isinstance(speed,(int,float)) and speed>0 and len(req)==n and all(isinstance(x.get('ttft_seconds'),(int,float)) and x['ttft_seconds']<=5 for x in req): candidates.append((n,speed))
    if not candidates: return 0,'no qualifying measured inference result'
    best=max(s for n,s in candidates); return min(n for n,s in candidates if s>=best*.95),'within 5% of best throughput, TTFT <=5s'

def main():
    p=argparse.ArgumentParser(); p.add_argument('--run',action='store_true'); p.add_argument('--seconds',type=int,default=120); p.add_argument('--combined',action='store_true'); p.add_argument('--report',default='stress-report.json'); p.add_argument('--inference-report'); p.add_argument('--apply',action='store_true'); p.add_argument('--worker',type=int,help=argparse.SUPPRESS); a=p.parse_args()
    if a.worker: worker(a.worker); return
    if not 10<=a.seconds<=900: p.error('seconds must be 10..900')
    if a.apply and not (a.run and a.combined and a.inference_report): p.error('--apply requires --run --combined --inference-report')
    pre=assess(); phases=[]
    if a.run and not pre['blockers']:
        phases.append(phase(a.seconds,False))
        if a.combined and phases[-1]['status']=='completed': phases.append(phase(a.seconds,True))
    inf=json.loads(pathlib.Path(a.inference_report).read_text()) if a.inference_report else {}
    n,why=choose(pre,phases,inf) if len(phases)==2 else (0,'both stress phases required')
    if inf and inf.get('preflight',{}).get('hardware',{}).get('gpu')!=pre['hardware']['gpu']: n,why=0,'inference report GPU mismatch'
    out={'preflight':pre,'phases':phases,'recommended_slots':n,'reason':why,'physical_5080_candidate': '5080' in pre['hardware']['gpu'] and len(phases)==2 and all(x['status']=='completed' for x in phases) and n>0,'applied':False}
    if a.apply and n:
        path=ROOT/'config/settings.json'; old=path.read_text(); cfg=json.loads(old); cfg['slots']=n; cfg['profiles']={k:min(v,n) for k,v in cfg['profiles'].items()}; backup=path.with_name('settings.json.pre-tune'); backup.write_text(old); tmp=path.with_suffix('.tmp'); tmp.write_text(json.dumps(cfg,indent=2)+'\n'); tmp.replace(path); out['applied']=True
    pathlib.Path(a.report).write_text(json.dumps(out,indent=2)+'\n'); print(json.dumps(out,indent=2)); sys.exit(0 if not a.run or (phases and all(x['status']=='completed' for x in phases) and (not a.combined or len(phases)==2) and (not a.apply or out['applied'])) else 2)
if __name__=='__main__': main()
