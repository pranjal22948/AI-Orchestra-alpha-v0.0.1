// SPDX-License-Identifier: Apache-2.0

use eframe::egui;
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

fn python() -> &'static str {
    if cfg!(windows) {
        "python"
    } else {
        "python3"
    }
}

fn telemetry() -> String {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    Command::new(core_path(&root))
        .arg("telemetry")
        .current_dir(root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_else(|| "Telemetry unavailable".into())
}

fn core_path(root: &std::path::Path) -> PathBuf {
    let name = if cfg!(windows) {
        "orchestra-core.exe"
    } else {
        "orchestra-core"
    };
    let shared = root.join("rust-target/release").join(name);
    if shared.exists() {
        shared
    } else {
        root.join("rust-core/target/release").join(name)
    }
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
            Self::SelfCorrection => "Self-Correction & Health",
            Self::Diagnostics => "Diagnostics & Safety",
        }
    }
}

#[derive(Clone, Debug, Default)]
struct TelemetryHistory {
    ram_used_pct: Vec<f32>,
}

impl TelemetryHistory {
    fn push_sample(&mut self, json_str: &str) {
        if let (Some(total), Some(avail)) = (
            extract_json_u64(json_str, "\"total\""),
            extract_json_u64(json_str, "\"available\""),
        ) {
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
}

impl App {
    fn run_advisory_cmd(&mut self, args: &[&str]) {
        let out = Command::new(core_path(&self.root))
            .args(args)
            .current_dir(&self.root)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_else(|| "Advisory command unavailable (build orchestra-core first)".into());
        self.advisory = format_advisory_output(&out);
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
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("AI Orchestra | Generation II Control Center");
            ui.label(
                "First Ideology: Agents are not models • Autonomous Kernel • Self-Correction",
            );
            ui.horizontal(|ui| {
                for t in [
                    ControlTab::Overview,
                    ControlTab::RoutingScheduler,
                    ControlTab::Optimizer,
                    ControlTab::SelfCorrection,
                    ControlTab::Diagnostics,
                ] {
                    ui.selectable_value(&mut self.tab, t, t.label());
                }
            });
            ui.separator();
            match self.tab {
                ControlTab::Overview => {
                    ui.label("Live Physical Telemetry (loopback / local NVML)");
                    ui.add(
                        egui::ProgressBar::new(self.history.latest())
                            .text(format!(
                                "Host RAM Utilization: {:.1}% ({} samples)",
                                self.history.latest() * 100.0,
                                self.history.ram_used_pct.len()
                            )),
                    );
                    ui.monospace(&self.telemetry);
                }
                ControlTab::RoutingScheduler => {
                    ui.horizontal(|ui| {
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
                        if ui.button("Scheduler trace").clicked() {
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
                    ui.horizontal(|ui| {
                        if ui.button("Optimizer advice (read-only)").clicked() {
                            let root_s = self.root.to_string_lossy().into_owned();
                            self.run_advisory_cmd(&["optimize", &root_s]);
                        }
                        if ui.button("Closed-loop tune (balanced)").clicked() {
                            let root_s = self.root.to_string_lossy().into_owned();
                            self.run_advisory_cmd(&["tune", &root_s, "--profile", "balanced"]);
                        }
                        if ui.button("Live residency state").clicked() {
                            let root_s = self.root.to_string_lossy().into_owned();
                            self.run_advisory_cmd(&["residency", &root_s]);
                        }
                        if ui.button("Engine advisor (read-only)").clicked() {
                            self.run_advisory_cmd(&["engines"]);
                        }
                    });
                }
                ControlTab::SelfCorrection => {
                    ui.horizontal(|ui| {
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
                        if ui.button("Failure Memory Patterns").clicked() {
                            let root_s = self.root.to_string_lossy().into_owned();
                            self.run_advisory_cmd(&["failure-memory", &root_s]);
                        }
                    });
                }
                ControlTab::Diagnostics => {
                    ui.horizontal(|ui| {
                        if ui.button("Hardware Diagnostics").clicked() {
                            self.run_advisory_cmd(&["hardware"]);
                        }
                        if ui.button("Hardware Backends").clicked() {
                            self.run_advisory_cmd(&["hardware-backends"]);
                        }
                        if ui.button("RTX 5080 Constrained Plan").clicked() {
                            let prof = self
                                .root
                                .join("config/hardware-profiles/l4-24g-constrained-to-rtx5080-14_5g.json")
                                .to_string_lossy()
                                .into_owned();
                            self.run_advisory_cmd(&[
                                "constrain-plan",
                                "--profile",
                                &prof,
                                "--topology",
                                "dense",
                                "--model-gib",
                                "19.8",
                                "--layers",
                                "64",
                                "--ctx",
                                "2048",
                                "--concurrency",
                                "4",
                            ]);
                        }
                        if ui.button("KV Budget (5.6G / 8K / 2 slots)").clicked() {
                            self.run_advisory_cmd(&["kv-budget", "5630", "8192", "2"]);
                        }
                    });
                }
            }
            if !self.advisory.is_empty() {
                egui::ScrollArea::vertical()
                    .id_salt("advisory_scroll")
                    .max_height(140.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.advisory);
                    });
            }
            ui.separator();
            ui.label("Repository path");
            ui.text_edit_singleline(&mut self.repo);
            ui.label("Task (review only)");
            ui.text_edit_multiline(&mut self.task);
            ui.horizontal(|ui| {
                egui::ComboBox::from_label("Profile")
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
                egui::ComboBox::from_label("Intelligence Effort")
                    .selected_text(&self.effort_profile)
                    .show_ui(ui, |ui| {
                        for ep in ["fast", "balanced", "quality", "conservative"] {
                            ui.selectable_value(&mut self.effort_profile, ep.into(), ep);
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut self.use_adaptive_controller,
                    "Adaptive Intelligence Controller",
                );
                ui.add(
                    egui::Slider::new(&mut self.reasoning_budget, 0..=2048)
                        .text("Reasoning / Output Budget (tokens)"),
                );
            });
            ui.add_enabled_ui(self.child.is_none(), |ui| {
                if ui.button("Suggest local models (read-only)").clicked() {
                    self.launch(vec!["model_recommend.py".into()]);
                }
                if ui.button("Evaluate machine").clicked() {
                    self.launch(vec![
                        "preflight.py".into(),
                        "--report".into(),
                        "machine-report.json".into(),
                    ]);
                }
                if ui
                    .button("Run short CPU / RAM / storage benchmark")
                    .clicked()
                {
                    self.launch(vec!["machine_bench.py".into(), "--run".into()]);
                }
                if ui
                    .add_enabled(
                        !self.repo.is_empty() && !self.task.is_empty(),
                        egui::Button::new("Run orchestra review"),
                    )
                    .clicked()
                {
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
            });
            if self.child.is_some() && ui.button("Stop running job").clicked() {
                self.stop_child();
            }
            if ui.button("Open live dashboard").clicked() {
                let _ = Command::new(python())
                    .args(["-m", "webbrowser", "http://127.0.0.1:8765"])
                    .spawn();
            }
            ui.label("Start monitor.py separately before opening dashboard.");
            ui.label(&self.status);
            ui.label("Latest job log (last 16 KiB)");
            if self.child.is_some() || self.log_dirty {
                let log = read_tail(self.root.join("desktop-run.log"));
                self.log_tail = String::from_utf8_lossy(&log).into_owned();
                self.log_dirty = false;
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.monospace(&self.log_tail);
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
    eframe::run_native(
        "AI Orchestra",
        eframe::NativeOptions::default(),
        Box::new(move |_| {
            Ok(Box::new(App {
                root,
                repo: String::new(),
                task: String::new(),
                profile: "eco".into(),
                effort_profile: "balanced".into(),
                reasoning_budget: 512,
                use_adaptive_controller: true,
                tab: ControlTab::Overview,
                rx,
                telemetry: "Collecting telemetry…".into(),
                history: TelemetryHistory::default(),
                advisory: String::new(),
                child: None,
                status: "Ready".into(),
                log_tail: String::new(),
                log_dirty: true,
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
            profile: "eco".into(),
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
    }
}
