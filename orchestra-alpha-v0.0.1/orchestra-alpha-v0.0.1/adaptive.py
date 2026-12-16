#!/usr/bin/env python3
"""Linux memory policy and supervised local engine launcher; no model downloads."""
import argparse,json,pathlib,subprocess,time,os,signal,shutil
ROOT=pathlib.Path(__file__).resolve().parent

def memory():
    if os.name=="nt":
        from host import memory_mib
        total,available=memory_mib()
        return dict(total=total,available=available,swap_used=None,psi_full=None,swap_out=0)
    m={k:int(v.split()[0])//1024 for k,v in (l.split(':',1) for l in pathlib.Path('/proc/meminfo').read_text().splitlines()) if v.strip() and v.split()[0].isdigit()}
    p=pathlib.Path('/proc/pressure/memory'); psi=None
    if p.exists():
        psi=float(next(l for l in p.read_text().splitlines() if l.startswith('full ')).split()[1].split('=')[1])
    vm=dict(l.split() for l in pathlib.Path('/proc/vmstat').read_text().splitlines())
    return dict(total=m['MemTotal'],available=m['MemAvailable'],swap_used=m.get('SwapTotal',0)-m.get('SwapFree',0),psi_full=psi,swap_out=int(vm.get('pswpout',0)))

def policy(total,headless=False):
    return dict(slots=1 if total<24000 else 2 if total<48000 else 4, reserve=5120 if headless else 6144, context_per_slot=8192)

def configure(headless=False):
    p=ROOT/'config/settings.json'; c=json.loads(p.read_text()); a=policy(memory()['total'],headless); c.update(slots=a['slots'],context_pool=a['slots']*a['context_per_slot'],min_ram_mib=a['reserve']); c['profiles']={k:min(v,a['slots']) for k,v in {'eco':1,'balanced':2,'performance':4,'deep':1,'cyber-lab':1,'gaming':0}.items()}; return c

def supervise(cmd,reserve,cpu=False):
    m=memory()
    if m['available']<reserve+2048: raise SystemExit('Insufficient available RAM to start engine')
    from host import physical_free_gib
    if physical_free_gib(ROOT)<2: raise SystemExit('Insufficient filesystem space')
    from orchestra import telemetry
    t=telemetry()
    if not cpu and (t['temp'] is None or t['temp']>=82): raise SystemExit('GPU thermal telemetry missing or too hot')
    from runtime import run_lock
    with run_lock(ROOT/'data/engine'):
        proc=subprocess.Popen(cmd,start_new_session=os.name!="nt"); bad=0; last=m['swap_out']
        try:
            while proc.poll() is None:
                time.sleep(2); m=memory(); t=telemetry(); pressure=m['available']<reserve or (m['psi_full'] is not None and m['psi_full']>5) or m['swap_out']-last>4096; last=m['swap_out']; bad=bad+1 if pressure else 0
                if bad>=3 or m['available']<2048 or (not cpu and (t['temp'] is None or t['temp']>=82)):
                    raise RuntimeError('Engine stopped: memory or thermal guard')
            return proc.returncode
        finally:
            if proc.poll() is None:
                proc.terminate() if os.name=="nt" else os.killpg(proc.pid,signal.SIGTERM)
                try: proc.wait(timeout=10)
                except subprocess.TimeoutExpired: proc.kill() if os.name=="nt" else os.killpg(proc.pid,signal.SIGKILL); proc.wait()

def main():
    p=argparse.ArgumentParser(); p.add_argument('--cpu',action='store_true',help='Explicit CPU-only llama.cpp'); p.add_argument('--headless',action='store_true'); p.add_argument('--apply',action='store_true'); p.add_argument('--engine',choices=['llama','basalt']); p.add_argument('--model'); p.add_argument('--binary'); p.add_argument('--basalt-config'); a=p.parse_args(); c=configure(a.headless)
    if a.engine and not a.apply: c=json.loads((ROOT/'config/settings.json').read_text())
    if a.apply:
        from runtime import atomic_text
        f=ROOT/'config/settings.json'; backup=f.with_suffix('.json.bak'); shutil.copy2(f,backup); atomic_text(f,json.dumps(c,indent=2))
    if not a.engine: print(json.dumps({'memory':memory(),'recommended':c},indent=2)); return
    if not a.binary: p.error('--binary required')
    if a.engine=='llama':
        if not a.model or not pathlib.Path(a.model).is_file(): p.error('Existing GGUF required')
        cmd=[a.binary,'-m',a.model,'--alias','local-main','--host','127.0.0.1','--port','8080','-ngl','0' if a.cpu else '99','-c',str(c['context_pool']),'--parallel',str(c['slots']),'-fa','on','-ctk','q8_0','-ctv','q8_0']
    else:
        if a.cpu: p.error('CPU Basalt support not verified')
        if os.name=="nt": p.error("Basalt native Windows support unverified; use llama.cpp")
        if not a.basalt_config or not pathlib.Path(a.basalt_config).is_file(): p.error('Verified local Basalt configuration required')
        cmd=[a.binary,'serve','--config',a.basalt_config]
    raise SystemExit(supervise(cmd,c['min_ram_mib'],a.cpu))
if __name__=='__main__': main()
