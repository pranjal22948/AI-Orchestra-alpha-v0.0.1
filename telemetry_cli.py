from host import memory_mib, host_live, cpu_temps, physical_free_gib
from preflight import command
from pathlib import Path
if __name__=='__main__':
    total,free=memory_mib(); h=host_live()
    print(f'RAM: {total-free} / {total} MiB | CPU host load: {h.get("cpu", "unavailable")}')
    print(f'CPU temperatures: {cpu_temps(h) or "unavailable"} | AC: {h.get("ac", "unavailable")}')
    print(f'Free disk (conservative): {physical_free_gib(Path.cwd()):.1f} GiB')
    print(command(['nvidia-smi','--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,power.limit','--format=csv']) or 'GPU telemetry unavailable')
