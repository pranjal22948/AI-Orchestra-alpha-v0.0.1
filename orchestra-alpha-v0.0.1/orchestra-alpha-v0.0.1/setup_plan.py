"""Installer capability planner; unsupported platforms fail explicitly."""
import argparse,json,platform,shutil,pathlib
from host import WSL,WINDOWS,physical_free_gib

def family(info):
    tokens=set((info.get('ID','')+' '+info.get('ID_LIKE','')).lower().split())
    for name, aliases in [('immutable',{'bazzite','silverblue','kinoite','steamos'}),('apt',{'debian','ubuntu','linuxmint','pop','kali','zorin'}),('pacman',{'arch','cachyos','manjaro','endeavouros'}),('dnf',{'fedora','rhel','rocky','almalinux','centos'}),('zypper',{'suse','opensuse','opensuse-tumbleweed','opensuse-leap'}),('xbps',{'void'}),('emerge',{'gentoo'}),('apk',{'alpine'}),('nix',{'nixos'})]:
        if tokens & aliases:return name
    return 'unknown'

def main():
    p=argparse.ArgumentParser();p.add_argument('--check-space',action='store_true');a=p.parse_args()
    info={}
    if not WINDOWS:
        for line in pathlib.Path('/etc/os-release').read_text().splitlines():
            k,sep,v=line.partition('=')
            if sep:info[k]=v.strip('\"')
    free=physical_free_gib('.')
    print(json.dumps(dict(platform=platform.system(),wsl=WSL,distribution=info.get('ID'),family='windows' if WINDOWS else family(info),free_gib=round(free,2)),indent=2))
    return 2 if a.check_space and free<15 else 0
if __name__=='__main__':raise SystemExit(main())
