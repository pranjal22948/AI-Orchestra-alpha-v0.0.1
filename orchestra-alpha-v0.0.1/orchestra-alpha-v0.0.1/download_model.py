"""Explicit HTTPS model acquisition with pinned SHA256 and bounded storage."""
import argparse, hashlib, os, pathlib, shutil, urllib.request, urllib.parse, re, tempfile

def download(url, target, digest, size):
    if not re.fullmatch(r'[a-fA-F0-9]{64}', digest): raise ValueError('Expected SHA256 required')
    if urllib.parse.urlsplit(url).scheme != 'https': raise ValueError('HTTPS required')
    target=pathlib.Path(target); target.parent.mkdir(parents=True,exist_ok=True)
    if target.exists(): raise FileExistsError(target)
    from host import physical_free_gib
    if size<=0 or physical_free_gib(target.parent)*2**30 < size+2**30: raise ValueError('Insufficient physical storage')
    h=hashlib.sha256(); count=0
    fd,tmp=tempfile.mkstemp(dir=target.parent,prefix='.model-')
    try:
        with os.fdopen(fd,'wb') as f, urllib.request.urlopen(url,timeout=30) as r:
            if urllib.parse.urlsplit(r.geturl()).scheme!='https': raise ValueError('Insecure redirect')
            while chunk:=r.read(1024*1024):
                count+=len(chunk)
                if count>size: raise ValueError('Download exceeds declared size')
                h.update(chunk); f.write(chunk)
        if count!=size or h.hexdigest()!=digest.lower(): raise ValueError('Size or hash mismatch')
        if target.exists(): raise FileExistsError(target)
        os.replace(tmp,target)
    finally:
        pathlib.Path(tmp).unlink(missing_ok=True)
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('url');p.add_argument('target');p.add_argument('--sha256',required=True);p.add_argument('--bytes',type=int,required=True);p.add_argument('--accept-license',action='store_true');a=p.parse_args()
    if not a.accept_license:p.error('Review provenance and license first; then explicitly accept')
    download(a.url,a.target,a.sha256,a.bytes)
