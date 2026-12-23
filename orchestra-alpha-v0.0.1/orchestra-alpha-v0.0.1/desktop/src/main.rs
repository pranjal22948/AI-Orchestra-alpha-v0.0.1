/mnt/d/AI-Orchestra-Dev/workspace/AI-Orchestra/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/desktop/src/main.rs:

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

mod state;

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use state::{
    build_governor_run_args, parse_governor_result, spawn_async_command, AsyncJobKind,
    AsyncJobResult, ChatEntry, ControlTab, M3Palette, ObservatoryEvent, TelemetryHistory,
    ThemeMode, MAX_OBSERVATORY_EVENTS,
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
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(12);

    visuals.widgets.inactive.bg_fill = p.surface_container_high;
    visuals.widgets.inactive.weak_bg_fill = p.surface_container_high;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(18);

    visuals.widgets.hovered.bg_fill = p.primary_container;
    visuals.widgets.hovered.weak_bg_fill = p.primary_container;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(18);

    visuals.widgets.active.bg_fill = p.primary;
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.on_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(18);

    visuals.selection.bg_fill = p.primary_container;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.primary);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.window_margin = Margin::same(16);
    ctx.set_style(style);
}

fn m3_card(ui: &mut egui::Ui, p: M3Palette, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(p.surface_container)
        .stroke(Stroke::new(1.0_f32, p.outline_variant))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(16))
        .show(ui, add_contents);
}

fn m3_kpi_tile(ui: &mut egui::Ui, p: M3Palette, label: &str, value: &str, accent: Color32) {
    egui::Frame::new()
        .fill(p.surface_container_high)
        .stroke(Stroke::new(1.0_f32, p.outline_variant))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_min_width(132.0);
            ui.label(RichText::new(label).size(11.5).color(p.on_surface_variant));
            ui.label(RichText::new(value).size(17.0).strong().color(accent));
        });
}

fn m3_filled_button(ui: &mut egui::Ui, p: M3Palette, text: &str, enabled: bool) -> egui::Response {
    let btn = egui::Button::new(RichText::new(text).strong().color(p.on_primary))
        .fill(p.primary)
        .corner_radius(CornerRadius::same(20))
        .min_size(Vec2::new(0.0, 34.0));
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
    chat_use_opencode: bool,
    chat_wait_ms: u64,
    observatory: Vec<ObservatoryEvent>,
    next_event_seq: u64,
    // Shield Center state
    shield_policy_path: String,
    shield_audit_path: String,
    shield_action: String,
    shield_resource: String,
    shield_output: String,
    strict_sandbox_mode: bool,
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
}

impl App {
    fn new(root: PathBuf, rx: mpsc::Receiver<String>) -> Self {
        let (async_tx, async_rx) = mpsc::channel();
        let policy_default = root
            .join("config/shield-policy.example.json")
            .to_string_lossy()
            .into_owned();
        let audit_default = root
            .join("data/shield-audit.jsonl")
            .to_string_lossy()
            .into_owned();
        let vex_default = root.join("data/vex.sqlite").to_string_lossy().into_owned();
        Self {
            root,
            repo: String::new(),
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
            next_job_id: 1,
            pending_chat_prompt: None,
            chat_history: Vec::new(),
            chat_use_opencode: false,
            chat_wait_ms: 15_000,
            observatory: Vec::new(),
            next_event_seq: 1,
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

    fn cancel_async(&mut self) {
        if let Some(flag) = &self.async_cancel {
            flag.store(true, Ordering::Relaxed);
            self.status = "Cancelling local wait/process...".into();
        }
    }

    fn assign_output(&mut self, kind: &AsyncJobKind, text: String) {
        match kind {
            AsyncJobKind::Advisory | AsyncJobKind::GovernorChat => self.advisory = text,
            AsyncJobKind::Shield => self.shield_output = text,
            AsyncJobKind::OpenCode => self.opencode_output = text,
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
                    self.chat_history.push(entry);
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
        let policy_path = PathBuf::from(&self.shield_policy_path);
        let audit_path = PathBuf::from(&self.shield_audit_path);
        let args = build_governor_run_args(
            &prompt,
            &self.profile,
            self.chat_use_opencode,
            &self.opencode_url,
            &self.opencode_provider,
            &self.opencode_model,
            self.chat_wait_ms,
            &policy_path,
            &audit_path,
        );
        let id = self.next_job_id;
        self.pending_chat_prompt = Some((id, prompt, self.profile.clone()));
        let mode_label = if self.chat_use_opencode {
            "governor-run (opt-in OpenCode)"
        } else {
            "governor-run (deterministic / fail-closed)"
        };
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
        while let Ok(s) = self.rx.try_recv() {
            self.history.push_sample(&s);
            self.telemetry = s;
        }
        while let Ok(res) = self.async_rx.try_recv() {
            self.handle_async_result(res);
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

        // Material 3 Navigation Rail
        egui::SidePanel::left("m3_nav_rail")
            .exact_width(214.0)
            .frame(
                egui::Frame::new()
                    .fill(p.surface_container)
                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("AI ORCHESTRA")
                        .size(16.0)
                        .strong()
                        .color(p.primary),
                );
                ui.label(
                    RichText::new(format!("v{} • Apache-2.0", env!("CARGO_PKG_VERSION")))
                        .size(11.5)
                        .color(p.on_surface_variant),
                );
                ui.add_space(10.0);
                for t in ControlTab::ALL {
                    let selected = self.tab == t;
                    let fill = if selected {
                        p.primary_container
                    } else {
                        Color32::TRANSPARENT
                    };
                    let txt_col = if selected {
                        p.primary
                    } else {
                        p.on_surface_variant
                    };
                    let btn = egui::Button::new(RichText::new(t.label()).size(13.5).color(txt_col))
                        .fill(fill)
                        .stroke(if selected {
                            Stroke::new(1.0_f32, p.primary)
                        } else {
                            Stroke::NONE
                        })
                        .corner_radius(CornerRadius::same(20))
                        .min_size(Vec2::new(ui.available_width(), 34.0));
                    if ui.add(btn).clicked() {
                        self.tab = t;
                    }
                }
                ui.add_space(8.0);
                if ui
                    .button(format!("Theme: {} (Toggle)", self.theme.label()))
                    .clicked()
                {
                    self.theme = self.theme.toggle();
                    self.theme_applied = false;
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    egui::Frame::new()
                        .fill(p.surface_container_high)
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            let badge_col = if self.async_busy || self.child.is_some() {
                                p.tertiary
                            } else {
                                p.success
                            };
                            ui.label(
                                RichText::new(format!("● {}", bounded_text(&self.status, 42)))
                                    .size(11.5)
                                    .strong()
                                    .color(badge_col),
                            );
                            ui.label(
                                RichText::new("First Ideology:\nAgents are not models.")
                                    .size(10.5)
                                    .color(p.on_surface_variant),
                            );
                        });
                });
            });

        // Main Surface
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        RichText::new(self.tab.label())
                            .size(22.0)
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
                    });
                });
                ui.add_space(4.0);

                // KPI Metric Strip
                ui.horizontal_wrapped(|ui| {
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
                        .map(|t| format!("{t} °C"))
                        .unwrap_or_else(|| "N/A".into());
                    m3_kpi_tile(ui, p, "Host RAM Used", &ram_pct, p.primary);
                    m3_kpi_tile(ui, p, "Available RAM", &avail, p.success);
                    m3_kpi_tile(ui, p, "Free VRAM", &vram, p.tertiary);
                    m3_kpi_tile(ui, p, "GPU Temp", &temp, p.secondary);
                });
                ui.add_space(6.0);

                match self.tab {
                    ControlTab::Chat => self.render_chat_tab(ui, p),
                    ControlTab::Observatory => self.render_observatory_tab(ui, p),
                    ControlTab::Shield => self.render_shield_tab(ui, p),
                    ControlTab::OpenCode => self.render_opencode_tab(ui, p),
                    ControlTab::Vex => self.render_vex_tab(ui, p),
                    ControlTab::Compute => self.render_compute_tab(ui, p),
                    ControlTab::Kernel => self.render_kernel_tab(ui, p),
                    ControlTab::Diagnostics => self.render_diagnostics_tab(ui, p),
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
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new("Submit Task via Governor (`governor-run`)")
                    .strong()
                    .color(p.primary),
            );
            m3_banner(
                ui,
                p,
                p.primary,
                "Deterministic tasks (e.g. 'Compute 42 * 13') execute locally and are recomputed. Model-backed tasks require opting into OpenCode and passing Shield net.request policy. Responses are never simulated.",
            );
            ui.add_space(4.0);
            ui.label(RichText::new("Prompt").color(p.on_surface_variant));
            ui.text_edit_multiline(&mut self.task);
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_label("Profile")
                    .selected_text(&self.profile)
                    .show_ui(ui, |ui| {
                        for prof in ["eco", "balanced", "performance", "deep"] {
                            ui.selectable_value(&mut self.profile, prof.into(), prof);
                        }
                    });
                ui.checkbox(
                    &mut self.chat_use_opencode,
                    "Opt-in OpenCode backend (Shield-gated)",
                );
            });
            if self.chat_use_opencode {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Endpoint:");
                    ui.text_edit_singleline(&mut self.opencode_url);
                    ui.label("Provider:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.opencode_provider)
                            .desired_width(110.0),
                    );
                    ui.label("Model:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.opencode_model).desired_width(150.0),
                    );
                });
            }
            ui.label(
                RichText::new(
                    "Context window override & reasoning budget override: unavailable on governor-run CLI (shown explicitly rather than silently ignored).",
                )
                .size(11.5)
                .color(p.on_surface_variant),
            );
            ui.horizontal_wrapped(|ui| {
                let can_send = !self.async_busy && !self.task.trim().is_empty();
                if m3_filled_button(ui, p, "Send Task", can_send).clicked() {
                    self.submit_chat();
                }
                if self.async_busy && m3_danger_button(ui, p, "Stop Local Wait").clicked() {
                    self.cancel_async();
                }
                if !self.chat_history.is_empty() && ui.button("Clear History").clicked() {
                    self.chat_history.clear();
                }
            });
        });

        ui.add_space(6.0);
        m3_card(ui, p, |ui| {
            ui.label(
                RichText::new(format!(
                    "Conversation History ({})",
                    self.chat_history.len()
                ))
                .strong()
                .color(p.secondary),
            );
            if self.chat_history.is_empty() {
                ui.label(
                    RichText::new("No tasks submitted yet. Try: Compute 42 * 13")
                        .color(p.on_surface_variant),
                );
            } else {
                for entry in self.chat_history.iter().rev() {
                    egui::Frame::new()
                        .fill(p.surface_container_high)
                        .stroke(Stroke::new(1.0_f32, p.outline_variant))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!("#{}", entry.id))
                                        .strong()
                                        .color(p.primary),
                                );
                                let sc = if entry.status == "completed" {
                                    p.success
                                } else {
                                    p.warning
                                };
                                ui.label(RichText::new(&entry.status).strong().color(sc));
                                ui.label(
                                    RichText::new(format!(
                                        "mode={} | profile={} | {} ms",
                                        entry.backend_label, entry.profile, entry.duration_ms
                                    ))
                                    .size(11.5)
                                    .color(p.on_surface_variant),
                                );
                                if let Some(ref eff) = entry.shield_effect {
                                    ui.label(
                                        RichText::new(format!("shield={eff}"))
                                            .size(11.5)
                                            .color(p.tertiary),
                                    );
                                }
                            });
                            ui.label(RichText::new(format!("Prompt: {}", entry.prompt)).strong());
                            if !entry.response.is_empty() {
                                ui.monospace(&entry.response);
                            }
                            if let Some(ref err) = entry.error {
                                ui.label(
                                    RichText::new(format!("Error / Reason: {err}"))
                                        .color(p.warning),
                                );
                            }
                            ui.label(
                                RichText::new(format!("Verification: {}", entry.verification))
                                    .size(11.5)
                                    .color(p.on_surface_variant),
                            );
                        });
                    ui.add_space(4.0);
                }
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
            });
            m3_banner(
                ui,
                p,
                p.secondary,
                "Only actual events reported by Orchestra are shown. No synthetic progress percentages, tool activity, or fake reasoning traces are invented.",
            );
            ui.add_space(4.0);
            if self.observatory.is_empty() {
                ui.label(
                    RichText::new("No execution events yet. Submit a task in AI Chat or run a Shield/OpenCode/VEX check.")
                        .color(p.on_surface_variant),
                );
            } else {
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
                });
            });
            ui.horizontal(|ui| {
                ui.label("Direct Prompt:");
                ui.text_edit_singleline(&mut self.opencode_prompt);
                let can_prompt = !self.opencode_session_id.trim().is_empty()
                    && !self.opencode_prompt.trim().is_empty();
                if m3_filled_button(ui, p, "Send Prompt", can_prompt).clicked() {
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
            ui.separator();
            ui.label(
                RichText::new("Raw Telemetry Snapshot")
                    .size(12.0)
                    .color(p.on_surface_variant),
            );
            ui.monospace(&self.telemetry);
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
}
/mnt/d/AI-Orchestra-Dev/workspace/AI-Orchestra/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/desktop/src/state.rs:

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
    surface: Color32::from_rgb(14, 17, 23),
    surface_container: Color32::from_rgb(22, 27, 38),
    surface_container_high: Color32::from_rgb(31, 38, 54),
    outline_variant: Color32::from_rgb(47, 57, 78),
    primary: Color32::from_rgb(168, 199, 250),
    on_primary: Color32::from_rgb(6, 46, 111),
    primary_container: Color32::from_rgb(27, 58, 107),
    secondary: Color32::from_rgb(194, 231, 255),
    tertiary: Color32::from_rgb(208, 188, 255),
    success: Color32::from_rgb(109, 213, 140),
    warning: Color32::from_rgb(253, 214, 99),
    error_container: Color32::from_rgb(140, 29, 24),
    on_surface: Color32::from_rgb(227, 232, 242),
    on_surface_variant: Color32::from_rgb(160, 172, 194),
    code_bg: Color32::from_rgb(10, 13, 19),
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
    Chat,
    Observatory,
    Shield,
    OpenCode,
    Vex,
    Compute,
    Kernel,
    Diagnostics,
}

impl ControlTab {
    pub const ALL: [Self; 8] = [
        Self::Chat,
        Self::Observatory,
        Self::Shield,
        Self::OpenCode,
        Self::Vex,
        Self::Compute,
        Self::Kernel,
        Self::Diagnostics,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Chat => "AI Chat",
            Self::Observatory => "Observatory",
            Self::Shield => "Shield Center",
            Self::OpenCode => "OpenCode",
            Self::Vex => "VEX Experience",
            Self::Compute => "Compute & GPU",
            Self::Kernel => "Kernel & Optimizer",
            Self::Diagnostics => "Diagnostics",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AsyncJobKind {
    GovernorChat,
    Advisory,
    Shield,
    OpenCode,
    Vex,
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

    let status = extract_json_string(raw_stdout, "status").unwrap_or_else(|| "error".into());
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
