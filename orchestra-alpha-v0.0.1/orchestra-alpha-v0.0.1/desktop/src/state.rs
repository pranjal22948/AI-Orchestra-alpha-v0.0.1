// SPDX-License-Identifier: Apache-2.0
//! Pure state, Material 3 palettes, telemetry parsing, observatory events, and
//! asynchronous background command runner for the AI Orchestra 2.0 desktop app.

use eframe::egui::Color32;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub const MAX_BOUNDED_OUTPUT_BYTES: usize = 65_536;
pub const MAX_OBSERVATORY_EVENTS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug)]
pub struct M3Palette {
    pub surface: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub outline_variant: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub secondary: Color32,
    pub tertiary: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub error_container: Color32,
    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub code_bg: Color32,
}

pub const M3_DARK: M3Palette = M3Palette {
    surface: Color32::from_rgb(12, 13, 16),           // #0C0D10
    surface_container: Color32::from_rgb(20, 22, 27), // #14161B
    surface_container_high: Color32::from_rgb(28, 31, 38), // #1C1F26
    outline_variant: Color32::from_rgb(48, 52, 61),   // #30343D
    primary: Color32::from_rgb(167, 139, 250),        // #A78BFA
    on_primary: Color32::from_rgb(12, 13, 16),
    primary_container: Color32::from_rgb(46, 36, 78),
    secondary: Color32::from_rgb(196, 181, 253),
    tertiary: Color32::from_rgb(148, 163, 184),
    success: Color32::from_rgb(74, 222, 128),
    warning: Color32::from_rgb(250, 204, 21),
    error_container: Color32::from_rgb(127, 29, 29),
    on_surface: Color32::from_rgb(231, 233, 238), // #E7E9EE
    on_surface_variant: Color32::from_rgb(146, 151, 163), // #9297A3
    code_bg: Color32::from_rgb(10, 11, 14),
};

pub const M3_LIGHT: M3Palette = M3Palette {
    surface: Color32::from_rgb(248, 249, 253),
    surface_container: Color32::from_rgb(239, 243, 250),
    surface_container_high: Color32::from_rgb(227, 233, 244),
    outline_variant: Color32::from_rgb(196, 204, 219),
    primary: Color32::from_rgb(11, 87, 208),
    on_primary: Color32::from_rgb(255, 255, 255),
    primary_container: Color32::from_rgb(211, 227, 253),
    secondary: Color32::from_rgb(0, 99, 155),
    tertiary: Color32::from_rgb(101, 85, 143),
    success: Color32::from_rgb(20, 108, 46),
    warning: Color32::from_rgb(154, 103, 0),
    error_container: Color32::from_rgb(249, 222, 220),
    on_surface: Color32::from_rgb(27, 31, 38),
    on_surface_variant: Color32::from_rgb(68, 76, 92),
    code_bg: Color32::from_rgb(232, 236, 244),
};

impl ThemeMode {
    pub fn palette(self) -> M3Palette {
        match self {
            Self::Dark => M3_DARK,
            Self::Light => M3_LIGHT,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlTab {
    Home,
    Chat,
    Agents,
    Terminal,
    ComputerUse,
    Observatory,
    Shield,
    OpenCode,
    RemoteCompute,
    Git,
    Vex,
    Compute,
    Kernel,
    Storage,
    Automation,
    Diagnostics,
    Settings,
}

impl ControlTab {
    #[allow(dead_code)]
    pub const ALL: [Self; 17] = [
        Self::Home,
        Self::Chat,
        Self::Agents,
        Self::Terminal,
        Self::ComputerUse,
        Self::Observatory,
        Self::Shield,
        Self::OpenCode,
        Self::RemoteCompute,
        Self::Git,
        Self::Vex,
        Self::Compute,
        Self::Kernel,
        Self::Storage,
        Self::Automation,
        Self::Diagnostics,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Chat => "AI Chat",
            Self::Agents => "Agents",
            Self::Terminal => "Terminal",
            Self::ComputerUse => "Computer Use",
            Self::Observatory => "Observatory",
            Self::Shield => "Shield Center",
            Self::OpenCode => "OpenCode",
            Self::RemoteCompute => "Remote Compute",
            Self::Git => "Git Workspace",
            Self::Vex => "VEX Experience",
            Self::Compute => "Compute & GPU",
            Self::Kernel => "Kernel & Optimizer",
            Self::Storage => "Storage & Fabric",
            Self::Automation => "Automation",
            Self::Diagnostics => "Diagnostics",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AsyncJobKind {
    GovernorChat,
    AgentRun(u64),
    Terminal,
    ComputerUse,
    Storage,
    Automation,
    Advisory,
    Shield,
    OpenCode,
    RemoteCompute,
    Git,
    Vex,
}

#[derive(Clone, Debug)]
pub enum StreamEvent {
    Line(String),
    Done {
        cancelled: bool,
        timed_out: bool,
        exit_code: Option<i32>,
        duration_ms: u64,
    },
}

/// Spawn a subprocess whose stdout lines are forwarded immediately through
/// `tx` as they arrive (for real-time SSE NDJSON streaming in the GUI).
#[allow(clippy::too_many_arguments)]
pub fn spawn_streaming_command(
    program: PathBuf,
    args: Vec<String>,
    cwd: PathBuf,
    timeout: Duration,
    cancel: Arc<AtomicBool>,
    tx: mpsc::Sender<StreamEvent>,
) {
    std::thread::spawn(move || {
        use std::io::BufRead as _;
        let start = Instant::now();
        let mut child = match Command::new(&program)
            .args(&args)
            .current_dir(&cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(StreamEvent::Line(format!(
                    "{{\"kind\":\"error\",\"detail\":\"Failed to spawn {}: {e}\"}}",
                    program.display()
                )));
                let _ = tx.send(StreamEvent::Done {
                    cancelled: false,
                    timed_out: false,
                    exit_code: None,
                    duration_ms: start.elapsed().as_millis() as u64,
                });
                return;
            }
        };

        let stdout = child.stdout.take();
        let tx_lines = tx.clone();
        let reader_handle = std::thread::spawn(move || {
            if let Some(pipe) = stdout {
                let mut reader = std::io::BufReader::new(pipe);
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    let trimmed = line.trim_end_matches(&['\r', '\n'][..]).to_string();
                    if !trimmed.is_empty() && tx_lines.send(StreamEvent::Line(trimmed)).is_err() {
                        break;
                    }
                    line.clear();
                }
            }
        });

        let mut cancelled = false;
        let mut timed_out = false;
        let status = loop {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                let _ = child.kill();
                break child.wait().ok();
            }
            if start.elapsed() >= timeout {
                timed_out = true;
                let _ = child.kill();
                break child.wait().ok();
            }
            match child.try_wait() {
                Ok(Some(s)) => break Some(s),
                Ok(None) => std::thread::sleep(Duration::from_millis(25)),
                Err(_) => {
                    let _ = child.kill();
                    break child.wait().ok();
                }
            }
        };
        let _ = reader_handle.join();
        let _ = tx.send(StreamEvent::Done {
            cancelled,
            timed_out,
            exit_code: status.and_then(|s| s.code()),
            duration_ms: start.elapsed().as_millis() as u64,
        });
    });
}

pub const MAX_CONCURRENT_AGENTS: usize = 2;

#[derive(Clone, Debug)]
pub struct AgentRecord {
    pub id: u64,
    pub name: String,
    pub provider: String,
    pub model: String,
    pub workspace: String,
    pub task: String,
    pub status: String,
    pub output: String,
    pub archived: bool,
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Atomically persist chat entries to a line-delimited JSONL file (zero extra
/// crates, no plaintext credentials).
pub fn save_chat_history_jsonl(path: &Path, entries: &[ChatEntry]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create chat dir {}: {e}", parent.display()))?;
        }
    }
    let tmp = path.with_extension("jsonl.tmp");
    let mut buf = String::new();
    for e in entries {
        let shield = e
            .shield_effect
            .as_deref()
            .map(|s| format!("\"{}\"", json_escape(s)))
            .unwrap_or_else(|| "null".into());
        let err = e
            .error
            .as_deref()
            .map(|s| format!("\"{}\"", json_escape(s)))
            .unwrap_or_else(|| "null".into());
        buf.push_str(&format!(
            "{{\"id\":{},\"prompt\":\"{}\",\"profile\":\"{}\",\"backend_label\":\"{}\",\"status\":\"{}\",\"response\":\"{}\",\"verification\":\"{}\",\"shield_effect\":{shield},\"duration_ms\":{},\"error\":{err}}}\n",
            e.id,
            json_escape(&e.prompt),
            json_escape(&e.profile),
            json_escape(&e.backend_label),
            json_escape(&e.status),
            json_escape(&e.response),
            json_escape(&e.verification),
            e.duration_ms,
        ));
    }
    {
        use std::io::Write as _;
        let mut f = std::fs::File::create(&tmp)
            .map_err(|e| format!("cannot create temp chat store {}: {e}", tmp.display()))?;
        f.write_all(buf.as_bytes())
            .and_then(|_| f.sync_all())
            .map_err(|e| format!("cannot flush temp chat store {}: {e}", tmp.display()))?;
    }
    let bak = path.with_extension("jsonl.bak");
    if path.exists() {
        if bak.exists() {
            let _ = std::fs::remove_file(&bak);
        }
        std::fs::rename(path, &bak)
            .map_err(|e| format!("cannot back up chat store {}: {e}", path.display()))?;
        if let Err(e) = std::fs::rename(&tmp, path) {
            // Roll back immediately so existing history is never lost.
            let _ = std::fs::rename(&bak, path);
            return Err(format!("cannot commit chat store {}: {e}", path.display()));
        }
        let _ = std::fs::remove_file(&bak);
    } else {
        std::fs::rename(&tmp, path)
            .map_err(|e| format!("cannot commit chat store {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Resolve the configured persistent Chats directory without silently falling
/// back to `C:` when `ORCHESTRA_DATA_ROOT` or `D:\AI-Orchestra-Data` is set.
pub fn configured_chats_dir(fallback_root: &Path) -> PathBuf {
    if let Some(root) = std::env::var_os("ORCHESTRA_DATA_ROOT").filter(|v| !v.is_empty()) {
        return PathBuf::from(root).join("Chats");
    }
    #[cfg(target_os = "windows")]
    {
        let d_chats = PathBuf::from(r"D:\AI-Orchestra-Data\Chats");
        if Path::new(r"D:\AI-Orchestra-Data").exists() {
            return d_chats;
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(xdg).join("ai-orchestra").join("Chats");
        }
    }
    fallback_root.join("data")
}

/// Sanitize a conversation name into a safe JSONL filename stem.
pub fn sanitize_conversation_id(name: &str) -> String {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = clean.trim_matches('-');
    if trimmed.is_empty() {
        "default".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

pub fn conversation_file_path(chats_dir: &Path, name: &str) -> PathBuf {
    let id = sanitize_conversation_id(name);
    if id == "default" {
        chats_dir.join("chat-history.jsonl")
    } else {
        chats_dir.join(format!("conv-{id}.jsonl"))
    }
}

pub fn list_conversation_names(chats_dir: &Path) -> Vec<String> {
    let mut names = vec!["default".to_string()];
    let Ok(rd) = std::fs::read_dir(chats_dir) else {
        return names;
    };
    for entry in rd.flatten() {
        let fname = entry.file_name().to_string_lossy().into_owned();
        if let Some(stem) = fname
            .strip_prefix("conv-")
            .and_then(|s| s.strip_suffix(".jsonl"))
        {
            if !stem.is_empty() && !names.contains(&stem.to_string()) {
                names.push(stem.to_string());
            }
        }
    }
    names.sort();
    names
}

/// Load persisted chat entries safely. If `path` is missing after an
/// interrupted swap, automatically recover from `path.jsonl.bak`. Malformed
/// lines are skipped and counted so a partial write never crashes startup.
pub fn load_chat_history_jsonl(path: &Path) -> (Vec<ChatEntry>, usize) {
    let bak = path.with_extension("jsonl.bak");
    let raw = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => match std::fs::read_to_string(&bak) {
            Ok(s) => s,
            Err(_) => return (Vec::new(), 0),
        },
    };
    let mut out = Vec::new();
    let mut skipped = 0usize;
    for line in raw.lines().filter(|l| !l.trim().is_empty()) {
        let Some(id) = extract_json_u64(line, "\"id\"") else {
            skipped += 1;
            continue;
        };
        let Some(prompt) = extract_json_string(line, "prompt") else {
            skipped += 1;
            continue;
        };
        let status = extract_json_string(line, "status").unwrap_or_else(|| "unknown".into());
        out.push(ChatEntry {
            id,
            prompt,
            profile: extract_json_string(line, "profile").unwrap_or_else(|| "balanced".into()),
            backend_label: extract_json_string(line, "backend_label")
                .unwrap_or_else(|| "unknown".into()),
            status,
            response: extract_json_string(line, "response").unwrap_or_default(),
            verification: extract_json_string(line, "verification")
                .unwrap_or_else(|| "unverified".into()),
            shield_effect: extract_json_string(line, "shield_effect"),
            duration_ms: extract_json_u64(line, "\"duration_ms\"").unwrap_or(0),
            error: extract_json_string(line, "error"),
        });
    }
    (out, skipped)
}

/// Real request/outcome counters for subscription & resource conservation.
/// Provider token counts and monetary costs remain explicitly unknown unless
/// reported by the backend (never fabricated).
#[derive(Clone, Debug, Default)]
pub struct UsageTracker {
    pub total_requests: u64,
    pub in_flight: u64,
    pub completed: u64,
    pub failed_or_error: u64,
    pub cancelled: u64,
    pub blocked_or_refused: u64,
    pub deterministic_zero_llm: u64,
    pub budget_max_requests: Option<u64>,
}

impl UsageTracker {
    pub fn budget_exhausted(&self) -> bool {
        self.budget_max_requests
            .is_some_and(|cap| self.total_requests.saturating_add(self.in_flight) >= cap)
    }

    /// Atomically reserve one request slot before dispatching to Chat or Agents.
    pub fn try_reserve(&mut self) -> bool {
        if self.budget_exhausted() {
            false
        } else {
            self.in_flight += 1;
            true
        }
    }

    pub fn release(&mut self) {
        self.in_flight = self.in_flight.saturating_sub(1);
    }

    pub fn record(&mut self, entry: &ChatEntry) {
        self.total_requests += 1;
        if entry.backend_label == "deterministic_zero_llm" && entry.status == "completed" {
            self.deterministic_zero_llm += 1;
        }
        match entry.status.as_str() {
            "completed" => self.completed += 1,
            "cancelled" => self.cancelled += 1,
            "blocked"
            | "refused_runtime_unavailable"
            | "shield_denied"
            | "shield_approval_required" => {
                self.blocked_or_refused += 1;
            }
            _ => self.failed_or_error += 1,
        }
    }

    pub fn summary(&self) -> String {
        format!(
            "Requests: {} | Completed: {} | Zero-LLM: {} | Blocked/Refused: {} | Cancelled: {} | Error: {} | Provider Tokens/Quota: Unknown",
            self.total_requests,
            self.completed,
            self.deterministic_zero_llm,
            self.blocked_or_refused,
            self.cancelled,
            self.failed_or_error
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageBlock {
    Prose(String),
    Code { lang: String, code: String },
}

/// Split text into prose and fenced Markdown code blocks for clean display and
/// per-block copy controls.
pub fn split_markdown_blocks(input: &str) -> Vec<MessageBlock> {
    let mut blocks = Vec::new();
    let mut prose = String::new();
    let mut code = String::new();
    let mut lang = String::new();
    let mut in_code = false;

    for line in input.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            if in_code {
                blocks.push(MessageBlock::Code {
                    lang: std::mem::take(&mut lang),
                    code: code.trim_end_matches('\n').to_string(),
                });
                code.clear();
                in_code = false;
            } else {
                if !prose.trim().is_empty() {
                    blocks.push(MessageBlock::Prose(prose.trim_end().to_string()));
                }
                prose.clear();
                lang = rest.trim().to_string();
                in_code = true;
            }
        } else if in_code {
            code.push_str(line);
            code.push('\n');
        } else {
            prose.push_str(line);
            prose.push('\n');
        }
    }
    if in_code {
        blocks.push(MessageBlock::Code {
            lang,
            code: code.trim_end_matches('\n').to_string(),
        });
    } else if !prose.trim().is_empty() {
        blocks.push(MessageBlock::Prose(prose.trim_end().to_string()));
    }
    blocks
}

#[derive(Clone, Debug)]
pub struct AsyncJobResult {
    pub id: u64,
    pub kind: AsyncJobKind,
    pub label: String,
    pub ok: bool,
    pub cancelled: bool,
    pub timed_out: bool,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
}

#[derive(Clone, Debug)]
pub struct ObservatoryEvent {
    pub seq: u64,
    pub stage: String,
    pub detail: String,
    pub is_error: bool,
}

#[derive(Clone, Debug)]
pub struct ChatEntry {
    pub id: u64,
    pub prompt: String,
    pub profile: String,
    pub backend_label: String,
    pub status: String,
    pub response: String,
    pub verification: String,
    pub shield_effect: Option<String>,
    pub duration_ms: u64,
    pub error: Option<String>,
}

/// Minimal safe string field extractor for flat JSON keys (no extra crate deps).
pub fn extract_json_string(s: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let idx = s.find(&needle)?;
    let rest = &s[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if let Some(after_quote) = after.strip_prefix('"') {
        let mut out = String::new();
        let mut escaped = false;
        for ch in after_quote.chars() {
            if escaped {
                match ch {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    other => out.push(other),
                }
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                return Some(out);
            } else {
                out.push(ch);
            }
        }
        None
    } else {
        None
    }
}

pub fn extract_json_u64(s: &str, key: &str) -> Option<u64> {
    let idx = s.find(key)?;
    let rest = &s[idx + key.len()..];
    let colon = rest.find(':')?;
    let digits: String = rest[colon + 1..]
        .chars()
        .skip_while(|c| c.is_whitespace())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

pub fn extract_json_bool(s: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\"");
    let idx = s.find(&needle)?;
    let rest = &s[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if after.starts_with("true") {
        Some(true)
    } else if after.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

/// Extract the first occurrence of `"key": value` inside a named object section.
pub fn extract_section<'a>(s: &'a str, section: &str) -> Option<&'a str> {
    let needle = format!("\"{section}\"");
    let idx = s.find(&needle)?;
    let rest = &s[idx + needle.len()..];
    let brace = rest.find('{')?;
    let slice = &rest[brace..];
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for (pos, ch) in slice.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else {
            match ch {
                '"' => in_str = true,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(&slice[..=pos]);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

#[derive(Clone, Debug, Default)]
pub struct TelemetryHistory {
    pub ram_used_pct: Vec<f32>,
    pub total_ram_mib: Option<u64>,
    pub avail_ram_mib: Option<u64>,
    pub vram_free_mib: Option<u64>,
    pub temp_c: Option<u64>,
    pub gpu_name: Option<String>,
    pub power_w: Option<String>,
}

impl TelemetryHistory {
    pub fn push_sample(&mut self, json_str: &str) {
        self.total_ram_mib = extract_json_u64(json_str, "\"total\"");
        self.avail_ram_mib = extract_json_u64(json_str, "\"available\"");
        self.vram_free_mib = extract_json_u64(json_str, "\"vram_free\"");
        self.temp_c = extract_json_u64(json_str, "\"temperature\"");
        self.gpu_name = extract_json_string(json_str, "gpu_name")
            .or_else(|| extract_json_string(json_str, "gpu"))
            .filter(|g| !g.trim().is_empty() && g != "null");
        self.power_w = extract_json_u64(json_str, "\"power_w\"")
            .or_else(|| extract_json_u64(json_str, "\"power\""))
            .map(|w| format!("{w} W"));
        if let (Some(total), Some(avail)) = (self.total_ram_mib, self.avail_ram_mib) {
            if total > 0 {
                let used_pct =
                    ((total.saturating_sub(avail)) as f32 / total as f32).clamp(0.0, 1.0);
                if self.ram_used_pct.len() >= 30 {
                    self.ram_used_pct.remove(0);
                }
                self.ram_used_pct.push(used_pct);
            }
        }
    }

    pub fn latest(&self) -> f32 {
        self.ram_used_pct.last().copied().unwrap_or(0.0)
    }

    /// Never label a detected non-NVIDIA GPU as "CPU-Only".
    pub fn vram_display(&self) -> String {
        if let Some(m) = self.vram_free_mib {
            format!("{:.1} GiB", m as f64 / 1024.0)
        } else if let Some(ref gpu) = self.gpu_name {
            format!("N/A ({gpu})")
        } else {
            "Unavailable / CPU-Only".into()
        }
    }
}

#[cfg(test)]
pub fn bounded_bytes_to_string(bytes: &[u8], max_bytes: usize) -> String {
    if bytes.len() <= max_bytes {
        String::from_utf8_lossy(bytes).into_owned()
    } else {
        let mut s = String::from_utf8_lossy(&bytes[..max_bytes]).into_owned();
        s.push_str("\n...[output truncated at 64 KiB]...");
        s
    }
}

/// Spawn a subprocess on a background thread with timeout, cancellation flag,
/// bounded output capture, and safe child cleanup. Never blocks the UI thread.
#[allow(clippy::too_many_arguments)]
pub fn spawn_async_command(
    id: u64,
    kind: AsyncJobKind,
    label: String,
    program: PathBuf,
    args: Vec<String>,
    cwd: PathBuf,
    timeout: Duration,
    cancel: Arc<AtomicBool>,
    tx: mpsc::Sender<AsyncJobResult>,
) {
    std::thread::spawn(move || {
        let start = Instant::now();
        let mut cmd = Command::new(&program);
        cmd.args(&args)
            .current_dir(&cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child: Child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(AsyncJobResult {
                    id,
                    kind,
                    label,
                    ok: false,
                    cancelled: false,
                    timed_out: false,
                    exit_code: None,
                    stdout: String::new(),
                    stderr: format!("Failed to spawn {}: {e}", program.display()),
                    duration_ms: start.elapsed().as_millis() as u64,
                });
                return;
            }
        };

        let stdout_pipe = child.stdout.take();
        let stderr_pipe = child.stderr.take();
        let stdout_handle = std::thread::spawn(move || read_bounded_pipe(stdout_pipe));
        let stderr_handle = std::thread::spawn(move || read_bounded_pipe(stderr_pipe));

        let mut cancelled = false;
        let mut timed_out = false;
        let status = loop {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                let _ = child.kill();
                break child.wait().ok();
            }
            if start.elapsed() >= timeout {
                timed_out = true;
                let _ = child.kill();
                break child.wait().ok();
            }
            match child.try_wait() {
                Ok(Some(s)) => break Some(s),
                Ok(None) => std::thread::sleep(Duration::from_millis(25)),
                Err(_) => {
                    let _ = child.kill();
                    break child.wait().ok();
                }
            }
        };

        let stdout = stdout_handle.join().unwrap_or_default();
        let stderr = stderr_handle.join().unwrap_or_default();
        let exit_code = status.and_then(|s| s.code());
        let ok = !cancelled && !timed_out && status.is_some_and(|s| s.success());
        let _ = tx.send(AsyncJobResult {
            id,
            kind,
            label,
            ok,
            cancelled,
            timed_out,
            exit_code,
            stdout,
            stderr,
            duration_ms: start.elapsed().as_millis() as u64,
        });
    });
}

fn read_bounded_pipe<R: std::io::Read>(pipe: Option<R>) -> String {
    let Some(mut r) = pipe else {
        return String::new();
    };
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut truncated = false;
    loop {
        match r.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if buf.len() < MAX_BOUNDED_OUTPUT_BYTES {
                    let take = (MAX_BOUNDED_OUTPUT_BYTES - buf.len()).min(n);
                    buf.extend_from_slice(&chunk[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
            Err(_) => break,
        }
    }
    let mut s = String::from_utf8_lossy(&buf).into_owned();
    if truncated {
        s.push_str("\n...[output truncated at 64 KiB]...");
    }
    s
}

#[allow(clippy::too_many_arguments)]
pub fn build_governor_run_args(
    task: &str,
    profile: &str,
    use_opencode: bool,
    opencode_url: &str,
    provider: &str,
    model: &str,
    wait_ms: u64,
    policy_path: &Path,
    audit_path: &Path,
) -> Vec<String> {
    let mut args = vec![
        "governor-run".to_string(),
        task.to_string(),
        "--profile".to_string(),
        profile.to_string(),
    ];
    if use_opencode && !opencode_url.trim().is_empty() {
        args.push("--opencode-url".into());
        args.push(opencode_url.trim().into());
        if !provider.trim().is_empty() && !model.trim().is_empty() {
            args.push("--opencode-provider".into());
            args.push(provider.trim().into());
            args.push("--opencode-model".into());
            args.push(model.trim().into());
        }
        args.push("--wait-ms".into());
        args.push(wait_ms.to_string());
        if policy_path.is_file() {
            args.push("--policy".into());
            args.push(policy_path.to_string_lossy().into_owned());
        }
        args.push("--audit".into());
        args.push(audit_path.to_string_lossy().into_owned());
    }
    args
}

/// Extract a string value for `key` strictly at JSON object depth 1 (top-level).
/// Handles compact, pretty-printed, reordered, and nested JSON without relying on
/// indentation, and returns `None` for malformed, truncated, or missing fields.
pub fn extract_top_level_json_string(raw: &str, key: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut depth: i32 = 0;
    let mut in_str = false;
    let mut escape = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if escape {
                escape = false;
            } else if b == b'\\' {
                escape = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            b'"' if depth == 1 => {
                let start = i + 1;
                i = start;
                let mut esc = false;
                while i < bytes.len() {
                    let sb = bytes[i];
                    if esc {
                        esc = false;
                    } else if sb == b'\\' {
                        esc = true;
                    } else if sb == b'"' {
                        break;
                    }
                    i += 1;
                }
                if i >= bytes.len() {
                    return None;
                }
                let field = std::str::from_utf8(&bytes[start..i]).ok()?;
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b':' {
                    i += 1;
                    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    if field == key {
                        if i < bytes.len() && bytes[i] == b'"' {
                            let vstart = i + 1;
                            i = vstart;
                            let mut val = String::new();
                            let mut vesc = false;
                            while i < bytes.len() {
                                let vb = bytes[i];
                                if vesc {
                                    match vb {
                                        b'"' => val.push('"'),
                                        b'\\' => val.push('\\'),
                                        b'n' => val.push('\n'),
                                        b'r' => val.push('\r'),
                                        b't' => val.push('\t'),
                                        _ => val.push(vb as char),
                                    }
                                    vesc = false;
                                } else if vb == b'\\' {
                                    vesc = true;
                                } else if vb == b'"' {
                                    return Some(val);
                                } else {
                                    val.push(vb as char);
                                }
                                i += 1;
                            }
                            return None;
                        }
                        return None;
                    }
                    continue;
                }
                continue;
            }
            b'"' => in_str = true,
            _ => {}
        }
        i += 1;
    }
    None
}

/// Parse an actual `governor-run` JSON response without inventing missing data.
#[allow(clippy::too_many_arguments)]
pub fn parse_governor_result(
    id: u64,
    prompt: &str,
    profile: &str,
    raw_stdout: &str,
    raw_stderr: &str,
    duration_ms: u64,
    cancelled: bool,
    timed_out: bool,
) -> (ChatEntry, Vec<(String, String, bool)>) {
    let mut events = Vec::new();
    if cancelled {
        events.push((
            "Cancelled".into(),
            "Local wait/process stopped by user. Note: remote OpenCode session cancellation must be triggered separately via Interrupt Session.".into(),
            true,
        ));
        return (
            ChatEntry {
                id,
                prompt: prompt.into(),
                profile: profile.into(),
                backend_label: "cancelled".into(),
                status: "cancelled".into(),
                response: String::new(),
                verification: "not performed".into(),
                shield_effect: None,
                duration_ms,
                error: Some("Cancelled locally".into()),
            },
            events,
        );
    }
    if timed_out {
        events.push((
            "Timeout".into(),
            "Local subprocess timed out and was terminated.".into(),
            true,
        ));
        return (
            ChatEntry {
                id,
                prompt: prompt.into(),
                profile: profile.into(),
                backend_label: "timeout".into(),
                status: "timed_out".into(),
                response: String::new(),
                verification: "not performed".into(),
                shield_effect: None,
                duration_ms,
                error: Some("Execution timed out".into()),
            },
            events,
        );
    }

    // Parse top-level `"status"` structurally (depth 1) so nested `"plan"."admission"."status"`
    // can never shadow a completed or blocked run regardless of formatting or key order.
    let status =
        extract_top_level_json_string(raw_stdout, "status").unwrap_or_else(|| "error".into());
    let answer = extract_json_string(raw_stdout, "answer").unwrap_or_default();
    let reason = extract_json_string(raw_stdout, "reason");
    let exec_mode = extract_section(raw_stdout, "execution")
        .and_then(|sec| extract_json_string(sec, "mode"))
        .unwrap_or_else(|| "unknown".into());
    let admission = extract_section(raw_stdout, "admission")
        .and_then(|sec| extract_json_string(sec, "status"))
        .unwrap_or_else(|| "unknown".into());
    let shield_effect = extract_section(raw_stdout, "shield_decision")
        .and_then(|sec| extract_json_string(sec, "effect"));
    let session_id = extract_section(raw_stdout, "backend")
        .and_then(|sec| extract_json_string(sec, "session_id"));
    let ver_sec = extract_section(raw_stdout, "verification");
    let ver_performed = ver_sec
        .and_then(|s| extract_json_bool(s, "performed"))
        .unwrap_or(false);
    let ver_verified = ver_sec
        .and_then(|s| extract_json_bool(s, "verified"))
        .unwrap_or(false);
    let ver_method = ver_sec
        .and_then(|s| extract_json_string(s, "method"))
        .unwrap_or_else(|| "none".into());
    let verification = if ver_performed {
        format!(
            "{} ({ver_method})",
            if ver_verified { "verified" } else { "failed" }
        )
    } else {
        "unverified (no independent verifier ran)".into()
    };

    events.push((
        "Governor Decision".into(),
        format!("admission={admission}, mode={exec_mode}, profile={profile}"),
        admission != "admitted",
    ));
    if let Some(ref eff) = shield_effect {
        events.push((
            "Shield Authorization".into(),
            format!("net.request effect={eff}"),
            eff != "allow",
        ));
    }
    if let Some(ref sid) = session_id {
        events.push((
            "OpenCode Session".into(),
            format!("session_id={sid}"),
            false,
        ));
    }
    events.push((
        "Outcome".into(),
        format!("status={status}, verification={verification}, duration={duration_ms}ms"),
        status != "completed",
    ));

    let error = if status != "completed" {
        reason.or_else(|| {
            let trimmed = raw_stderr.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        })
    } else {
        None
    };

    (
        ChatEntry {
            id,
            prompt: prompt.into(),
            profile: profile.into(),
            backend_label: exec_mode,
            status,
            response: answer,
            verification,
            shield_effect,
            duration_ms,
            error,
        },
        events,
    )
}

#[cfg(test)]
mod top_level_json_tests {
    use super::extract_top_level_json_string;

    #[test]
    fn extracts_top_level_status_ignoring_nested_compact_reordered_and_malformed() {
        let compact = r#"{"plan":{"admission":{"status":"admitted"}},"status":"completed"}"#;
        assert_eq!(
            extract_top_level_json_string(compact, "status").as_deref(),
            Some("completed")
        );
        let reordered = r#"{"status":"blocked","plan":{"admission":{"status":"admitted"}}}"#;
        assert_eq!(
            extract_top_level_json_string(reordered, "status").as_deref(),
            Some("blocked")
        );
        let pretty = "{\n    \"plan\": { \"admission\": { \"status\": \"admitted\" } },\n    \"status\": \"completed\"\n}";
        assert_eq!(
            extract_top_level_json_string(pretty, "status").as_deref(),
            Some("completed")
        );
        let nested_only = r#"{"plan":{"admission":{"status":"admitted"}}}"#;
        assert_eq!(extract_top_level_json_string(nested_only, "status"), None);
        let malformed = r#"{"status":"unterminated"#;
        assert_eq!(extract_top_level_json_string(malformed, "status"), None);
        let escaped = r#"{"note":"say \"status\": \"fake\"","status":"completed"}"#;
        assert_eq!(
            extract_top_level_json_string(escaped, "status").as_deref(),
            Some("completed")
        );
        let non_string = r#"{"status":200}"#;
        assert_eq!(extract_top_level_json_string(non_string, "status"), None);
        let trailing = r#"{"status":"completed"} trailing"#;
        assert_eq!(
            extract_top_level_json_string(trailing, "status").as_deref(),
            Some("completed")
        );
        let duplicate = r#"{"status":"first","status":"second"}"#;
        assert_eq!(
            extract_top_level_json_string(duplicate, "status").as_deref(),
            Some("first")
        );
    }
}
