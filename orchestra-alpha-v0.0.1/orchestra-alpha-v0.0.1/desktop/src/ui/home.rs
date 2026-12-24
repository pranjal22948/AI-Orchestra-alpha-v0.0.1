// SPDX-License-Identifier: Apache-2.0
//! Product Home command center using real live Orchestra state.
//!
//! Displays quick-launch workspace tiles, measured hardware/workspace state,
//! and recent Observatory events — never fabricated activity.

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

    // Hero welcome strip
    egui::Frame::new()
        .fill(p.surface_container)
        .stroke(egui::Stroke::new(1.0, p.outline_variant))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Welcome to AI Orchestra")
                            .size(20.0)
                            .strong()
                            .color(p.on_surface),
                    );
                    ui.label(
                        RichText::new(
                            "Hardware-aware local and hybrid AI orchestration — measured telemetry, zero fabricated metrics.",
                        )
                        .size(12.5)
                        .color(p.on_surface_variant),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
            });
        });

    ui.add_space(SPACE_SM);

    // Quick-launch 3x2 workspace card grid
    let tiles = [
        (
            "AI Chat",
            "Full-height workspace with deterministic zero-LLM routing and Shield-gated models.",
            ControlTab::Chat,
        ),
        (
            "Automation Studio",
            "n8n-style visual DAG editor executing exact graphs with zero AI tokens.",
            ControlTab::Automation,
        ),
        (
            "Atlas & Observatory",
            "Live ring-buffer telemetry charts and interactive force-directed graphs.",
            ControlTab::Observatory,
        ),
        (
            "Compute & AIE",
            "Measured hardware telemetry, quantization profiles, and VRAM/RAM/SSD fit planning.",
            ControlTab::Compute,
        ),
        (
            "Shield Center",
            "Default-deny policies, SHA-256 audit chains, and explicit approval enforcement.",
            ControlTab::Shield,
        ),
        (
            "Git Workspace",
            "Repository inspection, diffs, and safe development checkpoints.",
            ControlTab::Git,
        ),
    ];

    // Quick-launch 3x2 workspace card grid (strict equal-width columns, zero overflow).
    for row in tiles.chunks(3) {
        ui.columns(3, |cols| {
            for (col_idx, (title, desc, target)) in row.iter().enumerate() {
                egui::Frame::new()
                    .fill(p.surface_container)
                    .stroke(egui::Stroke::new(1.0, p.outline_variant))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(14))
                    .show(&mut cols[col_idx], |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.set_min_height(98.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(*title).size(14.0).strong().color(p.primary));
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(*desc).size(11.5).color(p.on_surface_variant),
                                )
                                .wrap(),
                            );
                            ui.add_space(8.0);
                            if ui.small_button(format!("Open {title}")).clicked() {
                                nav = Some(*target);
                            }
                        });
                    });
            }
        });
        ui.add_space(SPACE_SM);
    }

    // Bottom 2-column live state + recent execution activity
    ui.columns(2, |cols| {
        egui::Frame::new()
            .fill(p.surface_container)
            .stroke(egui::Stroke::new(1.0, p.outline_variant))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::same(14))
            .show(&mut cols[0], |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(130.0);
                section_header(ui, p, "System & Workspace State", "Measured live");
                ui.add_space(4.0);
                egui::Grid::new("home_state_kv")
                    .num_columns(2)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        for (k, v) in [
                            ("Host RAM Used", snap.ram_pct_text),
                            ("Available RAM", snap.avail_ram_text),
                            ("GPU", snap.gpu_text),
                            ("Active Conversation", snap.active_conversation),
                            ("Status", snap.status),
                        ] {
                            ui.label(RichText::new(k).size(12.0).color(p.on_surface_variant));
                            ui.label(RichText::new(v).size(12.0).strong().color(p.on_surface));
                            ui.end_row();
                        }
                        ui.label(
                            RichText::new("Saved Conversations")
                                .size(12.0)
                                .color(p.on_surface_variant),
                        );
                        ui.label(
                            RichText::new(snap.conversations.len().to_string())
                                .size(12.0)
                                .strong()
                                .color(p.on_surface),
                        );
                        ui.end_row();
                        ui.label(
                            RichText::new("Workflow Graph")
                                .size(12.0)
                                .color(p.on_surface_variant),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} nodes / {} edges",
                                snap.wf_node_count, snap.wf_edge_count
                            ))
                            .size(12.0)
                            .strong()
                            .color(p.on_surface),
                        );
                        ui.end_row();
                    });
            });

        egui::Frame::new()
            .fill(p.surface_container)
            .stroke(egui::Stroke::new(1.0, p.outline_variant))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::same(14))
            .show(&mut cols[1], |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(130.0);
                section_header(ui, p, "Recent Execution Activity", "Current session");
                ui.add_space(4.0);
                if snap.observatory.is_empty() {
                    ui.label(
                        RichText::new(
                            "No execution events yet this session. Open AI Chat or Automation Studio to run a task.",
                        )
                        .size(12.0)
                        .color(p.on_surface_variant),
                    );
                } else {
                    for ev in snap.observatory.iter().rev().take(6) {
                        ui.horizontal(|ui| {
                            let c = if ev.is_error { p.warning } else { p.success };
                            ui.label(RichText::new(&ev.stage).size(11.5).strong().color(c));
                            ui.label(
                                RichText::new(&ev.detail)
                                    .size(11.5)
                                    .color(p.on_surface_variant),
                            );
                        });
                    }
                }
            });
    });

    nav
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_renders_headlessly_via_egui_context_run() {
        let ctx = egui::Context::default();
        let convs = vec!["default".to_string()];
        let snap = HomeSnapshot {
            conversations: &convs,
            active_conversation: "default",
            wf_node_count: 4,
            wf_edge_count: 3,
            active_jobs: 0,
            avail_ram_text: "7.5 GiB",
            ram_pct_text: "51.2%",
            gpu_text: "No discrete GPU reported",
            status: "Ready",
            observatory: &[],
        };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1366.0, 768.0),
            )),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let nav = render_home(ui, crate::state::M3_DARK, &snap);
                assert!(nav.is_none());
            });
        });
        assert!(!out.shapes.is_empty());
    }
}
