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
        return payload
def handler(m):
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.headers.get('Host') not in (f'127.0.0.1:{self.server.server_port}',f'localhost:{self.server.server_port}'): self.send_error(403); return
            path=self.path.split('?',1)[0]
            if path=='/': body=(ROOT/'dashboard.html').read_bytes(); kind='text/html; charset=utf-8'
            elif path=='/api/status': body=json.dumps(m.payload()).encode(); kind='application/json'
            else: self.send_error(404); return
            self.send_response(200); self.send_header('Content-Type',kind); self.send_header('Content-Length',str(len(body))); self.send_header('Connection','close'); self.send_header('Cache-Control','no-store'); self.send_header('X-Content-Type-Options','nosniff'); self.send_header('Content-Security-Policy',"default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'"); self.end_headers(); self.wfile.write(body)
    return Handler
if __name__=='__main__':
    p=argparse.ArgumentParser(); p.add_argument('--state',type=pathlib.Path,default=ROOT/'data'); p.add_argument('--port',type=int,default=8765); p.add_argument('--interval',type=float,default=2); a=p.parse_args()
    m=Monitor(a.state,max(1,a.interval)); server=ThreadingHTTPServer(('127.0.0.1',a.port),handler(m)); threading.Thread(target=m.loop,daemon=True).start(); print(f'Open http://127.0.0.1:{a.port}',flush=True)
    try: server.serve_forever()
    except KeyboardInterrupt: pass
    finally: server.server_close()
