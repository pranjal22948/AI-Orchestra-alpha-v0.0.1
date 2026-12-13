import argparse,json,shutil,subprocess,pathlib,hashlib

def main():
 p=argparse.ArgumentParser(); p.add_argument('--model',type=pathlib.Path); p.add_argument('--sha256'); a=p.parse_args(); out={'tools':{x:shutil.which(x) for x in ('git','bwrap','nvidia-smi','nvcc','llama-server','llama-bench','llama-swap','opencode','ruff','mypy','pytest','semgrep')}}
 for name,cmd in {'gpu':['nvidia-smi','-q'],'cpu':['lscpu'],'pci':['lspci','-nn'],'storage':['lsblk','-o','NAME,SIZE,TYPE,ROTA']}.items():
  try: out[name]=subprocess.check_output(cmd,text=True,timeout=10,stderr=subprocess.DEVNULL)
  except (OSError,subprocess.SubprocessError): out[name]=None
 if a.model:
  with a.model.open('rb') as f:
   magic=f.read(4); f.seek(0); h=hashlib.sha256()
   for b in iter(lambda:f.read(1048576),b''): h.update(b)
  out['model']={'bytes':a.model.stat().st_size,'gguf_magic':magic==b'GGUF','sha256':h.hexdigest(),'matches_expected':h.hexdigest()==a.sha256.lower() if a.sha256 else None}
 print(json.dumps(out,indent=2))
 if a.sha256 and (not a.model or not out['model']['matches_expected']): raise SystemExit(1)
if __name__=='__main__': main()
