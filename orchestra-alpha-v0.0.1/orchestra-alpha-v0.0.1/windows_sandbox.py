"""Generate an opt-in Windows Sandbox VM session for an explicitly selected fixture.
No native host command execution or writable host mapping. Never enable Windows features.
"""
import argparse, os, pathlib, shutil, stat, subprocess, sys, tempfile, xml.etree.ElementTree as ET
MAX_BYTES=64*1024*1024
MAX_FILES=2000

def stage(source,dest):
    source=source.resolve();dest=dest.resolve()
    if not source.is_dir() or source==pathlib.Path(source.anchor) or source==pathlib.Path.home().resolve() or dest.is_relative_to(source): raise ValueError('Choose a dedicated disposable fixture directory')
    total=0;count=0
    for base,dirs,files in os.walk(source,followlinks=False):
        base=pathlib.Path(base)
        for name in list(dirs)+files:
            p=base/name; info=p.lstat()
            if p.is_symlink() or getattr(info,'st_file_attributes',0)&getattr(stat,'FILE_ATTRIBUTE_REPARSE_POINT',1024): raise ValueError('Symlinks/reparse points forbidden in fixture')
            if name.startswith('.') or any(word in name.lower() for word in ('secret','credential','password','token','private_key')): raise ValueError(f'Unapproved sensitive or hidden entry: {name}')
            if p.is_dir():continue
            if not stat.S_ISREG(info.st_mode):raise ValueError('Only regular files allowed')
            count+=1;total+=info.st_size
            if count>MAX_FILES or total>MAX_BYTES:raise ValueError('Fixture size limit exceeded')
            target=dest/p.relative_to(source);target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(p,target)
    return count,total

def configuration(staged):
    root=ET.Element('Configuration')
    for key in ('Networking','VGpu','ClipboardRedirection','AudioInput','VideoInput','PrinterRedirection'):ET.SubElement(root,key).text='Disable'
    ET.SubElement(root,'ProtectedClient').text='Enable'
    ET.SubElement(root,'MemoryInMB').text='4096'
    mapped=ET.SubElement(ET.SubElement(root,'MappedFolders'),'MappedFolder')
    ET.SubElement(mapped,'HostFolder').text=str(staged)
    ET.SubElement(mapped,'SandboxFolder').text=r'C:\OrchestraInput'
    ET.SubElement(mapped,'ReadOnly').text='true'
    # Static command copies input into the VM only. No user-supplied command or host output mapping.
    logon=ET.SubElement(root,'LogonCommand');ET.SubElement(logon,'Command').text=r'powershell.exe -NoProfile -Command "Copy-Item C:\OrchestraInput C:\OrchestraWorkspace -Recurse; explorer.exe C:\OrchestraWorkspace"'
    return ET.ElementTree(root)

def main():
    p=argparse.ArgumentParser();p.add_argument('fixture',type=pathlib.Path);p.add_argument('--session-dir',type=pathlib.Path,required=True);p.add_argument('--launch',action='store_true');a=p.parse_args()
    if os.name!='nt':raise SystemExit('Native Windows Sandbox required. No host execution fallback.')
    exe=pathlib.Path(os.environ.get('SystemRoot',r'C:\Windows'))/'System32'/'WindowsSandbox.exe'
    if a.launch and not exe.is_file():raise SystemExit('Windows Sandbox unavailable; do not run commands on host')
    if a.launch:
        from host import memory_mib
        from build_guard import disk_checks
        _,errors=disk_checks([a.session_dir],min_gib=10)
        if errors or memory_mib()[1]<8192:raise SystemExit('VM resource admission failed; no host execution fallback')
    dest=a.session_dir.resolve();dest.mkdir(parents=True,exist_ok=False); staged=dest/'input';staged.mkdir()
    try:
        count,size=stage(a.fixture,staged);cfg=dest/'session.wsb';configuration(staged).write(cfg,encoding='utf-8',xml_declaration=True)
    except Exception:
        shutil.rmtree(dest);raise
    print(f'{count} files, {size} bytes staged. Review contents before launching. Session: {cfg}')
    print('VM only, no host output mapping. Close Sandbox, then manually remove the session directory. No automatic command execution.')
    if a.launch:subprocess.Popen([str(exe),str(cfg)])
if __name__=='__main__':main()
