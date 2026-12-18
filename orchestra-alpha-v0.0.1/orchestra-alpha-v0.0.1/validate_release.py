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
        # Positive + negative network isolation control: bind a real reachable loopback listener on host.
        srv=socket.socket(socket.AF_INET,socket.SOCK_STREAM)
        srv.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)
        srv.bind(('127.0.0.1',0)); srv.listen(4); port=srv.getsockname()[1]
        stop_evt=threading.Event()
        def _accept():
            srv.settimeout(0.2)
            while not stop_evt.is_set():
                try:
                    conn,_=srv.accept()
                    with conn: conn.sendall(b'OK\n')
                except OSError: continue
        th=threading.Thread(target=_accept,daemon=True); th.start()
        try:
            with socket.create_connection(('127.0.0.1',port),timeout=1.5) as c:
                if c.recv(8)!=b'OK\n': raise RuntimeError('Host positive-control listener failed')
            probe_py=(
                "import os,socket,sys\n"
                "assert open('ok.txt').read()=='fixture'\n"
                "assert not os.access(sys.argv[1],os.R_OK)\n"
                "try:\n"
                " open('blocked.txt','w').close(); raise SystemExit(11)\n"
                "except OSError: pass\n"
                "assert 'ORCHESTRA_SENTINEL' not in os.environ\n"
                "s=socket.socket(socket.AF_INET,socket.SOCK_STREAM); s.settimeout(1.0)\n"
                "try:\n"
                " s.connect(('127.0.0.1',int(sys.argv[3]))); raise SystemExit(12)\n"
                "except OSError: pass\n"
                "finally: s.close()\n"
                "pids=[x for x in os.listdir('/proc') if x.isdigit()]\n"
                "assert str(os.getppid())=='1' or int(sys.argv[2]) not in map(int,pids)\n"
            )
            cmd=['bash',str(ROOT/'scripts/sandbox.sh'),str(work),'python3','-c',probe_py,str(outside),str(os.getpid()),str(port)]
            r=subprocess.run(cmd,capture_output=True,text=True,timeout=10,env={**os.environ,'ORCHESTRA_SENTINEL':'synthetic'})
            if r.returncode and ('namespace' in r.stderr.lower() or 'operation not permitted' in r.stderr.lower()):raise Blocked(r.stderr.strip())
            if r.returncode:raise RuntimeError(r.stderr or f'isolation probe failed ({r.returncode})')
            if (work/'blocked.txt').exists():raise RuntimeError('Host workspace modified')
        finally:
            stop_evt.set(); srv.close(); th.join(timeout=2)
        fail_closed=subprocess.run(['/bin/bash',str(ROOT/'scripts/sandbox.sh'),str(work),'true'],capture_output=True,text=True,timeout=10,env={'PATH':'/nonexistent'})
        if fail_closed.returncode!=3:raise RuntimeError('Sandbox did not fail closed without bwrap')
        return {'workspace_read':True,'host_synthetic_file_hidden':True,'workspace_write_denied':True,'environment_cleared':True,'network_positive_control_outside_ok':True,'network_negative_control_inside_blocked':True,'pid_namespace_isolated':True,'fail_closed_missing_bwrap':True}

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
    if not WINDOWS:
        inst_cmd=['bash','install-macos.sh','--dry-run'] if sys.platform=='darwin' else ['bash','install.sh','--profile','headless','--dry-run']
        record('installer-dry-run',lambda:command('installer-dry-run',inst_cmd))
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
        def rust_fault_and_lifecycle(e):
            import sqlite3
            from http.server import BaseHTTPRequestHandler
            class FlakyHandler(BaseHTTPRequestHandler):
                def do_POST(self):
                    n=int(self.headers.get('Content-Length','0'))
                    _ = self.rfile.read(n)
                    with self.server.lock:
                        self.server.calls+=1; idx=self.server.calls
                    if idx==1:
                        self.send_response(429);self.send_header('Retry-After','0');self.send_header('Content-Length','0');self.end_headers();return
                    if idx==3:
                        self.send_error(503);return
                    b=json.dumps({'choices':[{'message':{'content':'MOCK ONLY: fault test'}}],'usage':{'prompt_tokens':0,'completion_tokens':0}}).encode()
                    self.send_response(200);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(b)));self.end_headers();self.wfile.write(b)
                def log_message(self,*args): pass
            with tempfile.TemporaryDirectory() as td:
                root=pathlib.Path(td);repo=root/'fixture';repo.mkdir();(root/'config').mkdir()
                subprocess.run(['git','init','-q',str(repo)],check=True)
                (repo/'sample.py').write_text('print("rust fault")\n',encoding='utf-8')
                subprocess.run(['git','-C',str(repo),'add','sample.py'],check=True)
                cfg=json.loads((ROOT/'config/settings.json').read_text(encoding='utf-8'));cfg['timeout']=3
                s=ThreadingHTTPServer(('127.0.0.1',0),FlakyHandler);s.calls=0;s.lock=threading.Lock()
                th=threading.Thread(target=s.serve_forever,daemon=True);th.start()
                try:
                    cfg['base_url']=f'http://127.0.0.1:{s.server_port}/v1';(root/'config/settings.json').write_text(json.dumps(cfg))
                    hw=json.loads(subprocess.check_output([str(e),'hardware'],timeout=15))
                    if hw.get('available',0)<cfg['min_ram_mib']:raise Blocked('Rust live RAM below configured reserve')
                    cmd=[str(e),'run',str(root),str(repo),'fault test','eco']
                    fail_run=subprocess.run(cmd,capture_output=True,text=True,timeout=60)
                    if fail_run.returncode==0:raise RuntimeError('Expected 503 failure on call 3')
                    db=sqlite3.connect(root/'data/rust/state.db')
                    done_before=db.execute('select count(*) from results').fetchone()[0]
                    db.close()
                    if done_before<1:raise RuntimeError('Expected partial checkpoint before 503')
                    calls_before=s.calls
                    resumed=json.loads(subprocess.check_output(cmd+['--resume'],timeout=60))
                    if len(resumed)!=10 or s.calls-calls_before!=10-done_before:raise RuntimeError('Unexpected resume call count')
                finally:
                    s.shutdown();s.server_close();th.join()
            sup=subprocess.run([str(e),'supervise','1','cpu','--max-restarts','1','--restart-window','30','--',sys.executable,'-c','import sys; sys.exit(1)'],capture_output=True,text=True,timeout=30)
            if sup.returncode==0 or 'restart loop' not in sup.stderr.lower():raise RuntimeError(f'Unexpected supervise result: rc={sup.returncode} stderr={sup.stderr!r}')
            return {'http_429_retried':True,'http_503_partial_checkpoint':done_before,'resume_recovered':True,'supervise_restart_loop_guarded':True}
        def rust_advisor_parity(e):
            from model_recommend import recommend as py_rec, scenario as py_scen
            parity={}
            for scen in ('cpu-16','legion-32'):
                py_out=py_rec(py_scen(scen))
                rs_out=json.loads(subprocess.check_output([str(e),'recommend',str(ROOT),'--scenario',scen],timeout=30))
                for k in ('suggested_first_trial','host_reserve_mib','host_weight_budget_mib','gpu_weight_budget_mib'):
                    if py_out[k]!=rs_out[k]:
                        raise RuntimeError(f'Parity mismatch on {scen}.{k}: py={py_out[k]!r} rs={rs_out[k]!r}')
                py_cands=[(c['id'],c['fit_status'],c['weights_mib'],c['runtime_allowance_mib'],c['new_download_storage_ok']) for c in py_out['candidates']]
                rs_cands=[(c['id'],c['fit_status'],c['weights_mib'],c['runtime_allowance_mib'],c['new_download_storage_ok']) for c in rs_out['candidates']]
                if py_cands!=rs_cands:
                    raise RuntimeError(f'Candidate list mismatch on {scen}')
                parity[scen]={'suggested_first_trial':rs_out['suggested_first_trial'],'candidates_matched':len(rs_cands)}
            sim=json.loads(subprocess.check_output([str(e),'simulate-scheduler'],timeout=30))
            if not sim.get('simulated') or len(sim.get('trace',[]))<7:
                raise RuntimeError('Invalid scheduler simulation output')
            kv=json.loads(subprocess.check_output([str(e),'kv-budget','5630','8192','2'],timeout=30))
            if not kv.get('conservative_fallback') or kv.get('kv_cache_mib',0)<=0:
                raise RuntimeError('Invalid kv-budget output')
            return {'parity':parity,'scheduler_sim_steps':len(sim['trace']),'kv_budget_mib':kv['kv_cache_mib']}
        def rust_phase4_batch3_checks(e):
            from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
            import threading
            # 1. Engine routing & capability checks
            eng_legion=json.loads(subprocess.check_output([str(e),'engines','--scenario','legion-32'],timeout=30))
            if not eng_legion.get('blackwell_detected') or eng_legion.get('basalt_capabilities_verified') is not False:
                raise RuntimeError(f'Unexpected legion-32 engine check: {eng_legion}')
            eng_cpu=json.loads(subprocess.check_output([str(e),'engines','--scenario','cpu-16'],timeout=30))
            if eng_cpu.get('blackwell_detected'):
                raise RuntimeError(f'Unexpected cpu-16 engine check: {eng_cpu}')

            # 2. Hybrid RAM+VRAM admission & rejection checks
            plan_ok=json.loads(subprocess.check_output([str(e),'plan-offload','40','455','2650','14912','600','600','48000'],timeout=30))
            if not plan_ok.get('admitted') or plan_ok.get('fit_classification')!='estimated':
                raise RuntimeError(f'Expected admitted hybrid plan: {plan_ok}')
            plan_low_ram=json.loads(subprocess.check_output([str(e),'plan-offload','40','455','2650','14912','600','600','8000'],timeout=30))
            if plan_low_ram.get('admitted') is not False:
                raise RuntimeError(f'Expected low-RAM rejection: {plan_low_ram}')
            plan_low_vram=json.loads(subprocess.check_output([str(e),'plan-offload','40','455','2650','2000','600','600','48000'],timeout=30))
            if plan_low_vram.get('admitted') is not False:
                raise RuntimeError(f'Expected low-VRAM rejection: {plan_low_vram}')

            # 3. Optimizer evidence rejection (incomplete physical fixture + invalid class) & hardware isolation
            with tempfile.TemporaryDirectory() as td:
                tdp=pathlib.Path(td)
                t4_key='linux|Tesla T4|arch7.5|vram15360|ram52214|cpu8'
                bad_rec=tdp/'bad.json'
                bad_rec.write_text(json.dumps({'hardware_key':t4_key,'environment_label':'T4','evidence_class':'physical-measured','provenance':'test','cpu_model':'Intel Xeon','gpu_arch':'sm_75','driver_version':'580.82.07','ram_total_mib':52214,'vram_total_mib':15360,'engine':'llama.cpp','engine_version':'b5120','model':'m','model_format':'GGUF','model_sha256':'unknown','quant':'Q4_K_M','prompt_suite':'suite-a','gpu_layers':25,'total_layers':40,'concurrency':4,'context_tokens':16384,'kv_quant':'q8_0','peak_vram_mib':14311,'end_vram_mib':14300,'peak_ram_mib':9000,'end_ram_mib':8500,'aggregate_tok_s':43.0,'per_agent_tok_s':10.0,'p95_latency_ms':1000.0,'completed_answer_rate':1.0,'stability_score':0.99,'gpu_temp_c':61,'status':'PASS'}),encoding='utf-8')
                bad_r=subprocess.run([str(e),'optimize',str(tdp),'--record',str(bad_rec)],capture_output=True,text=True,timeout=30)
                if bad_r.returncode==0:
                    raise RuntimeError('Optimizer accepted incomplete physical fixture with placeholder model_sha256')
                good_rec=tdp/'good.json'
                good_rec.write_text(json.dumps({'hardware_key':t4_key,'environment_label':'Google Colab Tesla T4 High-RAM','evidence_class':'physical-measured','provenance':'colab-vram-sweetspot-report.json','cpu_model':'Intel Xeon 2.00GHz','gpu_arch':'sm_75','gpu_name':'Tesla T4','driver_version':'580.82.07','ram_total_mib':52214,'vram_total_mib':15360,'engine':'llama.cpp','engine_version':'ggml-cuda-sm75-b5120','model':'Qwen3.5-35B-A3B','model_format':'GGUF','model_sha256':'3b46d1066bc91cc2d613e3bc22ce691dd77e6f0d33c9060690d24ce6de494375','quant':'Q4_K_M','prompt_suite':'multi-agent-4to8','gpu_layers':25,'total_layers':40,'concurrency':4,'context_tokens':16384,'kv_quant':'q8_0','peak_vram_mib':14311,'end_vram_mib':14260,'peak_ram_mib':9200,'end_ram_mib':8800,'aggregate_tok_s':43.47,'per_agent_tok_s':10.87,'p95_latency_ms':12000.0,'completed_answer_rate':0.98,'task_accuracy':None,'stability_score':0.98,'gpu_temp_c':61,'gpu_power_w':42.14,'status':'PASS'}),encoding='utf-8')
                t4_opt=json.loads(subprocess.check_output([str(e),'optimize',str(tdp),'--record',str(good_rec),'--hardware-key',t4_key],timeout=30))
                rtx_opt=json.loads(subprocess.check_output([str(e),'optimize',str(tdp),'--hardware-key','linux|RTX 5080 Laptop|arch12.0|vram16384|ram32768|cpu24'],timeout=30))
                if not t4_opt.get('proposed') or t4_opt['proposed'].get('task_accuracy') is not None or rtx_opt.get('proposed') is not None:
                    raise RuntimeError(f'Optimizer hardware scoping or accuracy separation failed: t4={t4_opt} rtx={rtx_opt}')

            # 4. Synthetic telemetry guard + live AdaptiveScheduler + in-flight monitor + Thinking retry + Truncated DAG block
            hw_live=json.loads(subprocess.check_output([str(e),'hardware'],timeout=30))
            if (hw_live.get('available') or 0) < 4096:
                raise Blocked(f"Rust live RAM ({hw_live.get('available')} MiB) below configured 4096 MiB reserve; safety guard preserved")
            with tempfile.TemporaryDirectory() as td:
                tdp=pathlib.Path(td); cfg_dir=tdp/'config'; repo=tdp/'repo'; cfg_dir.mkdir(); repo.mkdir()
                (repo/'app.py').write_text('def x(): return 1\n',encoding='utf-8')
                subprocess.run(['git','init','-q'],cwd=repo,check=True)
                subprocess.run(['git','config','user.email','t@local'],cwd=repo,check=True)
                subprocess.run(['git','config','user.name','T'],cwd=repo,check=True)
                subprocess.run(['git','add','.'],cwd=repo,check=True)
                subprocess.run(['git','commit','-q','-m','init'],cwd=repo,check=True)
                calls={'n':0,'mode':'think_retry','server_saw_disconnect':False}
                class ThinkHandler(BaseHTTPRequestHandler):
                    def log_message(self,*a): pass
                    def do_POST(self):
                        self.rfile.read(int(self.headers.get('Content-Length','0')))
                        calls['n']+=1
                        if calls['n']==1 and calls['mode']=='think_retry':
                            time.sleep(0.25)
                            body=json.dumps({'choices':[{'finish_reason':'length','message':{'content':'','reasoning_content':'Thinking first...'}}],'usage':{'total_tokens':32}}).encode()
                        elif calls['mode']=='slow_3s':
                            try:
                                self.send_response(200)
                                self.send_header('Content-Type','application/json')
                                self.send_header('Transfer-Encoding','chunked')
                                self.end_headers()
                                for _ in range(30):
                                    time.sleep(0.1)
                                    self.wfile.write(b'1\r\n \r\n')
                                    self.wfile.flush()
                                final_b=json.dumps({'choices':[{'finish_reason':'stop','message':{'content':'Too late.','reasoning_content':''}}],'usage':{'total_tokens':16}}).encode()
                                self.wfile.write(f'{len(final_b):x}\r\n'.encode()+final_b+b'\r\n0\r\n\r\n')
                                self.wfile.flush()
                            except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError, OSError):
                                calls['server_saw_disconnect']=True
                            return
                        elif calls['mode']=='always_truncated':
                            body=json.dumps({'choices':[{'finish_reason':'length','message':{'content':'Cut off','reasoning_content':''}}],'usage':{'total_tokens':32}}).encode()
                        else:
                            body=json.dumps({'choices':[{'finish_reason':'stop','message':{'content':'Concise final review.','reasoning_content':'Thought'}}],'usage':{'total_tokens':40}}).encode()
                        self.send_response(200); self.send_header('Content-Type','application/json'); self.send_header('Content-Length',str(len(body))); self.end_headers(); self.wfile.write(body)
                srv=ThreadingHTTPServer(('127.0.0.1',0),ThinkHandler)
                th=threading.Thread(target=srv.serve_forever,daemon=True); th.start()
                try:
                    settings_obj=json.loads((ROOT/'config/settings.json').read_text(encoding='utf-8'))
                    settings_obj['base_url']=f'http://127.0.0.1:{srv.server_port}/v1'
                    (cfg_dir/'settings.json').write_text(json.dumps(settings_obj),encoding='utf-8')
                    trace_file=tdp/'telemetry-trace.json'
                    normal_frame={'os':'linux','total':64000,'available':48000,'vram_free':12000,'temperature':60,'psi_full':0.0,'telemetry_age_secs':0.0,'simulated':True}
                    hot_frame={'os':'linux','total':64000,'available':48000,'vram_free':12000,'temperature':88,'psi_full':0.0,'telemetry_age_secs':0.0,'simulated':True}
                    trace_file.write_text(json.dumps([normal_frame,hot_frame]+[normal_frame]*14),encoding='utf-8')
                    # 4a. Accidental synthetic telemetry injection WITHOUT test mode MUST fail closed
                    env_prod=os.environ.copy(); env_prod['ORCHESTRA_TELEMETRY_TRACE']=str(trace_file); env_prod.pop('ORCHESTRA_TEST_MODE',None)
                    prod_r=subprocess.run([str(e),'run',str(tdp),str(repo),'Review app.py','performance'],env=env_prod,capture_output=True,text=True,timeout=30)
                    if prod_r.returncode==0 or 'rejected outside explicit test mode' not in prod_r.stderr:
                        raise RuntimeError(f'Expected synthetic telemetry rejection in prod mode: rc={prod_r.returncode} stderr={prod_r.stderr!r}')
                    # 4b. Explicit test mode: verify thermal pause + in-flight monitor + thinking retry + 10-role DAG completion
                    env_test=os.environ.copy(); env_test['ORCHESTRA_TELEMETRY_TRACE']=str(trace_file); env_test['ORCHESTRA_TEST_MODE']='1'
                    dag_out=json.loads(subprocess.check_output([str(e),'run',str(tdp),str(repo),'Review app.py','performance','--allow-synthetic-telemetry'],env=env_test,timeout=60))
                    if len(dag_out)!=10 or dag_out['architect'].get('response_state')!='completed' or dag_out['architect'].get('retries')!=1:
                        raise RuntimeError(f'Thinking retry or DAG failed: {dag_out.get("architect")}')
                    sched_trace=json.loads((tdp/'data/rust/scheduler-trace.json').read_text(encoding='utf-8'))
                    paused_steps=[s for s in sched_trace.get('trace',[]) if s.get('decision',{}).get('paused')]
                    inflight_steps=[s for s in sched_trace.get('trace',[]) if s.get('phase')=='in_flight']
                    if not paused_steps or 'gpu_thermal_throttle' not in paused_steps[0]['decision'].get('reasons',[]) or not inflight_steps:
                        raise RuntimeError(f'Expected thermal pause and in-flight monitor trace: {sched_trace}')
                    # 4c. Persistent truncated response MUST block downstream DAG roles and store partial_results
                    calls['n']=0; calls['mode']='always_truncated'
                    trunc_r=subprocess.run([str(e),'run',str(tdp),str(repo),'Truncated check','performance','--allow-synthetic-telemetry'],env=env_test,capture_output=True,text=True,timeout=30)
                    if trunc_r.returncode==0 or calls['n']>2:
                        raise RuntimeError(f'Truncated response should block downstream DAG: rc={trunc_r.returncode} calls={calls["n"]}')
                    # 4d. Long-running 3s mock request with injected in-flight emergency MUST close TCP socket in <1.5s
                    calls['n']=0; calls['mode']='slow_3s'; calls['server_saw_disconnect']=False
                    env_emg=env_test.copy(); env_emg['ORCHESTRA_EMERGENCY_INJECT_MS']='150'
                    t_emg0=time.monotonic()
                    emg_r=subprocess.run([str(e),'run',str(tdp),str(repo),'Emergency cancel check','performance','--allow-synthetic-telemetry'],env=env_emg,capture_output=True,text=True,timeout=30)
                    emg_s=round(time.monotonic()-t_emg0,3)
                    time.sleep(0.25)
                    if emg_r.returncode==0 or 'emergency abort' not in emg_r.stderr.lower() or emg_s>=1.5 or not calls['server_saw_disconnect']:
                        raise RuntimeError(f'Bounded TCP emergency cancellation failed: rc={emg_r.returncode} elapsed={emg_s}s disconnect={calls["server_saw_disconnect"]} stderr={emg_r.stderr!r}')
                    # 4e. Live --dynamic-routing on trivial task runs ONLY 1 specialist (docs) & persists routing + residency state
                    calls['n']=0; calls['mode']='normal'
                    dyn_out=json.loads(subprocess.check_output([str(e),'run',str(tdp),str(repo),'Update README typo','performance','--allow-synthetic-telemetry','--dynamic-routing'],env=env_test,timeout=60))
                    if list(dyn_out.keys())!=['docs']:
                        raise RuntimeError(f'Dynamic routing should run only docs for trivial task: {list(dyn_out.keys())}')
                    rt_trace=json.loads((tdp/'data/rust/routing-trace.json').read_text(encoding='utf-8'))
                    res_state=json.loads((tdp/'data/rust/residency-state.json').read_text(encoding='utf-8'))
                    if rt_trace.get('mode')!='dynamic' or not res_state.get('shared_model_enforced'):
                        raise RuntimeError(f'Missing dynamic routing or residency state: rt={rt_trace} res={res_state}')
                    # 4f. Closed-loop tune persists SQLite decision and refuses unverified hardware promotion
                    tune_out=json.loads(subprocess.check_output([str(e),'tune',str(tdp),'--profile','quality-first','--hardware-key','linux|RTX 5080|arch12.0|vram16384|ram32768|cpu24'],timeout=30))
                    if tune_out.get('decision_action')!='ROLLBACK_NO_VERIFIED_CANDIDATE' or not tune_out.get('history'):
                        raise RuntimeError(f'Unexpected closed-loop tune output: {tune_out}')
                finally:
                    srv.shutdown(); srv.server_close(); th.join()
            return {'engines_checked':True,'hybrid_admission_checked':True,'optimizer_rejected_incomplete_physical':True,'synthetic_guard_enforced':True,'live_scheduler_paused_and_inflight_monitored':True,'thinking_retry_and_truncated_dag_block_verified':True,'bounded_emergency_cancel_seconds':emg_s,'server_saw_client_disconnect':True,'server_side_cancellation_verified':False,'dynamic_routing_1_vs_10_verified':True,'residency_state_persisted':True,'closed_loop_tune_persisted':True}
        record('rust-nvml-fallback',lambda:existing(nvml_probe))
        record('rust-fault-and-lifecycle',lambda:existing(rust_fault_and_lifecycle))
        record('rust-advisor-parity',lambda:existing(rust_advisor_parity))
        record('rust-phase4-batch3-checks',lambda:existing(rust_phase4_batch3_checks))
    else:
        for name in ('rust-cargo-tests','rust-model-free-dag','rust-monitor-http','rust-nvml-fallback','rust-fault-and-lifecycle','rust-advisor-parity','rust-phase4-batch3-checks'):results.append(dict(id=name,status='SKIPPED',evidence='Use --rust with prebuilt binaries and lockfiles'))
    for name,why in [('native-gui-rendering','Requires interactive desktop'),('native-windows-vm-isolation','Requires actual enabled Windows Sandbox and approved disposable fixture'),('nvml-physical-accuracy','Requires NVIDIA GPU and driver'),('basalt-real-inference','Requires verified engine and user supplied compatible model'),('llama-real-inference','Requires verified engine and user supplied compatible model'),('rtx5080-32gb-tuning','Requires target physical hardware')]:results.append(dict(id=name,status='BLOCKED',evidence=why))
    report={'environment':{'os':platform.platform(),'python':platform.python_version(),'wsl':WSL},'results':results}
    (out/'test-results.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
    md=['# AI Orchestra Alpha v0.0.1 - execution report','',f"Environment: {report['environment']}",'','| Test | Status | Evidence |','|---|---|---|']
    for r in results:md.append('| '+r['id']+' | '+r['status']+' | '+str(r['evidence']).replace('|','/').replace('\n',' ')+' |')
    (out/'TEST-REPORT.md').write_text('\n'.join(md)+'\n',encoding='utf-8');print('\n'.join(md));return int(any(r['status']=='FAIL' for r in results))
if __name__=='__main__':raise SystemExit(main())
