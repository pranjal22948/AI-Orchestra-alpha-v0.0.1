"""Bounded one-thread SHA256 and 8 MiB cached memory-copy proxies; no disk/GPU stress."""
import hashlib,json,platform,time
from host import memory_mib

def run():
    total,available=memory_mib()
    if available<4096:raise RuntimeError('RAM reserve below 4 GiB; benchmark not started')
    data=b'x'*(1024*1024);start=time.perf_counter();n=0
    while time.perf_counter()-start<.5:hashlib.sha256(data).digest();n+=1
    rate=n/(time.perf_counter()-start)
    src=bytearray(8*2**20);dst=bytearray(len(src));start=time.perf_counter();n=0
    while time.perf_counter()-start<.5:dst[:]=src;n+=1
    return {'sha256_mib_s':rate,'cached_copy_mib_s':8*n/(time.perf_counter()-start),'environment':platform.platform(),'scope':'short Python proxy, not RTX 5080, GPU, disk or Rust comparison'}
if __name__=='__main__':print(json.dumps(run(),indent=2))
