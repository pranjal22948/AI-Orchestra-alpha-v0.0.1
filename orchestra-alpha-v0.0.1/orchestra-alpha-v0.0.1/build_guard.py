"""No-download build admission. Check actual destinations, including WSL host drives."""
import argparse, os, pathlib, re, shutil, subprocess, sys, json
from host import WSL, WINDOWS, host_live, rows
ROOT=pathlib.Path(__file__).resolve().parent
MIN_RUST=(1,88,0)

def existing(path):
    p=pathlib.Path(path).expanduser().resolve()
    while not p.exists(): p=p.parent
    return p

def disk_checks(paths, min_gib=15, system_gib=10):
    result={str(p):shutil.disk_usage(existing(p)).free/2**30 for p in paths}
    failures=[f'{p}: {v:.1f} GiB free, need {min_gib}' for p,v in result.items() if v<min_gib]
    if WINDOWS:
        p=os.environ.get('SystemDrive','C:')+'\\'; v=shutil.disk_usage(p).free/2**30; result['Windows system drive']=v
        if v<system_gib: failures.append(f'Windows system drive has {v:.1f} GiB, need {system_gib}')
    if WSL:
        disks=rows(host_live().get('disks'))
        # Unknown VHD backing drive: conservatively check all reported fixed drives.
        if not disks: failures.append('WSL host storage unknown; cannot authorize large builds')
        for d in disks:
            if not isinstance(d.get('FreeSpace'),(int,float)): failures.append('WSL host disk free space unknown'); continue
            v=d['FreeSpace']/2**30; result['WSL host '+str(d.get('DeviceID'))]=v
            if v<system_gib: failures.append(f"WSL host {d.get('DeviceID')} has {v:.1f} GiB, need {system_gib}")
    return result,failures

def rust_version():
    try: text=subprocess.check_output(['rustc','--version'],text=True,timeout=15)
    except (OSError,subprocess.SubprocessError): raise RuntimeError('Rust unavailable; install a user-local rustup toolchain with approval') from None
    m=re.search(r'rustc (\d+)\.(\d+)\.(\d+)',text)
    if not m or tuple(map(int,m.groups()))<MIN_RUST: raise RuntimeError(f'Rust >= 1.88 required; found {text.strip()}')
    return text.strip()

def main():
    p=argparse.ArgumentParser();p.add_argument('--storage-only',action='store_true');p.add_argument('--require-locks',action='store_true');a=p.parse_args()
    paths=[ROOT,os.environ.get('CARGO_TARGET_DIR',ROOT/'rust-target'),os.environ.get('CARGO_HOME',pathlib.Path.home()/'.cargo'),os.environ.get('RUSTUP_HOME',pathlib.Path.home()/'.rustup'),os.environ.get('TMPDIR',os.environ.get('TEMP','/tmp' if not WINDOWS else str(ROOT)))]
    r,errors=disk_checks(paths); print(json.dumps(r,indent=2))
    if not a.storage_only and not errors:
        try: print(rust_version())
        except RuntimeError as e: errors.append(str(e))
        if a.require_locks:
            for crate in ('rust-core','desktop'):
                if not (ROOT/crate/'Cargo.lock').is_file(): errors.append(f'{crate}/Cargo.lock missing; bootstrap explicitly and preserve generated lock')
    if errors: print('\n'.join(errors),file=sys.stderr);return 1
    return 0
if __name__=='__main__': raise SystemExit(main())
