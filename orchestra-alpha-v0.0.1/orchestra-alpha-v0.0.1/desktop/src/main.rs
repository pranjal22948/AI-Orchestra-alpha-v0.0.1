// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra 2.0 — Material 3 Desktop Control Center.
//!
//! Built in pure egui 0.31 with a Material 3 (Material You) tonal dark design
//! system: navigation rail, elevated rounded cards, live vector sparkline,
//! KPI metric tiles, Adaptive Intelligence Kernel controls, and Self-Correction
//! diagnostics — with zero extra dependencies and 0 RustSec advisories.

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

// Material 3 Expressive Dark Tonal Palette
const M3_SURFACE: Color32 = Color32::from_rgb(14, 17, 23);
const M3_SURFACE_CONTAINER: Color32 = Color32::from_rgb(22, 27, 38);
const M3_SURFACE_CONTAINER_HIGH: Color32 = Color32::from_rgb(31, 38, 54);
const M3_OUTLINE_VARIANT: Color32 = Color32::from_rgb(47, 57, 78);
const M3_PRIMARY: Color32 = Color32::from_rgb(168, 199, 250);
const M3_ON_PRIMARY: Color32 = Color32::from_rgb(6, 46, 111);
const M3_PRIMARY_CONTAINER: Color32 = Color32::from_rgb(27, 58, 107);
const M3_SECONDARY: Color32 = Color32::from_rgb(194, 231, 255);
const M3_TERTIARY: Color32 = Color32::from_rgb(208, 188, 255);
const M3_SUCCESS: Color32 = Color32::from_rgb(109, 213, 140);
const M3_ERROR_CONTAINER: Color32 = Color32::from_rgb(140, 29, 24);
const M3_ON_SURFACE: Color32 = Color32::from_rgb(227, 232, 242);
const M3_ON_SURFACE_VARIANT: Color32 = Color32::from_rgb(160, 172, 194);

fn apply_material3_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = M3_SURFACE;
    visuals.window_fill = M3_SURFACE_CONTAINER;
    visuals.extreme_bg_color = Color32::from_rgb(10, 13, 19);
    visuals.faint_bg_color = M3_SURFACE_CONTAINER;
    visuals.override_text_color = Some(M3_ON_SURFACE);

    visuals.widgets.noninteractive.bg_fill = M3_SURFACE_CONTAINER;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, M3_OUTLINE_VARIANT);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(12);

    visuals.widgets.inactive.bg_fill = M3_SURFACE_CONTAINER_HIGH;
    visuals.widgets.inactive.weak_bg_fill = M3_SURFACE_CONTAINER_HIGH;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, M3_OUTLINE_VARIANT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(18);

    visuals.widgets.hovered.bg_fill = M3_PRIMARY_CONTAINER;
    visuals.widgets.hovered.weak_bg_fill = M3_PRIMARY_CONTAINER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, M3_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(18);

    visuals.widgets.active.bg_fill = M3_PRIMARY;
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, M3_ON_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(18);

    visuals.selection.bg_fill = M3_PRIMARY_CONTAINER;
    visuals.selection.stroke = Stroke::new(1.0, M3_PRIMARY);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.window_margin = Margin::same(16);
    ctx.set_style(style);
}

fn m3_card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(M3_SURFACE_CONTAINER)
        .stroke(Stroke::new(1.0, M3_OUTLINE_VARIANT))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(16))
        .show(ui, add_contents);
}

fn m3_kpi_tile(ui: &mut egui::Ui, label: &str, value: &str, accent: Color32) {
    egui::Frame::new()
        .fill(M3_SURFACE_CONTAINER_HIGH)
        .stroke(Stroke::new(1.0, M3_OUTLINE_VARIANT))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_min_width(132.0);
            ui.label(RichText::new(label).size(11.5).color(M3_ON_SURFACE_VARIANT));
            ui.label(RichText::new(value).size(18.0).strong().color(accent));
        });
}

fn m3_filled_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> egui::Response {
    let btn = egui::Button::new(RichText::new(text).strong().color(M3_ON_PRIMARY))
        .fill(M3_PRIMARY)
        .corner_radius(CornerRadius::same(20))
        .min_size(Vec2::new(0.0, 34.0));
    ui.add_enabled(enabled, btn)
}

fn m3_danger_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(text).strong().color(M3_ON_SURFACE))
        .fill(M3_ERROR_CONTAINER)
        .corner_radius(CornerRadius::same(20))
        .min_size(Vec2::new(0.0, 34.0));
    ui.add(btn)
}

fn draw_sparkline(ui: &mut egui::Ui, samples: &[f32], accent: Color32) {
    let desired = Vec2::new(ui.available_width().max(220.0), 64.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(10), Color32::from_rgb(12, 16, 24));
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, M3_OUTLINE_VARIANT),
        egui::StrokeKind::Inside,
    );
    if samples.len() < 2 {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Collecting telemetry samples...",
            egui::FontId::proportional(12.0),
            M3_ON_SURFACE_VARIANT,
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
        painter.line_segment([pair[0], pair[1]], Stroke::new(2.2, accent));
    }
    if let Some(&last) = pts.last() {
        painter.circle_filled(last, 3.8, M3_SECONDARY);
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

/// Candidate locations for the orchestra-core binary, most specific first.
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
    // Fallback preserves the historical crate-local release path so the UI can
    // report the exact missing binary location.
    root.join("rust-core/target/release")
        .join(if cfg!(windows) {
            "orchestra-core.exe"
        } else {
            "orchestra-core"
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ControlTab {
    Overview,
    RoutingScheduler,
    Optimizer,
    SelfCorrection,
    Diagnostics,
}

impl ControlTab {
    fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview & Run",
            Self::RoutingScheduler => "Kernel & Routing",
            Self::Optimizer => "Optimizer & Pareto",
            Self::SelfCorrection => "Self-Correction",
            Self::Diagnostics => "Diagnostics",
        }
    }
}

#[derive(Clone, Debug, Default)]
struct TelemetryHistory {
    ram_used_pct: Vec<f32>,
    total_ram_mib: Option<u64>,
    avail_ram_mib: Option<u64>,
    vram_free_mib: Option<u64>,
    temp_c: Option<u64>,
}

impl TelemetryHistory {
    fn push_sample(&mut self, json_str: &str) {
        self.total_ram_mib = extract_json_u64(json_str, "\"total\"");
        self.avail_ram_mib = extract_json_u64(json_str, "\"available\"");
        self.vram_free_mib = extract_json_u64(json_str, "\"vram_free\"");
        self.temp_c = extract_json_u64(json_str, "\"temperature\"");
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

    fn latest(&self) -> f32 {
        self.ram_used_pct.last().copied().unwrap_or(0.0)
    }
}

fn extract_json_u64(s: &str, key: &str) -> Option<u64> {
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

struct App {
    root: PathBuf,
    repo: String,
    task: String,
    profile: String,
    effort_profile: String,
    reasoning_budget: u32,
    use_adaptive_controller: bool,
    tab: ControlTab,
    rx: mpsc::Receiver<String>,
    telemetry: String,
    history: TelemetryHistory,
    advisory: String,
    child: Option<Child>,
    status: String,
    log_tail: String,
    log_dirty: bool,
    theme_applied: bool,
}

impl App {
    fn run_advisory_cmd(&mut self, args: &[&str]) {
        let core = core_path(&self.root);
        if !core.is_file() {
            self.advisory = missing_core_message(&core);
            return;
        }
        match Command::new(&core)
            .args(args)
            .current_dir(&self.root)
            .output()
        {
            Ok(o) if o.status.success() => {
                let out = String::from_utf8_lossy(&o.stdout).into_owned();
                self.advisory = format_advisory_output(&out);
            }
            Ok(o) => {
                let code = o
                    .status
                    .code()
                    .map_or_else(|| "signal".to_string(), |c| c.to_string());
                let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
                let stdout = String::from_utf8_lossy(&o.stdout).into_owned();
                let detail = if stderr.trim().is_empty() {
                    stdout
                } else {
                    stderr
                };
                self.advisory = format!(
                    "Advisory command failed (exit {code}): {}",
                    bounded_text(&detail, 600)
                );
            }
            Err(e) => {
                self.advisory = format!("Advisory command unavailable: {e} ({})", core.display());
            }
        }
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
                self.status = "Running; see log below".into();
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    fn stop_child(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
            self.log_dirty = true;
            self.status = "Stopped by user".into();
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if !self.theme_applied {
            apply_material3_theme(ctx);
            self.theme_applied = true;
        }
        while let Ok(s) = self.rx.try_recv() {
            self.history.push_sample(&s);
            self.telemetry = s;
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
            .exact_width(210.0)
            .frame(
                egui::Frame::new()
                    .fill(M3_SURFACE_CONTAINER)
                    .stroke(Stroke::new(1.0, M3_OUTLINE_VARIANT))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("AI ORCHESTRA")
                        .size(16.0)
                        .strong()
                        .color(M3_PRIMARY),
                );
                ui.label(
                    RichText::new(format!("v{} • Apache-2.0", env!("CARGO_PKG_VERSION")))
                        .size(11.5)
                        .color(M3_ON_SURFACE_VARIANT),
                );
                ui.add_space(12.0);
                for t in [
                    ControlTab::Overview,
                    ControlTab::RoutingScheduler,
                    ControlTab::Optimizer,
                    ControlTab::SelfCorrection,
                    ControlTab::Diagnostics,
                ] {
                    let selected = self.tab == t;
                    let fill = if selected {
                        M3_PRIMARY_CONTAINER
                    } else {
                        Color32::TRANSPARENT
                    };
                    let txt_col = if selected {
                        M3_PRIMARY
                    } else {
                        M3_ON_SURFACE_VARIANT
                    };
                    let btn = egui::Button::new(RichText::new(t.label()).size(13.5).color(txt_col))
                        .fill(fill)
                        .stroke(if selected {
                            Stroke::new(1.0, M3_PRIMARY)
                        } else {
                            Stroke::NONE
                        })
                        .corner_radius(CornerRadius::same(20))
                        .min_size(Vec2::new(ui.available_width(), 36.0));
                    if ui.add(btn).clicked() {
                        self.tab = t;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    egui::Frame::new()
                        .fill(M3_SURFACE_CONTAINER_HIGH)
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            let badge_col = if self.child.is_some() {
                                M3_TERTIARY
                            } else {
                                M3_SUCCESS
                            };
                            ui.label(
                                RichText::new(format!("● {}", self.status))
                                    .size(12.0)
                                    .strong()
                                    .color(badge_col),
                            );
                            ui.label(
                                RichText::new("First Ideology:\nAgents are not models.")
                                    .size(11.0)
                                    .color(M3_ON_SURFACE_VARIANT),
                            );
                        });
                });
            });

        // Material 3 Main Surface
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        RichText::new(self.tab.label())
                            .size(22.0)
                            .strong()
                            .color(M3_ON_SURFACE),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Web Dashboard").clicked() {
                            let _ = Command::new(python())
                                .args(["-m", "webbrowser", "http://127.0.0.1:8765"])
                                .spawn();
                        }
                        if self.child.is_some() && m3_danger_button(ui, "Stop Job").clicked() {
                            self.stop_child();
                        }
                    });
                });
                ui.add_space(6.0);

                // KPI Metric Strip
                ui.horizontal_wrapped(|ui| {
                    let ram_pct = format!("{:.1}%", self.history.latest() * 100.0);
                    let avail = self
                        .history
                        .avail_ram_mib
                        .map(|m| format!("{:.1} GiB", m as f64 / 1024.0))
                        .unwrap_or_else(|| "N/A".into());
                    let vram = self
                        .history
                        .vram_free_mib
                        .map(|m| format!("{:.1} GiB", m as f64 / 1024.0))
                        .unwrap_or_else(|| "CPU-Only".into());
                    let temp = self
                        .history
                        .temp_c
                        .map(|t| format!("{t} °C"))
                        .unwrap_or_else(|| "N/A".into());
                    m3_kpi_tile(ui, "Host RAM Used", &ram_pct, M3_PRIMARY);
                    m3_kpi_tile(ui, "Available RAM", &avail, M3_SUCCESS);
                    m3_kpi_tile(ui, "Free VRAM", &vram, M3_TERTIARY);
                    m3_kpi_tile(ui, "GPU Temp", &temp, M3_SECONDARY);
                });
                ui.add_space(6.0);

                // Tab-specific Material 3 Card
                m3_card(ui, |ui| match self.tab {
                    ControlTab::Overview => {
                        ui.label(
                            RichText::new("Live Memory Utilization Trend")
                                .strong()
                                .color(M3_PRIMARY),
                        );
                        draw_sparkline(ui, &self.history.ram_used_pct, M3_PRIMARY);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Raw Telemetry Snapshot")
                                .size(12.0)
                                .color(M3_ON_SURFACE_VARIANT),
                        );
                        ui.monospace(&self.telemetry);
                    }
                    ControlTab::RoutingScheduler => {
                        ui.label(
                            RichText::new("Autonomous Kernel & Dynamic DAG Controls")
                                .strong()
                                .color(M3_PRIMARY),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Kernel Explainability Plan").clicked() {
                                let t = if self.task.trim().is_empty() {
                                    "Audit backend API concurrency".to_string()
                                } else {
                                    self.task.clone()
                                };
                                let ep = self.effort_profile.clone();
                                self.run_advisory_cmd(&[
                                    "kernel-plan",
                                    &t,
                                    "--profile",
                                    &ep,
                                    "--reasoning-supported",
                                ]);
                            }
                            if ui.button("Adaptive Intelligence Plan").clicked() {
                                let t = if self.task.trim().is_empty() {
                                    "Audit backend API concurrency".to_string()
                                } else {
                                    self.task.clone()
                                };
                                let out_s = self.reasoning_budget.max(256).to_string();
                                let ep = self.effort_profile.clone();
                                self.run_advisory_cmd(&[
                                    "intelligence-plan",
                                    &t,
                                    "--profile",
                                    &ep,
                                    "--output",
                                    &out_s,
                                    "--reasoning-supported",
                                ]);
                            }
                            if ui.button("Preview Dynamic Route").clicked() {
                                let t = if self.task.trim().is_empty() {
                                    "Audit backend API concurrency".to_string()
                                } else {
                                    self.task.clone()
                                };
                                self.run_advisory_cmd(&["route", &t]);
                            }
                            if ui.button("Scheduler Trace").clicked() {
                                let tp = self.root.join("data/rust/scheduler-trace.json");
                                self.advisory = std::fs::read_to_string(tp)
                                    .unwrap_or_else(|_| "No scheduler trace recorded yet.".into());
                            }
                            if ui.button("Simulate Scheduler").clicked() {
                                self.run_advisory_cmd(&["simulate-scheduler"]);
                            }
                        });
                    }
                    ControlTab::Optimizer => {
                        ui.label(
                            RichText::new("Closed-Loop Optimizer, Pareto & Model Residency")
                                .strong()
                                .color(M3_PRIMARY),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Optimizer Advice").clicked() {
                                let root_s = self.root.to_string_lossy().into_owned();
                                self.run_advisory_cmd(&["optimize", &root_s]);
                            }
                            if ui.button("Closed-Loop Tune (Balanced)").clicked() {
                                let root_s = self.root.to_string_lossy().into_owned();
                                self.run_advisory_cmd(&["tune", &root_s, "--profile", "balanced"]);
                            }
                            if ui.button("Live Residency State").clicked() {
                                let root_s = self.root.to_string_lossy().into_owned();
                                self.run_advisory_cmd(&["residency", &root_s]);
                            }
                            if ui.button("Engine Advisor").clicked() {
                                self.run_advisory_cmd(&["engines"]);
                            }
                        });
                    }
                    ControlTab::SelfCorrection => {
                        ui.label(
                            RichText::new("Self-Reflection, Failure Memory & System Health")
                                .strong()
                                .color(M3_TERTIARY),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Failure Memory Patterns").clicked() {
                                let root_s = self.root.to_string_lossy().into_owned();
                                self.run_advisory_cmd(&["failure-memory", &root_s]);
                            }
                            if ui.button("Kernel Explainability Plan").clicked() {
                                let t = if self.task.trim().is_empty() {
                                    "Audit authentication sandbox and fix deadlock".to_string()
                                } else {
                                    self.task.clone()
                                };
                                let ep = self.effort_profile.clone();
                                self.run_advisory_cmd(&[
                                    "kernel-plan",
                                    &t,
                                    "--profile",
                                    &ep,
                                    "--reasoning-supported",
                                ]);
                            }
                            if ui.button("Cascade 9-Stage Plan").clicked() {
                                let t = if self.task.trim().is_empty() {
                                    "Compute 42 * 13".to_string()
                                } else {
                                    self.task.clone()
                                };
                                self.run_advisory_cmd(&["cascade-plan", &t]);
                            }
                            if ui.button("Calibration Check").clicked() {
                                self.run_advisory_cmd(&["calibration-check"]);
                            }
                            if ui.button("Model Fingerprints").clicked() {
                                self.run_advisory_cmd(&["fingerprints"]);
                            }
                        });
                    }
                    ControlTab::Diagnostics => {
                        ui.label(
                            RichText::new("Hardware Abstraction & RTX 5080 Constrained Planning")
                                .strong()
                                .color(M3_PRIMARY),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Hardware Diagnostics").clicked() {
                                self.run_advisory_cmd(&["hardware"]);
                            }
                            if ui.button("Hardware Backends").clicked() {
                                self.run_advisory_cmd(&["hardware-backends"]);
                            }
                            if ui.button("RTX 5080 Constrained Plan (14.5G)").clicked() {
                                // Flags must match `orchestra-core constrain-plan --profile NAME ...`.
                                self.run_advisory_cmd(&[
                                    "constrain-plan",
                                    "--profile",
                                    "rtx5080-constrained",
                                    "--topology",
                                    "dense",
                                    "--layers",
                                    "64",
                                    "--per-layer",
                                    "180",
                                    "--base",
                                    "7600",
                                    "--kv",
                                    "1024",
                                ]);
                            }
                            if ui.button("KV Budget (5.6G / 8K / 2 slots)").clicked() {
                                self.run_advisory_cmd(&["kv-budget", "5630", "8192", "2"]);
                            }
                            if ui.button("Governor Plan (Live Hardware)").clicked() {
                                let t = if self.task.trim().is_empty() {
                                    "Audit authentication sandbox and fix deadlock".to_string()
                                } else {
                                    self.task.clone()
                                };
                                let ep = self.effort_profile.clone();
                                self.run_advisory_cmd(&[
                                    "governor-plan",
                                    &t,
                                    "--profile",
                                    &ep,
                                    "--reasoning-supported",
                                ]);
                            }
                            if ui.button("Adapter Status (No Probe)").clicked() {
                                let root_s = self.root.to_string_lossy().into_owned();
                                self.run_advisory_cmd(&[
                                    "adapters",
                                    "status",
                                    "--root",
                                    &root_s,
                                    "--no-probe",
                                ]);
                            }
                            if ui.button("VEX Statistics").clicked() {
                                let db = self
                                    .root
                                    .join("data/vex.sqlite")
                                    .to_string_lossy()
                                    .into_owned();
                                self.run_advisory_cmd(&["vex", "stats", &db]);
                            }
                        });
                    }
                });

                if !self.advisory.is_empty() {
                    ui.add_space(4.0);
                    m3_card(ui, |ui| {
                        ui.label(
                            RichText::new("Live Advisory & Kernel Output")
                                .strong()
                                .color(M3_SECONDARY),
                        );
                        egui::ScrollArea::vertical()
                            .id_salt("advisory_scroll")
                            .max_height(150.0)
                            .show(ui, |ui| {
                                ui.monospace(&self.advisory);
                            });
                    });
                }

                ui.add_space(6.0);
                // Interactive Task Workspace Card
                m3_card(ui, |ui| {
                    ui.label(
                        RichText::new("Interactive Task Workspace")
                            .strong()
                            .color(M3_PRIMARY),
                    );
                    ui.label(RichText::new("Repository path").color(M3_ON_SURFACE_VARIANT));
                    ui.text_edit_singleline(&mut self.repo);
                    ui.label(RichText::new("Task prompt").color(M3_ON_SURFACE_VARIANT));
                    ui.text_edit_multiline(&mut self.task);
                    ui.horizontal_wrapped(|ui| {
                        egui::ComboBox::from_label("Operating Profile")
                            .selected_text(&self.profile)
                            .show_ui(ui, |ui| {
                                for p in [
                                    "eco",
                                    "balanced",
                                    "performance",
                                    "deep",
                                    "cyber-lab",
                                    "gaming",
                                ] {
                                    ui.selectable_value(&mut self.profile, p.into(), p);
                                }
                            });
                        egui::ComboBox::from_label("Effort / Energy")
                            .selected_text(&self.effort_profile)
                            .show_ui(ui, |ui| {
                                for ep in [
                                    "balanced",
                                    "fast",
                                    "quality",
                                    "min-energy",
                                    "min-memory",
                                    "battery",
                                ] {
                                    ui.selectable_value(&mut self.effort_profile, ep.into(), ep);
                                }
                            });
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(
                            &mut self.use_adaptive_controller,
                            "Adaptive Intelligence Controller",
                        );
                        ui.add(
                            egui::Slider::new(&mut self.reasoning_budget, 0..=2048)
                                .text("Reasoning Budget (tok)"),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        let can_run =
                            self.child.is_none() && !self.repo.is_empty() && !self.task.is_empty();
                        if m3_filled_button(ui, "Run Orchestra Review", can_run).clicked() {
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
                });

                ui.add_space(6.0);
                // Job Log Card
                m3_card(ui, |ui| {
                    ui.label(
                        RichText::new("Latest Job Log (bounded 16 KiB)")
                            .strong()
                            .color(M3_ON_SURFACE_VARIANT),
                    );
                    if self.child.is_some() || self.log_dirty {
                        let log = read_tail(self.root.join("desktop-run.log"));
                        self.log_tail = String::from_utf8_lossy(&log).into_owned();
                        self.log_dirty = false;
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("log_scroll")
                        .max_height(110.0)
                        .show(ui, |ui| {
                            ui.monospace(&self.log_tail);
                        });
                });
            });
        });

        let repaint_secs = if self.child.is_some() { 1 } else { 3 };
        ctx.request_repaint_after(Duration::from_secs(repaint_secs));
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
            .with_inner_size([960.0, 640.0])
            .with_min_inner_size([840.0, 560.0]),
        ..Default::default()
    };
    let title = format!("AI Orchestra v{}", env!("CARGO_PKG_VERSION"));
    eframe::run_native(
        &title,
        options,
        Box::new(move |_| {
            Ok(Box::new(App {
                root,
                repo: String::new(),
                task: String::new(),
                profile: "balanced".into(),
                effort_profile: "balanced".into(),
                reasoning_budget: 512,
                use_adaptive_controller: true,
                tab: ControlTab::Overview,
                rx,
                telemetry: "Collecting telemetry...".into(),
                history: TelemetryHistory::default(),
                advisory: String::new(),
                child: None,
                status: "Ready".into(),
                log_tail: String::new(),
                log_dirty: true,
                theme_applied: false,
            }))
        }),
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
        let mut app = App {
            root: root.clone(),
            repo: String::new(),
            task: String::new(),
            profile: "balanced".into(),
            effort_profile: "balanced".into(),
            reasoning_budget: 512,
            use_adaptive_controller: true,
            tab: ControlTab::Overview,
            rx,
            telemetry: String::new(),
            history: TelemetryHistory::default(),
            advisory: String::new(),
            child: None,
            status: "Ready".into(),
            log_tail: String::new(),
            log_dirty: false,
            theme_applied: false,
        };
        app.launch_program(PathBuf::from("nonexistent-orchestra-bin-xyz"), vec![]);
        assert!(app.child.is_none());
        assert_ne!(app.status, "Ready");
        assert_ne!(app.status, "Running; see log below");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn control_tabs_have_distinct_labels() {
        let tabs = [
            ControlTab::Overview,
            ControlTab::RoutingScheduler,
            ControlTab::Optimizer,
            ControlTab::SelfCorrection,
            ControlTab::Diagnostics,
        ];
        let labels: std::collections::HashSet<&str> = tabs.iter().map(|t| t.label()).collect();
        assert_eq!(labels.len(), 5);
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
    fn material3_theme_tokens_have_distinct_surface_hierarchy() {
        assert_ne!(M3_SURFACE, M3_SURFACE_CONTAINER);
        assert_ne!(M3_SURFACE_CONTAINER, M3_SURFACE_CONTAINER_HIGH);
        assert_ne!(M3_PRIMARY, M3_ON_PRIMARY);
    }
}
