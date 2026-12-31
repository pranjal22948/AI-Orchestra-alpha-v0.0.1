// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra 2.0 — Functional Material 3 Desktop Workspace.
//!
//! Pure egui 0.31 with zero extra crate dependencies:
//! - Material 3 Dark & Light themes with navigation rail
//! - Asynchronous background execution (no blocking subprocess calls on UI thread)
//! - AI Chat workspace wired to `governor-run` (deterministic + opt-in OpenCode)
//! - Live Agent Observatory (real reported events only, zero fabricated progress)
//! - Shield Approval Center (inspect, lint, evaluate, audit-verify; not an OS sandbox)
//! - OpenCode integration panel (config, status, session lifecycle, prompt, interrupt)
//! - VEX Experience workspace (list, stats, verify, recommend, quarantine, delete, expire)
//! - Compute & GPU dashboard (sparkline, KPI tiles, honest non-NVIDIA telemetry)

mod graph_view;
mod state;
mod ui;

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use state::{
    build_governor_run_args, extract_json_string, load_chat_history_jsonl, parse_governor_result,
    save_chat_history_jsonl, spawn_async_command, spawn_streaming_command, split_markdown_blocks,
    AgentRecord, AsyncJobKind, AsyncJobResult, ChatEntry, ControlTab, M3Palette, MessageBlock,
    ObservatoryEvent, StreamEvent, TelemetryHistory, ThemeMode, UsageTracker,
    MAX_CONCURRENT_AGENTS, MAX_OBSERVATORY_EVENTS,
};
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};

fn apply_material3_theme(ctx: &egui::Context, p: M3Palette, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = p.surface;
    visuals.window_fill = p.surface_container;
    visuals.extreme_bg_color = p.code_bg;
    visuals.faint_bg_color = p.surface_container;
    visuals.override_text_color = Some(p.on_surface);

    visuals.widgets.noninteractive.bg_fill = p.surface_container;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = p.surface_container_high;
    visuals.widgets.inactive.weak_bg_fill = p.surface_container_high;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = p.primary_container;
    visuals.widgets.hovered.weak_bg_fill = p.primary_container;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = p.primary;
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.on_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = p.primary_container;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.primary);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.window_margin = Margin::same(14);
    ctx.set_style(style);
}

fn m3_card(ui: &mut egui::Ui, p: M3Palette, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(p.surface_container)
        .stroke(Stroke::new(1.0_f32, p.outline_variant))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui);
        });
}

fn m3_filled_button(ui: &mut egui::Ui, p: M3Palette, text: &str, enabled: bool) -> egui::Response {
    let (fill, fg, stroke) = if enabled {
        (p.primary, p.on_primary, Stroke::NONE)
    } else {
        (
            p.surface_container_high,
            p.on_surface_variant,
            Stroke::new(1.0_f32, p.outline_variant),
        )
    };
    let btn = egui::Button::new(RichText::new(text).strong().color(fg))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, 30.0));
    ui.add_enabled(enabled, btn)
}

fn m3_danger_button(ui: &mut egui::Ui, p: M3Palette, text: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(text).strong().color(p.on_surface))
        .fill(p.error_container)
        .corner_radius(CornerRadius::same(20))
        .min_size(Vec2::new(0.0, 34.0));
    ui.add(btn)
}

fn m3_banner(ui: &mut egui::Ui, p: M3Palette, accent: Color32, text: &str) {
    egui::Frame::new()
        .fill(p.surface_container_high)
        .stroke(Stroke::new(1.0_f32, accent))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.0).color(p.on_surface));
        });
}

fn draw_sparkline(ui: &mut egui::Ui, p: M3Palette, samples: &[f32], accent: Color32) {
    let desired = Vec2::new(ui.available_width().max(220.0), 64.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(10), p.code_bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, p.outline_variant),
        egui::StrokeKind::Inside,
    );
    if samples.len() < 2 {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Collecting telemetry samples...",
            egui::FontId::proportional(12.0),
            p.on_surface_variant,
        );
        return;
    }
    let pad = 8.0;
    let w = (rect.width() - pad * 2.0).max(1.0);
    let h = (rect.height() - pad * 2.0).max(1.0);
    let step = w / (samples.len() - 1) as f32;
    let pts: Vec<egui::Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let x = rect.left() + pad + i as f32 * step;
            let y = rect.bottom() - pad - v.clamp(0.0, 1.0) * h;
            egui::pos2(x, y)
        })
        .collect();
    for pair in pts.windows(2) {
        painter.line_segment([pair[0], pair[1]], Stroke::new(2.2_f32, accent));
    }
    if let Some(&last) = pts.last() {
        painter.circle_filled(last, 3.8, p.secondary);
    }
}

fn python() -> &'static str {
    if cfg!(windows) {
        "python"
    } else {
        "python3"
    }
}

fn bounded_text(raw: &str, max_chars: usize) -> String {
    let cleaned = raw.trim();
    if cleaned.chars().count() <= max_chars {
        cleaned.to_string()
    } else {
        format!("{}...", cleaned.chars().take(max_chars).collect::<String>())
    }
}

fn missing_core_message(core: &std::path::Path) -> String {
    format!(
        "orchestra-core not found at {}. Build it with `cargo build --release --manifest-path rust-core/Cargo.toml` or set ORCHESTRA_CORE_BIN.",
        core.display()
    )
}

fn telemetry() -> String {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let core = core_path(&root);
    match Command::new(&core)
        .arg("telemetry")
        .current_dir(&root)
        .output()
    {
        Ok(o) if o.status.success() => {
            let out = String::from_utf8_lossy(&o.stdout).into_owned();
            if out.trim().is_empty() {
                format!(
                    "Telemetry unavailable: {} returned empty output",
                    core.display()
                )
            } else {
                out
            }
        }
        Ok(o) => {
            let code = o
                .status
                .code()
                .map_or_else(|| "signal".to_string(), |c| c.to_string());
            let detail = bounded_text(&String::from_utf8_lossy(&o.stderr), 240);
            if detail.is_empty() {
                format!("Telemetry unavailable (orchestra-core exit {code})")
            } else {
                format!("Telemetry unavailable (orchestra-core exit {code}): {detail}")
            }
        }
        Err(e) => format!("Telemetry unavailable: {e} (looked for {})", core.display()),
    }
}

fn core_candidates(root: &std::path::Path) -> Vec<PathBuf> {
    let name = if cfg!(windows) {
        "orchestra-core.exe"
    } else {
        "orchestra-core"
    };
    let mut candidates = Vec::new();
    if let Ok(p) = std::env::var("ORCHESTRA_CORE_BIN") {
        if !p.trim().is_empty() {
            candidates.push(PathBuf::from(p));
        }
    }
    candidates.push(root.join("rust-target/release").join(name));
    candidates.push(root.join("rust-core/target/release").join(name));
    candidates.push(root.join("target/release").join(name));
    candidates.push(root.join("bin").join(name));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(name));
        }
    }
    candidates
}

fn core_path(root: &std::path::Path) -> PathBuf {
    let candidates = core_candidates(root);
    if let Some(found) = candidates.iter().find(|p| p.is_file()) {
        return found.clone();
    }
    root.join("rust-core/target/release")
        .join(if cfg!(windows) {
            "orchestra-core.exe"
        } else {
            "orchestra-core"
        })
}

type WfNode = (String, String, String, egui::Vec2);
type WfSnapshot = (Vec<WfNode>, Vec<(usize, usize)>, Option<usize>);

struct App {
    root: PathBuf,
    repo: String,
    task: String,
    profile: String,
    effort_profile: String,
    reasoning_budget: u32,
    use_adaptive_controller: bool,
    tab: ControlTab,
    theme: ThemeMode,
    theme_applied: bool,
    // Telemetry background channel
    rx: mpsc::Receiver<String>,
    telemetry: String,
    history: TelemetryHistory,
    // Async command execution channel
    async_tx: mpsc::Sender<AsyncJobResult>,
    async_rx: mpsc::Receiver<AsyncJobResult>,
    async_cancel: Option<Arc<AtomicBool>>,
    async_busy: bool,
    async_label: String,
    next_job_id: u64,
    pending_chat_prompt: Option<(u64, String, String)>,
    // Chat & Observatory state
    chat_history: Vec<ChatEntry>,
    chat_store_path: PathBuf,
    chats_dir: PathBuf,
    active_conversation: String,
    conversation_name_input: String,
    conversations: Vec<String>,
    chat_search_query: String,
    chat_sidebar_open: bool,
    chat_backend_mode: String,
    ollama_url: String,
    ollama_model: String,
    chat_use_opencode: bool,
    chat_wait_ms: u64,
    usage: UsageTracker,
    observatory: Vec<ObservatoryEvent>,
    next_event_seq: u64,
    // Agents workspace state (max 2 concurrent)
    agents: Vec<AgentRecord>,
    next_agent_id: u64,
    new_agent_name: String,
    new_agent_task: String,
    // User-controlled terminal state (explicitly not a sandbox)
    terminal_cwd: String,
    terminal_cmd: String,
    terminal_output: String,
    // Remote Compute (Colab MCP) state
    mcp_command: String,
    mcp_args_raw: String,
    mcp_connect_tool: String,
    mcp_create_tool: String,
    mcp_exec_tool: String,
    mcp_code: String,
    mcp_output: String,
    // Git Workspace state (read-only inspection)
    git_output: String,
    git_file_path: String,
    git_commit_msg: String,
    git_commit_approved: bool,
    git_new_branch: String,
    // Shield Center state
    shield_policy_path: String,
    shield_audit_path: String,
    shield_action: String,
    shield_resource: String,
    shield_output: String,
    strict_sandbox_mode: bool,
    // Computer Use & Isolation state (honest boundary — no fake screenshots)
    computer_use_output: String,
    storage_output: String,
    storage_guard_op: String,
    storage_guard_path: String,
    automation_output: String,
    auto_wf_id: String,
    auto_wf_backend: String,
    auto_wf_payload: String,
    auto_wf_approved: bool,
    auto_show_scheduler: bool,
    // Live SSE streaming channel (NDJSON lines from `adapters opencode stream`)
    stream_tx: mpsc::Sender<StreamEvent>,
    stream_rx: mpsc::Receiver<StreamEvent>,
    stream_cancel: Option<Arc<AtomicBool>>,
    stream_active: bool,
    stream_buffer: String,
    // OpenCode Panel state
    opencode_url: String,
    opencode_provider: String,
    opencode_model: String,
    opencode_session_id: String,
    opencode_prompt: String,
    opencode_output: String,
    // VEX Workspace state
    vex_db_path: String,
    vex_query_task: String,
    vex_target_id: String,
    vex_quarantine_reason: String,
    vex_expire_secs: String,
    vex_output: String,
    // Shared advisory & legacy job runner
    advisory: String,
    child: Option<Child>,
    status: String,
    log_tail: String,
    log_dirty: bool,
    // Command palette (Ctrl+K) & interactive workflow canvas
    nav_collapsed: bool,
    cmd_palette_open: bool,
    cmd_palette_query: String,
    atlas_graph: graph_view::InteractiveGraphState,
    charts_paused: bool,
    wf_nodes: Vec<WfNode>,
    wf_edges: Vec<(usize, usize)>,
    wf_undo: Vec<WfSnapshot>,
    wf_redo: Vec<WfSnapshot>,
    wf_selected: Option<usize>,
    wf_connecting_from: Option<usize>,
    wf_pan: egui::Vec2,
    wf_zoom: f32,
    wf_payload: String,
    // AIE model-fit calculator state
    aie_target: String,
    aie_params_b: String,
    aie_quant: String,
}

impl App {
    fn new(root: PathBuf, rx: mpsc::Receiver<String>) -> Self {
        let (async_tx, async_rx) = mpsc::channel();
        let (stream_tx, stream_rx) = mpsc::channel();
        let policy_default = root
            .join("config/shield-policy.example.json")
            .to_string_lossy()
            .into_owned();
        let audit_default = root
            .join("data/shield-audit.jsonl")
            .to_string_lossy()
            .into_owned();
        let vex_default = root.join("data/vex.sqlite").to_string_lossy().into_owned();
        let repo_default = root.to_string_lossy().into_owned();
        let chats_dir = state::configured_chats_dir(&root);
        let conversations = state::list_conversation_names(&chats_dir);
        let active_conversation = "default".to_string();
        let chat_store_path = state::conversation_file_path(&chats_dir, &active_conversation);
        let (loaded_chat, skipped_lines) = load_chat_history_jsonl(&chat_store_path);
        let mut usage = UsageTracker::default();
        for e in &loaded_chat {
            usage.record(e);
        }
        let next_job_id = loaded_chat.iter().map(|e| e.id).max().unwrap_or(0) + 1;
        let mut observatory = Vec::new();
        let mut next_event_seq = 1u64;
        if skipped_lines > 0 {
            observatory.push(ObservatoryEvent {
                seq: next_event_seq,
                stage: "Persistence Warning".into(),
                detail: format!(
                    "Skipped {skipped_lines} malformed line(s) while restoring {}",
                    chat_store_path.display()
                ),
                is_error: true,
            });
            next_event_seq += 1;
        }
        Self {
            root,
            repo: repo_default.clone(),
            task: String::new(),
            profile: "balanced".into(),
            effort_profile: "balanced".into(),
            reasoning_budget: 512,
            use_adaptive_controller: true,
            tab: ControlTab::Chat,
            theme: ThemeMode::Dark,
            theme_applied: false,
            rx,
            telemetry: "Collecting telemetry...".into(),
            history: TelemetryHistory::default(),
            async_tx,
            async_rx,
            async_cancel: None,
            async_busy: false,
            async_label: String::new(),
            next_job_id,
            pending_chat_prompt: None,
            chat_history: loaded_chat,
            chat_store_path,
            chats_dir,
            active_conversation,
            conversation_name_input: String::new(),
            conversations,
            chat_search_query: String::new(),
            chat_sidebar_open: true,
            chat_backend_mode: if std::env::var_os("ORCHESTRA_OLLAMA_URL").is_some() {
                "ollama".into()
            } else {
                "auto".into()
            },
            ollama_url: std::env::var("ORCHESTRA_OLLAMA_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:11434".into()),
            ollama_model: std::env::var("ORCHESTRA_OLLAMA_MODEL")
                .unwrap_or_else(|_| "qwen2.5:0.5b".into()),
            chat_use_opencode: false,
            chat_wait_ms: 15_000,
            usage,
            observatory,
            next_event_seq,
            agents: Vec::new(),
            next_agent_id: 1,
            new_agent_name: String::new(),
            new_agent_task: String::new(),
            terminal_cwd: repo_default,
            terminal_cmd: String::new(),
            terminal_output: String::new(),
            mcp_command: String::new(),
            mcp_args_raw:
                "--from git+https://github.com/googlecolab/colab-mcp@b9ab3899e0f1fa493390b1fd6d54aa2e464ecdf1 colab-mcp"
                    .into(),
            mcp_connect_tool: "open_colab_browser_connection".into(),
            mcp_create_tool: "add_code_cell".into(),
            mcp_exec_tool: "run_code_cell".into(),
            mcp_code: "import platform; print('Colab CPU:', platform.platform())".into(),
            mcp_output: String::new(),
            git_output: String::new(),
            git_file_path: String::new(),
            git_commit_msg: String::new(),
            git_commit_approved: false,
            git_new_branch: String::new(),
            computer_use_output: String::new(),
            storage_output: String::new(),
            storage_guard_op: "data_write".into(),
            storage_guard_path: String::new(),
            automation_output: String::new(),
            auto_wf_id: "nightly-storage".into(),
            auto_wf_backend: "deterministic".into(),
            auto_wf_payload: "storage status".into(),
            auto_wf_approved: false,
            auto_show_scheduler: false,
            stream_tx,
            stream_rx,
            stream_cancel: None,
            stream_active: false,
            stream_buffer: String::new(),
            shield_policy_path: policy_default,
            shield_audit_path: audit_default,
            shield_action: "net.request".into(),
            shield_resource: "http://127.0.0.1:4099".into(),
            shield_output: String::new(),
            strict_sandbox_mode: false,
            opencode_url: "http://127.0.0.1:4099".into(),
            opencode_provider: String::new(),
            opencode_model: String::new(),
            opencode_session_id: String::new(),
            opencode_prompt: String::new(),
            opencode_output: String::new(),
            vex_db_path: vex_default,
            vex_query_task: String::new(),
            vex_target_id: String::new(),
            vex_quarantine_reason: String::new(),
            vex_expire_secs: "86400".into(),
            vex_output: String::new(),
            advisory: String::new(),
            child: None,
            status: "Ready".into(),
            log_tail: String::new(),
            log_dirty: true,
            nav_collapsed: false,
            cmd_palette_open: false,
            cmd_palette_query: String::new(),
            atlas_graph: graph_view::InteractiveGraphState::default(),
            charts_paused: false,
            wf_nodes: vec![
                (
                    "n1-trigger".into(),
                    "Manual Trigger".into(),
                    "trigger · text".into(),
                    egui::vec2(30.0, 70.0),
                ),
                (
                    "n2-upper".into(),
                    "Uppercase Transform".into(),
                    "logic · text→text".into(),
                    egui::vec2(235.0, 70.0),
                ),
                (
                    "n3-count".into(),
                    "Char Count".into(),
                    "logic · text→any".into(),
                    egui::vec2(440.0, 70.0),
                ),
                (
                    "n4-save".into(),
                    "Result Preview".into(),
                    "output · any".into(),
                    egui::vec2(645.0, 70.0),
                ),
            ],
            wf_edges: vec![(0, 1), (1, 2), (2, 3)],
            wf_undo: Vec::new(),
            wf_redo: Vec::new(),
            wf_selected: Some(0),
            wf_connecting_from: None,
            wf_pan: egui::Vec2::ZERO,
            wf_zoom: 1.0,
            wf_payload: "AI Orchestra 2.1".into(),
            aie_target: "rtx-5080-laptop-64g".into(),
            aie_params_b: "27".into(),
            aie_quant: "iq3_s".into(),
        }
    }

    fn push_event(&mut self, stage: impl Into<String>, detail: impl Into<String>, is_error: bool) {
        let ev = ObservatoryEvent {
            seq: self.next_event_seq,
            stage: stage.into(),
            detail: detail.into(),
            is_error,
        };
        self.next_event_seq += 1;
        if self.observatory.len() >= MAX_OBSERVATORY_EVENTS {
            self.observatory.remove(0);
        }
        self.observatory.push(ev);
    }

    fn run_core_async(&mut self, kind: AsyncJobKind, label: &str, args: Vec<String>) {
        if self.async_busy {
            self.push_event(
                "Busy",
                format!(
                    "Ignored '{label}' while '{}' is still running.",
                    self.async_label
                ),
                true,
            );
            return;
        }
        let core = core_path(&self.root);
        if !core.is_file() {
            let msg = missing_core_message(&core);
            self.assign_output(&kind, msg.clone());
            self.push_event("Missing Binary", msg, true);
            return;
        }
        let id = self.next_job_id;
        self.next_job_id += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.async_cancel = Some(Arc::clone(&cancel));
        self.async_busy = true;
        self.async_label = label.to_string();
        self.status = format!("Running: {label}");
        self.push_event("Task Submitted", format!("#{id} {label}"), false);
        spawn_async_command(
            id,
            kind,
            label.to_string(),
            core,
            args,
            self.root.clone(),
            Duration::from_secs(60),
            cancel,
            self.async_tx.clone(),
        );
    }

    fn run_core_stdin_async(
        &mut self,
        kind: AsyncJobKind,
        label: &str,
        args: Vec<String>,
        stdin_payload: String,
    ) {
        if self.async_busy {
            self.push_event(
                "Busy",
                format!(
                    "Ignored '{label}' while '{}' is still running.",
                    self.async_label
                ),
                true,
            );
            return;
        }
        let core = core_path(&self.root);
        if !core.is_file() {
            let msg = missing_core_message(&core);
            self.assign_output(&kind, msg.clone());
            self.push_event("Missing Binary", msg, true);
            return;
        }
        let id = self.next_job_id;
        self.next_job_id += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.async_cancel = Some(Arc::clone(&cancel));
        self.async_busy = true;
        self.async_label = label.to_string();
        self.status = format!("Running: {label}");
        self.push_event("Task Submitted", format!("#{id} {label}"), false);
        let tx = self.async_tx.clone();
        let cwd = self.root.clone();
        let label_owned = label.to_string();
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            use std::time::Instant;
            let started = Instant::now();
            if stdin_payload.len() > 2 * 1024 * 1024 {
                let _ = tx.send(AsyncJobResult {
                    id,
                    kind,
                    label: label_owned,
                    ok: false,
                    exit_code: Some(2),
                    stdout: String::new(),
                    stderr: "workflow payload exceeds 2 MiB safety limit".into(),
                    duration_ms: started.elapsed().as_millis() as u64,
                    timed_out: false,
                    cancelled: false,
                });
                return;
            }
            let mut cmd = Command::new(&core);
            cmd.args(&args)
                .current_dir(&cwd)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(AsyncJobResult {
                        id,
                        kind,
                        label: label_owned,
                        ok: false,
                        exit_code: None,
                        stdout: String::new(),
                        stderr: format!("spawn failed: {e}"),
                        duration_ms: started.elapsed().as_millis() as u64,
                        timed_out: false,
                        cancelled: false,
                    });
                    return;
                }
            };
            if let Some(mut si) = child.stdin.take() {
                let _ = si.write_all(stdin_payload.as_bytes());
            }
            // Drain stdout and stderr concurrently past the 64 KiB cap to avoid
            // pipe-full deadlocks or premature SIGPIPE.
            fn drain_bounded(mut r: impl Read, cap: usize) -> (String, bool) {
                let mut kept = Vec::new();
                let mut buf = [0u8; 4096];
                let mut truncated = false;
                loop {
                    match r.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            let rem = cap.saturating_sub(kept.len());
                            if rem > 0 {
                                let take = rem.min(n);
                                kept.extend_from_slice(&buf[..take]);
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
                (String::from_utf8_lossy(&kept).into_owned(), truncated)
            }
            let stdout_handle = child
                .stdout
                .take()
                .map(|s| std::thread::spawn(move || drain_bounded(s, 65536)));
            let stderr_handle = child
                .stderr
                .take()
                .map(|s| std::thread::spawn(move || drain_bounded(s, 65536)));
            let mut cancelled = false;
            let mut timed_out = false;
            let deadline = started + Duration::from_secs(30);
            let exit_code = loop {
                if cancel.load(Ordering::SeqCst) {
                    cancelled = true;
                    let _ = child.kill();
                    break child.wait().ok().and_then(|s| s.code());
                }
                match child.try_wait() {
                    Ok(Some(st)) => break st.code(),
                    Ok(None) if Instant::now() >= deadline => {
                        timed_out = true;
                        let _ = child.kill();
                        break child.wait().ok().and_then(|s| s.code());
                    }
                    Ok(None) => std::thread::sleep(Duration::from_millis(25)),
                    Err(_) => break None,
                }
            };
            let (stdout, out_trunc) = stdout_handle
                .and_then(|h| h.join().ok())
                .unwrap_or_default();
            let (mut stderr, err_trunc) = stderr_handle
                .and_then(|h| h.join().ok())
                .unwrap_or_default();
            if out_trunc || err_trunc {
                stderr.push_str("\n[note: output exceeded 64 KiB display cap; excess drained]");
            }
            let _ = tx.send(AsyncJobResult {
                id,
                kind,
                label: label_owned,
                ok: exit_code == Some(0) && !timed_out && !cancelled,
                exit_code,
                stdout,
                stderr,
                duration_ms: started.elapsed().as_millis() as u64,
                timed_out,
                cancelled,
            });
        });
    }

    fn cancel_async(&mut self) {
        if let Some(flag) = &self.async_cancel {
            flag.store(true, Ordering::Relaxed);
            self.status = "Cancelling local wait/process...".into();
        }
    }

    fn run_git_async(&mut self, label: &str, args: Vec<String>) {
        if self.async_busy {
            self.push_event(
                "Busy",
                format!(
                    "Ignored '{label}' while '{}' is still running.",
                    self.async_label
                ),
                true,
            );
            return;
        }
        let cwd = if !self.repo.trim().is_empty() && PathBuf::from(&self.repo).is_dir() {
            PathBuf::from(&self.repo)
        } else {
            self.root.clone()
        };
        let id = self.next_job_id;
        self.next_job_id += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.async_cancel = Some(Arc::clone(&cancel));
        self.async_busy = true;
        self.async_label = label.to_string();
        self.status = format!("Running: {label}");
        self.push_event("Git Inspection", format!("#{id} {label}"), false);
        spawn_async_command(
            id,
            AsyncJobKind::Git,
            label.to_string(),
            PathBuf::from("git"),
            args,
            cwd,
            Duration::from_secs(20),
            cancel,
            self.async_tx.clone(),
        );
    }

    fn active_agent_count(&self) -> usize {
        self.agents
            .iter()
            .filter(|a| !a.archived && a.status == "running")
            .count()
    }

    fn run_terminal_cmd(&mut self) {
        let cmd_text = self.terminal_cmd.trim().to_string();
        if cmd_text.is_empty() || self.async_busy {
            return;
        }
        let cwd =
            if !self.terminal_cwd.trim().is_empty() && PathBuf::from(&self.terminal_cwd).is_dir() {
                PathBuf::from(&self.terminal_cwd)
            } else {
                self.root.clone()
            };
        let (prog, args) = if cfg!(windows) {
            (
                PathBuf::from("cmd.exe"),
                vec!["/C".to_string(), cmd_text.clone()],
            )
        } else {
            (
                PathBuf::from("/bin/sh"),
                vec!["-c".to_string(), cmd_text.clone()],
            )
        };
        let id = self.next_job_id;
        self.next_job_id += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.async_cancel = Some(Arc::clone(&cancel));
        self.async_busy = true;
        self.async_label = "terminal".into();
        self.status = format!("Terminal running: {}", bounded_text(&cmd_text, 32));
        self.push_event("Terminal Command", format!("#{id} {cmd_text}"), false);
        spawn_async_command(
            id,
            AsyncJobKind::Terminal,
            cmd_text,
            prog,
            args,
            cwd,
            Duration::from_secs(60),
            cancel,
            self.async_tx.clone(),
        );
    }

    fn start_agent(&mut self, agent_id: u64) {
        if self.active_agent_count() >= MAX_CONCURRENT_AGENTS {
            self.push_event(
                "Concurrency Limit",
                format!("Cannot start agent #{agent_id}: max {MAX_CONCURRENT_AGENTS} concurrent agents reached."),
                true,
            );
            self.status = format!("Max {MAX_CONCURRENT_AGENTS} concurrent agents active");
            return;
        }
        if !self.usage.try_reserve() {
            let cap = self.usage.budget_max_requests.unwrap_or(0);
            self.push_event(
                "Budget Exhausted",
                format!("Agent #{agent_id} blocked: shared session budget cap ({cap}) reached."),
                true,
            );
            self.status = format!("Budget exhausted ({cap} requests)");
            return;
        }
        let core = core_path(&self.root);
        if !core.is_file() {
            let msg = missing_core_message(&core);
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == agent_id) {
                a.status = "error".into();
                a.output = msg;
            }
            return;
        }
        let Some(agent) = self.agents.iter_mut().find(|a| a.id == agent_id) else {
            return;
        };
        let task = agent.task.clone();
        let workspace = agent.workspace.clone();
        let provider = agent.provider.clone();
        let model = agent.model.clone();
        let name = agent.name.clone();
        agent.status = "running".into();
        agent.output.clear();

        let policy_path = PathBuf::from(&self.shield_policy_path);
        let audit_path = PathBuf::from(&self.shield_audit_path);
        let args = build_governor_run_args(
            &task,
            &self.profile,
            self.chat_use_opencode,
            &self.opencode_url,
            &provider,
            &model,
            self.chat_wait_ms,
            &policy_path,
            &audit_path,
        );
        let id = self.next_job_id;
        self.next_job_id += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.push_event("Agent Started", format!("#{agent_id} ({name})"), false);
        let cwd = if !workspace.trim().is_empty() && PathBuf::from(&workspace).is_dir() {
            PathBuf::from(workspace)
        } else {
            self.root.clone()
        };
        spawn_async_command(
            id,
            AsyncJobKind::AgentRun(agent_id),
            format!("agent:{name}"),
            core,
            args,
            cwd,
            Duration::from_secs(60),
            cancel,
            self.async_tx.clone(),
        );
    }

    fn start_sse_stream(&mut self) {
        if self.stream_active || self.opencode_session_id.trim().is_empty() {
            return;
        }
        let core = core_path(&self.root);
        if !core.is_file() {
            self.opencode_output = missing_core_message(&core);
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.stream_cancel = Some(Arc::clone(&cancel));
        self.stream_active = true;
        self.stream_buffer.clear();
        self.status = "Streaming SSE...".into();
        let args = vec![
            "adapters".into(),
            "opencode".into(),
            "stream".into(),
            "--url".into(),
            self.opencode_url.clone(),
            "--session".into(),
            self.opencode_session_id.trim().into(),
            "--wait-ms".into(),
            self.chat_wait_ms.to_string(),
        ];
        self.push_event(
            "SSE Stream Started",
            format!("session={}", self.opencode_session_id.trim()),
            false,
        );
        spawn_streaming_command(
            core,
            args,
            self.root.clone(),
            Duration::from_secs(60),
            cancel,
            self.stream_tx.clone(),
        );
    }

    fn stop_sse_stream(&mut self) {
        if let Some(flag) = &self.stream_cancel {
            flag.store(true, Ordering::Relaxed);
        }
    }

    fn assign_output(&mut self, kind: &AsyncJobKind, text: String) {
        match kind {
            AsyncJobKind::Advisory | AsyncJobKind::GovernorChat => self.advisory = text,
            AsyncJobKind::AgentRun(aid) => {
                if let Some(a) = self.agents.iter_mut().find(|a| a.id == *aid) {
                    a.output = text;
                }
            }
            AsyncJobKind::Terminal => self.terminal_output = text,
            AsyncJobKind::ComputerUse => self.computer_use_output = text,
            AsyncJobKind::Storage => self.storage_output = text,
            AsyncJobKind::Automation => self.automation_output = text,
            AsyncJobKind::Shield => self.shield_output = text,
            AsyncJobKind::OpenCode => self.opencode_output = text,
            AsyncJobKind::RemoteCompute => self.mcp_output = text,
            AsyncJobKind::Git => self.git_output = text,
            AsyncJobKind::Vex => self.vex_output = text,
        }
    }

    fn handle_async_result(&mut self, res: AsyncJobResult) {
        self.async_busy = false;
        self.async_cancel = None;
        self.async_label.clear();

        if res.kind == AsyncJobKind::GovernorChat {
            if let Some((pid, prompt, profile)) = self.pending_chat_prompt.take() {
                if pid == res.id {
                    let (entry, evs) = parse_governor_result(
                        res.id,
                        &prompt,
                        &profile,
                        &res.stdout,
                        &res.stderr,
                        res.duration_ms,
                        res.cancelled,
                        res.timed_out,
                    );
                    self.status = format!("Chat #{}: {}", entry.id, entry.status);
                    for (stage, detail, is_err) in evs {
                        self.push_event(stage, detail, is_err);
                    }
                    self.usage.release();
                    self.usage.record(&entry);
                    self.chat_history.push(entry);
                    if let Err(e) =
                        save_chat_history_jsonl(&self.chat_store_path, &self.chat_history)
                    {
                        self.push_event("Persistence Error", e, true);
                    }
                    self.advisory = format_advisory_output(if res.stdout.trim().is_empty() {
                        &res.stderr
                    } else {
                        &res.stdout
                    });
                    return;
                }
            }
        }

        let display = if res.cancelled {
            format!(
                "[Cancelled locally after {} ms] Local subprocess terminated. Remote OpenCode sessions require explicit Interrupt Session.",
                res.duration_ms
            )
        } else if res.timed_out {
            format!(
                "[Timed out after {} ms] Local subprocess terminated.",
                res.duration_ms
            )
        } else if res.ok {
            format_advisory_output(&res.stdout)
        } else {
            let code = res
                .exit_code
                .map_or_else(|| "signal".to_string(), |c| c.to_string());
            let detail = if res.stderr.trim().is_empty() {
                &res.stdout
            } else {
                &res.stderr
            };
            format!(
                "Command failed (exit {code}, {} ms):\n{}",
                res.duration_ms,
                bounded_text(detail, 1200)
            )
        };

        if let AsyncJobKind::AgentRun(aid) = res.kind {
            self.usage.release();
            let ev_detail = if let Some(a) = self.agents.iter_mut().find(|a| a.id == aid) {
                a.status = if res.cancelled {
                    "cancelled".into()
                } else if res.timed_out {
                    "timed_out".into()
                } else if res.ok {
                    "completed".into()
                } else {
                    "failed".into()
                };
                a.output = display;
                Some(format!(
                    "#{} ({}) status={} ({} ms)",
                    a.id, a.name, a.status, res.duration_ms
                ))
            } else {
                None
            };
            if let Some(detail) = ev_detail {
                self.push_event("Agent Finished", detail, !res.ok);
            }
            return;
        }
        if res.kind == AsyncJobKind::OpenCode && res.label == "opencode prompt" {
            self.usage.release();
        }
        self.status = if res.cancelled {
            "Cancelled locally".into()
        } else if res.timed_out {
            "Timed out".into()
        } else if res.ok {
            format!("Done: {} ({} ms)", res.label, res.duration_ms)
        } else {
            format!("Error: {}", res.label)
        };
        self.push_event(
            if res.ok { "Response Received" } else { "Error" },
            format!("{} ({} ms, ok={})", res.label, res.duration_ms, res.ok),
            !res.ok,
        );
        self.assign_output(&res.kind, display);
    }

    fn run_advisory_cmd(&mut self, label: &str, args: Vec<String>) {
        self.run_core_async(AsyncJobKind::Advisory, label, args);
    }

    fn submit_chat(&mut self) {
        let prompt = self.task.trim().to_string();
        if prompt.is_empty() || self.async_busy {
            return;
        }
        if !self.usage.try_reserve() {
            let cap = self.usage.budget_max_requests.unwrap_or(0);
            self.push_event(
                "Budget Exhausted",
                format!("Request blocked: shared session budget cap ({cap}) reached."),
                true,
            );
            self.status = format!("Budget exhausted ({cap} requests)");
            return;
        }
        let policy_path = PathBuf::from(&self.shield_policy_path);
        let audit_path = PathBuf::from(&self.shield_audit_path);
        let id = self.next_job_id;
        let use_ollama = self.chat_backend_mode == "ollama";
        let (mode_label, args) = if use_ollama {
            let mut a = vec![
                "ollama-chat".to_string(),
                self.ollama_model.trim().to_string(),
                prompt.clone(),
                "--url".to_string(),
                self.ollama_url.trim().to_string(),
                "--num-ctx".to_string(),
                "2048".to_string(),
                "--num-predict".to_string(),
                "128".to_string(),
            ];
            if policy_path.exists() {
                a.push("--policy".into());
                a.push(policy_path.to_string_lossy().into_owned());
            }
            a.push("--audit".into());
            a.push(audit_path.to_string_lossy().into_owned());
            ("ollama-chat (local Shield-gated)", a)
        } else {
            let use_oc = self.chat_backend_mode == "opencode" || self.chat_use_opencode;
            let a = build_governor_run_args(
                &prompt,
                &self.profile,
                use_oc,
                &self.opencode_url,
                &self.opencode_provider,
                &self.opencode_model,
                self.chat_wait_ms,
                &policy_path,
                &audit_path,
            );
            let lbl = if use_oc {
                "governor-run (opt-in OpenCode)"
            } else {
                "governor-run (deterministic / fail-closed)"
            };
            (lbl, a)
        };
        self.pending_chat_prompt = Some((id, prompt, self.profile.clone()));
        self.run_core_async(AsyncJobKind::GovernorChat, mode_label, args);
    }

    fn launch(&mut self, args: Vec<String>) {
        self.launch_program(PathBuf::from(python()), args);
    }

    fn launch_program(&mut self, program: PathBuf, args: Vec<String>) {
        if self.child.is_some() {
            return;
        }
        let log = self.root.join("desktop-run.log");
        let result = (|| -> std::io::Result<Child> {
            let file = std::fs::File::create(&log)?;
            Command::new(program)
                .args(args)
                .current_dir(&self.root)
                .stdout(Stdio::from(file.try_clone()?))
                .stderr(Stdio::from(file))
                .spawn()
        })();
        match result {
            Ok(c) => {
                self.child = Some(c);
                self.log_dirty = true;
                self.status = "Running background job; see Diagnostics log".into();
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    fn stop_child(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
            self.log_dirty = true;
            self.status = "Background job stopped by user".into();
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some(flag) = &self.async_cancel {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let p = self.theme.palette();
        if !self.theme_applied {
            apply_material3_theme(ctx, p, self.theme == ThemeMode::Dark);
            self.theme_applied = true;
        }
        // Global Ctrl+K command palette shortcut (consumed so focused editors do not swallow it).
        let toggle_palette = ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)
                || i.consume_key(egui::Modifiers::CTRL, egui::Key::K)
        });
        if toggle_palette {
            self.cmd_palette_open = !self.cmd_palette_open;
            self.cmd_palette_query.clear();
        }
        if self.cmd_palette_open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.cmd_palette_open = false;
            self.cmd_palette_query.clear();
        }
        if self.cmd_palette_open {
            let mut open = self.cmd_palette_open;
            let search_id = egui::Id::new("cmd_palette_search");
            let enter_pressed = ctx.input(|i| i.key_pressed(egui::Key::Enter));
            egui::Window::new("Command Palette (Ctrl+K)")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 64.0))
                .fixed_size(egui::vec2(460.0, 340.0))
                .show(ctx, |ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.cmd_palette_query)
                            .id(search_id)
                            .hint_text("Search workspaces or actions…")
                            .desired_width(f32::INFINITY),
                    );
                    if !resp.has_focus() {
                        resp.request_focus();
                    }
                    ui.separator();
                    let q = self.cmd_palette_query.trim().to_ascii_lowercase();
                    let mut chosen: Option<&str> = None;
                    let mut first_match: Option<&str> = None;
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let row_w = (ui.available_width() - 4.0).max(120.0);
                            for (label, id) in [
                                ("Go to Home", "tab:home"),
                                ("Go to Chat", "tab:chat"),
                                ("Go to Agents", "tab:agents"),
                                ("Go to Automation & Workflow Studio", "tab:auto"),
                                ("Go to Observatory", "tab:obs"),
                                ("Go to Shield Center", "tab:shield"),
                                ("Go to Compute & AIE", "tab:compute"),
                                ("Go to VEX Experience", "tab:vex"),
                                ("Go to Git Workspace", "tab:git"),
                                ("Go to Terminal", "tab:term"),
                                ("Go to Storage & Fabric", "tab:storage"),
                                ("Go to Settings", "tab:settings"),
                                (
                                    "Action: Run Deterministic Workflow Demo (0 tokens)",
                                    "act:wf-demo",
                                ),
                                ("Action: Inspect AIE Backends", "act:aie-backends"),
                                ("Action: Toggle Dark / Light Theme", "act:theme"),
                                ("Action: Emergency Stop Active Job", "act:stop"),
                            ] {
                                if q.is_empty() || label.to_ascii_lowercase().contains(&q) {
                                    if first_match.is_none() {
                                        first_match = Some(id);
                                    }
                                    if ui
                                        .add_sized(
                                            [row_w, 24.0],
                                            egui::Button::new(label)
                                                .fill(Color32::TRANSPARENT)
                                                .frame(false),
                                        )
                                        .clicked()
                                    {
                                        chosen = Some(id);
                                    }
                                }
                            }
                        });
                    if chosen.is_none() && enter_pressed {
                        chosen = first_match;
                    }
                    if let Some(id) = chosen {
                        self.cmd_palette_open = false;
                        match id {
                            "tab:home" => self.tab = ControlTab::Home,
                            "tab:chat" => self.tab = ControlTab::Chat,
                            "tab:agents" => self.tab = ControlTab::Agents,
                            "tab:auto" => self.tab = ControlTab::Automation,
                            "tab:obs" => self.tab = ControlTab::Observatory,
                            "tab:shield" => self.tab = ControlTab::Shield,
                            "tab:compute" => self.tab = ControlTab::Compute,
                            "tab:vex" => self.tab = ControlTab::Vex,
                            "tab:git" => self.tab = ControlTab::Git,
                            "tab:term" => self.tab = ControlTab::Terminal,
                            "tab:storage" => self.tab = ControlTab::Storage,
                            "tab:settings" => self.tab = ControlTab::Settings,
                            "act:wf-demo" => {
                                self.tab = ControlTab::Automation;
                                self.run_core_async(
                                    AsyncJobKind::Automation,
                                    "workflow-run-demo",
                                    vec!["workflow-run-demo".into()],
                                );
                            }
                            "act:aie-backends" => {
                                self.tab = ControlTab::Compute;
                                self.run_core_async(
                                    AsyncJobKind::Advisory,
                                    "aie-backends",
                                    vec!["aie-backends".into()],
                                );
                            }
                            "act:theme" => {
                                self.theme = self.theme.toggle();
                                self.theme_applied = false;
                            }
                            "act:stop" => {
                                self.cancel_async();
                                self.stop_child();
                            }
                            _ => {}
                        }
                    }
                });
            if !open {
                self.cmd_palette_open = false;
            }
        }
        while let Ok(s) = self.rx.try_recv() {
            self.history.push_sample(&s);
            self.telemetry = s;
        }
        while let Ok(res) = self.async_rx.try_recv() {
            self.handle_async_result(res);
        }
        while let Ok(sev) = self.stream_rx.try_recv() {
            match sev {
                StreamEvent::Line(line) => {
                    if let Some(delta) = extract_json_string(&line, "text") {
                        self.stream_buffer.push_str(&delta);
                    } else if let Some(detail) = extract_json_string(&line, "detail") {
                        self.push_event("SSE Error", detail, true);
                    }
                    if self.stream_buffer.len() > 65_536 {
                        self.stream_buffer.truncate(65_536);
                    }
                }
                StreamEvent::Done {
                    cancelled,
                    timed_out,
                    exit_code,
                    duration_ms,
                } => {
                    self.stream_active = false;
                    self.stream_cancel = None;
                    self.push_event(
                        "SSE Stream Closed",
                        format!(
                            "cancelled={cancelled} timed_out={timed_out} exit={exit_code:?} ({duration_ms} ms)"
                        ),
                        cancelled || timed_out,
                    );
                    self.status = if cancelled {
                        "SSE stream stopped".into()
                    } else if timed_out {
                        "SSE stream timed out".into()
                    } else {
                        "SSE stream completed".into()
                    };
                }
            }
        }
        if let Some(c) = self.child.as_mut() {
            match c.try_wait() {
                Ok(Some(s)) => {
                    self.status = format!("Finished: {s}");
                    self.child = None;
                    self.log_dirty = true;
                }
                Err(e) => {
                    self.status = e.to_string();
                }
                _ => {}
            }
        }

        // Collapsible Graphite Navigation Rail
        let rail_w = if self.nav_collapsed { 68.0 } else { 214.0 };
        egui::SidePanel::left("m3_nav_rail")
            .exact_width(rail_w)
            .frame(
                egui::Frame::new()
                    .fill(p.surface_container)
                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                    .inner_margin(Margin::same(if self.nav_collapsed { 6 } else { 10 })),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if !self.nav_collapsed {
                        ui.label(
                            RichText::new("AI ORCHESTRA")
                                .size(15.5)
                                .strong()
                                .color(p.primary),
                        );
                    }
                    let toggle_lbl = if self.nav_collapsed { "»" } else { "«" };
                    if ui
                        .small_button(toggle_lbl)
                        .on_hover_text("Collapse / expand navigation")
                        .clicked()
                    {
                        self.nav_collapsed = !self.nav_collapsed;
                    }
                });
                let shortcut_hint = ui::theme::cmd_shortcut_label();
                if !self.nav_collapsed {
                    ui.label(
                        RichText::new(format!("v{} · Apache-2.0", env!("CARGO_PKG_VERSION")))
                            .size(11.0)
                            .color(p.on_surface_variant),
                    );
                    ui.add_space(6.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(shortcut_hint)
                                    .size(12.0)
                                    .color(p.on_surface_variant),
                            )
                            .fill(p.surface_container_high)
                            .stroke(Stroke::new(1.0_f32, p.outline_variant))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(ui.available_width(), 28.0)),
                        )
                        .clicked()
                    {
                        self.cmd_palette_open = true;
                        self.cmd_palette_query.clear();
                    }
                }
                ui.add_space(6.0);
                // 9-workspace product navigation rail (Linear / Raycast style; zero sidebar scroll).
                let primary_nav: [(&str, &str, ControlTab, &[ControlTab]); 9] = [
                    ("Home", "Hm", ControlTab::Home, &[ControlTab::Home]),
                    ("Chat", "Ch", ControlTab::Chat, &[ControlTab::Chat]),
                    ("Agents", "Ag", ControlTab::Agents, &[ControlTab::Agents]),
                    (
                        "Automation",
                        "Au",
                        ControlTab::Automation,
                        &[ControlTab::Automation],
                    ),
                    (
                        "Knowledge",
                        "Kn",
                        ControlTab::Observatory,
                        &[ControlTab::Observatory, ControlTab::Vex],
                    ),
                    (
                        "Compute",
                        "Cp",
                        ControlTab::Compute,
                        &[
                            ControlTab::Compute,
                            ControlTab::Kernel,
                            ControlTab::Storage,
                            ControlTab::RemoteCompute,
                        ],
                    ),
                    (
                        "Developer",
                        "Dv",
                        ControlTab::Git,
                        &[
                            ControlTab::Git,
                            ControlTab::Terminal,
                            ControlTab::OpenCode,
                            ControlTab::ComputerUse,
                        ],
                    ),
                    (
                        "Security",
                        "Sc",
                        ControlTab::Shield,
                        &[ControlTab::Shield, ControlTab::Diagnostics],
                    ),
                    (
                        "Settings",
                        "St",
                        ControlTab::Settings,
                        &[ControlTab::Settings],
                    ),
                ];
                for (name, abbr, default_tab, group) in primary_nav {
                    let selected = group.contains(&self.tab);
                    let fill = if selected {
                        p.primary_container
                    } else {
                        Color32::TRANSPARENT
                    };
                    let txt_col = if selected {
                        p.on_surface
                    } else {
                        p.on_surface_variant
                    };
                    let display = if self.nav_collapsed { abbr } else { name };
                    let btn = egui::Button::new(
                        RichText::new(display).size(13.0).strong().color(txt_col),
                    )
                    .fill(fill)
                    .stroke(if selected {
                        Stroke::new(1.0_f32, p.outline_variant)
                    } else {
                        Stroke::NONE
                    })
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(ui.available_width(), 32.0));
                    let resp = ui.add(btn).on_hover_text(name);
                    if selected {
                        let bar = egui::Rect::from_min_size(
                            egui::pos2(resp.rect.left() + 2.0, resp.rect.top() + 6.0),
                            Vec2::new(3.0, resp.rect.height() - 12.0),
                        );
                        ui.painter().rect_filled(bar, 2.0, p.primary);
                    }
                    if resp.clicked() {
                        self.tab = default_tab;
                    }
                }
                ui.add_space(6.0);
                let theme_lbl = if self.nav_collapsed {
                    if self.theme == ThemeMode::Dark {
                        "☀"
                    } else {
                        "☾"
                    }
                    .to_string()
                } else {
                    format!("Theme: {} (Toggle)", self.theme.label())
                };
                if ui.button(theme_lbl).clicked() {
                    self.theme = self.theme.toggle();
                    self.theme_applied = false;
                }
                if !self.nav_collapsed {
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(p.surface_container_high)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            let st_low = self.status.to_ascii_lowercase();
                            let badge_col = if self.async_busy || self.child.is_some() {
                                p.tertiary
                            } else if st_low.contains("blocked")
                                || st_low.contains("error")
                                || st_low.contains("fail")
                            {
                                p.warning
                            } else {
                                p.success
                            };
                            ui.horizontal(|ui| {
                                let (dot_rect, _) = ui
                                    .allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                                ui.painter()
                                    .circle_filled(dot_rect.center(), 4.0, badge_col);
                                ui.label(
                                    RichText::new(bounded_text(&self.status, 36))
                                        .size(11.5)
                                        .strong()
                                        .color(badge_col),
                                );
                            });
                            ui.label(
                                RichText::new("First Ideology:\nAgents are not models.")
                                    .size(10.5)
                                    .color(p.on_surface_variant),
                            );
                        });
                }
            });

        // Main Surface
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                // Unified sleek top bar: title left, compact live telemetry pill + stop right.
                ui.horizontal(|ui| {
                    ui.heading(
                        RichText::new(self.tab.label())
                            .size(19.0)
                            .strong()
                            .color(p.on_surface),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.async_busy && m3_danger_button(ui, p, "Stop Local Wait").clicked() {
                            self.cancel_async();
                        }
                        if self.child.is_some() && m3_danger_button(ui, p, "Stop Job").clicked() {
                            self.stop_child();
                        }
                        let ram_pct = format!("{:.1}%", self.history.latest() * 100.0);
                        let avail = self
                            .history
                            .avail_ram_mib
                            .map(|m| format!("{:.1} GiB", m as f64 / 1024.0))
                            .unwrap_or_else(|| "N/A".into());
                        let vram = self.history.vram_display();
                        let temp = self
                            .history
                            .temp_c
                            .map(|t| format!("{t} C"))
                            .unwrap_or_else(|| "N/A".into());
                        egui::Frame::new()
                            .fill(p.surface_container_high)
                            .stroke(Stroke::new(1.0_f32, p.outline_variant))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.with_layout(
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!("RAM {ram_pct}"))
                                                .size(11.5)
                                                .strong()
                                                .color(p.primary),
                                        );
                                        ui.label(
                                            RichText::new(format!("|  {avail} free"))
                                                .size(11.5)
                                                .color(p.success),
                                        );
                                        ui.label(
                                            RichText::new(format!("|  {vram}"))
                                                .size(11.5)
                                                .color(p.on_surface_variant),
                                        );
                                        ui.label(
                                            RichText::new(format!("|  GPU {temp}"))
                                                .size(11.5)
                                                .color(p.on_surface_variant),
                                        );
                                    },
                                );
                            });
                    });
                });
                ui.add_space(4.0);
                ui.separator();
                // Contextual sub-tab navigation strip for grouped product workspaces.
                let subtabs: &[(&str, ControlTab)] = match self.tab {
                    ControlTab::Observatory | ControlTab::Vex => &[
                        ("Atlas & Observatory", ControlTab::Observatory),
                        ("VEX Experience", ControlTab::Vex),
                    ],
                    ControlTab::Compute
                    | ControlTab::Kernel
                    | ControlTab::Storage
                    | ControlTab::RemoteCompute => &[
                        ("Models & AIE", ControlTab::Compute),
                        ("Kernel & Optimizer", ControlTab::Kernel),
                        ("Storage & Fabric", ControlTab::Storage),
                        ("Remote Compute", ControlTab::RemoteCompute),
                    ],
                    ControlTab::Git
                    | ControlTab::Terminal
                    | ControlTab::OpenCode
                    | ControlTab::ComputerUse => &[
                        ("Git Workspace", ControlTab::Git),
                        ("Terminal", ControlTab::Terminal),
                        ("OpenCode", ControlTab::OpenCode),
                        ("Computer Use", ControlTab::ComputerUse),
                    ],
                    ControlTab::Shield | ControlTab::Diagnostics => &[
                        ("Shield Center", ControlTab::Shield),
                        ("Diagnostics", ControlTab::Diagnostics),
                    ],
                    _ => &[],
                };
                if !subtabs.is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for &(lbl, target) in subtabs {
                            let active = self.tab == target;
                            let btn = egui::Button::new(
                                RichText::new(lbl).size(12.0).strong().color(if active {
                                    p.primary
                                } else {
                                    p.on_surface_variant
                                }),
                            )
                            .fill(if active {
                                p.primary_container
                            } else {
                                p.surface_container
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active { p.primary } else { p.outline_variant },
                            ))
                            .corner_radius(CornerRadius::same(8));
                            if ui.add(btn).clicked() {
                                self.tab = target;
                            }
                        }
                    });
                }
                ui.add_space(6.0);

                match self.tab {
                    ControlTab::Home => {
                        let ram_pct = format!("{:.1}%", self.history.latest() * 100.0);
                        let avail = self
                            .history
                            .avail_ram_mib
                            .map(|m| format!("{:.1} GiB", m as f64 / 1024.0))
                            .unwrap_or_else(|| "Unavailable".into());
                        let gpu = self
                            .history
                            .gpu_name
                            .as_deref()
                            .unwrap_or("No discrete GPU reported");
                        let snap = ui::home::HomeSnapshot {
                            conversations: &self.conversations,
                            active_conversation: &self.active_conversation,
                            wf_node_count: self.wf_nodes.len(),
                            wf_edge_count: self.wf_edges.len(),
                            active_jobs: usize::from(self.async_busy)
                                + usize::from(self.child.is_some()),
                            avail_ram_text: &avail,
                            ram_pct_text: &ram_pct,
                            gpu_text: gpu,
                            status: &self.status,
                            observatory: &self.observatory,
                        };
                        if let Some(target) = ui::home::render_home(ui, p, &snap) {
                            self.tab = target;
                        }
                    }
                    ControlTab::Chat => self.render_chat_tab(ui, p),
                    ControlTab::Agents => self.render_agents_tab(ui, p),
                    ControlTab::Terminal => self.render_terminal_tab(ui, p),
                    ControlTab::ComputerUse => self.render_computer_use_tab(ui, p),
                    ControlTab::Observatory => self.render_observatory_tab(ui, p),
                    ControlTab::Shield => self.render_shield_tab(ui, p),
                    ControlTab::OpenCode => self.render_opencode_tab(ui, p),
                    ControlTab::RemoteCompute => self.render_remote_compute_tab(ui, p),
                    ControlTab::Git => self.render_git_tab(ui, p),
                    ControlTab::Vex => self.render_vex_tab(ui, p),
                    ControlTab::Compute => self.render_compute_tab(ui, p),
                    ControlTab::Kernel => self.render_kernel_tab(ui, p),
                    ControlTab::Storage => self.render_storage_tab(ui, p),
                    ControlTab::Automation => self.render_automation_tab(ui, p),
                    ControlTab::Diagnostics => self.render_diagnostics_tab(ui, p),
                    ControlTab::Settings => {
                        let act =
                            ui::settings::render_settings(ui, p, self.theme, self.nav_collapsed);
                        if act.toggle_theme {
                            self.theme = self.theme.toggle();
                            self.theme_applied = false;
                        }
                        if act.toggle_nav {
                            self.nav_collapsed = !self.nav_collapsed;
                        }
                    }
                }
            });
        });

        let repaint_ms = if self.async_busy || self.child.is_some() {
            100
        } else {
            1500
        };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));
    }
}

impl App {
    fn render_chat_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        let total_w = ui.available_width();
        let show_sidebar = self.chat_sidebar_open && total_w >= 760.0;
        let sidebar_w = if show_sidebar { 216.0 } else { 0.0 };
        let main_w = (total_w - sidebar_w - if show_sidebar { 10.0 } else { 0.0 }).max(360.0);
        let avail_h = ui.available_height().max(420.0);

        let mut resend_prompt: Option<String> = None;
        let mut edit_prompt: Option<String> = None;
        let mut starter_prompt: Option<String> = None;
        let mut switch_to: Option<String> = None;

        ui.horizontal_top(|ui| {
            // Left searchable conversation sidebar (ChatGPT / Claude style).
            if show_sidebar {
                egui::Frame::new()
                    .fill(p.surface_container)
                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(sidebar_w - 22.0);
                        ui.set_min_height((avail_h - 14.0).max(380.0));
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Conversations")
                                        .size(12.5)
                                        .strong()
                                        .color(p.on_surface),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("+ New").clicked() {
                                            let next = if self
                                                .conversation_name_input
                                                .trim()
                                                .is_empty()
                                            {
                                                format!("chat-{}", self.conversations.len() + 1)
                                            } else {
                                                state::sanitize_conversation_id(
                                                    &self.conversation_name_input,
                                                )
                                            };
                                            self.conversation_name_input.clear();
                                            switch_to = Some(next);
                                        }
                                    },
                                );
                            });
                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.chat_search_query)
                                    .hint_text("Search history...")
                                    .desired_width(f32::INFINITY),
                            );
                            ui.add_space(6.0);
                            let q = self.chat_search_query.trim().to_ascii_lowercase();
                            egui::ScrollArea::vertical()
                                .id_salt("chat_conv_list")
                                .max_height((avail_h - 248.0).max(120.0))
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for name in &self.conversations {
                                        if !q.is_empty() && !name.to_ascii_lowercase().contains(&q)
                                        {
                                            continue;
                                        }
                                        let active = name == &self.active_conversation;
                                        let btn = egui::Button::new(
                                            RichText::new(name).size(12.0).color(if active {
                                                p.on_surface
                                            } else {
                                                p.on_surface_variant
                                            }),
                                        )
                                        .fill(if active {
                                            p.primary_container
                                        } else {
                                            Color32::TRANSPARENT
                                        })
                                        .stroke(if active {
                                            Stroke::new(1.0_f32, p.outline_variant)
                                        } else {
                                            Stroke::NONE
                                        })
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::new(ui.available_width(), 26.0));
                                        if ui.add(btn).clicked() {
                                            switch_to = Some(name.clone());
                                        }
                                    }
                                });
                            ui.separator();
                            ui.add(
                                egui::TextEdit::singleline(&mut self.conversation_name_input)
                                    .hint_text("rename active...")
                                    .desired_width(f32::INFINITY),
                            );
                            ui.horizontal(|ui| {
                                if ui.small_button("Rename").clicked()
                                    && self.active_conversation != "default"
                                {
                                    let new_name = state::sanitize_conversation_id(
                                        &self.conversation_name_input,
                                    );
                                    if new_name != "default" && new_name != self.active_conversation
                                    {
                                        let old_path = self.chat_store_path.clone();
                                        let new_path = state::conversation_file_path(
                                            &self.chats_dir,
                                            &new_name,
                                        );
                                        if !new_path.exists()
                                            && (std::fs::rename(&old_path, &new_path).is_ok()
                                                || save_chat_history_jsonl(
                                                    &new_path,
                                                    &self.chat_history,
                                                )
                                                .is_ok())
                                        {
                                            self.active_conversation = new_name;
                                            self.chat_store_path = new_path;
                                            self.conversations =
                                                state::list_conversation_names(&self.chats_dir);
                                            self.conversation_name_input.clear();
                                        }
                                    }
                                }
                                if ui.small_button("Delete").clicked() {
                                    let path = self.chat_store_path.clone();
                                    let _ = std::fs::remove_file(&path);
                                    let _ = std::fs::remove_file(path.with_extension("jsonl.bak"));
                                    self.chat_history.clear();
                                    self.usage = UsageTracker::default();
                                    if self.active_conversation != "default" {
                                        switch_to = Some("default".into());
                                    }
                                    self.conversations =
                                        state::list_conversation_names(&self.chats_dir);
                                }
                            });
                            ui.separator();
                            ui.label(
                                RichText::new(self.usage.summary())
                                    .size(10.5)
                                    .color(p.on_surface_variant),
                            );
                            ui.horizontal(|ui| {
                                if ui.small_button("Cap +5").clicked() {
                                    let cur = self
                                        .usage
                                        .budget_max_requests
                                        .unwrap_or(self.usage.total_requests);
                                    self.usage.budget_max_requests = Some(cur + 5);
                                }
                                if self.usage.budget_max_requests.is_some()
                                    && ui.small_button("Clear cap").clicked()
                                {
                                    self.usage.budget_max_requests = None;
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
            }

            // Right full-height conversational column + bottom-anchored composer.
            ui.vertical(|ui| {
                ui.set_width(main_w);
                let extra_cfg_h = if self.chat_backend_mode == "ollama"
                    || self.chat_backend_mode == "opencode"
                    || self.chat_use_opencode
                {
                    36.0
                } else {
                    0.0
                };
                let composer_reserve = 132.0 + extra_cfg_h;
                let feed_height = (avail_h - composer_reserve).max(200.0);

                egui::Frame::new()
                    .fill(p.surface)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .id_salt("chat_feed_scroll")
                            .max_height(feed_height)
                            .auto_shrink([false, false])
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                if self.chat_history.is_empty() {
                                    ui.add_space((feed_height * 0.24).max(28.0));
                                    ui.vertical_centered(|ui| {
                                        ui.label(
                                            RichText::new("AI Orchestra")
                                                .size(28.0)
                                                .strong()
                                                .color(p.on_surface),
                                        );
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(
                                                "Deterministic zero-LLM execution, local Ollama inference, and Shield-gated routing.",
                                            )
                                            .size(12.5)
                                            .color(p.on_surface_variant),
                                        );
                                        ui.add_space(16.0);
                                        ui.horizontal_wrapped(|ui| {
                                            for sample in [
                                                "Compute 42 * 13",
                                                "What is 15% of 240",
                                                "Convert 100 km to miles",
                                            ] {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new(sample)
                                                                .size(12.0)
                                                                .color(p.primary),
                                                        )
                                                        .fill(p.surface_container)
                                                        .stroke(Stroke::new(
                                                            1.0_f32,
                                                            p.outline_variant,
                                                        ))
                                                        .corner_radius(CornerRadius::same(8)),
                                                    )
                                                    .clicked()
                                                {
                                                    starter_prompt = Some(sample.to_string());
                                                }
                                            }
                                        });
                                    });
                                } else {
                                    for entry in &self.chat_history {
                                        // User message turn
                                        egui::Frame::new()
                                            .fill(p.surface_container_high)
                                            .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                            .corner_radius(CornerRadius::same(10))
                                            .inner_margin(Margin::symmetric(12, 8))
                                            .show(ui, |ui| {
                                                ui.set_min_width(ui.available_width());
                                                ui.label(
                                                    RichText::new(format!("You  ·  #{}", entry.id))
                                                        .size(11.0)
                                                        .strong()
                                                        .color(p.primary),
                                                );
                                                ui.label(
                                                    RichText::new(&entry.prompt)
                                                        .size(13.5)
                                                        .color(p.on_surface),
                                                );
                                            });
                                        ui.add_space(3.0);

                                        // Assistant response card
                                        egui::Frame::new()
                                            .fill(p.surface_container)
                                            .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                            .corner_radius(CornerRadius::same(10))
                                            .inner_margin(Margin::symmetric(12, 10))
                                            .show(ui, |ui| {
                                                ui.set_min_width(ui.available_width());
                                                ui.horizontal_wrapped(|ui| {
                                                    let sc = if entry.status == "completed" {
                                                        p.success
                                                    } else {
                                                        p.warning
                                                    };
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "Orchestra  ·  {}",
                                                            entry.status
                                                        ))
                                                        .size(11.5)
                                                        .strong()
                                                        .color(sc),
                                                    );
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{}  ·  {}  ·  {} ms",
                                                            entry.backend_label,
                                                            entry.profile,
                                                            entry.duration_ms
                                                        ))
                                                        .size(11.0)
                                                        .color(p.on_surface_variant),
                                                    );
                                                    if let Some(ref eff) = entry.shield_effect {
                                                        ui.label(
                                                            RichText::new(format!("shield={eff}"))
                                                                .size(11.0)
                                                                .color(p.tertiary),
                                                        );
                                                    }
                                                });
                                                ui.add_space(3.0);
                                                if !entry.response.is_empty() {
                                                    for block in
                                                        split_markdown_blocks(&entry.response)
                                                    {
                                                        match block {
                                                            MessageBlock::Prose(t) => {
                                                                ui.label(
                                                                    RichText::new(t)
                                                                        .size(14.0)
                                                                        .color(p.on_surface),
                                                                );
                                                            }
                                                            MessageBlock::Code { lang, code } => {
                                                                egui::Frame::new()
                                                                    .fill(p.code_bg)
                                                                    .stroke(Stroke::new(
                                                                        1.0_f32,
                                                                        p.outline_variant,
                                                                    ))
                                                                    .corner_radius(
                                                                        CornerRadius::same(8),
                                                                    )
                                                                    .inner_margin(Margin::same(8))
                                                                    .show(ui, |ui| {
                                                                        ui.horizontal(|ui| {
                                                                            let lbl =
                                                                                if lang.is_empty() {
                                                                                    "code"
                                                                                } else {
                                                                                    lang.as_str()
                                                                                };
                                                                            ui.label(
                                                                                RichText::new(lbl)
                                                                                    .size(11.0)
                                                                                    .color(
                                                                                        p.primary,
                                                                                    ),
                                                                            );
                                                                            if ui
                                                                                .small_button(
                                                                                    "Copy code",
                                                                                )
                                                                                .clicked()
                                                                            {
                                                                                ui.ctx().copy_text(
                                                                                    code.clone(),
                                                                                );
                                                                            }
                                                                        });
                                                                        ui.monospace(&code);
                                                                    });
                                                            }
                                                        }
                                                    }
                                                }
                                                if let Some(ref err) = entry.error {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "Error / Reason: {err}"
                                                        ))
                                                        .color(p.warning),
                                                    );
                                                }
                                                ui.add_space(4.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "Verification: {}",
                                                            entry.verification
                                                        ))
                                                        .size(11.0)
                                                        .color(p.on_surface_variant),
                                                    );
                                                    if !entry.response.is_empty()
                                                        && ui
                                                            .small_button("Copy response")
                                                            .clicked()
                                                    {
                                                        ui.ctx().copy_text(entry.response.clone());
                                                    }
                                                    if !self.async_busy
                                                        && ui.small_button("Regenerate").clicked()
                                                    {
                                                        resend_prompt = Some(entry.prompt.clone());
                                                    }
                                                    if ui.small_button("Edit & resend").clicked() {
                                                        edit_prompt = Some(entry.prompt.clone());
                                                    }
                                                });
                                            });
                                        ui.add_space(8.0);
                                    }
                                }
                            });
                    });

                ui.add_space(6.0);

                // Bottom-anchored composer with Routing/Backend selector + Ctrl+Enter submit.
                m3_card(ui, p, |ui| {
                    let resp = ui.add(
                        egui::TextEdit::multiline(&mut self.task)
                            .desired_width(f32::INFINITY)
                            .desired_rows(2)
                            .hint_text(
                                "Message AI Orchestra... (Ctrl+Enter to send · e.g. Compute 42 * 13)",
                            ),
                    );
                    if resp.has_focus()
                        && ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter))
                        && !self.async_busy
                        && !self.task.trim().is_empty()
                    {
                        self.submit_chat();
                    }
                    if self.chat_backend_mode == "ollama" {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new("Ollama:")
                                    .size(11.5)
                                    .color(p.on_surface_variant),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.ollama_url)
                                    .desired_width(175.0),
                            );
                            ui.label(
                                RichText::new("Model:")
                                    .size(11.5)
                                    .color(p.on_surface_variant),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.ollama_model)
                                    .desired_width(120.0),
                            );
                        });
                    } else if self.chat_backend_mode == "opencode" || self.chat_use_opencode {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Endpoint:");
                            ui.text_edit_singleline(&mut self.opencode_url);
                            ui.label("Provider:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.opencode_provider)
                                    .desired_width(100.0),
                            );
                            ui.label("Model:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.opencode_model)
                                    .desired_width(130.0),
                            );
                        });
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let mode_lbl = match self.chat_backend_mode.as_str() {
                            "ollama" => "Local Ollama",
                            "opencode" => "OpenCode",
                            _ => "Automatic (Governor)",
                        };
                        egui::ComboBox::from_id_salt("composer_backend_combo")
                            .selected_text(mode_lbl)
                            .width(155.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.chat_backend_mode,
                                    "auto".into(),
                                    "Automatic (Governor)",
                                );
                                ui.selectable_value(
                                    &mut self.chat_backend_mode,
                                    "ollama".into(),
                                    "Local Ollama (Shield)",
                                );
                                ui.selectable_value(
                                    &mut self.chat_backend_mode,
                                    "opencode".into(),
                                    "OpenCode (Shield)",
                                );
                            });
                        egui::ComboBox::from_id_salt("composer_profile_combo")
                            .selected_text(&self.profile)
                            .width(96.0)
                            .show_ui(ui, |ui| {
                                for prof in ["eco", "balanced", "performance", "deep"] {
                                    ui.selectable_value(&mut self.profile, prof.into(), prof);
                                }
                            });
                        if ui
                            .small_button(if self.chat_sidebar_open {
                                "Hide History"
                            } else {
                                "History"
                            })
                            .clicked()
                        {
                            self.chat_sidebar_open = !self.chat_sidebar_open;
                        }
                        if !self.chat_history.is_empty() && ui.small_button("Clear").clicked() {
                            self.chat_history.clear();
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let can_send = !self.async_busy && !self.task.trim().is_empty();
                            if m3_filled_button(ui, p, "Send Task", can_send).clicked() {
                                self.submit_chat();
                            }
                            if self.async_busy && m3_danger_button(ui, p, "Stop").clicked() {
                                self.cancel_async();
                            }
                        });
                    });
                });
            });
        });

        if let Some(next) = switch_to {
            self.switch_conversation(&next);
        }
        if let Some(sample) = starter_prompt {
            self.task = sample;
            self.submit_chat();
        }
        if let Some(prompt) = edit_prompt {
            self.task = prompt;
        }
        if let Some(prompt) = resend_prompt {
            self.task = prompt;
            self.submit_chat();
        }
    }

    fn render_agents_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new(format!(
                    "Multi-Agent Session Manager (Active: {}/{MAX_CONCURRENT_AGENTS})",
                    self.active_agent_count()
                ))
                .strong()
                .color(p.primary),
            );
            m3_banner(
                ui,
                p,
                p.secondary,
                "Runs real independent tasks through governor-run with bounded concurrency (max 2 simultaneous). No recursive spawning or simulated agent activity.",
            );
            ui.horizontal_wrapped(|ui| {
                ui.label("Name:");
                ui.add(egui::TextEdit::singleline(&mut self.new_agent_name).desired_width(140.0));
                ui.label("Task:");
                ui.text_edit_singleline(&mut self.new_agent_task);
                if m3_filled_button(ui, p, "Add Agent", !self.new_agent_task.trim().is_empty())
                    .clicked()
                {
                    let id = self.next_agent_id;
                    self.next_agent_id += 1;
                    let name = if self.new_agent_name.trim().is_empty() {
                        format!("agent-{id}")
                    } else {
                        self.new_agent_name.trim().to_string()
                    };
                    self.agents.push(AgentRecord {
                        id,
                        name,
                        provider: self.opencode_provider.clone(),
                        model: self.opencode_model.clone(),
                        workspace: self.repo.clone(),
                        task: self.new_agent_task.trim().to_string(),
                        status: "idle".into(),
                        output: String::new(),
                        archived: false,
                    });
                    self.new_agent_name.clear();
                    self.new_agent_task.clear();
                }
            });
            ui.separator();
            let mut to_start: Option<u64> = None;
            let mut to_archive: Option<u64> = None;
            for a in self.agents.iter().filter(|a| !a.archived) {
                egui::Frame::new()
                    .fill(p.surface_container_high)
                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("#{} {} [{}]", a.id, a.name, a.status))
                                    .strong()
                                    .color(p.primary),
                            );
                            if a.status != "running" && ui.small_button("Start / Retry").clicked() {
                                to_start = Some(a.id);
                            }
                            if a.status != "running" && ui.small_button("Archive").clicked() {
                                to_archive = Some(a.id);
                            }
                        });
                        ui.label(format!("Task: {}", a.task));
                        if !a.output.is_empty() {
                            ui.monospace(bounded_text(&a.output, 600));
                        }
                    });
                ui.add_space(4.0);
            }
            if let Some(id) = to_start {
                self.start_agent(id);
            }
            if let Some(id) = to_archive {
                if let Some(a) = self.agents.iter_mut().find(|a| a.id == id) {
                    a.archived = true;
                }
            }
        });
    }

    fn render_terminal_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("User-Controlled Terminal")
                    .strong()
                    .color(p.primary),
            );
            m3_banner(
                ui,
                p,
                p.warning,
                "Runs YOUR command directly (cmd.exe /C on Windows, /bin/sh -c on Unix). This is NOT a sandbox and is strictly separate from agent-initiated execution.",
            );
            ui.horizontal(|ui| {
                ui.label("Working dir:");
                ui.text_edit_singleline(&mut self.terminal_cwd);
            });
            ui.horizontal(|ui| {
                ui.label("Command:");
                ui.text_edit_singleline(&mut self.terminal_cmd);
                let can_run = !self.async_busy && !self.terminal_cmd.trim().is_empty();
                if m3_filled_button(ui, p, "Run", can_run).clicked() {
                    self.run_terminal_cmd();
                }
                if !self.terminal_output.is_empty() && ui.button("Copy output").clicked() {
                    ui.ctx().copy_text(self.terminal_output.clone());
                }
            });
            if !self.terminal_output.is_empty() {
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("term_out")
                    .max_height(300.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.terminal_output);
                    });
            }
        });
    }

    fn switch_conversation(&mut self, name: &str) {
        let id = state::sanitize_conversation_id(name);
        let path = state::conversation_file_path(&self.chats_dir, &id);
        let (entries, skipped) = load_chat_history_jsonl(&path);
        let mut usage = UsageTracker::default();
        for e in &entries {
            usage.record(e);
        }
        self.next_job_id = entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
        self.chat_history = entries;
        self.usage = usage;
        self.active_conversation = id;
        self.chat_store_path = path;
        self.conversations = state::list_conversation_names(&self.chats_dir);
        if skipped > 0 {
            self.push_event(
                "Persistence Warning",
                format!(
                    "Skipped {skipped} malformed line(s) while opening {}",
                    self.chat_store_path.display()
                ),
                true,
            );
        }
    }

    fn render_computer_use_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("Computer Use & OS Isolation (NVIDIA NOCA / OpenShell)")
                    .strong()
                    .color(p.primary),
            );
            m3_banner(
                ui,
                p,
                p.warning,
                "Neither NVIDIA NOCA nor OpenShell is installed/verified in this runtime. Strict sandbox mode remains disabled. No screenshots or mouse/keyboard actions are simulated.",
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Probe NOCA / OpenShell Status").clicked() {
                    let root_s = self.root.to_string_lossy().into_owned();
                    self.run_core_async(
                        AsyncJobKind::ComputerUse,
                        "adapters status (isolation probe)",
                        vec![
                            "adapters".into(),
                            "status".into(),
                            "--root".into(),
                            root_s,
                            "--no-probe".into(),
                        ],
                    );
                }
            });
            ui.separator();
            ui.monospace(
                "Strict OS Isolation: UNAVAILABLE (requires verified OpenShell / Bubblewrap / disposable VM)\n\
                 Computer Use (NOCA): DISCOVERY ONLY (requires Apache-2.0 NVIDIA/NOCA in isolated environment)\n\
                 Personal desktop / browser access: DENIED BY DEFAULT",
            );
            if !self.computer_use_output.is_empty() {
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("cu_out")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.computer_use_output);
                    });
            }
        });
    }

    fn render_storage_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("Storage Management & Orchestra Memory Fabric (L3 SSD)")
                    .strong()
                    .color(p.primary),
            );
            m3_banner(
                ui,
                p,
                p.secondary,
                "Configurable root defaults to D:\\AI-Orchestra-Data on Windows (never silently falls back to C:). Migrations must be copy-verify-switch; originals are never deleted automatically. L1 VRAM & L2 RAM remain engine-managed.",
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Storage Status").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Storage,
                        "storage status",
                        vec!["storage".into(), "status".into()],
                    );
                }
                if ui.button("Init Layout").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Storage,
                        "storage init",
                        vec!["storage".into(), "init".into()],
                    );
                }
                if ui.button("Tool Env Overrides").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Storage,
                        "storage env",
                        vec!["storage".into(), "env".into()],
                    );
                }
                if ui.button("Fabric Status").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Storage,
                        "memory-fabric status",
                        vec!["memory-fabric".into(), "status".into()],
                    );
                }
                if ui.button("Fabric Verify").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Storage,
                        "memory-fabric verify",
                        vec!["memory-fabric".into(), "verify".into()],
                    );
                }
                if ui.button("Fabric Evict").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Storage,
                        "memory-fabric evict",
                        vec!["memory-fabric".into(), "evict".into()],
                    );
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label("Guard op:");
                egui::ComboBox::from_id_salt("storage_guard_op")
                    .selected_text(&self.storage_guard_op)
                    .show_ui(ui, |ui| {
                        for op in [
                            "data_write",
                            "system_write",
                            "remote",
                            "cache_write",
                            "model_download",
                            "database_write",
                            "temp_write",
                        ] {
                            ui.selectable_value(&mut self.storage_guard_op, op.into(), op);
                        }
                    });
                ui.label("Target path (optional):");
                ui.text_edit_singleline(&mut self.storage_guard_path);
                if ui.button("Check Guard").clicked() {
                    let mut args = vec![
                        "storage".into(),
                        "guard".into(),
                        "--op".into(),
                        self.storage_guard_op.clone(),
                    ];
                    let p_trim = self.storage_guard_path.trim();
                    if !p_trim.is_empty() {
                        args.push("--path".into());
                        args.push(p_trim.to_string());
                    }
                    self.run_core_async(AsyncJobKind::Storage, "storage guard", args);
                }
            });
            if !self.storage_output.is_empty() {
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("storage_out")
                    .max_height(320.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.storage_output);
                    });
            }
        });
    }

    fn render_automation_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        // Contextual sub-tab switcher: Full-Height Workflow Studio (default) vs Scheduler & OpenClaw.
        ui.horizontal(|ui| {
            for (lbl, is_sched) in [
                ("Workflow Canvas (n8n Studio)", false),
                ("Scheduler & OpenClaw", true),
            ] {
                let active = self.auto_show_scheduler == is_sched;
                let btn =
                    egui::Button::new(RichText::new(lbl).size(12.0).strong().color(if active {
                        p.primary
                    } else {
                        p.on_surface_variant
                    }))
                    .fill(if active {
                        p.primary_container
                    } else {
                        p.surface_container
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if active { p.primary } else { p.outline_variant },
                    ))
                    .corner_radius(CornerRadius::same(8));
                if ui.add(btn).clicked() {
                    self.auto_show_scheduler = is_sched;
                }
            }
        });
        ui.add_space(6.0);

        if self.auto_show_scheduler {
            m3_card(ui, p, |ui| {
                ui.label(
                    RichText::new("Automation Engine & OpenClaw (Optional, Modular)")
                        .strong()
                        .color(p.primary),
                );
                m3_banner(
                    ui,
                    p,
                    p.secondary,
                    "Deterministic due-checks use 0 AI tokens. OpenClaw (MIT, openclaw/openclaw) is disabled by default, loopback-only, and treats external skills as untrusted until reviewed. Strict OS sandbox remains disabled.",
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Status").clicked() {
                        self.run_core_async(
                            AsyncJobKind::Automation,
                            "automation status",
                            vec!["automation".into(), "status".into()],
                        );
                    }
                    if ui.button("Check Due (0 tokens)").clicked() {
                        self.run_core_async(
                            AsyncJobKind::Automation,
                            "automation due",
                            vec!["automation".into(), "due".into()],
                        );
                    }
                    if ui.button("Run Due Now").clicked() {
                        self.run_core_async(
                            AsyncJobKind::Automation,
                            "automation run-due",
                            vec!["automation".into(), "run-due".into()],
                        );
                    }
                    if ui.button("Serve 1 Tick").clicked() {
                        self.run_core_async(
                            AsyncJobKind::Automation,
                            "automation serve --max-ticks 1",
                            vec![
                                "automation".into(),
                                "serve".into(),
                                "--poll-secs".into(),
                                "1".into(),
                                "--max-ticks".into(),
                                "1".into(),
                            ],
                        );
                    }
                    if ui.button("Global Cap 5").clicked() {
                        self.run_core_async(
                            AsyncJobKind::Automation,
                            "automation set-global-budget 5",
                            vec!["automation".into(), "set-global-budget".into(), "5".into()],
                        );
                    }
                    if ui.button("Emergency Stop").clicked() {
                        self.run_core_async(
                            AsyncJobKind::Automation,
                            "automation emergency-stop on",
                            vec!["automation".into(), "emergency-stop".into(), "on".into()],
                        );
                    }
                    if ui.button("Clear Stop").clicked() {
                        self.run_core_async(
                            AsyncJobKind::Automation,
                            "automation emergency-stop off",
                            vec!["automation".into(), "emergency-stop".into(), "off".into()],
                        );
                    }
                    if ui.button("OpenClaw Status").clicked() {
                        self.run_core_async(
                            AsyncJobKind::Automation,
                            "openclaw status",
                            vec!["openclaw".into(), "status".into()],
                        );
                    }
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label("Workflow ID:");
                    ui.add(egui::TextEdit::singleline(&mut self.auto_wf_id).desired_width(130.0));
                    ui.label("Backend:");
                    egui::ComboBox::from_id_salt("auto_backend_combo")
                        .selected_text(&self.auto_wf_backend)
                        .show_ui(ui, |ui| {
                            for b in ["deterministic", "opencode", "openclaw", "noca"] {
                                ui.selectable_value(&mut self.auto_wf_backend, b.into(), b);
                            }
                        });
                    ui.label("Payload:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.auto_wf_payload).desired_width(200.0),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Add Workflow").clicked() {
                        self.run_core_async(
                            AsyncJobKind::Automation,
                            "automation add",
                            vec![
                                "automation".into(),
                                "add".into(),
                                "--id".into(),
                                self.auto_wf_id.trim().into(),
                                "--backend".into(),
                                self.auto_wf_backend.clone(),
                                "--payload".into(),
                                self.auto_wf_payload.trim().into(),
                                "--requires-approval".into(),
                            ],
                        );
                    }
                    ui.checkbox(&mut self.auto_wf_approved, "Approve run");
                    if m3_filled_button(
                        ui,
                        p,
                        "Trigger Workflow",
                        !self.auto_wf_id.trim().is_empty(),
                    )
                    .clicked()
                    {
                        let mut args = vec![
                            "automation".into(),
                            "trigger".into(),
                            self.auto_wf_id.trim().into(),
                        ];
                        if self.auto_wf_approved {
                            args.push("--approved".into());
                        }
                        self.auto_wf_approved = false;
                        self.run_core_async(AsyncJobKind::Automation, "automation trigger", args);
                    }
                });
                if !self.automation_output.is_empty() {
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("auto_out")
                        .max_height(280.0)
                        .show(ui, |ui| {
                            ui.monospace(&self.automation_output);
                        });
                }
            });
            return;
        }

        m3_card(ui, p, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Interactive Workflow Canvas (n8n-inspired · Zero AI Tokens)")
                        .strong()
                        .color(p.primary),
                );
                if ui.button("Run Current Graph (0 tokens)").clicked() {
                    let mut nodes_json = Vec::new();
                    for (idx, (id, label, meta, pos)) in self.wf_nodes.iter().enumerate() {
                        let (node_type, cat, in_port, out_port, cfg) = if idx == 0 {
                            let escaped = self
                                .wf_payload
                                .replace('\\', "\\\\")
                                .replace('"', "\\\"");
                            (
                                "manual_trigger",
                                "trigger",
                                "null",
                                "\"text\"",
                                format!("{{\"payload\":\"{escaped}\"}}"),
                            )
                        } else if meta.contains("output") {
                            ("save_result", "output", "\"any\"", "null", "{}".into())
                        } else if id.contains("count") {
                            (
                                "transform_count_chars",
                                "logic",
                                "\"text\"",
                                "\"any\"",
                                "{}".into(),
                            )
                        } else {
                            (
                                "transform_upper",
                                "logic",
                                "\"text\"",
                                "\"text\"",
                                "{}".into(),
                            )
                        };
                        let esc_label = label.replace('\\', "\\\\").replace('"', "\\\"");
                        nodes_json.push(format!(
                            "{{\"id\":\"{id}\",\"label\":\"{esc_label}\",\"node_type\":\"{node_type}\",\"category\":\"{cat}\",\"x\":{:.1},\"y\":{:.1},\"input_port\":{in_port},\"output_port\":{out_port},\"enabled\":true,\"requires_approval\":false,\"config\":{cfg}}}",
                            pos.x, pos.y
                        ));
                    }
                    let mut edges_json = Vec::new();
                    for (ei, &(u, v)) in self.wf_edges.iter().enumerate() {
                        if let (Some(src), Some(dst)) = (self.wf_nodes.get(u), self.wf_nodes.get(v))
                        {
                            edges_json.push(format!(
                                "{{\"id\":\"e{ei}\",\"from_node\":\"{}\",\"to_node\":\"{}\"}}",
                                src.0, dst.0
                            ));
                        }
                    }
                    let doc = format!(
                        "{{\"schema\":\"orchestra-workflow/2.1\",\"id\":\"desktop-edited-graph\",\"name\":\"Desktop Graph\",\"permissions_granted\":false,\"nodes\":[{}],\"edges\":[{}]}}",
                        nodes_json.join(","),
                        edges_json.join(",")
                    );
                    self.run_core_stdin_async(
                        AsyncJobKind::Automation,
                        "workflow-run (stdin)",
                        vec!["workflow-run".into(), "-".into()],
                        doc,
                    );
                }
                if ui.button("+ Upper Node").clicked() {
                    self.wf_undo
                        .push((self.wf_nodes.clone(), self.wf_edges.clone(), self.wf_selected));
                    self.wf_redo.clear();
                    let next = self.wf_nodes.len() + 1;
                    let new_idx = self.wf_nodes.len();
                    let x = 30.0 + (new_idx as f32) * 205.0;
                    self.wf_nodes.push((
                        format!("n{next}-upper"),
                        "Uppercase Transform".into(),
                        "logic · text→text".into(),
                        egui::vec2(x, 70.0),
                    ));
                    if let Some(sel) = self.wf_selected {
                        if sel < new_idx {
                            self.wf_edges.push((sel, new_idx));
                        }
                    }
                    self.wf_selected = Some(new_idx);
                }
                if ui.button("+ Count Node").clicked() {
                    self.wf_undo
                        .push((self.wf_nodes.clone(), self.wf_edges.clone(), self.wf_selected));
                    self.wf_redo.clear();
                    let next = self.wf_nodes.len() + 1;
                    let new_idx = self.wf_nodes.len();
                    let x = 30.0 + (new_idx as f32) * 205.0;
                    self.wf_nodes.push((
                        format!("n{next}-count"),
                        "Char Count".into(),
                        "logic · text→any".into(),
                        egui::vec2(x, 140.0),
                    ));
                    if let Some(sel) = self.wf_selected {
                        if sel < new_idx {
                            self.wf_edges.push((sel, new_idx));
                        }
                    }
                    self.wf_selected = Some(new_idx);
                }
                if ui.button("Delete Selected").clicked() && self.wf_nodes.len() > 1 {
                    if let Some(sel) = self.wf_selected {
                        if sel < self.wf_nodes.len() {
                            self.wf_undo.push((
                                self.wf_nodes.clone(),
                                self.wf_edges.clone(),
                                self.wf_selected,
                            ));
                            self.wf_redo.clear();
                            self.wf_nodes.remove(sel);
                            self.wf_edges.retain_mut(|(u, v)| {
                                if *u == sel || *v == sel {
                                    return false;
                                }
                                if *u > sel {
                                    *u -= 1;
                                }
                                if *v > sel {
                                    *v -= 1;
                                }
                                true
                            });
                            self.wf_selected = Some(sel.min(self.wf_nodes.len() - 1));
                        }
                    }
                }
                if ui
                    .add_enabled(!self.wf_undo.is_empty(), egui::Button::new("Undo"))
                    .clicked()
                {
                    if let Some((pn, pe, ps)) = self.wf_undo.pop() {
                        self.wf_redo
                            .push((self.wf_nodes.clone(), self.wf_edges.clone(), self.wf_selected));
                        self.wf_nodes = pn;
                        self.wf_edges = pe;
                        self.wf_selected = ps;
                    }
                }
                if ui
                    .add_enabled(!self.wf_redo.is_empty(), egui::Button::new("Redo"))
                    .clicked()
                {
                    if let Some((nn, ne, ns)) = self.wf_redo.pop() {
                        self.wf_undo
                            .push((self.wf_nodes.clone(), self.wf_edges.clone(), self.wf_selected));
                        self.wf_nodes = nn;
                        self.wf_edges = ne;
                        self.wf_selected = ns;
                    }
                }
                if ui.button("-").clicked() {
                    self.wf_zoom = (self.wf_zoom - 0.15).max(0.5);
                }
                ui.label(format!("{:.0}%", self.wf_zoom * 100.0));
                if ui.button("+").clicked() {
                    self.wf_zoom = (self.wf_zoom + 0.15).min(1.75);
                }
                if ui.button("Duplicate").clicked() {
                    if let Some(sel) = self.wf_selected.and_then(|i| self.wf_nodes.get(i).cloned())
                    {
                        self.wf_undo
                            .push((self.wf_nodes.clone(), self.wf_edges.clone(), self.wf_selected));
                        self.wf_redo.clear();
                        let next = self.wf_nodes.len() + 1;
                        let new_idx = self.wf_nodes.len();
                        self.wf_nodes.push((
                            format!("n{next}-copy"),
                            format!("{} (copy)", sel.1),
                            sel.2,
                            sel.3 + egui::vec2(28.0, 28.0),
                        ));
                        self.wf_selected = Some(new_idx);
                    }
                }
                if ui.button("Auto Layout").clicked() {
                    self.wf_undo
                        .push((self.wf_nodes.clone(), self.wf_edges.clone(), self.wf_selected));
                    self.wf_redo.clear();
                    self.wf_pan = egui::Vec2::ZERO;
                    self.wf_zoom = 1.0;
                    for (idx, (_, _, _, pos)) in self.wf_nodes.iter_mut().enumerate() {
                        *pos = egui::vec2(30.0 + (idx as f32) * 205.0, 70.0);
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Trigger Payload:");
                ui.add(egui::TextEdit::singleline(&mut self.wf_payload).desired_width(260.0));
            });
            let wf_canvas_h = (ui.available_height() - 180.0).clamp(360.0, 680.0);
            let (canvas_rect, bg_resp) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), wf_canvas_h),
                egui::Sense::drag(),
            );
            if bg_resp.dragged() {
                self.wf_pan += bg_resp.drag_delta();
            }
            let z = self.wf_zoom;
            let painter = ui.painter_at(canvas_rect);
            painter.rect_filled(canvas_rect, 8.0, p.code_bg);
            painter.rect_stroke(
                canvas_rect,
                8.0,
                egui::Stroke::new(1.0, p.outline_variant),
                egui::StrokeKind::Inside,
            );
            // Subtle dotted grid
            let step = (24.0 * z).max(10.0);
            let mut gx = canvas_rect.left() + (self.wf_pan.x.rem_euclid(step));
            while gx < canvas_rect.right() {
                let mut gy = canvas_rect.top() + (self.wf_pan.y.rem_euclid(step));
                while gy < canvas_rect.bottom() {
                    painter.circle_filled(egui::pos2(gx, gy), 1.0, p.outline_variant);
                    gy += step;
                }
                gx += step;
            }
            let node_size = egui::vec2(170.0 * z, 68.0 * z);
            // Draw Bézier edges from real editable `wf_edges`
            for &(u, v) in &self.wf_edges {
                let (Some(src), Some(dst)) = (self.wf_nodes.get(u), self.wf_nodes.get(v)) else {
                    continue;
                };
                let p1 = canvas_rect.min
                    + self.wf_pan
                    + src.3 * z
                    + egui::vec2(node_size.x, node_size.y * 0.5);
                let p2 =
                    canvas_rect.min + self.wf_pan + dst.3 * z + egui::vec2(0.0, node_size.y * 0.5);
                let ctrl = (p2.x - p1.x).abs().max(40.0 * z) * 0.5;
                let curve = egui::epaint::CubicBezierShape::from_points_stroke(
                    [
                        p1,
                        egui::pos2(p1.x + ctrl, p1.y),
                        egui::pos2(p2.x - ctrl, p2.y),
                        p2,
                    ],
                    false,
                    Color32::TRANSPARENT,
                    egui::Stroke::new(2.0, p.primary),
                );
                painter.add(curve);
            }
            // Rubber-band curve while dragging from an output port handle
            if let Some(src_idx) = self.wf_connecting_from {
                if let (Some(src), Some(ptr)) =
                    (self.wf_nodes.get(src_idx), ui.ctx().pointer_latest_pos())
                {
                    let p1 = canvas_rect.min
                        + self.wf_pan
                        + src.3 * z
                        + egui::vec2(node_size.x, node_size.y * 0.5);
                    let ctrl = (ptr.x - p1.x).abs().max(40.0 * z) * 0.5;
                    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                        [
                            p1,
                            egui::pos2(p1.x + ctrl, p1.y),
                            egui::pos2(ptr.x - ctrl, ptr.y),
                            ptr,
                        ],
                        false,
                        Color32::TRANSPARENT,
                        egui::Stroke::new(2.0, p.warning),
                    ));
                }
            }
            let run_ok = self.automation_output.contains("\"ok\": true")
                && (self.automation_output.contains("desktop-edited-graph")
                    || self
                        .automation_output
                        .contains("demo-deterministic-pipeline"));
            // Draw & interact with draggable nodes + visible port handles
            let port_r = (6.0 * z).max(4.5);
            let mut drop_target: Option<usize> = None;
            for idx in 0..self.wf_nodes.len() {
                let (id, label, meta, offset) = self.wf_nodes[idx].clone();
                let rect = egui::Rect::from_min_size(
                    canvas_rect.min + self.wf_pan + offset * z,
                    node_size,
                );
                let in_pos = egui::pos2(rect.left(), rect.center().y);
                let out_pos = egui::pos2(rect.right(), rect.center().y);
                let out_rect =
                    egui::Rect::from_center_size(out_pos, egui::vec2(port_r * 2.6, port_r * 2.6));
                let out_resp = ui.interact(
                    out_rect,
                    ui.make_persistent_id(("wf_out", idx)),
                    egui::Sense::drag(),
                );
                if out_resp.drag_started() {
                    self.wf_connecting_from = Some(idx);
                }
                let in_rect =
                    egui::Rect::from_center_size(in_pos, egui::vec2(port_r * 2.8, port_r * 2.8));
                if self.wf_connecting_from.is_some() {
                    if let Some(ptr) = ui.ctx().pointer_latest_pos() {
                        if in_rect.contains(ptr) {
                            drop_target = Some(idx);
                        }
                    }
                }
                let resp = ui.interact(
                    rect,
                    ui.make_persistent_id(("wf_node", idx)),
                    egui::Sense::click_and_drag(),
                );
                if resp.clicked() {
                    self.wf_selected = Some(idx);
                }
                if resp.dragged() && self.wf_connecting_from.is_none() {
                    self.wf_nodes[idx].3 += resp.drag_delta() / z;
                }
                let selected = self.wf_selected == Some(idx);
                let stroke_color = if selected {
                    p.primary
                } else if run_ok {
                    p.success
                } else {
                    p.outline_variant
                };
                painter.rect_filled(rect, 8.0 * z, p.surface_container_high);
                painter.rect_stroke(
                    rect,
                    8.0 * z,
                    egui::Stroke::new(if selected { 2.0 } else { 1.0 }, stroke_color),
                    egui::StrokeKind::Inside,
                );
                painter.circle_filled(in_pos, port_r, p.surface_container);
                painter.circle_stroke(in_pos, port_r, egui::Stroke::new(1.5, p.secondary));
                painter.circle_filled(out_pos, port_r, p.primary);
                painter.circle_stroke(out_pos, port_r, egui::Stroke::new(1.5, p.on_primary));
                painter.text(
                    rect.min + egui::vec2(10.0 * z, 12.0 * z),
                    egui::Align2::LEFT_TOP,
                    label,
                    egui::FontId::proportional((13.0 * z).max(9.0)),
                    p.on_surface,
                );
                painter.text(
                    rect.min + egui::vec2(10.0 * z, 34.0 * z),
                    egui::Align2::LEFT_TOP,
                    meta,
                    egui::FontId::monospace((10.5 * z).max(8.0)),
                    p.on_surface_variant,
                );
                let status_txt = if run_ok { "completed" } else { "idle" };
                let status_col = if run_ok {
                    p.success
                } else {
                    p.on_surface_variant
                };
                painter.text(
                    rect.min + egui::vec2(10.0 * z, 50.0 * z),
                    egui::Align2::LEFT_TOP,
                    format!("{id} · {status_txt}"),
                    egui::FontId::monospace((9.5 * z).max(7.5)),
                    status_col,
                );
            }
            // Minimap overlay (bottom-right)
            let mm_size = egui::vec2(128.0, 56.0);
            let mm_rect = egui::Rect::from_min_size(
                egui::pos2(
                    canvas_rect.right() - mm_size.x - 8.0,
                    canvas_rect.bottom() - mm_size.y - 8.0,
                ),
                mm_size,
            );
            painter.rect_filled(mm_rect, 4.0, p.surface_container);
            painter.rect_stroke(
                mm_rect,
                4.0,
                egui::Stroke::new(1.0, p.outline_variant),
                egui::StrokeKind::Inside,
            );
            for (idx, (_, _, _, pos)) in self.wf_nodes.iter().enumerate() {
                let mx = (pos.x / 1000.0).clamp(0.0, 0.85) * mm_size.x;
                let my = (pos.y / 240.0).clamp(0.0, 0.78) * mm_size.y;
                let nr = egui::Rect::from_min_size(
                    mm_rect.min + egui::vec2(mx + 4.0, my + 4.0),
                    egui::vec2(14.0, 6.0),
                );
                let col = if self.wf_selected == Some(idx) {
                    p.primary
                } else if run_ok {
                    p.success
                } else {
                    p.on_surface_variant
                };
                painter.rect_filled(nr, 2.0, col);
            }
            if ui.ctx().input(|i| i.pointer.any_released()) {
                if let Some(src) = self.wf_connecting_from.take() {
                    if let Some(dst) = drop_target {
                        if src != dst && !self.wf_edges.contains(&(src, dst)) {
                            self.wf_undo.push((
                                self.wf_nodes.clone(),
                                self.wf_edges.clone(),
                                self.wf_selected,
                            ));
                            self.wf_redo.clear();
                            self.wf_edges.push((src, dst));
                        }
                    }
                }
            }
            if !self.wf_edges.is_empty() {
                let mut remove_edge: Option<usize> = None;
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Edges:")
                            .size(11.5)
                            .color(p.on_surface_variant),
                    );
                    for (ei, &(u, v)) in self.wf_edges.iter().enumerate() {
                        let a = self.wf_nodes.get(u).map(|n| n.0.as_str()).unwrap_or("?");
                        let b = self.wf_nodes.get(v).map(|n| n.0.as_str()).unwrap_or("?");
                        if ui.small_button(format!("{a} -> {b} x")).clicked() {
                            remove_edge = Some(ei);
                        }
                    }
                });
                if let Some(ei) = remove_edge {
                    self.wf_undo.push((
                        self.wf_nodes.clone(),
                        self.wf_edges.clone(),
                        self.wf_selected,
                    ));
                    self.wf_redo.clear();
                    self.wf_edges.remove(ei);
                }
            }
            // Editable inspector for selected node
            if let Some(sel_idx) = self.wf_selected {
                if let Some((id, label, meta, pos)) = self.wf_nodes.get_mut(sel_idx) {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Selected Node:").strong().color(p.secondary));
                        ui.monospace(id.as_str());
                        ui.label("Label:");
                        ui.add(egui::TextEdit::singleline(label).desired_width(180.0));
                        ui.monospace(format!("@ ({:.0}, {:.0}) · {}", pos.x, pos.y, meta));
                    });
                }
            }
        });
    }

    fn render_remote_compute_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("Remote Compute — Persistent Google Colab MCP")
                    .strong()
                    .color(p.primary),
            );
            m3_banner(
                ui,
                p,
                p.secondary,
                "Uses one persistent MCP stdio session (connect -> tools/list -> create cell -> automatic exact cell_id extraction -> execute cell -> shutdown). Explicit absolute command path required; no public tunnels.",
            );
            ui.horizontal(|ui| {
                ui.label("Server command (abs path):");
                ui.text_edit_singleline(&mut self.mcp_command);
            });
            ui.horizontal(|ui| {
                ui.label("Args (space-separated):");
                ui.text_edit_singleline(&mut self.mcp_args_raw);
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Connect tool:");
                ui.add(egui::TextEdit::singleline(&mut self.mcp_connect_tool).desired_width(190.0));
                ui.label("Create tool:");
                ui.add(egui::TextEdit::singleline(&mut self.mcp_create_tool).desired_width(130.0));
                ui.label("Exec tool:");
                ui.add(egui::TextEdit::singleline(&mut self.mcp_exec_tool).desired_width(130.0));
            });
            ui.label(RichText::new("Python cell code:").color(p.on_surface_variant));
            ui.text_edit_multiline(&mut self.mcp_code);
            ui.horizontal_wrapped(|ui| {
                let has_cmd = !self.mcp_command.trim().is_empty();
                ui.add_enabled_ui(has_cmd && !self.async_busy, |ui| {
                    if ui.button("Probe MCP Server").clicked() {
                        let mut args = vec![
                            "mcp".into(),
                            "probe".into(),
                            "--command".into(),
                            self.mcp_command.trim().into(),
                        ];
                        for tok in self.mcp_args_raw.split_whitespace() {
                            args.push("--arg".into());
                            args.push(tok.into());
                        }
                        self.run_core_async(AsyncJobKind::RemoteCompute, "mcp probe", args);
                    }
                    if m3_filled_button(
                        ui,
                        p,
                        "Run Cell (Persistent Session)",
                        has_cmd && !self.mcp_code.trim().is_empty(),
                    )
                    .clicked()
                    {
                        let mut args = vec![
                            "mcp".into(),
                            "notebook-run".into(),
                            "--command".into(),
                            self.mcp_command.trim().into(),
                        ];
                        for tok in self.mcp_args_raw.split_whitespace() {
                            args.push("--arg".into());
                            args.push(tok.into());
                        }
                        if !self.mcp_connect_tool.trim().is_empty() {
                            args.push("--connect-tool".into());
                            args.push(self.mcp_connect_tool.trim().into());
                        }
                        args.push("--create-tool".into());
                        args.push(self.mcp_create_tool.trim().into());
                        args.push("--exec-tool".into());
                        args.push(self.mcp_exec_tool.trim().into());
                        args.push("--code".into());
                        args.push(self.mcp_code.clone());
                        self.run_core_async(AsyncJobKind::RemoteCompute, "mcp notebook-run", args);
                    }
                });
            });
            if !self.mcp_output.is_empty() {
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("mcp_out")
                    .max_height(240.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.mcp_output);
                    });
            }
        });
    }

    fn render_git_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("Git Workspace (Inspection & Approval-Gated Local Ops)")
                    .strong()
                    .color(p.primary),
            );
            m3_banner(
                ui,
                p,
                p.primary,
                "Runs real git commands asynchronously. Remote pushes, merges, and destructive ops are intentionally blocked here. Local commits require fresh explicit approval checkbox confirmation every time.",
            );
            ui.horizontal(|ui| {
                ui.label("Repository path:");
                ui.text_edit_singleline(&mut self.repo);
            });
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!self.async_busy, |ui| {
                    if ui.button("Status").clicked() {
                        self.run_git_async(
                            "git status",
                            vec!["status".into(), "--short".into(), "--branch".into()],
                        );
                    }
                    if ui.button("Branches").clicked() {
                        self.run_git_async(
                            "git branch",
                            vec!["branch".into(), "-a".into(), "-v".into()],
                        );
                    }
                    if ui.button("Diff Stat").clicked() {
                        self.run_git_async("git diff --stat", vec!["diff".into(), "--stat".into()]);
                    }
                    if ui.button("Diff").clicked() {
                        self.run_git_async("git diff", vec!["diff".into()]);
                    }
                    if ui.button("Recent Commits").clicked() {
                        self.run_git_async(
                            "git log",
                            vec!["log".into(), "-n".into(), "15".into(), "--oneline".into()],
                        );
                    }
                });
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label("File path:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.git_file_path)
                        .hint_text("path/to/file.rs")
                        .desired_width(240.0),
                );
                let has_file = !self.async_busy && !self.git_file_path.trim().is_empty();
                ui.add_enabled_ui(has_file, |ui| {
                    if ui.button("File Diff").clicked() {
                        let fp = self.git_file_path.trim().to_string();
                        self.run_git_async(
                            "git diff -- file",
                            vec!["diff".into(), "--".into(), fp],
                        );
                    }
                    if ui.button("Stage File").clicked() {
                        let fp = self.git_file_path.trim().to_string();
                        self.run_git_async("git add -- file", vec!["add".into(), "--".into(), fp]);
                    }
                    if ui.button("Unstage File").clicked() {
                        let fp = self.git_file_path.trim().to_string();
                        self.run_git_async(
                            "git restore --staged",
                            vec!["restore".into(), "--staged".into(), "--".into(), fp],
                        );
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Commit msg:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.git_commit_msg)
                        .hint_text("feat: summary")
                        .desired_width(260.0),
                );
                ui.checkbox(&mut self.git_commit_approved, "Approve local commit");
                let can_commit = !self.async_busy
                    && self.git_commit_approved
                    && !self.git_commit_msg.trim().is_empty();
                if m3_filled_button(ui, p, "Commit Staged", can_commit).clicked() {
                    let msg = self.git_commit_msg.trim().to_string();
                    self.git_commit_approved = false;
                    self.git_commit_msg.clear();
                    self.run_git_async("git commit -m", vec!["commit".into(), "-m".into(), msg]);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("New branch:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.git_new_branch)
                        .hint_text("feature/name")
                        .desired_width(180.0),
                );
                let can_branch = !self.async_busy && !self.git_new_branch.trim().is_empty();
                ui.add_enabled_ui(can_branch, |ui| {
                    if ui.button("Create Branch").clicked() {
                        let br = self.git_new_branch.trim().to_string();
                        self.git_new_branch.clear();
                        self.run_git_async(
                            "git checkout -b",
                            vec!["checkout".into(), "-b".into(), br],
                        );
                    }
                });
            });
            if !self.git_output.is_empty() {
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("git_out")
                    .max_height(280.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.git_output);
                    });
            }
        });
    }

    fn render_observatory_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Live Agent Observatory (Reported Events Only)")
                        .strong()
                        .color(p.primary),
                );
                if !self.observatory.is_empty() && ui.button("Clear Events").clicked() {
                    self.observatory.clear();
                }
                if ui
                    .button(if self.charts_paused {
                        "Resume Charts"
                    } else {
                        "Pause Charts"
                    })
                    .clicked()
                {
                    self.charts_paused = !self.charts_paused;
                }
            });
            m3_banner(
                ui,
                p,
                p.secondary,
                "Only actual events reported by Orchestra are shown. No synthetic progress percentages, tool activity, or fake reasoning traces are invented.",
            );
            ui.add_space(4.0);
            if !self.charts_paused {
                ui::charts::render_timeseries_chart(
                    ui,
                    p,
                    "Live RAM Utilization History (Measured Ring Buffer)",
                    &self.history.ram_used_pct,
                    p.primary,
                    96.0,
                );
            } else {
                ui.label(
                    RichText::new("Live charts paused — historical buffer preserved.")
                        .size(12.0)
                        .color(p.warning),
                );
            }
            ui.add_space(6.0);
            // Auto-populate Atlas with real Orchestra workflow records on first visit.
            if self.atlas_graph.nodes.is_empty() && !self.wf_nodes.is_empty() {
                self.atlas_graph.nodes = self
                    .wf_nodes
                    .iter()
                    .map(|(id, label, meta, pos)| graph_view::GraphNodeItem {
                        id: id.clone(),
                        label: label.clone(),
                        category: "workflow".into(),
                        provenance: "actual".into(),
                        detail: meta.clone(),
                        pos: *pos,
                        vel: egui::Vec2::ZERO,
                    })
                    .collect();
                self.atlas_graph.edges = self
                    .wf_edges
                    .iter()
                    .map(|&(u, v)| graph_view::GraphEdgeItem {
                        from: u,
                        to: v,
                        label: "flows_to".into(),
                    })
                    .collect();
                self.atlas_graph.apply_hierarchical_layout();
            }
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Interactive Atlas / Workflow Graph (Actual Orchestra Records)")
                        .strong()
                        .color(p.primary),
                );
                if ui.button("Load Workflow Graph").clicked() {
                    self.atlas_graph.nodes = self
                        .wf_nodes
                        .iter()
                        .map(|(id, label, meta, pos)| graph_view::GraphNodeItem {
                            id: id.clone(),
                            label: label.clone(),
                            category: "workflow".into(),
                            provenance: "actual".into(),
                            detail: meta.clone(),
                            pos: *pos,
                            vel: egui::Vec2::ZERO,
                        })
                        .collect();
                    self.atlas_graph.edges = self
                        .wf_edges
                        .iter()
                        .map(|&(u, v)| graph_view::GraphEdgeItem {
                            from: u,
                            to: v,
                            label: "edge".into(),
                        })
                        .collect();
                    self.atlas_graph.settled = false;
                }
                if ui.button("Load Event Graph").clicked() {
                    self.atlas_graph.nodes = self
                        .observatory
                        .iter()
                        .rev()
                        .take(12)
                        .enumerate()
                        .map(|(i, ev)| graph_view::GraphNodeItem {
                            id: format!("ev-{}", ev.seq),
                            label: ev.stage.clone(),
                            category: if ev.is_error { "error" } else { "event" }.into(),
                            provenance: "actual".into(),
                            detail: ev.detail.clone(),
                            pos: egui::vec2(
                                30.0 + ((i % 4) as f32) * 165.0,
                                30.0 + ((i / 4) as f32) * 76.0,
                            ),
                            vel: egui::Vec2::ZERO,
                        })
                        .collect();
                    self.atlas_graph.edges = (0..self.atlas_graph.nodes.len().saturating_sub(1))
                        .map(|i| graph_view::GraphEdgeItem {
                            from: i,
                            to: i + 1,
                            label: "next".into(),
                        })
                        .collect();
                    self.atlas_graph.settled = false;
                }
            });
            self.atlas_graph.render(
                ui,
                p,
                "Graph empty. Click 'Load Workflow Graph' or 'Load Event Graph' to inspect actual Orchestra records.",
            );
            ui.add_space(6.0);
            if self.observatory.is_empty() {
                ui.label(
                    RichText::new("No execution events yet. Submit a task in AI Chat or run a Shield/OpenCode/VEX check.")
                        .color(p.on_surface_variant),
                );
            } else {
                // Live Execution Timeline Graph from ACTUAL reported events
                let shown: Vec<&ObservatoryEvent> = self.observatory.iter().rev().take(8).collect();
                let (grect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 92.0),
                    egui::Sense::hover(),
                );
                let gp = ui.painter_at(grect);
                gp.rect_filled(grect, 8.0, p.code_bg);
                gp.rect_stroke(
                    grect,
                    8.0,
                    egui::Stroke::new(1.0, p.outline_variant),
                    egui::StrokeKind::Inside,
                );
                let nw = 136.0_f32;
                let gap = 20.0_f32;
                for (i, ev) in shown.iter().rev().enumerate() {
                    let x = grect.left() + 12.0 + (i as f32) * (nw + gap);
                    if x + nw > grect.right() - 8.0 {
                        break;
                    }
                    let nr = egui::Rect::from_min_size(
                        egui::pos2(x, grect.top() + 18.0),
                        egui::vec2(nw, 56.0),
                    );
                    if i > 0 {
                        let prev_r = egui::pos2(x - gap, grect.top() + 46.0);
                        gp.line_segment(
                            [prev_r, egui::pos2(x, grect.top() + 46.0)],
                            egui::Stroke::new(2.0, p.primary),
                        );
                    }
                    let sc = if ev.is_error { p.warning } else { p.success };
                    gp.rect_filled(nr, 6.0, p.surface_container_high);
                    gp.rect_stroke(
                        nr,
                        6.0,
                        egui::Stroke::new(1.25, sc),
                        egui::StrokeKind::Inside,
                    );
                    gp.text(
                        nr.min + egui::vec2(8.0, 10.0),
                        egui::Align2::LEFT_TOP,
                        format!("#{} {}", ev.seq, bounded_text(&ev.stage, 14)),
                        egui::FontId::proportional(11.5),
                        sc,
                    );
                    gp.text(
                        nr.min + egui::vec2(8.0, 32.0),
                        egui::Align2::LEFT_TOP,
                        bounded_text(&ev.detail, 18),
                        egui::FontId::monospace(9.5),
                        p.on_surface_variant,
                    );
                }
                ui.add_space(6.0);
                for ev in self.observatory.iter().rev() {
                    let col = if ev.is_error { p.warning } else { p.success };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("[{:03}] {}", ev.seq, ev.stage))
                                .strong()
                                .color(col),
                        );
                        ui.monospace(&ev.detail);
                    });
                }
            }
        });
    }

    fn render_shield_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("Shield Policy & Audit Center")
                    .strong()
                    .color(p.primary),
            );
            m3_banner(
                ui,
                p,
                p.warning,
                "Shield is a process authorization mechanism, NOT a complete operating-system sandbox. Strict sandbox mode remains disabled until OS isolation is verified.",
            );
            ui.add_enabled(
                false,
                egui::Checkbox::new(
                    &mut self.strict_sandbox_mode,
                    "Strict OS Sandbox Mode (Unavailable — requires verified OS isolation)",
                ),
            );
            ui.horizontal(|ui| {
                ui.label("Policy file:");
                ui.text_edit_singleline(&mut self.shield_policy_path);
            });
            ui.horizontal(|ui| {
                ui.label("Audit log:");
                ui.text_edit_singleline(&mut self.shield_audit_path);
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Inspect Default Policy").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Shield,
                        "shield default-policy",
                        vec!["shield".into(), "default-policy".into()],
                    );
                }
                if ui.button("Lint Policy").clicked() {
                    let pp = self.shield_policy_path.clone();
                    self.run_core_async(
                        AsyncJobKind::Shield,
                        "shield lint",
                        vec!["shield".into(), "lint".into(), pp],
                    );
                }
                if ui.button("Verify Audit Chain").clicked() {
                    let ap = self.shield_audit_path.clone();
                    self.run_core_async(
                        AsyncJobKind::Shield,
                        "shield audit-verify",
                        vec!["shield".into(), "audit-verify".into(), ap],
                    );
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label("Action:");
                ui.add(egui::TextEdit::singleline(&mut self.shield_action).desired_width(140.0));
                ui.label("Resource:");
                ui.text_edit_singleline(&mut self.shield_resource);
                if ui.button("Evaluate Action").clicked() {
                    let mut args = vec![
                        "shield".into(),
                        "evaluate".into(),
                        self.shield_action.clone(),
                        self.shield_resource.clone(),
                    ];
                    if PathBuf::from(&self.shield_policy_path).is_file() {
                        args.push("--policy".into());
                        args.push(self.shield_policy_path.clone());
                    }
                    self.run_core_async(AsyncJobKind::Shield, "shield evaluate", args);
                }
            });
            if !self.shield_output.is_empty() {
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("shield_out")
                    .max_height(240.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.shield_output);
                    });
            }
        });
    }

    fn render_opencode_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("OpenCode Integration (Loopback Only)")
                    .strong()
                    .color(p.primary),
            );
            m3_banner(
                ui,
                p,
                p.secondary,
                "Auth is read exclusively from OPENCODE_SERVER_PASSWORD or ORCHESTRA_OPENCODE_AUTH env vars and is never echoed in the UI or logs. Native Windows OpenCode is installed as opencode.cmd.",
            );
            ui.horizontal(|ui| {
                ui.label("Endpoint URL:");
                ui.text_edit_singleline(&mut self.opencode_url);
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Provider:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.opencode_provider).desired_width(130.0),
                );
                ui.label("Model:");
                ui.add(egui::TextEdit::singleline(&mut self.opencode_model).desired_width(190.0));
                ui.label("Session ID:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.opencode_session_id).desired_width(190.0),
                );
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Probe Status").clicked() {
                    let root_s = self.root.to_string_lossy().into_owned();
                    self.run_core_async(
                        AsyncJobKind::OpenCode,
                        "adapters status",
                        vec!["adapters".into(), "status".into(), "--root".into(), root_s],
                    );
                }
                if ui.button("Create Session").clicked() {
                    let mut args = vec![
                        "adapters".into(),
                        "opencode".into(),
                        "create".into(),
                        "--url".into(),
                        self.opencode_url.clone(),
                    ];
                    if !self.opencode_provider.trim().is_empty()
                        && !self.opencode_model.trim().is_empty()
                    {
                        args.push("--provider".into());
                        args.push(self.opencode_provider.trim().into());
                        args.push("--model".into());
                        args.push(self.opencode_model.trim().into());
                    }
                    self.run_core_async(AsyncJobKind::OpenCode, "opencode create", args);
                }
                let has_sess = !self.opencode_session_id.trim().is_empty();
                ui.add_enabled_ui(has_sess, |ui| {
                    if ui.button("Get Session").clicked() {
                        self.run_core_async(
                            AsyncJobKind::OpenCode,
                            "opencode get",
                            vec![
                                "adapters".into(),
                                "opencode".into(),
                                "get".into(),
                                "--url".into(),
                                self.opencode_url.clone(),
                                "--session".into(),
                                self.opencode_session_id.trim().into(),
                            ],
                        );
                    }
                    if ui.button("List Messages").clicked() {
                        self.run_core_async(
                            AsyncJobKind::OpenCode,
                            "opencode messages",
                            vec![
                                "adapters".into(),
                                "opencode".into(),
                                "messages".into(),
                                "--url".into(),
                                self.opencode_url.clone(),
                                "--session".into(),
                                self.opencode_session_id.trim().into(),
                            ],
                        );
                    }
                    if ui.button("Interrupt Remote Session").clicked() {
                        self.run_core_async(
                            AsyncJobKind::OpenCode,
                            "opencode interrupt",
                            vec![
                                "adapters".into(),
                                "opencode".into(),
                                "interrupt".into(),
                                "--url".into(),
                                self.opencode_url.clone(),
                                "--session".into(),
                                self.opencode_session_id.trim().into(),
                            ],
                        );
                    }
                    if ui.button("Delete Session").clicked() {
                        self.run_core_async(
                            AsyncJobKind::OpenCode,
                            "opencode delete",
                            vec![
                                "adapters".into(),
                                "opencode".into(),
                                "delete".into(),
                                "--url".into(),
                                self.opencode_url.clone(),
                                "--session".into(),
                                self.opencode_session_id.trim().into(),
                            ],
                        );
                    }
                    if !self.stream_active && ui.button("Stream Session (SSE)").clicked() {
                        self.start_sse_stream();
                    }
                    if self.stream_active && m3_danger_button(ui, p, "Stop SSE").clicked() {
                        self.stop_sse_stream();
                    }
                });
            });
            if !self.stream_buffer.is_empty() || self.stream_active {
                ui.separator();
                ui.label(
                    RichText::new(if self.stream_active {
                        "Live SSE Stream (receiving...)"
                    } else {
                        "Last SSE Stream Output"
                    })
                    .strong()
                    .color(p.tertiary),
                );
                egui::ScrollArea::vertical()
                    .id_salt("sse_live")
                    .max_height(140.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.stream_buffer);
                    });
            }
            ui.horizontal(|ui| {
                ui.label("Direct Prompt:");
                ui.text_edit_singleline(&mut self.opencode_prompt);
                let can_prompt = !self.opencode_session_id.trim().is_empty()
                    && !self.opencode_prompt.trim().is_empty()
                    && !self.async_busy;
                if m3_filled_button(ui, p, "Send Prompt", can_prompt).clicked() {
                    if !self.usage.try_reserve() {
                        let cap = self.usage.budget_max_requests.unwrap_or(0);
                        self.push_event(
                            "Budget Exhausted",
                            format!("Direct OpenCode prompt blocked: cap ({cap}) reached."),
                            true,
                        );
                        self.status = format!("Budget exhausted ({cap} requests)");
                    } else {
                        self.run_core_async(
                            AsyncJobKind::OpenCode,
                            "opencode prompt",
                            vec![
                                "adapters".into(),
                                "opencode".into(),
                                "prompt".into(),
                                "--url".into(),
                                self.opencode_url.clone(),
                                "--session".into(),
                                self.opencode_session_id.trim().into(),
                                "--text".into(),
                                self.opencode_prompt.clone(),
                                "--wait-ms".into(),
                                self.chat_wait_ms.to_string(),
                            ],
                        );
                    }
                }
            });
            if !self.opencode_output.is_empty() {
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("oc_out")
                    .max_height(240.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.opencode_output);
                    });
            }
        });
    }

    fn render_vex_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("VEX Verified Experience Workspace")
                    .strong()
                    .color(p.primary),
            );
            m3_banner(
                ui,
                p,
                p.tertiary,
                "LLM responses are never auto-promoted to verified_success. Recording a verified outcome requires an independent verifier name and evidence.",
            );
            ui.horizontal(|ui| {
                ui.label("Database path:");
                ui.text_edit_singleline(&mut self.vex_db_path);
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Stats").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Vex,
                        "vex stats",
                        vec!["vex".into(), "stats".into(), self.vex_db_path.clone()],
                    );
                }
                if ui.button("List Experiences").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Vex,
                        "vex list",
                        vec!["vex".into(), "list".into(), self.vex_db_path.clone()],
                    );
                }
                if ui.button("Verify Hash Chain").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Vex,
                        "vex verify",
                        vec!["vex".into(), "verify".into(), self.vex_db_path.clone()],
                    );
                }
            });
            ui.horizontal(|ui| {
                ui.label("Recommend for task:");
                ui.text_edit_singleline(&mut self.vex_query_task);
                if ui.button("Get Recommendations").clicked()
                    && !self.vex_query_task.trim().is_empty()
                {
                    self.run_core_async(
                        AsyncJobKind::Vex,
                        "vex recommend",
                        vec![
                            "vex".into(),
                            "recommend".into(),
                            self.vex_db_path.clone(),
                            self.vex_query_task.clone(),
                        ],
                    );
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Record ID:");
                ui.add(egui::TextEdit::singleline(&mut self.vex_target_id).desired_width(60.0));
                ui.label("Reason:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.vex_quarantine_reason)
                        .desired_width(140.0),
                );
                if ui.button("Quarantine").clicked() && !self.vex_target_id.trim().is_empty() {
                    self.run_core_async(
                        AsyncJobKind::Vex,
                        "vex quarantine",
                        vec![
                            "vex".into(),
                            "quarantine".into(),
                            self.vex_db_path.clone(),
                            self.vex_target_id.trim().into(),
                            "--reason".into(),
                            if self.vex_quarantine_reason.trim().is_empty() {
                                "manual quarantine".into()
                            } else {
                                self.vex_quarantine_reason.trim().into()
                            },
                        ],
                    );
                }
                if ui.button("Delete").clicked() && !self.vex_target_id.trim().is_empty() {
                    self.run_core_async(
                        AsyncJobKind::Vex,
                        "vex delete",
                        vec![
                            "vex".into(),
                            "delete".into(),
                            self.vex_db_path.clone(),
                            self.vex_target_id.trim().into(),
                        ],
                    );
                }
                ui.label("Expire > secs:");
                ui.add(egui::TextEdit::singleline(&mut self.vex_expire_secs).desired_width(80.0));
                if ui.button("Expire Unverified").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Vex,
                        "vex expire",
                        vec![
                            "vex".into(),
                            "expire".into(),
                            self.vex_db_path.clone(),
                            "--older-than-secs".into(),
                            self.vex_expire_secs.trim().into(),
                            "--keep-verified".into(),
                        ],
                    );
                }
            });
            if !self.vex_output.is_empty() {
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("vex_out")
                    .max_height(240.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.vex_output);
                    });
            }
        });
    }

    fn render_compute_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("Live Memory Utilization Trend (Measured)")
                    .strong()
                    .color(p.primary),
            );
            draw_sparkline(ui, p, &self.history.ram_used_pct, p.primary);
            ui.horizontal_wrapped(|ui| {
                let gpu_txt = self
                    .history
                    .gpu_name
                    .as_deref()
                    .unwrap_or("No discrete GPU reported by telemetry");
                let pwr_txt = self.history.power_w.as_deref().unwrap_or("Unavailable");
                ui.label(format!("GPU: {gpu_txt}"));
                ui.label(format!("| Power: {pwr_txt}"));
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ollama Local Models").clicked() {
                    self.run_advisory_cmd(
                        "ollama-models",
                        vec![
                            "ollama-models".into(),
                            "--url".into(),
                            self.ollama_url.trim().into(),
                        ],
                    );
                }
                if ui.button("Hardware Diagnostics").clicked() {
                    self.run_advisory_cmd("hardware", vec!["hardware".into()]);
                }
                if ui.button("Hardware Backends").clicked() {
                    self.run_advisory_cmd("hardware-backends", vec!["hardware-backends".into()]);
                }
                if ui.button("RTX 5080 Constrained Plan (14.5G)").clicked() {
                    self.run_advisory_cmd(
                        "constrain-plan",
                        vec![
                            "constrain-plan".into(),
                            "--profile".into(),
                            "rtx5080-constrained".into(),
                            "--topology".into(),
                            "dense".into(),
                            "--layers".into(),
                            "64".into(),
                            "--per-layer".into(),
                            "180".into(),
                            "--base".into(),
                            "7600".into(),
                            "--kv".into(),
                            "1024".into(),
                        ],
                    );
                }
                if ui.button("KV Budget (5.6G / 8K / 2 slots)").clicked() {
                    self.run_advisory_cmd(
                        "kv-budget",
                        vec!["kv-budget".into(), "5630".into(), "8192".into(), "2".into()],
                    );
                }
                if ui.button("Engine Advisor").clicked() {
                    self.run_advisory_cmd("engines", vec!["engines".into()]);
                }
            });
            ui.add_space(6.0);
            // LM Studio-style structured hardware cards (raw JSON collapsed by default).
            let ram_pct = format!("{:.1}%", self.history.latest() * 100.0);
            let avail_txt = self
                .history
                .avail_ram_mib
                .map(|m| format!("{:.1} GiB", m as f64 / 1024.0))
                .unwrap_or_else(|| "Unavailable".into());
            let vram_txt = self.history.vram_display();
            let temp_txt = self
                .history
                .temp_c
                .map(|t| format!("{t} C"))
                .unwrap_or_else(|| "Unavailable".into());
            ui.columns(4, |cols| {
                for (idx, (lbl, val, col)) in [
                    ("Host RAM Used", ram_pct.as_str(), p.primary),
                    ("Available RAM", avail_txt.as_str(), p.success),
                    ("Accelerator / VRAM", vram_txt.as_str(), p.tertiary),
                    ("GPU Temp", temp_txt.as_str(), p.secondary),
                ]
                .iter()
                .enumerate()
                {
                    egui::Frame::new()
                        .fill(p.surface_container_high)
                        .stroke(Stroke::new(1.0_f32, p.outline_variant))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(&mut cols[idx], |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(RichText::new(*lbl).size(11.0).color(p.on_surface_variant));
                            ui.label(RichText::new(*val).size(15.0).strong().color(*col));
                        });
                }
            });
            ui.add_space(4.0);
            ui.collapsing("Raw Telemetry JSON (Diagnostics)", |ui| {
                ui.monospace(&self.telemetry);
            });
        });
        ui.add_space(6.0);
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("AIE Model-Fit Calculator (Simulated — Hypothetical Profiles)")
                    .strong()
                    .color(p.primary),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label("Target:");
                for (label, id) in [
                    ("Iris Xe 16G (dev)", "intel-iris-xe-16g"),
                    ("5080 32G*", "rtx-5080-laptop-32g"),
                    ("5080 64G*", "rtx-5080-laptop-64g"),
                    ("5080 96G*", "rtx-5080-laptop-96g"),
                    ("Spark 64G*", "rtx-spark-64g"),
                    ("Spark 128G*", "rtx-spark-128g"),
                ] {
                    if ui.selectable_label(self.aie_target == id, label).clicked() {
                        self.aie_target = id.into();
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Params (B):");
                ui.add(egui::TextEdit::singleline(&mut self.aie_params_b).desired_width(60.0));
                ui.label("Quant:");
                ui.add(egui::TextEdit::singleline(&mut self.aie_quant).desired_width(80.0));
                if ui.button("Plan Model Fit").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Advisory,
                        "aie-plan",
                        vec![
                            "aie-plan".into(),
                            "--target".into(),
                            self.aie_target.trim().into(),
                            "--params-b".into(),
                            self.aie_params_b.trim().into(),
                            "--quant".into(),
                            self.aie_quant.trim().into(),
                            "--context".into(),
                            "16384".into(),
                        ],
                    );
                }
                if ui.button("AIE Backends").clicked() {
                    self.run_core_async(
                        AsyncJobKind::Advisory,
                        "aie-backends",
                        vec!["aie-backends".into()],
                    );
                }
            });
            ui.label(
                RichText::new(
                    "*Hypothetical targets are simulated planning profiles, not detected hardware.",
                )
                .size(11.0)
                .color(p.on_surface_variant),
            );
            ui.add_space(6.0);
            let (vram_g, ram_g, ssd_g) = match self.aie_target.as_str() {
                "intel-iris-xe-16g" => (0.0_f32, 15.3_f32, 0.0_f32),
                "rtx-5080-laptop-32g" => (15.92, 32.0, 0.0),
                "rtx-5080-laptop-64g" => (15.92, 64.0, 0.0),
                "rtx-5080-laptop-96g" => (15.92, 96.0, 0.0),
                "rtx-spark-64g" => (0.0, 64.0, 0.0),
                "rtx-spark-128g" => (0.0, 128.0, 0.0),
                _ => (0.0, 15.3, 0.0),
            };
            ui::components::render_memory_tier_bar(ui, p, vram_g, ram_g, ssd_g, "Simulated");
        });
        if !self.advisory.is_empty() {
            ui.add_space(6.0);
            m3_card(ui, p, |ui| {
                ui.label(RichText::new("Command Output").strong().color(p.secondary));
                egui::ScrollArea::vertical()
                    .id_salt("compute_adv")
                    .max_height(200.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.advisory);
                    });
            });
        }
    }

    fn render_kernel_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("Kernel, Routing, Optimizer & Self-Correction")
                    .strong()
                    .color(p.primary),
            );
            let default_task = if self.task.trim().is_empty() {
                "Audit backend API concurrency".to_string()
            } else {
                self.task.clone()
            };
            let ep = self.effort_profile.clone();
            let root_s = self.root.to_string_lossy().into_owned();
            ui.horizontal_wrapped(|ui| {
                if ui.button("Governor Plan (Live Hardware)").clicked() {
                    self.run_advisory_cmd(
                        "governor-plan",
                        vec![
                            "governor-plan".into(),
                            default_task.clone(),
                            "--profile".into(),
                            ep.clone(),
                            "--reasoning-supported".into(),
                        ],
                    );
                }
                if ui.button("Kernel Explainability Plan").clicked() {
                    self.run_advisory_cmd(
                        "kernel-plan",
                        vec![
                            "kernel-plan".into(),
                            default_task.clone(),
                            "--profile".into(),
                            ep.clone(),
                            "--reasoning-supported".into(),
                        ],
                    );
                }
                if ui.button("Preview Dynamic Route").clicked() {
                    self.run_advisory_cmd("route", vec!["route".into(), default_task.clone()]);
                }
                if ui.button("Cascade 9-Stage Plan").clicked() {
                    self.run_advisory_cmd(
                        "cascade-plan",
                        vec!["cascade-plan".into(), default_task.clone()],
                    );
                }
                if ui.button("Simulate Scheduler").clicked() {
                    self.run_advisory_cmd("simulate-scheduler", vec!["simulate-scheduler".into()]);
                }
                if ui.button("Optimizer Advice").clicked() {
                    self.run_advisory_cmd("optimize", vec!["optimize".into(), root_s.clone()]);
                }
                if ui.button("Live Residency State").clicked() {
                    self.run_advisory_cmd("residency", vec!["residency".into(), root_s.clone()]);
                }
                if ui.button("Failure Memory").clicked() {
                    self.run_advisory_cmd(
                        "failure-memory",
                        vec!["failure-memory".into(), root_s.clone()],
                    );
                }
                if ui.button("Calibration Check").clicked() {
                    self.run_advisory_cmd("calibration-check", vec!["calibration-check".into()]);
                }
                if ui.button("Model Fingerprints").clicked() {
                    self.run_advisory_cmd("fingerprints", vec!["fingerprints".into()]);
                }
            });
            if !self.advisory.is_empty() {
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("kernel_adv")
                    .max_height(260.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.advisory);
                    });
            }
        });
    }

    fn render_diagnostics_tab(&mut self, ui: &mut egui::Ui, p: M3Palette) {
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("Runtime Diagnostics & Legacy Job Launchers")
                    .strong()
                    .color(p.primary),
            );
            let core = core_path(&self.root);
            ui.monospace(format!("Version: v{}", env!("CARGO_PKG_VERSION")));
            ui.monospace(format!("Workspace root: {}", self.root.display()));
            ui.monospace(format!(
                "orchestra-core: {} ({})",
                core.display(),
                if core.is_file() { "found" } else { "MISSING" }
            ));
            ui.separator();
            ui.label(RichText::new("Repository path (for Review)").color(p.on_surface_variant));
            ui.text_edit_singleline(&mut self.repo);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(
                    &mut self.use_adaptive_controller,
                    "Adaptive Intelligence Controller",
                );
                ui.add(
                    egui::Slider::new(&mut self.reasoning_budget, 0..=2048)
                        .text("Reasoning Budget (legacy run)"),
                );
            });
            ui.horizontal_wrapped(|ui| {
                let can_run =
                    self.child.is_none() && !self.repo.is_empty() && !self.task.is_empty();
                if m3_filled_button(ui, p, "Run Orchestra Review", can_run).clicked() {
                    let mut run_args = vec![
                        "run".into(),
                        self.root.to_string_lossy().into_owned(),
                        self.repo.clone(),
                        self.task.clone(),
                        self.profile.clone(),
                    ];
                    if self.use_adaptive_controller {
                        run_args.push("--adaptive-controller".into());
                    }
                    self.launch_program(core_path(&self.root), run_args);
                }
                ui.add_enabled_ui(self.child.is_none(), |ui| {
                    if ui.button("Suggest Local Models").clicked() {
                        self.launch(vec!["model_recommend.py".into()]);
                    }
                    if ui.button("Evaluate Machine").clicked() {
                        self.launch(vec![
                            "preflight.py".into(),
                            "--report".into(),
                            "machine-report.json".into(),
                        ]);
                    }
                    if ui.button("Short Hardware Bench").clicked() {
                        self.launch(vec!["machine_bench.py".into(), "--run".into()]);
                    }
                });
            });
            ui.separator();
            ui.label(
                RichText::new("Latest Job Log (bounded 16 KiB)")
                    .strong()
                    .color(p.on_surface_variant),
            );
            if self.child.is_some() || self.log_dirty {
                let log = read_tail(self.root.join("desktop-run.log"));
                self.log_tail = String::from_utf8_lossy(&log).into_owned();
                self.log_dirty = false;
            }
            egui::ScrollArea::vertical()
                .id_salt("log_scroll")
                .max_height(180.0)
                .show(ui, |ui| {
                    ui.monospace(&self.log_tail);
                });
        });
    }
}

fn main() -> eframe::Result<()> {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        while let Ok(()) | Err(mpsc::TrySendError::Full(_)) = tx.try_send(telemetry()) {
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 720.0])
            .with_min_inner_size([860.0, 580.0]),
        ..Default::default()
    };
    let title = format!("AI Orchestra v{}", env!("CARGO_PKG_VERSION"));
    eframe::run_native(
        &title,
        options,
        Box::new(move |_| Ok(Box::new(App::new(root, rx)))),
    )
}

fn format_advisory_output(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Advisory output empty.".into();
    }
    if !(trimmed.starts_with('{') || trimmed.starts_with('[')) {
        return format!("Non-JSON advisory output: {trimmed}");
    }
    trimmed.to_string()
}

fn read_tail(path: PathBuf) -> Vec<u8> {
    use std::io::{Read, Seek, SeekFrom};
    let mut out = Vec::new();
    if let Ok(mut f) = std::fs::File::open(path) {
        if let Ok(m) = f.metadata() {
            let _ = f.seek(SeekFrom::Start(m.len().saturating_sub(16384)));
            let _ = f.take(16384).read_to_end(&mut out);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_tmp_dir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "orchestra-desktop-test-{tag}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn advisory_output_formatting_handles_json_empty_and_errors() {
        assert_eq!(format_advisory_output("   "), "Advisory output empty.");
        assert_eq!(
            format_advisory_output("{\"selected_engine\":\"llama.cpp\"}"),
            "{\"selected_engine\":\"llama.cpp\"}"
        );
        assert!(format_advisory_output("error text").starts_with("Non-JSON advisory output:"));
    }

    #[test]
    fn core_path_prefers_shared_release_target() {
        let root = unique_tmp_dir("core-path");
        let name = if cfg!(windows) {
            "orchestra-core.exe"
        } else {
            "orchestra-core"
        };
        assert_eq!(
            core_path(&root),
            root.join("rust-core/target/release").join(name)
        );
        let shared_dir = root.join("rust-target/release");
        std::fs::create_dir_all(&shared_dir).unwrap();
        std::fs::write(shared_dir.join(name), b"stub").unwrap();
        assert_eq!(core_path(&root), shared_dir.join(name));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn core_path_finds_binary_target_and_error_helpers_are_bounded() {
        let root = unique_tmp_dir("core-path-extra");
        let name = if cfg!(windows) {
            "orchestra-core.exe"
        } else {
            "orchestra-core"
        };
        let target = root.join("target/release");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join(name), b"stub").unwrap();
        assert_eq!(core_path(&root), target.join(name));
        let _ = std::fs::remove_dir_all(&root);

        assert_eq!(bounded_text("  hello  ", 10), "hello");
        assert_eq!(bounded_text("abcdefghij", 4), "abcd...");
        assert!(
            missing_core_message(std::path::Path::new("x/orchestra-core"))
                .contains("ORCHESTRA_CORE_BIN")
        );
    }

    #[test]
    fn read_tail_bounds_output_at_16kib() {
        let root = unique_tmp_dir("tail");
        let log = root.join("sample.log");
        let data = vec![b'A'; 20_000];
        std::fs::write(&log, &data).unwrap();
        let tail = read_tail(log);
        assert_eq!(tail.len(), 16384);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn job_lifecycle_handles_missing_binary_cleanly() {
        let root = unique_tmp_dir("lifecycle");
        let (_tx, rx) = mpsc::sync_channel(1);
        let mut app = App::new(root.clone(), rx);
        app.launch_program(PathBuf::from("nonexistent-orchestra-bin-xyz"), vec![]);
        assert!(app.child.is_none());
        assert_ne!(app.status, "Ready");
        assert_ne!(app.status, "Running background job; see Diagnostics log");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn control_tabs_have_distinct_labels() {
        let labels: std::collections::HashSet<&str> =
            ControlTab::ALL.iter().map(|t| t.label()).collect();
        assert_eq!(labels.len(), ControlTab::ALL.len());
    }

    #[test]
    fn telemetry_history_parses_and_bounds_samples() {
        let mut h = TelemetryHistory::default();
        for i in 0..40 {
            let sample = format!("{{\"total\": 16000, \"available\": {}}}", 8000 - i * 50);
            h.push_sample(&sample);
        }
        assert_eq!(h.ram_used_pct.len(), 30);
        assert!(h.latest() > 0.5 && h.latest() <= 1.0);
        assert_eq!(h.total_ram_mib, Some(16000));
    }

    #[test]
    fn material3_dark_and_light_palettes_have_distinct_hierarchy() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let pal = mode.palette();
            assert_ne!(pal.surface, pal.surface_container);
            assert_ne!(pal.surface_container, pal.surface_container_high);
            assert_ne!(pal.primary, pal.on_primary);
        }
        assert_ne!(
            ThemeMode::Dark.palette().surface,
            ThemeMode::Light.palette().surface
        );
        assert_eq!(ThemeMode::Dark.toggle(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.toggle(), ThemeMode::Dark);
    }

    #[test]
    fn vram_display_does_not_mislabel_non_nvidia_gpu_as_cpu_only() {
        let mut h = TelemetryHistory::default();
        h.push_sample(r#"{"total": 16000, "available": 8000, "gpu_name": "Intel Iris Xe"}"#);
        let disp = h.vram_display();
        assert!(!disp.contains("CPU-Only"));
        assert!(disp.contains("Intel Iris Xe"));
    }

    #[test]
    fn governor_args_and_result_parser_are_honest() {
        let pol = PathBuf::from("/nonexistent-policy.json");
        let aud = PathBuf::from("/tmp/audit.jsonl");
        let det_args = build_governor_run_args(
            "Compute 42 * 13",
            "balanced",
            false,
            "http://127.0.0.1:4099",
            "",
            "",
            15000,
            &pol,
            &aud,
        );
        assert!(!det_args.iter().any(|a| a == "--opencode-url"));

        let oc_args = build_governor_run_args(
            "Explain ownership",
            "deep",
            true,
            "http://127.0.0.1:4099",
            "ollama",
            "qwen3",
            5000,
            &pol,
            &aud,
        );
        assert!(oc_args.iter().any(|a| a == "--opencode-url"));
        assert!(oc_args.iter().any(|a| a == "--opencode-provider"));
        assert!(oc_args.iter().any(|a| a == "--opencode-model"));

        let det_json = r#"{
            "status": "completed",
            "answer": "546",
            "plan": {
                "admission": { "status": "admitted" },
                "execution": { "mode": "deterministic_zero_llm" }
            },
            "verification": { "performed": true, "verified": true, "method": "deterministic-recompute" }
        }"#;
        let (entry, evs) = parse_governor_result(
            1,
            "Compute 42 * 13",
            "balanced",
            det_json,
            "",
            12,
            false,
            false,
        );
        assert_eq!(entry.status, "completed");
        assert_eq!(entry.response, "546");
        assert!(entry.verification.starts_with("verified"));
        assert!(!evs.is_empty());

        let oc_json = r#"{
            "status": "completed",
            "answer": "draft",
            "plan": {
                "admission": { "status": "admitted" },
                "execution": { "mode": "local_cpu_shared_model" }
            },
            "shield_decision": { "effect": "allow" },
            "backend": { "session_id": "ses-1" },
            "verification": { "performed": false, "verified": false, "method": "none" }
        }"#;
        let (oc_entry, _) =
            parse_governor_result(2, "Explain", "balanced", oc_json, "", 55, false, false);
        assert!(oc_entry.verification.contains("unverified"));
        assert_eq!(oc_entry.shield_effect.as_deref(), Some("allow"));

        let (cancel_entry, cancel_evs) =
            parse_governor_result(3, "Wait", "balanced", "", "", 20, true, false);
        assert_eq!(cancel_entry.status, "cancelled");
        assert!(cancel_evs[0].1.contains("remote OpenCode"));
    }

    #[test]
    fn async_runner_handles_missing_binary_and_bounded_output() {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        spawn_async_command(
            42,
            AsyncJobKind::Advisory,
            "missing".into(),
            PathBuf::from("nonexistent-orchestra-desktop-bin-xyz"),
            vec![],
            std::env::temp_dir(),
            Duration::from_secs(2),
            cancel,
            tx,
        );
        let res = rx.recv_timeout(Duration::from_secs(5)).expect("result");
        assert_eq!(res.id, 42);
        assert!(!res.ok);
        assert!(res.stderr.contains("Failed to spawn"));

        let big = vec![b'x'; state::MAX_BOUNDED_OUTPUT_BYTES + 100];
        let bounded = state::bounded_bytes_to_string(&big, state::MAX_BOUNDED_OUTPUT_BYTES);
        assert!(bounded.contains("truncated at 64 KiB"));
    }

    #[test]
    fn usage_tracker_and_markdown_code_blocks_are_accurate() {
        let mut usage = UsageTracker::default();
        usage.record(&ChatEntry {
            id: 1,
            prompt: "2+2".into(),
            profile: "balanced".into(),
            backend_label: "deterministic_zero_llm".into(),
            status: "completed".into(),
            response: "4".into(),
            verification: "verified".into(),
            shield_effect: None,
            duration_ms: 5,
            error: None,
        });
        usage.record(&ChatEntry {
            id: 2,
            prompt: "x".into(),
            profile: "balanced".into(),
            backend_label: "local_cpu_shared_model".into(),
            status: "refused_runtime_unavailable".into(),
            response: String::new(),
            verification: "none".into(),
            shield_effect: None,
            duration_ms: 3,
            error: Some("refused".into()),
        });
        assert_eq!(usage.total_requests, 2);
        assert_eq!(usage.deterministic_zero_llm, 1);
        assert_eq!(usage.blocked_or_refused, 1);
        assert!(usage.summary().contains("Unknown"));

        let blocks = split_markdown_blocks("Intro line\n```rust\nfn main() {}\n```\nOutro");
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0], MessageBlock::Prose("Intro line".into()));
        assert_eq!(
            blocks[1],
            MessageBlock::Code {
                lang: "rust".into(),
                code: "fn main() {}".into()
            }
        );
        assert_eq!(blocks[2], MessageBlock::Prose("Outro".into()));
    }

    #[test]
    fn persistent_chat_store_and_budget_enforcement() {
        let dir = unique_tmp_dir("chat-store");
        let path = dir.join("chat-history.jsonl");
        let entries = vec![ChatEntry {
            id: 7,
            prompt: "Compute 6 * 7".into(),
            profile: "balanced".into(),
            backend_label: "deterministic_zero_llm".into(),
            status: "completed".into(),
            response: "42".into(),
            verification: "verified (deterministic-recompute)".into(),
            shield_effect: None,
            duration_ms: 4,
            error: None,
        }];
        save_chat_history_jsonl(&path, &entries).unwrap();
        let (loaded, skipped) = load_chat_history_jsonl(&path);
        assert_eq!(skipped, 0);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].response, "42");

        // Append a malformed line and verify graceful recovery.
        let mut raw = std::fs::read_to_string(&path).unwrap();
        raw.push_str("{not valid json\n");
        std::fs::write(&path, raw).unwrap();
        let (recovered, skipped2) = load_chat_history_jsonl(&path);
        assert_eq!(recovered.len(), 1);
        assert_eq!(skipped2, 1);

        let mut u = UsageTracker {
            budget_max_requests: Some(1),
            ..Default::default()
        };
        assert!(!u.budget_exhausted());
        u.record(&entries[0]);
        assert!(u.budget_exhausted());

        // Atomic reservation prevents concurrent overshoot.
        let mut r = UsageTracker {
            budget_max_requests: Some(2),
            ..Default::default()
        };
        assert!(r.try_reserve());
        assert!(r.try_reserve());
        assert!(!r.try_reserve());
        r.release();
        assert!(r.try_reserve());

        // Overwriting an existing file must succeed cleanly (Windows-safe bak-swap).
        save_chat_history_jsonl(&path, &entries).unwrap();
        let (reloaded, skipped3) = load_chat_history_jsonl(&path);
        assert_eq!(skipped3, 0);
        assert_eq!(reloaded.len(), 1);

        // Simulated interrupted swap: primary missing, .jsonl.bak present.
        let bak = path.with_extension("jsonl.bak");
        std::fs::rename(&path, &bak).unwrap();
        let (from_bak, skipped4) = load_chat_history_jsonl(&path);
        assert_eq!(skipped4, 0);
        assert_eq!(from_bak.len(), 1);
        assert_eq!(from_bak[0].response, "42");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn workflow_canvas_state_supports_add_delete_undo_redo() {
        let (_tx, rx) = mpsc::channel();
        let mut app = App::new(PathBuf::from("."), rx);
        assert_eq!(app.wf_nodes.len(), 4);
        assert_eq!(app.wf_edges.len(), 3);
        app.wf_undo
            .push((app.wf_nodes.clone(), app.wf_edges.clone(), app.wf_selected));
        app.wf_nodes.push((
            "n5-upper".into(),
            "Uppercase Transform".into(),
            "logic · text→text".into(),
            egui::vec2(850.0, 70.0),
        ));
        app.wf_edges.push((3, 4));
        assert_eq!(app.wf_nodes.len(), 5);
        assert_eq!(app.wf_edges.len(), 4);
        // Undo restores BOTH nodes AND edges atomically
        let (pn, pe, ps) = app.wf_undo.pop().unwrap();
        app.wf_redo
            .push((app.wf_nodes.clone(), app.wf_edges.clone(), app.wf_selected));
        app.wf_nodes = pn;
        app.wf_edges = pe;
        app.wf_selected = ps;
        assert_eq!(app.wf_nodes.len(), 4);
        assert_eq!(app.wf_edges.len(), 3);
        // Redo restores BOTH nodes AND edges atomically
        let (nn, ne, ns) = app.wf_redo.pop().unwrap();
        app.wf_nodes = nn;
        app.wf_edges = ne;
        app.wf_selected = ns;
        assert_eq!(app.wf_nodes.len(), 5);
        assert_eq!(app.wf_edges.len(), 4);
        assert_eq!(app.aie_target, "rtx-5080-laptop-64g");
    }
}
