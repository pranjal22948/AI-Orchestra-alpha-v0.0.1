#!/usr/bin/env python3
"""Read-only hardware shortlist and optional operator-attested benchmark comparison."""
import argparse, json, math, os, pathlib, platform, re, shutil
from adaptive import policy
ROOT = pathlib.Path(__file__).resolve().parent
CATALOG = ROOT / 'config/model-recommendations.json'
SUITE = 'orchestra-benign-smoke-v1'
CONTEXT = 4096

def number(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v) and v >= 0

def hardware(total, available, disk, gpu_name=None, gpu_free=None, os_kind='linux', headless=False, cpu=None, gpu_total=None, host_available=None, simulated=False):
    return dict(total_mib=total, available_mib=available, disk_free_gib=disk, gpu_name=gpu_name, gpu_free_mib=gpu_free, gpu_total_mib=gpu_total, os=os_kind, headless=headless, cpu=cpu, host_available_mib=host_available, simulated=simulated)

def identity(h):
    return {k:h.get(k) for k in ('os','cpu','total_mib','gpu_name','gpu_total_mib','headless')}

def system_disk_budget(disk, windows):
    if not windows:return disk
    drive=os.environ.get("SystemDrive")
    if not drive or not number(disk):return None
    try:return min(disk,shutil.disk_usage(drive+os.sep).free/2**30)
    except OSError:return None

def live(directory, headless=False):
    from host import memory_mib, physical_free_gib, WSL, WINDOWS, host_live, inventory
    from monitor import gpu
    total,avail=memory_mib(); rows=gpu(); g=rows[0] if rows else {}
    gt,gu=g.get('memory.total'),g.get('memory.used')
    free=max(0,gt-gu) if number(gt) and number(gu) and gt>=gu else None
    cpu=platform.processor() or platform.machine()
    if WINDOWS or WSL:
        c=inventory().get('cpu') or {}
        if isinstance(c,dict): cpu=c.get('Name') or cpu
    else:
        try:
            cpu=next(line.split(':',1)[1].strip() for line in pathlib.Path('/proc/cpuinfo').read_text().splitlines() if line.startswith('model name'))
        except (OSError,StopIteration): pass
    host=host_live().get('ram_free_mib') if WSL else None
    return hardware(total,avail,system_disk_budget(physical_free_gib(directory),WINDOWS),g.get('name'),free,'wsl' if WSL else 'windows' if WINDOWS else 'linux',headless,cpu,gt,host)

def scenario(name):
    if name=='cpu-16': return hardware(16384,12288,69,os_kind='windows',cpu='example CPU',simulated=True)
    return hardware(32768,24576,100,'NVIDIA GeForce RTX 5080 Laptop GPU',14336,'linux',False,'example Core Ultra 9',16384,simulated=True)

def recommend(h, catalog=None):
    catalog=catalog or json.loads(CATALOG.read_text(encoding='utf-8'))
    total=h.get('total_mib'); available=h.get('available_mib'); disk=h.get('disk_free_gib')
    configured=json.loads((ROOT/'config/settings.json').read_text(encoding='utf-8')).get('min_ram_mib',8192)
    reserve=max(policy(total if number(total) else 0,h.get('headless',False))['reserve'],configured if number(configured) else 8192)
    if h.get('os')=='wsl':
        host=h.get('host_available_mib'); available=min(available,host) if number(host) and number(available) else None
    ram=max(0,min(available,total)-reserve) if number(available) and number(total) and total>0 else 0
    v=h.get('gpu_free_mib'); gt=h.get('gpu_total_mib'); vram=max(0,min(v,gt)-3072) if number(v) and number(gt) and h.get('gpu_name') else 0
    # Headroom assumptions for one 4K text slot; these are not architecture-specific KV estimates.
    candidates=[]
    for c in catalog['candidates']:
        w=math.ceil(c['size_gb']*10**9/2**20); overhead=2048 if w<10240 else 4096
        mode='blocked'; reason='Insufficient measured RAM/VRAM headroom'
        if c['engine']=='Basalt':
            blackwell=bool(re.search(r'\bRTX\s+50[0-9]{2}\b',h.get('gpu_name') or '',re.I))
            if h.get('os')!='linux' or not blackwell: reason='Basalt trial requires native Linux and detected supported Blackwell; backend compatibility must be checked'
            elif ram>=max(0,w-vram)+overhead and vram>=8192: mode='offload-experimental';reason='Combined weight budget only; verify Basalt pack and actual residency'
        elif ram>=overhead and vram>=w: mode='gpu-candidate';reason='Weight budget with GPU and host reserves; verify actual context allocation'
        elif vram>=4096 and ram>=max(0,w-vram)+overhead: mode='offload-experimental';reason='Partial GPU offload may fit; actual split and speed unknown'
        elif ram>=w+overhead: mode='cpu-candidate';reason='Host weight budget with runtime allowance; CPU speed unknown'
        storage_ok=number(disk) and disk>=w/1024+10
        candidates.append({**c,'weights_mib':w,'runtime_allowance_mib':overhead,'fit_status':mode,'fit_reason':reason,'new_download_storage_ok':storage_ok,'start_context_tokens':CONTEXT,'start_slots':1,'local_fit_verified':False})
    # Favor conservative GPU candidates and smaller CPU trials. Larger/offload variants remain alternatives.
    def rank(c):
        mode=c['fit_status']; tier=c['tier'];
        if mode=='gpu-candidate': return (0,abs(tier-3),-tier)
        if mode=='cpu-candidate': return (1,abs(tier-2),tier)
        if mode=='offload-experimental': return (2,tier,0)
        return (3,tier,0)
    candidates.sort(key=rank)
    eligible=[c for c in candidates if c['fit_status'] in ('gpu-candidate','cpu-candidate') and c['new_download_storage_ok']]
    return {'hardware':h,'hardware_identity':identity(h),'catalog_snapshot':catalog['snapshot_date'],'host_reserve_mib':reserve,'host_weight_budget_mib':ram,'gpu_weight_budget_mib':vram,'disk_reserve_gib':10,'suggested_first_trial':eligible[0]['id'] if eligible else None,'candidates':candidates,'unresolved_registry_names':catalog['unresolved_registry_names'],'limitations':['Read-only estimates, not verified fits or approval to launch/download.','GPU budget is for first detected NVIDIA GPU only; no pooling or integrated-GPU inference assumed.','Unknown memory/storage blocks relevant estimates; WSL host and guest availability both required.','Only one text slot at 4096 tokens; no vision/draft overhead included.','Check exact artifact, checksum, license, engine version and model compatibility.','Abliterated models may lose accuracy and safety behavior; use independent permissions and moderation rather than model trust. Publisher benchmark data are not used as comparable local scores.']}

def benchmark_template(h):
    return {'schema':1,'hardware_identity':identity(h),'suite':SUITE,'context_tokens':CONTEXT,'slots':1,'mode':'real','operator_attested':False,'rows':[], 'row_fields':['id','engine','quant','fit_mode','engine_version','artifact_sha256','trials','accuracy','median_tokens_s','median_ttft_s','min_available_ram_mib','guard_passed','peak_gpu_c (GPU only)','min_free_vram_mib (GPU only)']}

def apply_benchmarks(report, evidence):
    """Compare only explicitly attested, comparable real measurements; never authorize a launch."""
    h=report['hardware']; result={'status':'unverified','suggested_measured_trial':None,'rows':[],'note':'Operator-provided evidence; no independent verification. Accuracy then speed, within one suite.'}
    if h.get('simulated') or not isinstance(evidence,dict) or evidence.get('hardware_identity')!=identity(h) or evidence.get('schema')!=1 or evidence.get('suite')!=SUITE or evidence.get('context_tokens')!=CONTEXT or evidence.get('slots')!=1 or evidence.get('mode')!='real' or evidence.get('operator_attested') is not True:
        result['note']='Ignored: benchmark identity, suite, context, slot count, real-mode or operator attestation missing/mismatched.';return result
    rows=evidence.get('rows');
    if not isinstance(rows,list):return result
    lookup={c['id']:c for c in report['candidates']}; accepted=[]; seen=set()
    for row in rows:
        if not isinstance(row,dict):continue
        cid=row.get('id'); c=lookup.get(cid) if isinstance(cid,str) else None
        if not c or cid in seen:continue
        seen.add(cid)
        required=('accuracy','median_tokens_s','median_ttft_s','min_available_ram_mib')
        if any(not number(row.get(k)) for k in required) or not 0<=row['accuracy']<=1 or row['accuracy']<.75 or row['median_tokens_s']<=0 or not isinstance(row.get('trials'),int) or isinstance(row.get('trials'),bool) or row['trials']<12 or row.get('engine')!=c['engine'] or row.get('quant')!=c['quant'] or row.get('guard_passed') is not True or row.get('min_available_ram_mib',0)<report['host_reserve_mib'] or not isinstance(row.get('engine_version'),str) or not row['engine_version'].strip() or not re.fullmatch(r'[0-9a-fA-F]{64}',str(row.get('artifact_sha256',''))):continue
        if c['fit_status']=='blocked':continue
        # Require thermal evidence for accelerated trials and match the actual mode used.
        if row.get('fit_mode')!=c['fit_status']:continue
        if c['fit_status']!='cpu-candidate' and (not number(row.get('peak_gpu_c')) or row['peak_gpu_c']>=80 or not number(row.get('min_free_vram_mib')) or row['min_free_vram_mib']<1024):continue
        accepted.append({k:row[k] for k in ('id','accuracy','median_tokens_s','median_ttft_s','trials','engine_version','artifact_sha256')})
    accepted.sort(key=lambda r:(-r['accuracy'],-r['median_tokens_s'],r['median_ttft_s']))
    result.update(status='operator-attested' if accepted else 'no-eligible-results',rows=accepted,suggested_measured_trial=accepted[0]['id'] if accepted else None)
    return result

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--scenario',choices=['cpu-16','legion-32']);p.add_argument('--directory',type=pathlib.Path,default=ROOT);p.add_argument('--headless',action='store_true');p.add_argument('--benchmark',type=pathlib.Path);p.add_argument('--benchmark-template',action='store_true');p.add_argument('--machine-benchmark',type=pathlib.Path,help='Existing machine_bench.py JSON, context only');a=p.parse_args()
    if a.scenario and a.benchmark_template:p.error('Benchmark template requires live hardware')
    if not a.directory.is_dir():p.error('Provide an existing directory on the intended model drive')
    h=scenario(a.scenario) if a.scenario else live(a.directory,a.headless)
    if a.scenario:h['headless']=a.headless
    if a.benchmark_template:out=benchmark_template(h)
    else:
        out=recommend(h)
        if a.benchmark:out['benchmark_comparison']=apply_benchmarks(out,json.loads(a.benchmark.read_text(encoding='utf-8')))
        else:out['benchmark_comparison']={'status':'not-measured','suggested_measured_trial':None}
        if a.machine_benchmark:
            b=json.loads(a.machine_benchmark.read_text(encoding='utf-8')); m=b.get('measurements',{})
            out['machine_benchmark_context']={'source':str(a.machine_benchmark),'measurements':{k:m[k] for k in ('cpu_single_sha256_mib_s','cpu_parallel_sha256_mib_s','memory_copy_mib_s','storage') if k in m},'note':'Reported proxies only; machine identity and model identity not established. Not used to predict inference speed or rank models.'}
    print(json.dumps(out,indent=2,allow_nan=False))
if __name__=='__main__':main()
