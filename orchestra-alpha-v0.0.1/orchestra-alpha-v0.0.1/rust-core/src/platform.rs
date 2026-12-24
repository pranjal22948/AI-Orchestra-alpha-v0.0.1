use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, OnceLock,
};

#[derive(Clone, Default)]
pub struct SuperviseOptions {
    pub max_restarts: usize,
    pub restart_window_secs: u64,
    pub health_url: Option<String>,
}

fn stop_flag() -> Result<Arc<AtomicBool>> {
    static HANDLER: OnceLock<std::result::Result<Arc<AtomicBool>, String>> = OnceLock::new();
    let res = HANDLER.get_or_init(|| {
        let flag = Arc::new(AtomicBool::new(false));
        let f = flag.clone();
        ctrlc::set_handler(move || {
            f.store(true, Ordering::SeqCst);
        })
        .map(|()| flag)
        .map_err(|e| e.to_string())
    });
    match res {
        Ok(f) => {
            f.store(false, Ordering::SeqCst);
            Ok(f.clone())
        }
        Err(e) => Err(err(e)),
    }
}

pub fn disk_free_gib(path: &Path) -> Option<f64> {
    fs2::available_space(path)
        .ok()
        .map(|bytes| bytes as f64 / (1024.0 * 1024.0 * 1024.0))
}

pub fn gpu_vendor_name(vendor_id: &str) -> &'static str {
    match vendor_id.trim().to_ascii_lowercase().as_str() {
        "0x8086" => "intel",
        "0x10de" => "nvidia",
        "0x1002" | "0x1022" => "amd",
        _ => "unknown",
    }
}

pub fn parse_swap_meminfo_mib(meminfo: &str) -> Option<(u64, u64, u64)> {
    let mut total_kb = None;
    let mut free_kb = None;
    for line in meminfo.lines() {
        if let Some(rest) = line.strip_prefix("SwapTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok());
        } else if let Some(rest) = line.strip_prefix("SwapFree:") {
            free_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok());
        }
    }
    let total = total_kb?;
    let free = free_kb?;
    let used = total.saturating_sub(free);
    Some((total / 1024, used / 1024, free / 1024))
}

fn detect_linux_drm_gpu() -> Option<Value> {
    let entries = fs::read_dir("/sys/class/drm").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let dev = entry.path().join("device");
        let Ok(vendor_raw) = fs::read_to_string(dev.join("vendor")) else {
            continue;
        };
        let vendor_id = vendor_raw.trim().to_string();
        if vendor_id.is_empty() {
            continue;
        }
        let device_id = fs::read_to_string(dev.join("device"))
            .ok()
            .map(|s| s.trim().to_string());
        let driver = fs::read_link(dev.join("driver"))
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        let vendor = gpu_vendor_name(&vendor_id);
        let integrated = vendor == "intel";
        return Some(json!({
            "card": name,
            "vendor_id": vendor_id,
            "vendor": vendor,
            "device_id": device_id,
            "driver": driver,
            "integrated": integrated,
            "dedicated_vram_reported": false,
            "cuda_available": false
        }));
    }
    None
}

pub fn hardware() -> Value {
    let mut v = mem().unwrap_or_else(|e| json!({"error": e.to_string()}));
    v["os"] = json!(std::env::consts::OS);
    v["threads"] = json!(std::thread::available_parallelism().map(|n| n.get()).ok());
    v["wsl"] = json!(fs::read_to_string("/proc/sys/kernel/osrelease")
        .unwrap_or_default()
        .to_lowercase()
        .contains("microsoft"));
    v["gpu_detected"] = json!(v["vram_free"].is_number());
    v["cuda_available"] = json!(v["vram_free"].is_number());
    if cfg!(target_os = "linux") {
        if let Some(gpu) = detect_linux_drm_gpu() {
            if !v["gpu_detected"].as_bool().unwrap_or(false) {
                v["gpu_detected"] = json!(true);
                v["cuda_available"] = json!(false);
            }
            v["drm_gpu"] = gpu;
        }
        if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
            if let Some((total_mib, used_mib, free_mib)) = parse_swap_meminfo_mib(&meminfo) {
                v["swap_total_mib"] = json!(total_mib);
                v["swap_used_mib"] = json!(used_mib);
                v["swap_free_mib"] = json!(free_mib);
            }
        }
    }
    v["disk_free_gib"] = json!(disk_free_gib(Path::new(".")));
    v
}

// Bounded, model-free CPU and memory workload proxies, not hardware certification.
pub fn bench() -> Value {
    let m = match mem() {
        Ok(v) => v,
        Err(e) => return json!({"error": e.to_string()}),
    };
    if m["available"].as_u64().unwrap_or(0) < 4096 || m["psi_full"].as_f64().unwrap_or(0.0) > 5.0 {
        return json!({"error": "memory reserve breached"});
    }
    let start = Instant::now();
    let mut count = 0u64;
    let mut digest = [0u8; 32];
    while start.elapsed() < Duration::from_secs(1) {
        for _ in 0..256 {
            digest = Sha256::digest(digest).into();
            count += 1;
        }
    }
    let rate = count as f64 / start.elapsed().as_secs_f64();
    let a = vec![7u8; 8 * 1024 * 1024];
    let mut b = vec![0u8; a.len()];
    let t = Instant::now();
    let mut bytes = 0u64;
    while t.elapsed() < Duration::from_secs(1) {
        b.copy_from_slice(std::hint::black_box(&a));
        std::hint::black_box(&b);
        bytes += a.len() as u64;
    }
    json!({
        "sha256_operations_per_second": rate,
        "memory_copy_mib_s": bytes as f64 / 1_048_576.0 / t.elapsed().as_secs_f64(),
        "hardware": hardware(),
        "scope": "short CPU and cached memory proxy; no GPU stress"
    })
}

fn snapshot_payload() -> Value {
    let mut v = hardware();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    v["sampled_at"] = json!(ts);
    v
}

// Read-only loopback dashboard; telemetry sampled independently of requests.
pub fn serve(port: u16) -> Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let initial = snapshot_payload();
    let initial_hw = hw_profile_from_telemetry(&initial);
    // Probe engine binary availability once at startup instead of spawning subprocesses on every HTTP request.
    let cached_engine = engine::select_engine(
        &initial_hw,
        engine::command_available("basalt"),
        engine::command_available("llama-server"),
    );
    let cached_hw_key = optimizer::hardware_key_from_live(&initial);
    let cache = Arc::new(std::sync::Mutex::new(initial));
    let c = cache.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(3));
        let v = snapshot_payload();
        if let Ok(mut x) = c.lock() {
            *x = v;
        }
    });
    for conn in listener.incoming() {
        let Ok(mut s) = conn else { continue };
        let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
        let mut buf = [0u8; 4096];
        let Ok(n) = s.read(&mut buf) else { continue };
        let request = String::from_utf8_lossy(&buf[..n]);
        let req_line = request.lines().next().unwrap_or("");
        let mut parts = req_line.split_whitespace();
        let method = parts.next().unwrap_or("");
        let target = parts.next().unwrap_or("").split('?').next().unwrap_or("");
        let allowed = request
            .lines()
            .find_map(|l| {
                let (k, v) = l.split_once(':')?;
                if k.trim().eq_ignore_ascii_case("host") {
                    Some(v.trim())
                } else {
                    None
                }
            })
            .is_some_and(|v| {
                v.eq_ignore_ascii_case(&format!("127.0.0.1:{port}"))
                    || v.eq_ignore_ascii_case(&format!("localhost:{port}"))
            });
        let (status, kind, body) = if !allowed {
            ("403 Forbidden", "text/plain", "Forbidden".into())
        } else if method == "GET" && target == "/api/telemetry" {
            let mut v = cache.lock().map_err(|_| err("cache poisoned"))?.clone();
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            if let Some(ts) = v["sampled_at"].as_f64() {
                v["telemetry_age_seconds"] = json!((now - ts).max(0.0));
            }
            ("200 OK", "application/json", v.to_string())
        } else if method == "GET" && target == "/api/advisory" {
            let hw_live = cache.lock().map_err(|_| err("cache poisoned"))?.clone();
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            let age = hw_live["sampled_at"]
                .as_f64()
                .map(|ts| (now - ts).max(0.0))
                .unwrap_or(0.0);
            let hw_prof = hw_profile_from_telemetry(&hw_live);
            let opt = optimizer::propose_advisory(
                Path::new("data/benchmarks.db"),
                &cached_hw_key,
                85,
                512,
            )
            .unwrap_or_else(|e| json!({"advisory_only": true, "error": e.to_string()}));
            let sched_trace = fs::read_to_string("data/rust/scheduler-trace.json")
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok());
            let routing_trace = fs::read_to_string("data/rust/routing-trace.json")
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok());
            let residency_state = fs::read_to_string("data/rust/residency-state.json")
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok());
            let adv = json!({
                "read_only": true,
                "hardware_mode": if hw_prof.simulated { "simulated" } else { "physical" },
                "telemetry_age_seconds": age,
                "hardware": hw_live,
                "engine_advisor": cached_engine,
                "optimizer_recommendation": opt,
                "scheduler_trace": sched_trace,
                "routing_trace": routing_trace,
                "residency_state": residency_state
            });
            ("200 OK", "application/json", adv.to_string())
        } else if method == "GET" && target == "/" {
            (
                "200 OK",
                "text/html",
                include_str!("dashboard.html").to_string(),
            )
        } else {
            ("404 Not Found", "text/plain", "Not found".into())
        };
        let _ = write!(
            s,
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'\r\n\r\n{body}",
            body.len()
        );
    }
    Ok(())
}

fn terminate_child(child: &mut std::process::Child) {
    if child.try_wait().ok().flatten().is_some() {
        return;
    }
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &child.id().to_string()])
            .status();
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if child.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn validate_local_health_url(s: &str) -> Result<String> {
    let u = reqwest::Url::parse(s)?;
    if u.scheme() != "http"
        || !matches!(u.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"))
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return Err(err("local HTTP health URL required"));
    }
    Ok(s.to_string())
}

// Explicit CPU mode permits absent GPU telemetry; GPU mode fails closed.
#[allow(dead_code)]
pub fn supervise(reserve: u64, cpu: bool, program: &str, args: &[String]) -> Result<()> {
    supervise_with_options(reserve, cpu, program, args, SuperviseOptions::default())
}

pub fn supervise_with_options(
    reserve: u64,
    cpu: bool,
    program: &str,
    args: &[String],
    opts: SuperviseOptions,
) -> Result<()> {
    let check = || -> Result<()> {
        let m = mem()?;
        if num(&m, "available")? < reserve
            || m["psi_full"]
                .as_f64()
                .is_some_and(|p| !p.is_finite() || !(0.0..=5.0).contains(&p))
        {
            return Err(err("memory pressure"));
        }
        if !cpu && m["temperature"].as_u64().is_none_or(|t| t >= 82) {
            return Err(err("GPU temperature unavailable or unsafe"));
        }
        Ok(())
    };
    let health = opts
        .health_url
        .as_deref()
        .map(validate_local_health_url)
        .transpose()?;
    let client = if health.is_some() {
        Some(
            reqwest::blocking::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(2))
                .build()?,
        )
    } else {
        None
    };
    let stop = stop_flag()?;
    let mut restarts: Vec<Instant> = Vec::new();
    let window = Duration::from_secs(opts.restart_window_secs.max(1));

    loop {
        check()?;
        let mut child = Command::new(program).args(args).spawn()?;
        let mut health_seen = false;
        let mut unhealthy = 0usize;
        let mut polls = 0usize;
        let mut forced_restart = false;
        let exit_ok = loop {
            if let Some(s) = child.try_wait()? {
                break s.success();
            }
            if stop.load(Ordering::SeqCst) {
                terminate_child(&mut child);
                return Ok(());
            }
            if let Err(e) = check() {
                terminate_child(&mut child);
                return Err(e);
            }
            polls += 1;
            if let (Some(url), Some(cli)) = (&health, &client) {
                let ok = cli.get(url).send().is_ok_and(|r| r.status().as_u16() < 500);
                if ok {
                    health_seen = true;
                    unhealthy = 0;
                } else if health_seen || polls >= 5 {
                    unhealthy += 1;
                    if unhealthy >= 3 {
                        forced_restart = true;
                        terminate_child(&mut child);
                        break false;
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        };
        if exit_ok && !forced_restart {
            return Ok(());
        }
        if opts.max_restarts == 0 {
            return Err(err("engine exited unsuccessfully"));
        }
        let now = Instant::now();
        restarts.retain(|t| now.duration_since(*t) <= window);
        if restarts.len() >= opts.max_restarts {
            return Err(err("engine restart loop detected; stopping supervision"));
        }
        restarts.push(now);
        let backoff_ms = (250u64 << (restarts.len() - 1).min(4)).min(4000);
        std::thread::sleep(Duration::from_millis(backoff_ms));
    }
}

/// Mission 5 (v0.0.2): Honest cross-vendor hardware abstraction and backend capability matrix.
pub fn hardware_backend_matrix() -> Value {
    let hw = hardware();
    let os = std::env::consts::OS;
    let is_wsl = hw["wsl"].as_bool().unwrap_or(false);
    let has_nvidia = hw["gpu_detected"].as_bool().unwrap_or(false)
        && hw["gpu_name"]
            .as_str()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("nvidia");
    let has_rocm = Path::new("/opt/rocm").exists() || engine::command_available("rocminfo");
    let has_vulkan = engine::command_available("vulkaninfo");
    let has_intel_gpu = Path::new("/dev/dri/renderD128").exists()
        && !has_nvidia
        && !has_rocm
        && engine::command_available("sycl-ls");
    let has_llama = engine::command_available("llama-server");
    let has_basalt = engine::command_available("basalt");

    let recommended_backend = if has_nvidia {
        "nvidia-cuda-llama-cpp"
    } else if has_rocm {
        "amd-rocm-unverified"
    } else if has_vulkan {
        "vulkan-experimental-unverified"
    } else if has_intel_gpu {
        "intel-sycl-unverified"
    } else {
        "cpu-only-llama-cpp"
    };

    json!({
        "os": os,
        "wsl2": is_wsl,
        "recommended_backend": recommended_backend,
        "engines_detected": {
            "llama_server": has_llama,
            "basalt": has_basalt
        },
        "backends": [
            {
                "id": "nvidia-cuda-llama-cpp",
                "vendor": "NVIDIA",
                "detected": has_nvidia,
                "verification_status": "verified-t4-l4-unverified-blackwell-sm120",
                "supports_hybrid_offload": true
            },
            {
                "id": "nvidia-basalt-blackwell",
                "vendor": "NVIDIA",
                "detected": has_nvidia && has_basalt,
                "verification_status": "unverified",
                "supports_hybrid_offload": false
            },
            {
                "id": "amd-rocm",
                "vendor": "AMD",
                "detected": has_rocm,
                "verification_status": "unverified",
                "supports_hybrid_offload": true
            },
            {
                "id": "vulkan",
                "vendor": "Cross-Vendor",
                "detected": has_vulkan,
                "verification_status": "experimental-unverified",
                "supports_hybrid_offload": true
            },
            {
                "id": "intel-sycl",
                "vendor": "Intel",
                "detected": has_intel_gpu,
                "verification_status": "unverified",
                "supports_hybrid_offload": true
            },
            {
                "id": "cpu-only",
                "vendor": "Generic",
                "detected": true,
                "verification_status": "verified-ci",
                "supports_hybrid_offload": false
            }
        ],
        "local_integrations": {
            "openai_compatible_loopback": {
                "endpoint_template": "http://127.0.0.1:<port>/v1/chat/completions",
                "status": "supported-local-only",
                "cloud_required": false
            },
            "llama_swap": {
                "mode": "loopback-proxy-compatible",
                "status": "supported-local-only",
                "notes": "Point --base-url to local llama-swap loopback port; Orchestra preserves shared-model residency"
            },
            "opencode": {
                "mode": "openai-compatible-provider",
                "status": "compatible-via-loopback-api",
                "notes": "Expose Orchestra advisory/inference loopback endpoint without cloud dependencies"
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_vendor_name_maps_known_pci_ids() {
        assert_eq!(gpu_vendor_name("0x8086"), "intel");
        assert_eq!(gpu_vendor_name("0x10DE"), "nvidia");
        assert_eq!(gpu_vendor_name("0x1002"), "amd");
        assert_eq!(gpu_vendor_name("0x9999"), "unknown");
    }

    #[test]
    fn parse_swap_meminfo_mib_computes_used_swap() {
        let sample = "\
MemTotal:       16084304 kB
SwapTotal:      32861176 kB
SwapFree:       32858728 kB
";
        let (total, used, free) = parse_swap_meminfo_mib(sample).unwrap();
        assert_eq!(total, 32091);
        assert_eq!(used, 2);
        assert_eq!(free, 32088);
        assert!(parse_swap_meminfo_mib("MemTotal: 1024 kB\n").is_none());
    }
}
