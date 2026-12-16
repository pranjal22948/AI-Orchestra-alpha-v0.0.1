"""Rust build driver: explicit first lock resolution, then locked builds only."""
import argparse, os, pathlib, subprocess, sys, shutil
from build_guard import ROOT, rust_version, disk_checks

def main():
    p=argparse.ArgumentParser();p.add_argument('--bootstrap-locks',action='store_true');p.add_argument('--headless',action='store_true');p.add_argument('--check-only',action='store_true');a=p.parse_args()
    os.chdir(ROOT)
    subprocess.run([sys.executable,str(ROOT/'build_guard.py')],check=True)
    for name in (['rust-core'] if a.headless else ['rust-core','desktop']):
        manifest=f'{name}/Cargo.toml'; lock=ROOT/name/'Cargo.lock'
        if not lock.exists():
            if not a.bootstrap_locks: raise SystemExit(f'{lock} missing. Use --bootstrap-locks once with network approval; retain generated lock.')
            subprocess.run(['cargo','generate-lockfile','--manifest-path',manifest],check=True)
        subprocess.run(['cargo','check','--locked','--manifest-path',manifest],check=True)
        if not a.check_only:
            for cmd in (['test'],['build','--release']):
                subprocess.run(['cargo',*cmd,'--locked','--manifest-path',manifest],check=True)
if __name__=='__main__': main()
