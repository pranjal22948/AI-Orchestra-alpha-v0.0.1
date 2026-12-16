//! Optional native NVML telemetry. Missing libraries and unsupported fields remain null.
use libloading::Library;
use serde_json::{json, Value};
use std::ffi::c_void;

type Device = *mut c_void;
type Init = unsafe extern "C" fn() -> i32;
type Count = unsafe extern "C" fn(*mut u32) -> i32;
type Handle = unsafe extern "C" fn(u32, *mut Device) -> i32;
type Metric = unsafe extern "C" fn(Device, *mut u32) -> i32;

#[repr(C)]
struct Memory {
    total: u64,
    free: u64,
    used: u64,
}

pub fn sample() -> Option<Value> {
    unsafe {
        let names: Vec<std::path::PathBuf> = if cfg!(windows) {
            let sys = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
            let pf = std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into());
            vec![
                std::path::PathBuf::from(sys).join("System32/nvml.dll"),
                std::path::PathBuf::from(pf).join("NVIDIA Corporation/NVSMI/nvml.dll"),
            ]
        } else {
            vec![
                "libnvidia-ml.so.1".into(),
                "/usr/lib/wsl/lib/libnvidia-ml.so.1".into(),
            ]
        };
        let lib = names.iter().find_map(|n| Library::new(n).ok())?;
        let init = lib.get::<Init>(b"nvmlInit_v2\0").ok()?;
        let shutdown = lib.get::<Init>(b"nvmlShutdown\0").ok()?;
        if init() != 0 {
            return None;
        }
        struct Guard<'a>(&'a Init);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                unsafe {
                    (self.0)();
                }
            }
        }
        let _guard = Guard(&*shutdown);
        let count = lib.get::<Count>(b"nvmlDeviceGetCount_v2\0").ok()?;
        let handle = lib.get::<Handle>(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?;
        let mut n = 0;
        if count(&mut n) != 0 {
            return None;
        }
        let mut rows = Vec::new();
        for i in 0..n.min(64) {
            let mut d = std::ptr::null_mut();
            if handle(i, &mut d) != 0 {
                continue;
            }
            let metric = |name: &[u8]| {
                let f = lib.get::<Metric>(name).ok()?;
                let mut v = 0;
                if f(d, &mut v) == 0 {
                    Some(v)
                } else {
                    None
                }
            };
            let temp = lib
                .get::<unsafe extern "C" fn(Device, u32, *mut u32) -> i32>(
                    b"nvmlDeviceGetTemperature\0",
                )
                .ok()
                .and_then(|f| {
                    let mut t = 0;
                    if f(d, 0, &mut t) == 0 {
                        Some(t)
                    } else {
                        None
                    }
                });
            let memory = lib
                .get::<unsafe extern "C" fn(Device, *mut Memory) -> i32>(
                    b"nvmlDeviceGetMemoryInfo\0",
                )
                .ok()
                .and_then(|f| {
                    let mut m = Memory {
                        total: 0,
                        free: 0,
                        used: 0,
                    };
                    if f(d, &mut m) == 0 {
                        Some(json!({
                            "total_mib": m.total / 1_048_576,
                            "free_mib": m.free / 1_048_576,
                            "used_mib": m.used / 1_048_576
                        }))
                    } else {
                        None
                    }
                });
            let name = lib
                .get::<unsafe extern "C" fn(Device, *mut std::ffi::c_char, u32) -> i32>(
                    b"nvmlDeviceGetName\0",
                )
                .ok()
                .and_then(|f| {
                    let mut buf = [0u8; 128];
                    if f(d, buf.as_mut_ptr().cast(), buf.len() as u32) == 0 {
                        let end = buf.iter().position(|x| *x == 0).unwrap_or(buf.len());
                        Some(String::from_utf8_lossy(&buf[..end]).into_owned())
                    } else {
                        None
                    }
                });
            rows.push(json!({
                "index": i,
                "name": name,
                "temperature": temp,
                "memory": memory,
                "power_w": metric(b"nvmlDeviceGetPowerUsage\0").map(|v| v as f64 / 1000.0),
                "power_limit_w": metric(b"nvmlDeviceGetEnforcedPowerLimit\0").map(|v| v as f64 / 1000.0)
            }));
        }
        Some(json!(rows))
    }
}
