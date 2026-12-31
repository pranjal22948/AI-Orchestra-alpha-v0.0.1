// SPDX-License-Identifier: Apache-2.0
//! Reusable graphite design tokens, spacing constants, and platform helpers.

#![allow(dead_code)]

use crate::state::M3Palette;
use eframe::egui::{self, Color32, RichText, Stroke};

pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;
pub const RADIUS_CARD: f32 = 10.0;
pub const RADIUS_PILL: f32 = 8.0;

pub fn cmd_shortcut_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘K  Search / Actions"
    } else {
        "Ctrl+K  Search / Actions"
    }
}

pub fn status_badge(ui: &mut egui::Ui, label: &str, color: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(11.0).strong().color(color));
        });
}

pub fn section_header(ui: &mut egui::Ui, p: M3Palette, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(15.0).strong().color(p.on_surface));
    if !subtitle.is_empty() {
        ui.label(
            RichText::new(subtitle)
                .size(11.5)
                .color(p.on_surface_variant),
        );
    }
    ui.add_space(SPACE_XS);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_label_matches_platform() {
        let lbl = cmd_shortcut_label();
        assert!(lbl.contains('K'));
        assert!(lbl.contains("Search"));
    }
}
