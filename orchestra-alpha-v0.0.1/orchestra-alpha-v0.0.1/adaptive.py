#!/usr/bin/env python3
"""Linux memory policy and supervised local engine launcher; no model downloads."""
import argparse,json,pathlib,subprocess,time,os,signal,shutil,threading,urllib.request
ROOT=pathlib.Path(__file__).resolve().parent

def memory():
    if os.name=="nt" or os.uname().sysname=="Darwin":
        from host import memory_mib
        total,available=memory_mib()
        return dict(total=total,available=available,swap_used=0 if os.name!="nt" else None,psi_full=None,swap_out=0)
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

def _terminate_proc(proc, timeout=10):
    """Gracefully terminate a supervised child (and process group on POSIX), escalating to kill on timeout."""
    if proc.poll() is not None:
        return
    try:
        if os.name=="nt": proc.terminate()
        else: os.killpg(proc.pid,signal.SIGTERM)
    except OSError:
        return
    try: proc.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        try:
            if os.name=="nt": proc.kill()
            else: os.killpg(proc.pid,signal.SIGKILL)
        except OSError:
            return
        proc.wait()

def _check_health(url, timeout=2.0):
    from runtime import local_open
    import urllib.error
    req=urllib.request.Request(url,method='GET')
    try:
        with local_open(req,timeout=timeout) as r:
            return 200<=getattr(r,'status',200)<500
    except ValueError:
        raise
    except urllib.error.HTTPError as e:
        e.close()
        return False
    except OSError:
        return False

def _guard_check(reserve, cpu):
    from host import physical_free_gib
    from orchestra import telemetry
    m=memory()
    if m['available']<reserve+2048: raise SystemExit('Insufficient available RAM to start engine')
    if physical_free_gib(ROOT)<2: raise SystemExit('Insufficient filesystem space')
    t=telemetry()
    if not cpu and (t['temp'] is None or t['temp']>=82): raise SystemExit('GPU thermal telemetry missing or too hot')
    return m, t

def supervise(cmd,reserve,cpu=False,health_url=None,max_restarts=0,restart_window=60,poll_interval=2.0,health_failures=3,shutdown_timeout=10,health_grace_polls=5):
    if health_url:
        _check_health(health_url, timeout=1.0)
    m, _=_guard_check(reserve, cpu)
    from orchestra import telemetry
    from runtime import run_lock
    stop=threading.Event()
    prev_handlers={}
    if threading.current_thread() is threading.main_thread():
        def _on_sig(signum, frame): stop.set()
        for sig in [s for s in (getattr(signal,'SIGINT',None),getattr(signal,'SIGTERM',None)) if s is not None]:
            prev_handlers[sig]=signal.getsignal(sig); signal.signal(sig,_on_sig)
    restarts=[]
    try:
        with run_lock(ROOT/'data/engine'):
            while not stop.is_set():
                proc=subprocess.Popen(cmd,start_new_session=os.name!="nt"); bad=0; last=m['swap_out']; unhealthy=0; health_seen=False; polls=0; forced_restart=False
                try:
                    while proc.poll() is None:
                        if stop.wait(poll_interval):
                            _terminate_proc(proc, timeout=shutdown_timeout)
                            return 0
                        polls+=1
                        m=memory(); t=telemetry()
                        pressure=m['available']<reserve or (m['psi_full'] is not None and m['psi_full']>5) or m['swap_out']-last>4096
                        last=m['swap_out']; bad=bad+1 if pressure else 0
                        if bad>=3 or m['available']<2048 or (not cpu and (t['temp'] is None or t['temp']>=82)):
                            raise RuntimeError('Engine stopped: memory or thermal guard')
                        if health_url:
                            ok=_check_health(health_url)
                            if ok: health_seen=True; unhealthy=0
                            elif health_seen or polls>=health_grace_polls:
                                unhealthy+=1
                                if unhealthy>=health_failures:
                                    forced_restart=True
                                    _terminate_proc(proc, timeout=shutdown_timeout)
                                    break
                finally:
                    _terminate_proc(proc, timeout=shutdown_timeout)
                rc=proc.returncode
                if stop.is_set(): return 0
                if rc==0 and not forced_restart: return 0
                if max_restarts<=0: return rc if rc is not None else 1
                now=time.monotonic()
                restarts=[ts for ts in restarts if now-ts<=restart_window]
                if len(restarts)>=max_restarts:
                    raise RuntimeError('Engine restart loop detected; stopping supervision')
                restarts.append(now)
                backoff=min(0.25*(2**(len(restarts)-1)),4.0)
                if stop.wait(backoff): return 0
                m, _=_guard_check(reserve, cpu)
            return 0
    finally:
        for sig, h in prev_handlers.items(): signal.signal(sig, h)

def main():
    p=argparse.ArgumentParser(); p.add_argument('--cpu',action='store_true',help='Explicit CPU-only llama.cpp'); p.add_argument('--headless',action='store_true'); p.add_argument('--apply',action='store_true'); p.add_argument('--engine',choices=['llama','basalt']); p.add_argument('--model'); p.add_argument('--binary'); p.add_argument('--basalt-config'); p.add_argument('--health-url'); p.add_argument('--max-restarts',type=int,default=0); p.add_argument('--restart-window',type=int,default=60); a=p.parse_args(); c=configure(a.headless)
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
    raise SystemExit(supervise(cmd,c['min_ram_mib'],a.cpu,health_url=a.health_url,max_restarts=max(0,a.max_restarts),restart_window=max(1,a.restart_window)))
if __name__=='__main__': main()
