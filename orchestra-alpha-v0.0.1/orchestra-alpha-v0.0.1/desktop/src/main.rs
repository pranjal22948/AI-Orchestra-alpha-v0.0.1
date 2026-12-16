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
        .unwrap_or_else(|| std::env::current_dir().unwrap());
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

struct App {
    root: PathBuf,
    repo: String,
    task: String,
    profile: String,
    rx: mpsc::Receiver<String>,
    telemetry: String,
    advisory: String,
    child: Option<Child>,
    status: String,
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
        self.advisory = out;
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
                self.status = "Running; see log below".into();
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    fn stop_child(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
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
            self.telemetry = s;
        }
        if let Some(c) = self.child.as_mut() {
            match c.try_wait() {
                Ok(Some(s)) => {
                    self.status = format!("Finished: {s}");
                    self.child = None;
                }
                Err(e) => {
                    self.status = e.to_string();
                }
                _ => {}
            }
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("AI Orchestra | Alpha v0.0.1");
            ui.label("Native desktop control and monitoring • read-only advisory + live telemetry");
            ui.separator();
            ui.label("Live Physical Telemetry (loopback / local NVML)");
            ui.monospace(&self.telemetry);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Engine advisor (read-only)").clicked() {
                    self.run_advisory_cmd(&["engines"]);
                }
                if ui.button("Optimizer advice (read-only)").clicked() {
                    let root_s = self.root.to_string_lossy().into_owned();
                    self.run_advisory_cmd(&["optimize", &root_s]);
                }
                if ui.button("Scheduler trace").clicked() {
                    let tp = self.root.join("data/rust/scheduler-trace.json");
                    self.advisory = std::fs::read_to_string(tp)
                        .unwrap_or_else(|_| "No scheduler trace recorded yet.".into());
                }
            });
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
                    self.launch_program(
                        core_path(&self.root),
                        vec![
                            "run".into(),
                            self.root.to_string_lossy().into_owned(),
                            self.repo.clone(),
                            self.task.clone(),
                            self.profile.clone(),
                        ],
                    );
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
            let log = read_tail(self.root.join("desktop-run.log"));
            let tail = String::from_utf8_lossy(&log[log.len().saturating_sub(16384)..]);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.monospace(tail.as_ref());
            });
        });
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}

fn main() -> eframe::Result<()> {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap());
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
                rx,
                telemetry: "Collecting telemetry…".into(),
                advisory: String::new(),
                child: None,
                status: "Ready".into(),
            }))
        }),
    )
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
