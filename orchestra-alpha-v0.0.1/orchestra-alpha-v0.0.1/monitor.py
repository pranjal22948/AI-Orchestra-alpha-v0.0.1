#!/usr/bin/env python3
"""Read-only loopback dashboard. No model prompts or commands exposed."""
import argparse, csv, json, pathlib, shutil, sqlite3, subprocess, time, threading
from collections import deque
from contextlib import closing
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from host import HOST, WINDOWS, WSL, host_live, memory_mib, gpu_command, cpu_temps, physical_free_gib
ROOT=pathlib.Path(__file__).resolve().parent
FIELDS='index,name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,power.limit,clocks.sm'
def read(p):
    try: return pathlib.Path(p).read_text().strip()
    except OSError: return None
def number(s):
    try: return float(s)
    except (ValueError,TypeError): return None
def cpu():
    if WINDOWS: return (0,0)
    raw=read('/proc/stat')
    if not raw: return (0,0)
    parts=raw.splitlines()[0].split()[1:9]
    if len(parts)<5: return (0,0)
    a=list(map(int,parts)); return sum(a),a[3]+a[4]
def gpu():
    try:
        s=subprocess.check_output(gpu_command(['--query-gpu='+FIELDS,'--format=csv,noheader,nounits']),text=True,timeout=3)
        return [dict(zip(FIELDS.split(','),[v.strip() if i<2 else number(v.strip()) for i,v in enumerate(row)])) for row in csv.reader(s.splitlines()) if len(row)==9]
    except (OSError,subprocess.SubprocessError): return []
def tasks(state):
    p=state/'state.db'
    if not p.is_file(): return []
    try:
        with closing(sqlite3.connect(p.resolve().as_uri()+'?mode=ro',uri=True,timeout=1)) as db:
            rows=db.execute('select run,role,payload from results order by rowid desc limit 100').fetchall()
        out=[]
        for r,role,v in rows:
            try:
                obj=json.loads(v)
                if isinstance(obj,dict): out.append({'run':r[:12],'role':role,'seconds':obj.get('seconds'),'usage':obj.get('usage',{})})
            except (ValueError,TypeError): continue
        return out
    except sqlite3.Error: return []
def activity(state):
    p=state/'state.db'
    if not p.is_file(): return []
    try:
        with closing(sqlite3.connect(p.resolve().as_uri()+'?mode=ro',uri=True,timeout=1)) as db:
            return [dict(run=r[:12],role=a,status=s,updated=t) for r,a,s,t in db.execute('select run,role,status,updated from activity order by updated desc limit 100')]
    except sqlite3.Error: return []
def sample(state,previous):
    from adaptive import memory
    pressure=memory()
    now=cpu(); dt=now[0]-previous[0]; busy=100*(1-(now[1]-previous[1])/dt) if dt>0 else None
    total,available=memory_mib(); h=host_live()
    if WINDOWS: busy=h.get('cpu')
    temps=[]
    for p in pathlib.Path('/sys/class/thermal').glob('thermal_zone*'):
        v=number(read(p/'temp'))
        if v is not None: temps.append({'sensor':read(p/'type'),'celsius':v/1000})
    power=[{'name':p.name,'online':read(p/'online'),'status':read(p/'status')} for p in pathlib.Path('/sys/class/power_supply').glob('*')]
    act=sorted(activity(state)+activity(state/'rust'),key=lambda x:x['updated'],reverse=True)[:100]
    summary={}
    for item in act:
        st=item.get('status','unknown'); summary[st]=summary.get(st,0)+1
    ts=time.time()
    return {'time':ts,'sampled_at':ts,'cpu':busy,'ram_used':max(0,total-available),'ram_total':total,'disk_free':physical_free_gib(state if state.exists() else ROOT),'host':h,'gpus':gpu(),'temperatures':temps+[{'sensor':'Host CPU','celsius':v} for v in cpu_temps(h)],'power':power,'memory_pressure':pressure,'tasks':(tasks(state)+tasks(state/'rust'))[:100],'activity':act,'scheduler_summary':summary},now
def advisory_snapshot(state,latest,age_s):
    try: cfg=json.loads((ROOT/'config/settings.json').read_text(encoding='utf-8'))
    except (OSError,ValueError): cfg={}
    g=latest['gpus'][0] if latest.get('gpus') else {}
    gt,gu=g.get('memory.total'),g.get('memory.used')
    act=latest.get('activity') or []
    active_roles=[a['role'] for a in act if a.get('status')=='running']
    waiting_roles=[a['role'] for a in act if str(a.get('status','')).startswith(('waiting','paused'))]
    sched_trace=None
    tp=state/'rust'/'scheduler-trace.json'
    if tp.is_file():
        try: sched_trace=json.loads(tp.read_text(encoding='utf-8'))
        except (OSError,ValueError): sched_trace=None
    throttle_reasons=[]
    if isinstance(sched_trace,dict) and sched_trace.get('trace'):
        last_t=sched_trace['trace'][-1]
        throttle_reasons=(last_t.get('decision') or {}).get('reasons') or []
    opt_rec={'advisory_only':True,'proposed':None,'provenance':None}
    bp=state/'benchmarks.db'
    if bp.is_file():
        try:
            with closing(sqlite3.connect(bp.resolve().as_uri()+'?mode=ro',uri=True,timeout=1)) as db:
                row=db.execute("select environment_label,evidence_class,provenance,engine,model,quant,gpu_layers,total_layers,concurrency,aggregate_tok_s,gpu_temp_c from benchmark_evidence_v2 where status='PASS' and evidence_class in ('physical-measured','operator-attested') order by aggregate_tok_s desc limit 1").fetchone()
            if row:
                opt_rec={'advisory_only':True,'environment_label':row[0],'evidence_class':row[1],'provenance':row[2],'engine':row[3],'model':row[4],'quant':row[5],'gpu_layers':row[6],'total_layers':row[7],'concurrency':row[8],'aggregate_tok_s':row[9],'gpu_temp_c':row[10]}
        except sqlite3.Error: pass
    warnings=[]
    if not g: warnings.append('No NVIDIA GPU detected; CPU-only mode')
    if age_s>60.0: warnings.append('Telemetry stale (>60s)')
    if latest.get('ram_total',0)-latest.get('ram_used',0)<cfg.get('min_ram_mib',8192): warnings.append('Available RAM below configured reserve')
    if g.get('temperature.gpu') is not None and g['temperature.gpu']>=cfg.get('max_temp',85): warnings.append('GPU thermal threshold reached')
    slots=cfg.get('slots',4); ctx_pool=cfg.get('context_pool',16384)
    return {
        'read_only':True,
        'hardware_mode':'physical',
        'active_model':{'main':cfg.get('main'),'deep':cfg.get('deep')},
        'engine_detected':'llama.cpp' if shutil.which('llama-server') else ('Basalt' if shutil.which('basalt') else 'mock'),
        'loaded_model_residency':'likely_resident' if (gu is not None and gu>=1024) else 'unloaded_or_unknown',
        'concurrency':{'current_active':len(active_roles),'waiting':len(waiting_roles),'max_configured':slots,'active_specialists':active_roles,'waiting_specialists':waiting_roles[:16]},
        'memory_budgets':{'ram_total_mib':latest.get('ram_total'),'ram_used_measured_mib':latest.get('ram_used'),'ram_reserve_estimated_mib':cfg.get('min_ram_mib',8192),'vram_total_mib':gt,'vram_used_measured_mib':gu},
        'kv_context_estimate':{'context_pool':ctx_pool,'slots':slots,'per_slot_tokens':ctx_pool//max(1,slots),'note':'Estimated pool; reducing request concurrency does not free preallocated KV cache.'},
        'thermal_status':{'gpu_temp_c':g.get('temperature.gpu'),'cpu_temps':latest.get('temperatures'),'max_temp_c':cfg.get('max_temp',85)},
        'telemetry_freshness_s':age_s,
        'scheduler_throttling_reasons':throttle_reasons,
        'optimizer_recommendation':opt_rec,
        'safety_warnings':warnings,
    }
class Monitor:
    def __init__(self,state,interval): self.state=state; self.interval=interval; self.history=deque(maxlen=300); self.lock=threading.Lock(); self.error=None
    def loop(self):
        prev=cpu()
        while True:
            try:
                row,prev=sample(self.state,prev)
                with self.lock: self.history.append(row); self.error=None
            except Exception as e:
                with self.lock: self.error=str(e)
            time.sleep(self.interval)
    def payload(self):
        with self.lock: payload={'history':list(self.history),'error':self.error}
        if payload['history']:
            from model_recommend import hardware, recommend, system_disk_budget
            s=payload['history'][-1]; g=s['gpus'][0] if s['gpus'] else {}; gt,gu=g.get('memory.total'),g.get('memory.used')
            payload['telemetry_age_seconds']=round(max(0.0,time.time()-s.get('sampled_at',s['time'])),3)
            h=hardware(s['ram_total'],s['ram_total']-s['ram_used'],system_disk_budget(s['disk_free'],WINDOWS),g.get('name'),max(0,gt-gu) if gt is not None and gu is not None else None,'wsl' if WSL else 'windows' if WINDOWS else 'linux',gpu_total=gt,host_available=(s.get('host') or {}).get('ram_free_mib'))
            try:
                r=recommend(h);payload['model_advice']={'first_trial':r['suggested_first_trial'],'candidates':[{k:c[k] for k in ('name','quant','size_gb','fit_status','new_download_storage_ok')} for c in r['candidates']],'note':'Hardware estimates only; run model_recommend.py for benchmark comparison and sources.'}
            except (OSError,ValueError,KeyError) as e:payload['model_advice']={'note':'Model advice unavailable: '+str(e)}
            payload['advisory']=advisory_snapshot(self.state,s,payload['telemetry_age_seconds'])
        return payload
def handler(m):
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.headers.get('Host') not in (f'127.0.0.1:{self.server.server_port}',f'localhost:{self.server.server_port}'): self.send_error(403); return
            path=self.path.split('?',1)[0]
            if path=='/': body=(ROOT/'dashboard.html').read_bytes(); kind='text/html; charset=utf-8'
            elif path=='/api/status': body=json.dumps(m.payload()).encode(); kind='application/json'
            elif path=='/api/advisory': body=json.dumps(m.payload().get('advisory',{'read_only':True,'hardware_mode':'physical','safety_warnings':['No sample yet']})).encode(); kind='application/json'
            else: self.send_error(404); return
            self.send_response(200); self.send_header('Content-Type',kind); self.send_header('Content-Length',str(len(body))); self.send_header('Connection','close'); self.send_header('Cache-Control','no-store'); self.send_header('X-Content-Type-Options','nosniff'); self.send_header('Content-Security-Policy',"default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'"); self.end_headers(); self.wfile.write(body)
    return Handler
if __name__=='__main__':
    p=argparse.ArgumentParser(); p.add_argument('--state',type=pathlib.Path,default=ROOT/'data'); p.add_argument('--port',type=int,default=8765); p.add_argument('--interval',type=float,default=2); a=p.parse_args()
    m=Monitor(a.state,max(1,a.interval)); server=ThreadingHTTPServer(('127.0.0.1',a.port),handler(m)); threading.Thread(target=m.loop,daemon=True).start(); print(f'Open http://127.0.0.1:{a.port}',flush=True)
    try: server.serve_forever()
    except KeyboardInterrupt: pass
    finally: server.server_close()
