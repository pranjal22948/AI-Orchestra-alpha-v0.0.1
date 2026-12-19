"""Read-only platform adapters; unknown sensors remain unknown."""
import os, sys, platform, subprocess, json, shutil, pathlib, time, functools
WINDOWS=os.name=='nt'
WSL=not WINDOWS and 'microsoft' in platform.release().lower()
HOST=WINDOWS or WSL

def ps(script):
    try:
        return json.loads(subprocess.check_output(['powershell.exe','-NoProfile','-NonInteractive','-Command',script+' | ConvertTo-Json -Depth 5 -Compress'],timeout=12,stderr=subprocess.DEVNULL,encoding='utf-8',errors='replace'))
    except (OSError,ValueError,subprocess.SubprocessError): return None

def rows(x): return x if isinstance(x,list) else [x] if isinstance(x,dict) else []

@functools.lru_cache(maxsize=1)
def inventory():
    if not HOST: return {}
    return {'cpu':ps('Get-CimInstance Win32_Processor | Select-Object Name,NumberOfCores,NumberOfLogicalProcessors,MaxClockSpeed'),'ram':rows(ps('Get-CimInstance Win32_PhysicalMemory | Select-Object Manufacturer,Capacity,Speed,ConfiguredClockSpeed'))}

def host_live():
    if not HOST: return {}
    return ps("$o=Get-CimInstance Win32_OperatingSystem; $c=Get-CimInstance Win32_Processor; $b=Get-CimInstance Win32_Battery; $d=Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3'; $s=Get-CimInstance -Namespace root/LibreHardwareMonitor -ClassName Sensor -ErrorAction SilentlyContinue; Add-Type -AssemblyName System.Windows.Forms; [pscustomobject]@{ram_total_mib=$o.TotalVisibleMemorySize/1024;ram_free_mib=$o.FreePhysicalMemory/1024;cpu=($c | Measure-Object LoadPercentage -Average).Average;ac=[string][System.Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus;battery=$b.EstimatedChargeRemaining;disks=@($d | Select-Object DeviceID,FreeSpace,Size);sensors=@($s | Select-Object Name,Identifier,SensorType,Value)}") or {}

def memory_mib():
    if WINDOWS:
        import ctypes
        class Memory(ctypes.Structure):
            _fields_=[('length',ctypes.c_ulong),('load',ctypes.c_ulong)]+[(k,ctypes.c_ulonglong) for k in ('total','available','page_total','page_available','virtual_total','virtual_available','extended')]
        m=Memory(); m.length=ctypes.sizeof(m)
        if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m)): return m.total//2**20,m.available//2**20
        h=host_live(); return int(h.get('ram_total_mib') or 0),int(h.get('ram_free_mib') or 0)
    if sys.platform == 'darwin':
        try:
            total = int(subprocess.check_output(['sysctl', '-n', 'hw.memsize'], text=True, timeout=3).strip()) // 2**20
            vm = subprocess.check_output(['vm_stat'], text=True, timeout=3)
            page_sz = 16384
            first = vm.splitlines()[0] if vm else ''
            if 'page size of ' in first:
                tok = first.split('page size of ', 1)[1].split()[0]
                if tok.isdigit(): page_sz = int(tok)
            free_pages = 0
            for line in vm.splitlines():
                low = line.lower()
                if low.startswith(('pages free:', 'pages inactive:', 'pages speculative:')):
                    val = line.split(':', 1)[1].strip().rstrip('.')
                    if val.isdigit(): free_pages += int(val)
            avail = min(total, (free_pages * page_sz) // 2**20) if free_pages > 0 else total // 2
            return total, avail
        except (OSError, subprocess.SubprocessError, ValueError):
            return 0, 0
    m={}
    try:
        for line in pathlib.Path('/proc/meminfo').read_text().splitlines():
            k,_,v=line.partition(':')
            if k in ('MemTotal','MemAvailable'): m[k]=int(v.split()[0])//1024
    except OSError: pass
    return m.get('MemTotal',0),m.get('MemAvailable',0)

def gpu_command(args):
    if WSL:
        exe=shutil.which('nvidia-smi') or ( '/usr/lib/wsl/lib/nvidia-smi' if os.path.isfile('/usr/lib/wsl/lib/nvidia-smi') else shutil.which('nvidia-smi.exe') or 'nvidia-smi')
        return [exe,*args]
    return ['nvidia-smi',*args]

def ac_status(h): return {'Online':True,'Offline':False}.get(h.get('ac'))

def cpu_temps(h):
    return [float(s['Value']) for s in rows(h.get('sensors')) if s.get('SensorType')=='Temperature' and '/cpu' in str(s.get('Identifier','')).lower() and isinstance(s.get('Value'),(int,float))]

def physical_free_gib(path):
    free=shutil.disk_usage(path).free/2**30
    if WSL:
        # Conservative: cannot infer the VHD backing drive from guest path.
        disks=rows(host_live().get('disks'))
        vals=[d['FreeSpace']/2**30 for d in disks if isinstance(d.get('FreeSpace'),(int,float))]
        return min([free,*vals]) if vals else 0
    return free
