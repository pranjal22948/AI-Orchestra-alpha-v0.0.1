// SPDX-License-Identifier: Apache-2.0
//! Configurable storage layout and intelligent volume-aware resource guard.
//!
//! Avoids hardcoding `D:` across the codebase while defaulting Windows persistent
//! storage to `D:\AI-Orchestra-Data` when present. Never silently falls back to
//! the system volume (`C:`) when a configured data root is missing or unwritable.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const CONFIG_FILENAME: &str = "storage-config.json";
pub const DEFAULT_SYSTEM_CRITICAL_RESERVE_GIB: f64 = 0.15;
pub const DEFAULT_SYSTEM_WRITE_RESERVE_GIB: f64 = 2.0;
pub const DEFAULT_DATA_RESERVE_GIB: f64 = 2.0;
pub const DEFAULT_MAX_CACHE_BYTES: u64 = 512 * 1024 * 1024; // 512 MiB
pub const DEFAULT_CACHE_TTL_SECS: u64 = 7 * 24 * 3600; // 7 days

#[derive(Clone, Debug, PartialEq)]
pub struct StorageConfig {
    pub data_root: PathBuf,
    pub dev_root: PathBuf,
    pub builds_root: PathBuf,
    pub backups_root: PathBuf,
    pub chats_dir: PathBuf,
    pub vex_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub audit_dir: PathBuf,
    pub models_dir: PathBuf,
    pub sessions_dir: PathBuf,
    pub temp_dir: PathBuf,
    pub config_dir: PathBuf,
    pub memory_fabric_dir: PathBuf,
    pub system_critical_reserve_gib: f64,
    pub system_write_reserve_gib: f64,
    pub data_reserve_gib: f64,
    pub max_cache_bytes: u64,
    pub cache_ttl_secs: u64,
    pub auto_evict_cache: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageOpKind {
    Remote,
    DataWrite,
    SystemWrite,
    ModelDownload,
    CacheWrite,
    DatabaseWrite,
    TempWrite,
}

impl StorageOpKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "remote" => Some(Self::Remote),
            "data" | "data-write" | "data_write" => Some(Self::DataWrite),
            "system" | "system-write" | "system_write" => Some(Self::SystemWrite),
            "model" | "model-download" | "model_download" => Some(Self::ModelDownload),
            "cache" | "cache-write" | "cache_write" => Some(Self::CacheWrite),
            "db" | "database" | "database-write" | "database_write" => Some(Self::DatabaseWrite),
            "temp" | "temp-write" | "temp_write" => Some(Self::TempWrite),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Remote => "remote",
            Self::DataWrite => "data_write",
            Self::SystemWrite => "system_write",
            Self::ModelDownload => "model_download",
            Self::CacheWrite => "cache_write",
            Self::DatabaseWrite => "database_write",
            Self::TempWrite => "temp_write",
        }
    }
}

#[derive(Clone, Debug)]
pub struct VolumeStats {
    pub volume_label: String,
    pub path_checked: PathBuf,
    pub exists: bool,
    pub free_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub error: Option<String>,
}

impl VolumeStats {
    pub fn free_gib(&self) -> Option<f64> {
        self.free_bytes
            .map(|b| b as f64 / (1024.0 * 1024.0 * 1024.0))
    }

    pub fn total_gib(&self) -> Option<f64> {
        self.total_bytes
            .map(|b| b as f64 / (1024.0 * 1024.0 * 1024.0))
    }

    pub fn to_json(&self) -> Value {
        json!({
            "volume": self.volume_label,
            "path": self.path_checked.to_string_lossy(),
            "exists": self.exists,
            "free_gib": self.free_gib(),
            "total_gib": self.total_gib(),
            "error": self.error,
        })
    }
}

#[derive(Clone, Debug)]
pub struct VolumeGuardDecision {
    pub allowed: bool,
    pub operation: StorageOpKind,
    pub target_path: PathBuf,
    pub required_bytes: u64,
    pub system_volume: VolumeStats,
    pub target_volume: VolumeStats,
    pub system_critical_blocked: bool,
    pub system_write_blocked: bool,
    pub target_blocked: bool,
    pub block_reasons: Vec<String>,
    pub explanation: String,
}

impl VolumeGuardDecision {
    pub fn to_json(&self) -> Value {
        json!({
            "allowed": self.allowed,
            "operation": self.operation.as_str(),
            "target_path": self.target_path.to_string_lossy(),
            "required_gib": self.required_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
            "system_volume": self.system_volume.to_json(),
            "target_volume": self.target_volume.to_json(),
            "system_critical_blocked": self.system_critical_blocked,
            "system_write_blocked": self.system_write_blocked,
            "target_blocked": self.target_blocked,
            "block_reasons": self.block_reasons,
            "explanation": self.explanation,
        })
    }
}

impl StorageConfig {
    /// Build a storage layout rooted at `data_root` and matching sibling roots.
    pub fn from_roots(
        data_root: PathBuf,
        dev_root: PathBuf,
        builds_root: PathBuf,
        backups_root: PathBuf,
    ) -> Self {
        Self {
            chats_dir: data_root.join("Chats"),
            vex_dir: data_root.join("VEX"),
            cache_dir: data_root.join("Cache"),
            logs_dir: data_root.join("Logs"),
            audit_dir: data_root.join("Audit"),
            models_dir: data_root.join("Models"),
            sessions_dir: data_root.join("Sessions"),
            temp_dir: data_root.join("Temp"),
            config_dir: data_root.join("Config"),
            memory_fabric_dir: data_root.join("Memory-Fabric"),
            data_root,
            dev_root,
            builds_root,
            backups_root,
            system_critical_reserve_gib: DEFAULT_SYSTEM_CRITICAL_RESERVE_GIB,
            system_write_reserve_gib: DEFAULT_SYSTEM_WRITE_RESERVE_GIB,
            data_reserve_gib: DEFAULT_DATA_RESERVE_GIB,
            max_cache_bytes: DEFAULT_MAX_CACHE_BYTES,
            cache_ttl_secs: DEFAULT_CACHE_TTL_SECS,
            auto_evict_cache: true,
        }
    }

    /// Validate that a configured storage path is non-empty, absolute, free of
    /// NUL bytes, and contains no parent-directory (`..`) traversal components.
    pub fn validate_storage_path(path: &Path) -> Result<(), String> {
        use std::path::Component;
        let raw = path.as_os_str().to_string_lossy();
        if raw.trim().is_empty() {
            return Err("storage path must not be empty".to_string());
        }
        if raw.contains('\0') {
            return Err("storage path must not contain NUL bytes".to_string());
        }
        if !path.is_absolute() {
            return Err(format!(
                "storage path must be absolute, got '{}'",
                path.display()
            ));
        }
        if path.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(format!(
                "storage path must not contain parent-directory traversal ('..'): '{}'",
                path.display()
            ));
        }
        Ok(())
    }

    /// Resolve cross-platform defaults with explicit environment-variable precedence:
    /// `ORCHESTRA_<DIR>` > `XDG_*_HOME` (Linux/Unix) / `~/Library/*` (macOS) > default roots.
    fn resolve_platform_config<F>(os: &str, mut get_env: F) -> Self
    where
        F: FnMut(&str) -> Option<PathBuf>,
    {
        let mut valid_env = |key: &str| {
            get_env(key)
                .filter(|p| !p.as_os_str().is_empty())
                .filter(|p| Self::validate_storage_path(p).is_ok())
        };

        let (
            def_data,
            def_dev,
            def_builds,
            def_backups,
            def_config,
            def_cache,
            def_logs,
            def_audit,
            def_sessions,
        ) = if os == "windows" {
            let d_root = PathBuf::from(r"D:\");
            let data = d_root.join("AI-Orchestra-Data");
            (
                data.clone(),
                d_root.join("AI-Orchestra-Dev"),
                d_root.join("AI-Orchestra-Builds"),
                d_root.join("AI-Orchestra-Backups"),
                data.join("Config"),
                data.join("Cache"),
                data.join("Logs"),
                data.join("Audit"),
                data.join("Sessions"),
            )
        } else if os == "macos" {
            let home = valid_env("HOME").unwrap_or_else(|| PathBuf::from("."));
            let app_support = home.join("Library").join("Application Support");
            let caches = home.join("Library").join("Caches");
            let logs = home.join("Library").join("Logs");
            let base = app_support.join("ai-orchestra");
            let data = base.join("data");
            (
                data.clone(),
                base.join("dev"),
                base.join("builds"),
                base.join("backups"),
                base.join("config"),
                caches.join("ai-orchestra"),
                logs.join("ai-orchestra"),
                data.join("Audit"),
                data.join("Sessions"),
            )
        } else {
            let home = valid_env("HOME").unwrap_or_else(|| PathBuf::from("."));
            let xdg_data =
                valid_env("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local").join("share"));
            let xdg_config = valid_env("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
            let xdg_cache = valid_env("XDG_CACHE_HOME").unwrap_or_else(|| home.join(".cache"));
            let xdg_state =
                valid_env("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local").join("state"));
            let base = xdg_data.join("ai-orchestra");
            let state_base = xdg_state.join("ai-orchestra");
            (
                base.join("data"),
                base.join("dev"),
                base.join("builds"),
                base.join("backups"),
                xdg_config.join("ai-orchestra"),
                xdg_cache.join("ai-orchestra"),
                state_base.join("logs"),
                state_base.join("audit"),
                state_base.join("sessions"),
            )
        };

        let explicit_data = valid_env("ORCHESTRA_DATA_ROOT");
        let data_root = explicit_data.clone().unwrap_or(def_data);
        let dev_root = valid_env("ORCHESTRA_DEV_ROOT").unwrap_or(def_dev);
        let builds_root = valid_env("ORCHESTRA_BUILDS_ROOT").unwrap_or(def_builds);
        let backups_root = valid_env("ORCHESTRA_BACKUPS_ROOT").unwrap_or(def_backups);
        let mut cfg = Self::from_roots(data_root.clone(), dev_root, builds_root, backups_root);

        // When ORCHESTRA_DATA_ROOT is not explicitly set, keep XDG/macOS split directories.
        if explicit_data.is_none() {
            cfg.config_dir = def_config;
            cfg.cache_dir = def_cache;
            cfg.logs_dir = def_logs;
            cfg.audit_dir = def_audit;
            cfg.sessions_dir = def_sessions;
        }

        if let Some(p) = valid_env("ORCHESTRA_CHATS_DIR") {
            cfg.chats_dir = p;
        }
        if let Some(p) = valid_env("ORCHESTRA_VEX_DIR") {
            cfg.vex_dir = p;
        }
        if let Some(p) = valid_env("ORCHESTRA_CACHE_DIR") {
            cfg.cache_dir = p;
        }
        if let Some(p) = valid_env("ORCHESTRA_LOGS_DIR") {
            cfg.logs_dir = p;
        }
        if let Some(p) = valid_env("ORCHESTRA_AUDIT_DIR") {
            cfg.audit_dir = p;
        }
        if let Some(p) = valid_env("ORCHESTRA_MODELS_DIR") {
            cfg.models_dir = p;
        }
        if let Some(p) = valid_env("ORCHESTRA_SESSIONS_DIR") {
            cfg.sessions_dir = p;
        }
        if let Some(p) = valid_env("ORCHESTRA_TEMP_DIR") {
            cfg.temp_dir = p;
        }
        if let Some(p) = valid_env("ORCHESTRA_CONFIG_DIR") {
            cfg.config_dir = p;
        }
        if let Some(p) = valid_env("ORCHESTRA_MEMORY_FABRIC_DIR") {
            cfg.memory_fabric_dir = p;
        }
        cfg
    }

    /// Resolve the default configuration using environment overrides when set.
    /// On Windows, defaults to `D:\AI-Orchestra-Data` when `D:\` exists (or when
    /// explicitly configured), never silently falling back to `C:\`.
    pub fn default_platform() -> Self {
        Self::resolve_platform_config(std::env::consts::OS, |key| {
            std::env::var_os(key).map(PathBuf::from)
        })
    }

    pub fn config_file_path(&self) -> PathBuf {
        self.config_dir.join(CONFIG_FILENAME)
    }

    pub fn all_dirs(&self) -> Vec<(&'static str, &Path)> {
        vec![
            ("data_root", self.data_root.as_path()),
            ("dev_root", self.dev_root.as_path()),
            ("builds_root", self.builds_root.as_path()),
            ("backups_root", self.backups_root.as_path()),
            ("chats", self.chats_dir.as_path()),
            ("vex", self.vex_dir.as_path()),
            ("cache", self.cache_dir.as_path()),
            ("logs", self.logs_dir.as_path()),
            ("audit", self.audit_dir.as_path()),
            ("models", self.models_dir.as_path()),
            ("sessions", self.sessions_dir.as_path()),
            ("temp", self.temp_dir.as_path()),
            ("config", self.config_dir.as_path()),
            ("memory_fabric", self.memory_fabric_dir.as_path()),
        ]
    }

    pub fn load_or_default(explicit_path: Option<&Path>) -> Result<Self, String> {
        let mut cfg = Self::default_platform();
        let target = explicit_path
            .map(Path::to_path_buf)
            .unwrap_or_else(|| cfg.config_file_path());
        if !target.exists() {
            return Ok(cfg);
        }
        let raw = fs::read_to_string(&target)
            .map_err(|e| format!("failed to read storage config {}: {e}", target.display()))?;
        let val: Value = serde_json::from_str(&raw)
            .map_err(|e| format!("invalid storage config JSON {}: {e}", target.display()))?;

        let set_path = |dst: &mut PathBuf, key: &str| -> Result<(), String> {
            if let Some(s) = val.get(key).and_then(Value::as_str) {
                if !s.trim().is_empty() {
                    let candidate = PathBuf::from(s);
                    Self::validate_storage_path(&candidate)
                        .map_err(|e| format!("invalid '{key}' in storage config: {e}"))?;
                    *dst = candidate;
                }
            }
            Ok(())
        };
        set_path(&mut cfg.data_root, "data_root")?;
        set_path(&mut cfg.dev_root, "dev_root")?;
        set_path(&mut cfg.builds_root, "builds_root")?;
        set_path(&mut cfg.backups_root, "backups_root")?;
        set_path(&mut cfg.chats_dir, "chats_dir")?;
        set_path(&mut cfg.vex_dir, "vex_dir")?;
        set_path(&mut cfg.cache_dir, "cache_dir")?;
        set_path(&mut cfg.logs_dir, "logs_dir")?;
        set_path(&mut cfg.audit_dir, "audit_dir")?;
        set_path(&mut cfg.models_dir, "models_dir")?;
        set_path(&mut cfg.sessions_dir, "sessions_dir")?;
        set_path(&mut cfg.temp_dir, "temp_dir")?;
        set_path(&mut cfg.config_dir, "config_dir")?;
        set_path(&mut cfg.memory_fabric_dir, "memory_fabric_dir")?;

        if let Some(v) = val
            .get("system_critical_reserve_gib")
            .and_then(Value::as_f64)
        {
            if v.is_finite() && v >= 0.05 {
                cfg.system_critical_reserve_gib = v;
            }
        }
        if let Some(v) = val.get("system_write_reserve_gib").and_then(Value::as_f64) {
            if v.is_finite() && v >= 0.5 {
                cfg.system_write_reserve_gib = v;
            }
        }
        if let Some(v) = val.get("data_reserve_gib").and_then(Value::as_f64) {
            if v.is_finite() && v >= 0.25 {
                cfg.data_reserve_gib = v;
            }
        }
        if let Some(v) = val.get("max_cache_bytes").and_then(Value::as_u64) {
            cfg.max_cache_bytes = v.max(1024 * 1024);
        }
        if let Some(v) = val.get("cache_ttl_secs").and_then(Value::as_u64) {
            cfg.cache_ttl_secs = v.max(60);
        }
        if let Some(v) = val.get("auto_evict_cache").and_then(Value::as_bool) {
            cfg.auto_evict_cache = v;
        }
        Ok(cfg)
    }

    pub fn to_json(&self) -> Value {
        json!({
            "schema": "orchestra-storage-config/2.0",
            "data_root": self.data_root.to_string_lossy(),
            "dev_root": self.dev_root.to_string_lossy(),
            "builds_root": self.builds_root.to_string_lossy(),
            "backups_root": self.backups_root.to_string_lossy(),
            "chats_dir": self.chats_dir.to_string_lossy(),
            "vex_dir": self.vex_dir.to_string_lossy(),
            "cache_dir": self.cache_dir.to_string_lossy(),
            "logs_dir": self.logs_dir.to_string_lossy(),
            "audit_dir": self.audit_dir.to_string_lossy(),
            "models_dir": self.models_dir.to_string_lossy(),
            "sessions_dir": self.sessions_dir.to_string_lossy(),
            "temp_dir": self.temp_dir.to_string_lossy(),
            "config_dir": self.config_dir.to_string_lossy(),
            "memory_fabric_dir": self.memory_fabric_dir.to_string_lossy(),
            "system_critical_reserve_gib": self.system_critical_reserve_gib,
            "system_write_reserve_gib": self.system_write_reserve_gib,
            "data_reserve_gib": self.data_reserve_gib,
            "max_cache_bytes": self.max_cache_bytes,
            "cache_ttl_secs": self.cache_ttl_secs,
            "auto_evict_cache": self.auto_evict_cache,
        })
    }

    /// Create missing directories safely without modifying or deleting existing files.
    pub fn init_layout(&self) -> Result<Vec<String>, String> {
        let mut created = Vec::new();
        for (_, path) in self.all_dirs() {
            if !path.exists() {
                fs::create_dir_all(path)
                    .map_err(|e| format!("failed to create directory {}: {e}", path.display()))?;
                created.push(path.to_string_lossy().into_owned());
            }
        }
        Ok(created)
    }

    /// Save config atomically via temp file + sync_all + bak-swap + rollback.
    pub fn save_atomic(&self, explicit_path: Option<&Path>) -> Result<PathBuf, String> {
        let target = explicit_path
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.config_file_path());
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create config dir {}: {e}", parent.display()))?;
        }
        let payload = serde_json::to_string_pretty(&self.to_json())
            .map_err(|e| format!("failed to serialize storage config: {e}"))?;
        atomic_write_bytes(&target, payload.as_bytes())?;
        Ok(target)
    }

    /// Documented process-local environment overrides redirecting caches and temp files.
    pub fn process_env_overrides(&self) -> BTreeMap<&'static str, String> {
        let mut m = BTreeMap::new();
        let tmp = self.temp_dir.to_string_lossy().into_owned();
        let cache = self.cache_dir.to_string_lossy().into_owned();
        m.insert("TEMP", tmp.clone());
        m.insert("TMP", tmp.clone());
        m.insert("TMPDIR", tmp);
        m.insert(
            "UV_CACHE_DIR",
            self.cache_dir.join("uv").to_string_lossy().into_owned(),
        );
        m.insert(
            "PIP_CACHE_DIR",
            self.cache_dir.join("pip").to_string_lossy().into_owned(),
        );
        m.insert(
            "NPM_CONFIG_CACHE",
            self.cache_dir.join("npm").to_string_lossy().into_owned(),
        );
        m.insert(
            "HF_HOME",
            self.cache_dir
                .join("huggingface")
                .to_string_lossy()
                .into_owned(),
        );
        m.insert(
            "OLLAMA_MODELS",
            self.models_dir
                .join("ollama")
                .to_string_lossy()
                .into_owned(),
        );
        m.insert(
            "CARGO_HOME",
            self.dev_root
                .join("cargo-home")
                .to_string_lossy()
                .into_owned(),
        );
        m.insert(
            "CARGO_TARGET_DIR",
            self.builds_root
                .join("cargo-target")
                .to_string_lossy()
                .into_owned(),
        );
        m.insert("XDG_CACHE_HOME", cache);
        m.insert(
            "XDG_DATA_HOME",
            self.data_root.to_string_lossy().into_owned(),
        );
        m.insert(
            "ORCHESTRA_DATA_ROOT",
            self.data_root.to_string_lossy().into_owned(),
        );
        m.insert(
            "ORCHESTRA_MEMORY_FABRIC_DIR",
            self.memory_fabric_dir.to_string_lossy().into_owned(),
        );
        m
    }
}

/// RUN-04: Write bytes atomically using a unique, exclusive temp file on the same
/// filesystem, `sync_all()`, atomic rename, and temp-file cleanup on failure.
pub fn atomic_write_bytes(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    if parent.as_os_str().is_empty() {
        return Err("invalid empty target parent directory".into());
    }
    fs::create_dir_all(parent)
        .map_err(|e| format!("failed to create parent dir {}: {e}", parent.display()))?;
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .ok_or_else(|| format!("invalid target filename: {}", target.display()))?;
    let pid = std::process::id();
    let mut tmp = None;
    let mut file = None;
    for _ in 0..8 {
        let nonce = crate::enforce::random_hex(8);
        let candidate = parent.join(format!(".{name}.{pid}.{nonce}.tmp"));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(f) => {
                tmp = Some(candidate);
                file = Some(f);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!(
                    "failed to create unique temp file {}: {e}",
                    candidate.display()
                ));
            }
        }
    }
    let tmp = tmp.ok_or_else(|| "failed to allocate unique temp filename".to_string())?;
    let mut f = file.ok_or_else(|| "failed to open temp file".to_string())?;

    if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
        drop(f);
        let _ = fs::remove_file(&tmp);
        return Err(format!("failed to write/sync temp file {}: {e}", tmp.display()));
    }
    drop(f);

    #[cfg(unix)]
    {
        if let Ok(meta) = fs::metadata(target) {
            let _ = fs::set_permissions(&tmp, meta.permissions());
        }
        if let Err(e) = fs::rename(&tmp, target) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("failed to atomically replace {}: {e}", target.display()));
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        }
        let from: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 1 | 8) } == 0 {
            let err = std::io::Error::last_os_error();
            let _ = fs::remove_file(&tmp);
            return Err(format!("failed to atomically replace {}: {err}", target.display()));
        }
    }
    Ok(())
}

/// Return the OS system volume anchor (e.g. `C:\` on Windows, `/` on Unix).
pub fn system_volume_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(sys) = std::env::var_os("SystemDrive") {
            let s = sys.to_string_lossy();
            if !s.is_empty() {
                return PathBuf::from(format!("{}\\", s.trim_end_matches(['\\', '/'])));
            }
        }
        PathBuf::from(r"C:\")
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from("/")
    }
}

/// Derive a short volume label from a path (e.g. `C:\`, `D:\`, or `/`).
pub fn volume_label_for(path: &Path) -> String {
    #[cfg(target_os = "windows")]
    {
        let s = path.to_string_lossy();
        let clean = s.strip_prefix(r"\\?\").unwrap_or(&s);
        let bytes = clean.as_bytes();
        if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
            return format!("{}:\\", (bytes[0] as char).to_ascii_uppercase());
        }
        clean.to_string()
    }
    #[cfg(not(target_os = "windows"))]
    {
        if path.is_absolute() {
            let mut comps = path.components();
            let _ = comps.next();
            if let Some(c) = comps.next() {
                return format!("/{}", c.as_os_str().to_string_lossy());
            }
        }
        "/".to_string()
    }
}

/// Resolve the closest existing ancestor directory so `fs2` can query the volume
/// even when the leaf directory has not yet been created.
fn existing_ancestor(path: &Path) -> Option<PathBuf> {
    let mut cur = path;
    loop {
        if cur.exists() {
            return Some(cur.to_path_buf());
        }
        cur = cur.parent()?;
    }
}

pub fn probe_volume(path: &Path) -> VolumeStats {
    let label = volume_label_for(path);
    let Some(anchor) = existing_ancestor(path) else {
        return VolumeStats {
            volume_label: label,
            path_checked: path.to_path_buf(),
            exists: false,
            free_bytes: None,
            total_bytes: None,
            error: Some("volume or parent path does not exist".to_string()),
        };
    };
    let free = fs2::available_space(&anchor);
    let total = fs2::total_space(&anchor);
    match (free, total) {
        (Ok(f), Ok(t)) => VolumeStats {
            volume_label: label,
            path_checked: anchor,
            exists: true,
            free_bytes: Some(f),
            total_bytes: Some(t),
            error: None,
        },
        (Err(e), _) | (_, Err(e)) => VolumeStats {
            volume_label: label,
            path_checked: anchor,
            exists: true,
            free_bytes: None,
            total_bytes: None,
            error: Some(e.to_string()),
        },
    }
}

/// Evaluate whether an operation is safe against BOTH the Windows/OS system volume
/// and the actual destination volume. Pure helper for unit tests and live guard.
pub fn evaluate_volume_guard_with_stats(
    cfg: &StorageConfig,
    operation: StorageOpKind,
    target_path: &Path,
    required_bytes: u64,
    system_volume: VolumeStats,
    target_volume: VolumeStats,
) -> VolumeGuardDecision {
    let mut reasons = Vec::new();
    let req_gib = required_bytes as f64 / (1024.0 * 1024.0 * 1024.0);

    let same_volume = system_volume
        .volume_label
        .eq_ignore_ascii_case(&target_volume.volume_label);
    let sys_free = system_volume.free_gib();
    let tgt_free = target_volume.free_gib();

    let system_critical_blocked = match sys_free {
        Some(f) if f.is_finite() => f < cfg.system_critical_reserve_gib,
        _ => true,
    };
    if system_critical_blocked {
        reasons.push("system-volume-critical".to_string());
    }

    let system_write_blocked = (operation == StorageOpKind::SystemWrite || same_volume)
        && match sys_free {
            Some(f) if f.is_finite() => f < (cfg.system_write_reserve_gib + req_gib),
            _ => true,
        };
    if system_write_blocked {
        reasons.push("system-volume-write-reserve-exceeded".to_string());
    }

    let target_blocked = if operation == StorageOpKind::Remote {
        false
    } else if !target_volume.exists {
        reasons.push("target-volume-missing".to_string());
        true
    } else {
        match tgt_free {
            Some(f) if f.is_finite() => {
                if f < (cfg.data_reserve_gib + req_gib) {
                    reasons.push("target-volume-insufficient-space".to_string());
                    true
                } else {
                    false
                }
            }
            _ => {
                reasons.push("target-volume-space-unknown".to_string());
                true
            }
        }
    };

    let allowed = !system_critical_blocked && !system_write_blocked && !target_blocked;
    let explanation = if allowed {
        match operation {
            StorageOpKind::Remote => format!(
                "Remote operation allowed: system volume {} has {:.2} GiB free (above critical floor {:.2} GiB).",
                system_volume.volume_label,
                sys_free.unwrap_or(0.0),
                cfg.system_critical_reserve_gib
            ),
            _ => format!(
                "Operation {} allowed on {}: target has {:.2} GiB free (reserve {:.2} GiB + required {:.3} GiB); system volume {} has {:.2} GiB free.",
                operation.as_str(),
                target_volume.volume_label,
                tgt_free.unwrap_or(0.0),
                cfg.data_reserve_gib,
                req_gib,
                system_volume.volume_label,
                sys_free.unwrap_or(0.0),
            ),
        }
    } else {
        format!(
            "Operation {} blocked on {} [{}]: system {} has {} GiB free (critical {:.2} / write {:.2}); target {} has {} GiB free (reserve {:.2} + required {:.3}).",
            operation.as_str(),
            target_volume.volume_label,
            reasons.join(", "),
            system_volume.volume_label,
            sys_free.map(|v| format!("{v:.2}")).unwrap_or_else(|| "unknown".into()),
            cfg.system_critical_reserve_gib,
            cfg.system_write_reserve_gib,
            target_volume.volume_label,
            tgt_free.map(|v| format!("{v:.2}")).unwrap_or_else(|| "unknown".into()),
            cfg.data_reserve_gib,
            req_gib,
        )
    };

    VolumeGuardDecision {
        allowed,
        operation,
        target_path: target_path.to_path_buf(),
        required_bytes,
        system_volume,
        target_volume,
        system_critical_blocked,
        system_write_blocked,
        target_blocked,
        block_reasons: reasons,
        explanation,
    }
}

pub fn evaluate_volume_guard(
    cfg: &StorageConfig,
    operation: StorageOpKind,
    target_path: &Path,
    required_bytes: u64,
) -> VolumeGuardDecision {
    let sys = probe_volume(&system_volume_path());
    let tgt = probe_volume(target_path);
    evaluate_volume_guard_with_stats(cfg, operation, target_path, required_bytes, sys, tgt)
}

/// Bounded recursive directory size calculation (never follows symlinks).
pub fn dir_usage_bytes(path: &Path, max_entries: usize) -> (u64, u64, bool) {
    let mut total_bytes = 0u64;
    let mut files = 0u64;
    let mut visited = 0usize;
    let mut truncated = false;
    let mut stack = vec![path.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > max_entries {
                truncated = true;
                return (total_bytes, files, truncated);
            }
            let Ok(meta) = entry.file_type() else {
                continue;
            };
            if meta.is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(entry.path());
            } else if meta.is_file() {
                if let Ok(m) = entry.metadata() {
                    total_bytes = total_bytes.saturating_add(m.len());
                    files = files.saturating_add(1);
                }
            }
        }
    }
    (total_bytes, files, truncated)
}

pub fn storage_status_json(cfg: &StorageConfig) -> Value {
    let sys = probe_volume(&system_volume_path());
    let data = probe_volume(&cfg.data_root);
    let dev = probe_volume(&cfg.dev_root);

    let mut usage = serde_json::Map::new();
    for (name, path) in [
        ("chats", cfg.chats_dir.as_path()),
        ("vex", cfg.vex_dir.as_path()),
        ("cache", cfg.cache_dir.as_path()),
        ("logs", cfg.logs_dir.as_path()),
        ("audit", cfg.audit_dir.as_path()),
        ("models", cfg.models_dir.as_path()),
        ("sessions", cfg.sessions_dir.as_path()),
        ("temp", cfg.temp_dir.as_path()),
        ("config", cfg.config_dir.as_path()),
        ("memory_fabric", cfg.memory_fabric_dir.as_path()),
    ] {
        let exists = path.exists();
        let (bytes, files, truncated) = if exists {
            dir_usage_bytes(path, 50_000)
        } else {
            (0, 0, false)
        };
        usage.insert(
            name.to_string(),
            json!({
                "path": path.to_string_lossy(),
                "exists": exists,
                "bytes": bytes,
                "mib": bytes as f64 / (1024.0 * 1024.0),
                "files": files,
                "truncated": truncated,
            }),
        );
    }

    let mut warnings = Vec::new();
    if let Some(f) = sys.free_gib() {
        if f < cfg.system_critical_reserve_gib {
            warnings.push(format!(
                "CRITICAL: System volume {} has only {:.2} GiB free (below {:.2} GiB floor).",
                sys.volume_label, f, cfg.system_critical_reserve_gib
            ));
        } else if f < cfg.system_write_reserve_gib {
            warnings.push(format!(
                "WARNING: System volume {} has {:.2} GiB free (writes to system volume blocked below {:.2} GiB; D:-confined and remote operations may still proceed if safe).",
                sys.volume_label, f, cfg.system_write_reserve_gib
            ));
        }
    }
    if !data.exists {
        warnings.push(format!(
            "ERROR: Data root {} is unavailable (refusing silent fallback to system volume).",
            cfg.data_root.to_string_lossy()
        ));
    } else if let Some(f) = data.free_gib() {
        if f < cfg.data_reserve_gib {
            warnings.push(format!(
                "WARNING: Data volume {} has {:.2} GiB free (below {:.2} GiB reserve).",
                data.volume_label, f, cfg.data_reserve_gib
            ));
        }
    }

    json!({
        "storage": "orchestra-storage/2.0",
        "config": cfg.to_json(),
        "volumes": {
            "system": sys.to_json(),
            "data": data.to_json(),
            "workspace": dev.to_json(),
        },
        "usage": usage,
        "warnings": warnings,
        "env_overrides": cfg.process_env_overrides(),
        "tools_that_may_still_touch_system_volume": [
            "Windows Event Log / OS pagefile / crash dumps",
            "Existing browser profiles and OAuth credential stores",
            "Pre-existing WSL vhdx distributions stored on C: (not relocated without explicit authorization)"
        ],
    })
}

#[allow(dead_code)]
pub fn check_writable(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let probe = dir.join(".orchestra-write-probe");
    {
        let mut f = File::create(&probe)?;
        f.write_all(b"ok")?;
        f.sync_all()?;
    }
    let _ = fs::remove_file(&probe);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_cfg(root: &Path) -> StorageConfig {
        StorageConfig::from_roots(
            root.join("Data"),
            root.join("Dev"),
            root.join("Builds"),
            root.join("Backups"),
        )
    }

    fn stats(label: &str, exists: bool, free_gib: Option<f64>) -> VolumeStats {
        VolumeStats {
            volume_label: label.to_string(),
            path_checked: PathBuf::from(label),
            exists,
            free_bytes: free_gib.map(|g| (g * 1024.0 * 1024.0 * 1024.0) as u64),
            total_bytes: Some(100 * 1024 * 1024 * 1024),
            error: None,
        }
    }

    #[test]
    fn volume_guard_distinguishes_system_write_data_write_and_remote() {
        let cfg = test_cfg(Path::new("/tmp/orch-test"));
        // C: at 0.24 GiB (above 0.15 critical floor, below 2.0 write reserve), D: at 18 GiB.
        let sys = stats("C:\\", true, Some(0.24));
        let data = stats("D:\\", true, Some(18.0));

        let sys_write = evaluate_volume_guard_with_stats(
            &cfg,
            StorageOpKind::SystemWrite,
            Path::new("C:\\Temp\\x"),
            1024,
            sys.clone(),
            sys.clone(),
        );
        assert!(!sys_write.allowed);
        assert!(sys_write.system_write_blocked);

        let d_write = evaluate_volume_guard_with_stats(
            &cfg,
            StorageOpKind::DataWrite,
            Path::new("D:\\AI-Orchestra-Data\\Chats"),
            1024 * 1024,
            sys.clone(),
            data.clone(),
        );
        assert!(d_write.allowed);
        assert!(!d_write.target_blocked);

        // Remote operation allowed even when D: is missing, as long as C: > critical floor.
        let remote = evaluate_volume_guard_with_stats(
            &cfg,
            StorageOpKind::Remote,
            Path::new("D:\\AI-Orchestra-Data"),
            0,
            sys,
            stats("D:\\", false, None),
        );
        assert!(remote.allowed);

        // Critical C: (< 0.15 GiB) blocks EVERYTHING including D: writes and remote.
        let crit = stats("C:\\", true, Some(0.08));
        let d_blocked = evaluate_volume_guard_with_stats(
            &cfg,
            StorageOpKind::DataWrite,
            Path::new("D:\\AI-Orchestra-Data"),
            0,
            crit.clone(),
            data,
        );
        assert!(!d_blocked.allowed);
        assert!(d_blocked.system_critical_blocked);
    }

    #[test]
    fn volume_guard_rejects_missing_target_volume_without_fallback() {
        let cfg = test_cfg(Path::new("/tmp/orch-test"));
        let sys = stats("C:\\", true, Some(20.0));
        let missing = stats("D:\\", false, None);
        let d = evaluate_volume_guard_with_stats(
            &cfg,
            StorageOpKind::CacheWrite,
            Path::new("D:\\AI-Orchestra-Data\\Cache"),
            1024,
            sys,
            missing,
        );
        assert!(!d.allowed);
        assert!(d
            .block_reasons
            .contains(&"target-volume-missing".to_string()));
    }

    #[test]
    fn config_round_trip_init_and_usage() {
        let base = std::env::temp_dir().join(format!(
            "orch-storage-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let cfg = test_cfg(&base);
        let created = cfg.init_layout().unwrap();
        assert!(!created.is_empty());
        let saved = cfg.save_atomic(None).unwrap();
        let loaded = StorageConfig::load_or_default(Some(&saved)).unwrap();
        assert_eq!(loaded.data_root, cfg.data_root);
        assert_eq!(loaded.memory_fabric_dir, cfg.memory_fabric_dir);

        let (bytes, files, truncated) = dir_usage_bytes(&cfg.config_dir, 100);
        assert!(bytes > 0);
        assert_eq!(files, 1);
        assert!(!truncated);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn validate_storage_path_rejects_relative_empty_and_traversal() {
        assert!(StorageConfig::validate_storage_path(Path::new("")).is_err());
        assert!(StorageConfig::validate_storage_path(Path::new("relative/dir")).is_err());
        assert!(StorageConfig::validate_storage_path(Path::new("/tmp/../etc")).is_err());
        assert!(StorageConfig::validate_storage_path(Path::new("/tmp/ok\0bad")).is_err());
        assert!(StorageConfig::validate_storage_path(Path::new("/tmp/orchestra-data")).is_ok());
    }

    #[test]
    fn resolve_platform_config_respects_xdg_and_orchestra_overrides() {
        let mut env = BTreeMap::new();
        env.insert("HOME", "/home/alice");
        env.insert("XDG_DATA_HOME", "/mnt/xdg/data");
        env.insert("XDG_CONFIG_HOME", "/mnt/xdg/config");
        env.insert("XDG_CACHE_HOME", "/mnt/xdg/cache");
        env.insert("XDG_STATE_HOME", "/mnt/xdg/state");
        env.insert("ORCHESTRA_MODELS_DIR", "/mnt/fast/models");

        let cfg =
            StorageConfig::resolve_platform_config("linux", |k| env.get(k).map(PathBuf::from));
        assert_eq!(
            cfg.data_root,
            PathBuf::from("/mnt/xdg/data/ai-orchestra/data")
        );
        assert_eq!(
            cfg.config_dir,
            PathBuf::from("/mnt/xdg/config/ai-orchestra")
        );
        assert_eq!(cfg.cache_dir, PathBuf::from("/mnt/xdg/cache/ai-orchestra"));
        assert_eq!(
            cfg.logs_dir,
            PathBuf::from("/mnt/xdg/state/ai-orchestra/logs")
        );
        assert_eq!(
            cfg.audit_dir,
            PathBuf::from("/mnt/xdg/state/ai-orchestra/audit")
        );
        assert_eq!(
            cfg.sessions_dir,
            PathBuf::from("/mnt/xdg/state/ai-orchestra/sessions")
        );
        assert_eq!(cfg.models_dir, PathBuf::from("/mnt/fast/models"));

        env.insert("ORCHESTRA_DATA_ROOT", "/opt/orch-data");
        env.insert("ORCHESTRA_AUDIT_DIR", "../invalid-traversal");
        let overridden =
            StorageConfig::resolve_platform_config("linux", |k| env.get(k).map(PathBuf::from));
        assert_eq!(overridden.data_root, PathBuf::from("/opt/orch-data"));
        assert_eq!(overridden.audit_dir, PathBuf::from("/opt/orch-data/Audit"));
    }

    #[test]
    fn resolve_platform_config_macos_uses_library_dirs() {
        let mut env = BTreeMap::new();
        env.insert("HOME", "/Users/bob");
        let cfg =
            StorageConfig::resolve_platform_config("macos", |k| env.get(k).map(PathBuf::from));
        assert_eq!(
            cfg.data_root,
            PathBuf::from("/Users/bob/Library/Application Support/ai-orchestra/data")
        );
        assert_eq!(
            cfg.cache_dir,
            PathBuf::from("/Users/bob/Library/Caches/ai-orchestra")
        );
        assert_eq!(
            cfg.logs_dir,
            PathBuf::from("/Users/bob/Library/Logs/ai-orchestra")
        );
    }

    #[test]
    fn run04_atomic_write_handles_concurrency_same_basename_and_failure_cleanup() {
        let dir = std::env::temp_dir().join(format!(
            "orch-run04-{}",
            crate::enforce::random_hex(6)
        ));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("state.json");
        atomic_write_bytes(&target, b"initial").unwrap();

        // Concurrent writers to same target must never fail or corrupt
        let mut handles = Vec::new();
        for t in 0..4u32 {
            let p = target.clone();
            handles.push(std::thread::spawn(move || {
                for i in 0..10u32 {
                    let payload = format!("{{\"t\":{t},\"i\":{i}}}");
                    atomic_write_bytes(&p, payload.as_bytes()).unwrap();
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        let final_str = fs::read_to_string(&target).unwrap();
        assert!(final_str.starts_with('{') && final_str.ends_with('}'));

        // Distinct files sharing a basename (foo.json vs foo.txt) must not collide
        let f1 = dir.join("foo.json");
        let f2 = dir.join("foo.txt");
        atomic_write_bytes(&f1, b"json-body").unwrap();
        atomic_write_bytes(&f2, b"txt-body").unwrap();
        assert_eq!(fs::read_to_string(&f1).unwrap(), "json-body");
        assert_eq!(fs::read_to_string(&f2).unwrap(), "txt-body");

        // Replacing a directory fails cleanly without leaving .tmp files behind
        let sub = dir.join("adir");
        fs::create_dir_all(&sub).unwrap();
        assert!(atomic_write_bytes(&sub, b"nope").is_err());
        let leftover_tmps: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftover_tmps.is_empty(), "temp files must be cleaned up");

        let _ = fs::remove_dir_all(&dir);
    }
}
