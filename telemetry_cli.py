from host import memory_mib, host_live, cpu_temps, physical_free_gib
from preflight import command
from pathlib import Path
import json
import sys

def collect_telemetry():
    """Collect telemetry data from system."""
    total, free = memory_mib()
    h = host_live()
    
    telemetry = {
        'ram_used_mib': total - free,
        'ram_total_mib': total,
        'cpu_host_load': h.get('cpu', 'unavailable'),
        'cpu_temperatures': cpu_temps(h) or 'unavailable',
        'ac_status': h.get('ac', 'unavailable'),
        'physical_free_gib': physical_free_gib(Path.cwd()),
        'gpu': command(['nvidia-smi', '--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,power.limit', '--format=csv']) or 'GPU telemetry unavailable'
    }
    
    return telemetry

def print_human(telemetry):
    """Print telemetry in human-readable format."""
    print(f'RAM: {telemetry["ram_used_mib"]} / {telemetry["ram_total_mib"]} MiB | CPU host load: {telemetry["cpu_host_load"]}')
    print(f'CPU temperatures: {telemetry["cpu_temperatures"]} | AC: {telemetry["ac_status"]}')
    print(f'Free disk (conservative): {telemetry["physical_free_gib"]:.1f} GiB')
    print(telemetry["gpu"])

if __name__=='__main__':
    telemetry = collect_telemetry()
    
    if '--json' in sys.argv:
        print(json.dumps(telemetry))
    else:
        print_human(telemetry)
