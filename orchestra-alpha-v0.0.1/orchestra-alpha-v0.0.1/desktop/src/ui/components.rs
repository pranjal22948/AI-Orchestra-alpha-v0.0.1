// SPDX-License-Identifier: Apache-2.0
//! Reusable desktop UI components (memory-tier bar, key-value pills).

#![allow(dead_code)]

use crate::state::M3Palette;
use eframe::egui::{self, Color32, Rect, RichText, Stroke};

/// Render a proportional horizontal stacked bar showing VRAM / RAM / SSD tiers.
/// Always displays an explicit provenance label (`Simulated` or `Measured`).
pub fn render_memory_tier_bar(
    ui: &mut egui::Ui,
    p: M3Palette,
    vram_gib: f32,
    ram_gib: f32,
    ssd_gib: f32,
    provenance_label: &str,
) {
    let total = (vram_gib + ram_gib + ssd_gib).max(0.01);
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("Memory Tier Allocation")
                .size(12.0)
                .strong()
                .color(p.on_surface),
        );
        ui.label(
            RichText::new(format!(
                "[{provenance_label}]  VRAM {vram_gib:.1} GiB · RAM {ram_gib:.1} GiB · SSD {ssd_gib:.1} GiB"
            ))
            .size(11.0)
            .color(if provenance_label.eq_ignore_ascii_case("simulated") {
                p.warning
            } else {
                p.success
            }),
        );
    });
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 16.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, p.code_bg);
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, p.outline_variant),
        egui::StrokeKind::Inside,
    );
    let mut x = rect.left();
    for (gib, col) in [
        (vram_gib.max(0.0), p.primary),
        (ram_gib.max(0.0), p.success),
        (ssd_gib.max(0.0), p.warning),
    ] {
        if gib <= 0.0 {
            continue;
        }
        let w = (gib / total) * rect.width();
        let seg = Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w, rect.height()));
        painter.rect_filled(seg, 2.0, col);
        x += w;
    }
    resp.on_hover_text(format!(
        "VRAM is dedicated GPU memory; RAM and SSD are slower tiers and never VRAM-equivalent.\n\
         VRAM: {vram_gib:.2} GiB | RAM: {ram_gib:.2} GiB | SSD: {ssd_gib:.2} GiB"
    ));
}

pub fn color_swatch(ui: &mut egui::Ui, label: &str, color: Color32) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
        ui.painter().rect_filled(r, 3.0, color);
        ui.monospace(format!(
            "{label} (#{:02X}{:02X}{:02X})",
            color.r(),
            color.g(),
            color.b()
        ));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_tier_bar_renders_at_multiple_viewports() {
        let ctx = egui::Context::default();
        for (w, h) in [(1366.0_f32, 768.0_f32), (1920.0_f32, 1080.0_f32)] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))),
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_memory_tier_bar(ui, crate::state::M3_DARK, 15.9, 40.0, 0.0, "Simulated");
                });
            });
            assert!(!out.shapes.is_empty());
        }
    }
}
