"""Conservative admission guidance, not model-fit certification. Never applies settings."""
import argparse,json,pathlib
from adaptive import memory,policy
from host import physical_free_gib
from orchestra import settings,telemetry

def recommend(total,available,vram,model_bytes=None,headless=False):
    base=policy(total,headless);reserve=base['reserve'];host_budget=max(0,available-reserve)
    # GGUF file size is only an input; offloading, runtime, KV and activation overhead unknown.
    return {'ram_total_mib':total,'ram_available_mib':available,'ram_reserve_mib':reserve,'host_budget_after_reserve_mib':host_budget,'gpu_free_mib':vram,'model_file_mib':None if model_bytes is None else round(model_bytes/2**20,1),'initial_slots':1 if host_budget>=2048 else 0,'policy_slot_ceiling':base['slots'],'initial_profile':'eco' if host_budget>=2048 else 'gaming','context_pool_upper_bound':base['slots']*8192,'model_fit':'unverified','next_steps':['Supply an existing compatible model and verified backend build.','Measure idle and loaded RAM/VRAM, context and thermal headroom with one slot.','Test two slots only after one-slot stability and memory admission; retain better measured configuration.','Never infer fit from file size alone or run two large engines simultaneously.']}

def main():
    p=argparse.ArgumentParser();p.add_argument('--model',type=pathlib.Path);p.add_argument('--headless',action='store_true');a=p.parse_args()
    if a.model and not a.model.is_file():p.error('Provide an existing local model file')
    m=memory();t=telemetry();r=recommend(m['total'],m['available'],t['vram'],a.model.stat().st_size if a.model else None,a.headless);r['physical_free_gib']=physical_free_gib(pathlib.Path(__file__).resolve().parent);print(json.dumps(r,indent=2))
if __name__=='__main__':main()
