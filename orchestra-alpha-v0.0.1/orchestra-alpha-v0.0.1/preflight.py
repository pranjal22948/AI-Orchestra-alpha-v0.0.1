#!/usr/bin/env python3
"""Read-only machine assessment; optional guarded engine launch."""
import argparse, json, os, pathlib, platform, shutil, subprocess, sys
from pathlib import Path
from host import HOST, WINDOWS, WSL, inventory, host_live, memory_mib, gpu_command, ac_status, physical_free_gib
ROOT = pathlib.Path(__file__).resolve().parent

def command(args):
    if args[0]=='nvidia-smi': args=gpu_command(args[1:])
    try: return subprocess.check_output(args, text=True, stderr=subprocess.DEVNULL, timeout=8).strip()
    except (OSError, subprocess.SubprocessError): return ''

def number(value):
    try: return float(value.strip().split()[0])
    except (ValueError, IndexError, AttributeError): return None

def power_memory():
    # No sudo, no writes, no stress test. Unknown readings remain null.
    fields = ('power.draw','power.limit','power.default_limit','power.max_limit','enforced.power.limit')
    gpu = {f: number(command(['nvidia-smi','-i','0','--query-gpu='+f,'--format=csv,noheader,nounits'])) for f in fields}
    dmi = command(['dmidecode','--type','17'])
    modules = []
    for block in dmi.split('Memory Device\n')[1:]:
        row = dict(line.strip().split(':',1) for line in block.splitlines() if ':' in line)
        if row.get('Size','').strip() in ('No Module Installed','Unknown',''): continue
        modules.append({'locator':row.get('Locator','').strip(), 'type':row.get('Type','').strip(), 'rated_speed_mt_s':number(row.get('Speed')), 'configured_speed_mt_s':number(row.get('Configured Memory Speed',row.get('Configured Clock Speed')))})
    def readnum(path):
        try: return number(path.read_text())
        except OSError: return None
    zones=[]
    for path in sorted(Path('/sys/class/powercap').glob('*')):
        try: name=(path/'name').read_text().strip()
        except OSError: continue
        if not name.startswith('package'): continue
        limits=[]
        for f in sorted(path.glob('constraint_*_power_limit_uw')):
            v=readnum(f)
            try: label=f.with_name(f.name.replace('power_limit_uw','name')).read_text().strip()
            except OSError: label=f.name
            if v is not None: limits.append({'name':label,'watts':v/1e6})
        zones.append({'name':name,'limits':limits})
    supplies=[]
    for path in Path('/sys/class/power_supply').glob('*'):
        try: kind=(path/'type').read_text().strip()
        except OSError: continue
        online=readnum(path/'online'); power=readnum(path/'power_now'); voltage=readnum(path/'voltage_now'); current=readnum(path/'current_now')
        supplies.append({'name':path.name,'type':kind,'online':online,'reported_power_w':power/1e6 if power is not None else abs(voltage*current)/1e12 if voltage is not None and current is not None else None})
    ac=[x['online'] for x in supplies if x['type'] in ('Mains','USB','USB_C','USB_PD') and x['online'] is not None]
    if HOST:
        h=host_live(); modules=[{'locator':x.get('Manufacturer'),'rated_speed_mt_s':x.get('Speed'),'configured_speed_mt_s':x.get('ConfiguredClockSpeed')} for x in inventory().get('ram',[])]; online=ac_status(h)
        if online is not None: ac=[online]
    return {'ram_modules':modules,'gpu_power_w':gpu,'cpu_package_power_limits':zones,'power_supplies':supplies,'external_power_online':any(ac) if ac else None,'whole_system_wall_power_w':None,'cpu_rated_tdp_w':None,'gpu_advertised_tgp_w':None,'adapter_rated_w':None}

def assess(model=None, engine='llama-server'):
    ram, available = memory_mib()
    gpu = command(['nvidia-smi','-i','0','--query-gpu=name,memory.total,memory.free,temperature.gpu,driver_version','--format=csv,noheader,nounits'])
    name, total, free, temp, driver = 'Unknown',0,0,None,''
    try:
        name,t,f,h,driver = [x.strip() for x in gpu.split(',')]; total,free,temp = int(t),int(f),int(h)
    except ValueError: pass
    cpu = len(os.sched_getaffinity(0)) if hasattr(os,'sched_getaffinity') else os.cpu_count() or 1
    disk = int(physical_free_gib(ROOT))
    tools = {x: bool(shutil.which(x)) for x in ('git','bwrap','cmake','nvcc','nvidia-smi')}
    points = {'gpu': min(40, int(total/16384*40)), 'ram': min(25,int(ram/65536*25)), 'cpu': min(15,int(cpu/16*15)), 'disk': min(10,int(disk/50*10)), 'tools': 5*int(tools['git'])+5*int(tools['bwrap'])}
    score = sum(points.values()); blockers=[]; warnings=[]
    if platform.system() not in ('Linux','Windows') or sys.version_info<(3,10): blockers.append('Windows or Linux and Python 3.10+ required')
    if not tools['git']: blockers.append('Git missing')
    if available<8192: warnings.append('Less than 8 GiB available RAM: inference may be unsuitable')
    if disk<2: blockers.append('Less than 2 GiB free project disk')
    if temp is not None and temp>=85: blockers.append('GPU too hot for launch')
    if not tools['bwrap']: warnings.append('Sandbox unavailable; review-only use')
    if not total: warnings.append('NVIDIA GPU telemetry unavailable; CPU fallback requires explicit approval')
    profile = 'performance' if score>=80 and free>=12000 and available>=24000 else 'balanced' if score>=55 and free>=8000 and available>=16000 else 'eco'
    slots = {'performance':4,'balanced':2,'eco':1}[profile]
    telemetry = power_memory()
    if telemetry['external_power_online'] is False:
        warnings.append('Running on battery: cap concurrency at one; connect AC for benchmarking'); profile='eco'; slots=1
    if not telemetry['ram_modules']: warnings.append('RAM speed unavailable; optional administrator-run dmidecode --type 17 can verify it')
    if telemetry['gpu_power_w']['enforced.power.limit'] is not None and telemetry['gpu_power_w']['enforced.power.limit'] < 75:
        warnings.append('Low enforced GPU power limit (heuristic); cap concurrency at one'); profile='eco'; slots=1
    size = None
    if model:
        p=pathlib.Path(model)
        if not p.is_file(): blockers.append('Model file missing')
        else:
            with p.open('rb') as f: magic=f.read(4)
            if magic!=b'GGUF': blockers.append('Model is not a GGUF file')
            size=(p.stat().st_size+2**20-1)//2**20
    else: warnings.append('No model supplied; fit cannot be assessed')
    if size is not None and free < size+3072:
        warnings.append('Full GPU residency not recommended: file size plus 3 GiB reserve exceeds free VRAM'); profile='eco'; slots=1
    from readiness import evaluate
    return dict(readiness=evaluate(ram,available,disk,bool(total)),pci_devices=command(['lspci']),score=score,points=points,profile=profile,slots=slots,blockers=blockers,warnings=warnings,hardware=dict(host=host_live(),host_inventory=inventory(),os=platform.platform(),cpu_threads=cpu,ram_mib=ram,available_ram_mib=available,gpu=name,vram_mib=total,free_vram_mib=free,temp_c=temp,driver=driver,disk_gib=disk),power_memory=telemetry,tools=tools,model_mib=size,engine_found=bool(shutil.which(engine)),model=model)

def main():
    p=argparse.ArgumentParser(); p.add_argument('--model',default=os.getenv('MODEL')); p.add_argument('--engine',default=os.getenv('LLAMA_SERVER','llama-server')); p.add_argument('--report',type=pathlib.Path); p.add_argument('--launch',action='store_true'); p.add_argument('--allow-cpu',action='store_true'); a=p.parse_args()
    r=assess(a.model,a.engine); cpu=False
    if a.launch:
        if r['hardware']['available_ram_mib']<8192: r['blockers'].append('Less than 8 GiB available RAM for inference')
        if not r['engine_found']: r['blockers'].append('llama-server not found')
        if r['model_mib'] is None: r['blockers'].append('Provide --model')
        elif r['hardware']['free_vram_mib']<r['model_mib']+3072:
            if a.allow_cpu and r['hardware']['available_ram_mib']>=r['model_mib']+8192: cpu=True
            else: r['blockers'].append('Insufficient estimated GPU fit; use smaller model or explicitly allow CPU fallback')
    r['decision']='blocked' if r['blockers'] else ('launch-cpu' if cpu else 'launch-gpu') if a.launch else 'assessment-only'
    if a.report: a.report.write_text(json.dumps(r,indent=2)+'\n')
    print(json.dumps(r,indent=2),flush=True)
    if r['blockers']: return 2
    if a.launch:
        # Existing scheduler assumes four server slots and a 16K total context.
        # Preserve that contract; recommended profile caps client concurrency.
        print('Use orchestra.py --profile '+r['profile']+' in another terminal.',flush=True)
        return subprocess.call([a.engine,'-m',str(pathlib.Path(a.model).resolve()),'--alias','local-main','--host','127.0.0.1','--port','8080','-ngl','0' if cpu else '99','-c','16384','--parallel','4','-fa','on','-ctk','q8_0','-ctv','q8_0'],env=os.environ)
    return 0
if __name__=='__main__': sys.exit(main())
