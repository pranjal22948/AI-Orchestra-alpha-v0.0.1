// SPDX-License-Identifier: Apache-2.0
//! Functional Home command-center workspace using actual live Orchestra state.
//!
//! Displays real conversations, workflow graph size, active jobs, measured RAM,
//! recent Observatory events, and quick actions — never fabricated activity.

use crate::state::{ControlTab, M3Palette, ObservatoryEvent};
use crate::ui::theme::{section_header, status_badge, SPACE_SM};
use eframe::egui::{self, RichText};

pub struct HomeSnapshot<'a> {
    pub conversations: &'a [String],
    pub active_conversation: &'a str,
    pub wf_node_count: usize,
    pub wf_edge_count: usize,
    pub active_jobs: usize,
    pub avail_ram_text: &'a str,
    pub ram_pct_text: &'a str,
    pub gpu_text: &'a str,
    pub status: &'a str,
    pub observatory: &'a [ObservatoryEvent],
}

pub fn render_home(ui: &mut egui::Ui, p: M3Palette, snap: &HomeSnapshot<'_>) -> Option<ControlTab> {
    let mut nav: Option<ControlTab> = None;

    egui::Frame::new()
        .fill(p.surface_container)
        .stroke(egui::Stroke::new(1.0, p.outline_variant))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                section_header(
                    ui,
                    p,
                    "AI Orchestra Command Center",
                    "Live snapshot of your local workspace — no fabricated metrics.",
                );
                let col = if snap.active_jobs > 0 {
                    p.warning
                } else {
                    p.success
                };
                status_badge(
                    ui,
                    if snap.active_jobs > 0 {
                        "Busy"
                    } else {
                        "Ready"
                    },
                    col,
                    p.surface_container_high,
                );
            });
            ui.add_space(SPACE_SM);
            ui.horizontal_wrapped(|ui| {
                for (lbl, target) in [
                    ("New / Open Chat", ControlTab::Chat),
                    ("Workflow Studio", ControlTab::Automation),
                    ("Atlas & Observatory", ControlTab::Observatory),
                    ("Compute & AIE", ControlTab::Compute),
                    ("Shield Center", ControlTab::Shield),
                    ("Git Workspace", ControlTab::Git),
                ] {
                    if ui.button(lbl).clicked() {
                        nav = Some(target);
                    }
                }
            });
        });

    ui.add_space(SPACE_SM);

    egui::Frame::new()
        .fill(p.surface_container)
        .stroke(egui::Stroke::new(1.0, p.outline_variant))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            section_header(ui, p, "Workspace State (Measured)", "");
            ui.horizontal_wrapped(|ui| {
                ui.monospace(format!("RAM Used: {}", snap.ram_pct_text));
                ui.separator();
                ui.monospace(format!("Available: {}", snap.avail_ram_text));
                ui.separator();
                ui.monospace(format!("GPU: {}", snap.gpu_text));
                ui.separator();
                ui.monospace(format!(
                    "Workflow Graph: {} nodes / {} edges",
                    snap.wf_node_count, snap.wf_edge_count
                ));
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Active conversation: {} ({} total saved) · Status: {}",
                    snap.active_conversation,
                    snap.conversations.len(),
                    snap.status
                ))
                .size(12.0)
                .color(p.on_surface_variant),
            );
        });

    ui.add_space(SPACE_SM);

    egui::Frame::new()
        .fill(p.surface_container)
        .stroke(egui::Stroke::new(1.0, p.outline_variant))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            section_header(ui, p, "Recent Execution Activity", "");
            if snap.observatory.is_empty() {
                ui.label(
                    RichText::new("No execution events recorded yet this session.")
                        .size(12.0)
                        .color(p.on_surface_variant),
                );
            } else {
                for ev in snap.observatory.iter().rev().take(6) {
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

    nav
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_renders_headlessly_via_egui_context_run() {
        let ctx = egui::Context::default();
        let convs = vec!["default".to_string(), "research".to_string()];
        let obs = vec![ObservatoryEvent {
            seq: 1,
            stage: "Boot".into(),
            detail: "Ready".into(),
            is_error: false,
        }];
        let snap = HomeSnapshot {
            conversations: &convs,
            active_conversation: "default",
            wf_node_count: 4,
            wf_edge_count: 3,
            active_jobs: 0,
            avail_ram_text: "7.4 GiB",
            ram_pct_text: "51.0%",
            gpu_text: "Intel Iris Xe",
            status: "Ready",
            observatory: &obs,
        };
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = render_home(ui, crate::state::M3_DARK, &snap);
            });
        });
        assert!(!out.shapes.is_empty());
    }
}
