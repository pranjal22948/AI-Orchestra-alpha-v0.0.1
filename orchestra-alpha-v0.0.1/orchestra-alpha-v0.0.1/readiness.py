"""Workload-specific readiness; no model or GPU required for GUI testing."""
import argparse,json,shutil,sys,platform
from host import memory_mib,physical_free_gib,WSL,host_live
from pathlib import Path

def evaluate(total,available,disk,gpu=False):
    slots=1 if total<24000 or available<10240 or not gpu else 2 if total<48000 or available<24576 else 4
    return {'application_ready':available>=1024 and disk>=1,'cpu_inference_candidate':available>=8192,'gpu_detected':gpu,'recommended_profile':{1:'eco',2:'balanced',4:'performance'}[slots],'slots':slots,'scores':{'application':min(100,int(available/2048*70)+min(30,int(disk*15))), 'cpu_memory':min(100,int(available/16384*100)), 'storage':min(100,int(disk/20*100))},'inference_validated':False}
def main():
    p=argparse.ArgumentParser();p.add_argument('--json',action='store_true');a=p.parse_args();t,f=memory_mib();d=physical_free_gib(Path(__file__).resolve().parent);r=evaluate(t,f,d);r.update(total_mib=t,available_mib=f,physical_free_gib=d,wsl=WSL,host=host_live() if WSL else {},tools={x:bool(shutil.which(x)) for x in ('git','cargo','cmake','gcc')});print(json.dumps(r,indent=2))
if __name__=='__main__':main()
