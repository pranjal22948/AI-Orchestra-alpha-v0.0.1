"""Explicit, sequential engine trials. No model changes or invented backend flags."""
import argparse,json,subprocess,time,urllib.request,pathlib,sys,os
from adaptive import memory
from runtime import run_lock, NoRedirect
ROOT=pathlib.Path(__file__).resolve().parent

def trial(c,reserve):
    if memory()['available']<reserve+2048: raise RuntimeError('RAM admission failed')
    url='http://127.0.0.1:8080'
    opener=urllib.request.build_opener(urllib.request.ProxyHandler({}),NoRedirect())
    try:
        with opener.open(url+'/health',timeout=1): pass
    except Exception: pass
    else: raise RuntimeError('Existing engine detected; stop it first')
    # Bind probe also detects servers with no health endpoint.
    import socket
    with socket.socket() as s: s.bind(('127.0.0.1',8080))
    p=subprocess.Popen(c['argv'],start_new_session=os.name!='nt')
    try:
        start=time.monotonic()
        while time.monotonic()-start<120:
            if p.poll() is not None: raise RuntimeError('engine exited')
            if memory()['available']<reserve: raise RuntimeError('RAM reserve breached')
            try:
                with opener.open(url+'/health',timeout=1): break
            except Exception: time.sleep(1)
        else: raise RuntimeError('startup timeout')
        req=urllib.request.Request(url+'/v1/chat/completions',data=json.dumps({'model':c['model'],'messages':[{'role':'user','content':'Return only the integer result of 17 + 25.'}],'max_tokens':32,'temperature':0}).encode(),headers={'Content-Type':'application/json'})
        t=time.monotonic()
        with opener.open(req,timeout=30) as r: v=json.load(r)
        elapsed=time.monotonic()-t
        if memory()['available']<reserve: raise RuntimeError('RAM reserve breached')
        return {'name':c['name'],'seconds':elapsed,'correct':v['choices'][0]['message']['content'].strip()=='42','usage':v.get('usage'),'available_after_mib':memory()['available']}
    finally:
        if p.poll() is None:
            if os.name=='nt': p.terminate()
            else:
                import signal
                os.killpg(p.pid,signal.SIGTERM)
            try:p.wait(timeout=5)
            except subprocess.TimeoutExpired:
                if os.name=='nt':p.kill()
                else:os.killpg(p.pid,signal.SIGKILL)
                p.wait()

def main():
    a=argparse.ArgumentParser();a.add_argument('config');a.add_argument('--run',action='store_true');a.add_argument('--reserve',type=int,default=6144);args=a.parse_args()
    cs=json.loads(pathlib.Path(args.config).read_text());print(json.dumps(cs,indent=2))
    if not args.run:return
    if any(c.get('cpu_only') is not True for c in cs):raise SystemExit('Live matrix currently restricted to explicitly configured CPU-only trials; GPU thermal supervision pending')
    if args.reserve<4096:raise SystemExit('Reserve must be at least 4096 MiB')
    rows=[]
    with run_lock(ROOT/'data/engine'):
        for c in cs:
            try:rows.append(trial(c,args.reserve))
            except Exception as e:rows.append({'name':c['name'],'error':str(e)})
    good=sorted((r for r in rows if r.get('correct')),key=lambda r:r['seconds']);report={'trials':rows,'recommended':good[0]['name'] if good else None,'scope':'single arithmetic smoke test, not production ranking'}
    pathlib.Path('engine-matrix-report.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
if __name__=='__main__':main()
