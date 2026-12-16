"""One source of truth for Markdown/JSON results. No downloads or privileged changes."""
import argparse, contextlib, hashlib, json, os, pathlib, platform, shutil, socket, subprocess, sys, tempfile, threading, time, urllib.request
from http.server import ThreadingHTTPServer
from mock_inference import Handler
from build_guard import ROOT
from host import WSL, WINDOWS, memory_mib

class Blocked(Exception): pass

def rust_smoke(exe):
    with tempfile.TemporaryDirectory() as td:
        root=pathlib.Path(td);repo=root/'fixture';repo.mkdir();(root/'config').mkdir()
        subprocess.run(['git','init','-q',str(repo)],check=True)
        (repo/'example.py').write_text('print("hello fixture")\n');subprocess.run(['git','-C',str(repo),'add','example.py'],check=True)
        cfg=json.loads((ROOT/'config/settings.json').read_text());cfg['timeout']=3
        s=ThreadingHTTPServer(('127.0.0.1',0),Handler);s.fail=False;s.delay=0
        thread=threading.Thread(target=s.serve_forever,daemon=True);thread.start()
        try:
            cfg['base_url']=f'http://127.0.0.1:{s.server_port}/v1';(root/'config/settings.json').write_text(json.dumps(cfg))
            hardware=json.loads(subprocess.check_output([str(exe),'hardware'],timeout=30))
            if hardware.get('available',0)<cfg['min_ram_mib']:raise Blocked('Rust live RAM below configured reserve')
            if hardware.get('psi_full') is not None and hardware['psi_full']>5:raise Blocked('Rust live memory pressure exceeds policy')
            cmd=[str(exe),'run',str(root),str(repo),'Review the fixture','eco']
            result=json.loads(subprocess.check_output(cmd,timeout=90))
            if len(result)!=10 or not all('MOCK ONLY' in r['text'] for r in result.values()):raise RuntimeError('Unexpected DAG result')
            resumed=json.loads(subprocess.check_output(cmd+['--resume'],timeout=30))
            if result!=resumed:raise RuntimeError('Checkpoint differs')
            return {'roles_completed':len(result),'resume_equal':True,'hardware':hardware}
        finally:s.shutdown();s.server_close();thread.join()

def rust_monitor(exe):
    with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
    p=subprocess.Popen([str(exe),'monitor',str(port)],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        url=f'http://127.0.0.1:{port}'; end=time.monotonic()+30
        while time.monotonic()<end:
            if p.poll() is not None:raise RuntimeError('Monitor exited')
            try:
                with urllib.request.urlopen(url+'/api/telemetry',timeout=2) as r:data=json.load(r)
                break
            except OSError:time.sleep(.2)
        else:raise RuntimeError('Monitor startup timed out')
        with urllib.request.urlopen(url,timeout=3) as r:
            if b'AI Orchestra' not in r.read():raise RuntimeError('Dashboard content missing')
        try:urllib.request.urlopen(urllib.request.Request(url,headers={'Host':'example.invalid'}),timeout=3)
        except urllib.error.HTTPError as e:
            if e.code!=403:raise
        else:raise RuntimeError('Unexpected Host accepted')
        return data
    finally:
        p.terminate()
        try:p.wait(timeout=5)
        except subprocess.TimeoutExpired:p.kill();p.wait()

def sandbox_probe():
    if WINDOWS or not shutil.which('bwrap'):raise Blocked('Linux Bubblewrap runtime unavailable')
    with tempfile.TemporaryDirectory() as d:
        p=pathlib.Path(d);work=p/'workspace';work.mkdir();outside=p/'outside.txt';outside.write_text('SYNTHETIC');(work/'ok.txt').write_text('fixture')
        cmd=['bash',str(ROOT/'scripts/sandbox.sh'),str(work),'sh','-c','test "$(cat ok.txt)" = fixture && ! test -r "$1" && ! touch blocked.txt && test -z "${ORCHESTRA_SENTINEL:-}"','probe',str(outside)]
        r=subprocess.run(cmd,capture_output=True,text=True,timeout=10,env={**os.environ,'ORCHESTRA_SENTINEL':'synthetic'})
        if r.returncode and ('namespace' in r.stderr.lower() or 'operation not permitted' in r.stderr.lower()):raise Blocked(r.stderr.strip())
        if r.returncode:raise RuntimeError(r.stderr or 'isolation probe failed')
        if (work/'blocked.txt').exists():raise RuntimeError('Host workspace modified')
        return {'workspace_read':True,'host_synthetic_file_hidden':True,'workspace_write_denied':True,'environment_cleared':True,'network':'not tested','process_limits':'not tested'}

def main():
    p=argparse.ArgumentParser();p.add_argument('--rust',action='store_true',help='Test existing Rust binaries and locked Cargo tests; no dependency downloads');p.add_argument('--output',type=pathlib.Path,default=ROOT/'validation');a=p.parse_args();out=a.output.resolve();out.mkdir(parents=True,exist_ok=True);logs=out/'logs';logs.mkdir(exist_ok=True);results=[]
    def record(name,fn):
        start=time.monotonic();status='PASS';evidence=None
        try:evidence=fn()
        except Blocked as e:status='BLOCKED';evidence=str(e)
        except Exception as e:status='FAIL';evidence=repr(e)
        results.append(dict(id=name,status=status,duration_seconds=round(time.monotonic()-start,3),evidence=evidence))
    def command(name,cmd,timeout=180):
        r=subprocess.run(cmd,cwd=ROOT,capture_output=True,text=True,errors='replace',timeout=timeout);path=logs/(name+'.log');path.write_text('$ '+repr(cmd)+'\n'+r.stdout+'\n'+r.stderr,encoding='utf-8')
        if r.returncode:raise RuntimeError(f'exit {r.returncode}: {path.name}')
        return {'command':cmd,'exit_code':r.returncode,'log':str(path.relative_to(out))}
    record('python-regression',lambda:command('python-regression',[sys.executable,'-m','unittest','discover','-s','tests','-v']))
    def shell():
        if WINDOWS or not shutil.which('bash'):raise Blocked('Bash not available on native Windows')
        files=sorted(ROOT.glob('*.sh'))+sorted((ROOT/'scripts').glob('*.sh'))
        for f in files:subprocess.run(['bash','-n',str(f)],check=True)
        return {'scripts':len(files)}
    record('shell-syntax',shell);record('linux-sandbox-probe',sandbox_probe)
    from short_benchmark import run as short_bench
    if memory_mib()[1]>=4096:record('short-python-benchmark',short_bench)
    else:results.append(dict(id='short-python-benchmark',status='BLOCKED',evidence='RAM below 4 GiB reserve'))
    if not WINDOWS:record('installer-dry-run',lambda:command('installer-dry-run',['bash','install.sh','--profile','headless','--dry-run']))
    if a.rust:
        def cargo():
            if not shutil.which('cargo'):raise Blocked('Cargo unavailable')
            if not (ROOT/'rust-core/Cargo.lock').exists():raise Blocked('No verified Cargo.lock; bootstrap separately with approval')
            if shutil.which('rustup') and '1.88.0-' not in subprocess.check_output(['rustup','toolchain','list'],text=True):raise Blocked('Pinned Rust toolchain not installed; no downloads permitted')
            return command('cargo-tests',['cargo','test','--offline','--locked','--manifest-path','rust-core/Cargo.toml'],600)
        record('rust-cargo-tests',cargo)
        exe_name='orchestra-core.exe' if WINDOWS else 'orchestra-core'
        candidates=[pathlib.Path(os.environ.get('CARGO_TARGET_DIR',ROOT/'rust-target'))/p/exe_name for p in ('release','debug')]+[ROOT/'rust-core'/'target'/p/exe_name for p in ('release','debug')]
        exe=next((x.resolve() for x in candidates if x.is_file()),None)
        def existing(fn):
            if exe is None:raise Blocked('Compiled Rust core unavailable')
            return fn(exe)
        record('rust-model-free-dag',lambda:existing(rust_smoke));record('rust-monitor-http',lambda:existing(rust_monitor))
        def nvml_probe(e):
            v=json.loads(subprocess.check_output([str(e),'hardware'],timeout=30))
            if 'error' in v or not isinstance(v.get('total'),int) or 'native_nvml' not in v:raise RuntimeError('Invalid hardware result')
            if v['native_nvml'] is not None and not isinstance(v['native_nvml'],list):raise RuntimeError('Invalid NVML payload')
            return v
        record('rust-nvml-fallback',lambda:existing(nvml_probe))
    else:
        for name in ('rust-cargo-tests','rust-model-free-dag','rust-monitor-http','rust-nvml-fallback'):results.append(dict(id=name,status='SKIPPED',evidence='Use --rust with prebuilt binaries and lockfiles'))
    for name,why in [('native-gui-rendering','Requires interactive desktop'),('native-windows-vm-isolation','Requires actual enabled Windows Sandbox and approved disposable fixture'),('nvml-physical-accuracy','Requires NVIDIA GPU and driver'),('basalt-real-inference','Requires verified engine and user supplied compatible model'),('llama-real-inference','Requires verified engine and user supplied compatible model'),('rtx5080-32gb-tuning','Requires target physical hardware')]:results.append(dict(id=name,status='BLOCKED',evidence=why))
    report={'environment':{'os':platform.platform(),'python':platform.python_version(),'wsl':WSL},'results':results}
    (out/'test-results.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
    md=['# AI Orchestra Alpha v0.0.1 - execution report','',f"Environment: {report['environment']}",'','| Test | Status | Evidence |','|---|---|---|']
    for r in results:md.append('| '+r['id']+' | '+r['status']+' | '+str(r['evidence']).replace('|','/').replace('\n',' ')+' |')
    (out/'TEST-REPORT.md').write_text('\n'.join(md)+'\n',encoding='utf-8');print('\n'.join(md));return int(any(r['status']=='FAIL' for r in results))
if __name__=='__main__':raise SystemExit(main())
