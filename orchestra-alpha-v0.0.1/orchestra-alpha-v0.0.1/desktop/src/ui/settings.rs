// SPDX-License-Identifier: Apache-2.0
//! Settings & Appearance workspace.

use crate::state::{M3Palette, ThemeMode};
use crate::ui::components::color_swatch;
use crate::ui::theme::{cmd_shortcut_label, section_header, SPACE_SM};
use eframe::egui::{self, RichText};

pub struct SettingsActions {
    pub toggle_theme: bool,
    pub toggle_nav: bool,
}

pub fn render_settings(
    ui: &mut egui::Ui,
    p: M3Palette,
    theme: ThemeMode,
    nav_collapsed: bool,
) -> SettingsActions {
    let mut actions = SettingsActions {
        toggle_theme: false,
        toggle_nav: false,
    };

    egui::Frame::new()
        .fill(p.surface_container)
        .stroke(egui::Stroke::new(1.0, p.outline_variant))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            section_header(
                ui,
                p,
                "Appearance & Layout",
                "Graphite design system inspired by Linear, Raycast, and Claude.",
            );
            ui.horizontal(|ui| {
                if ui
                    .button(format!("Theme: {} (Toggle)", theme.label()))
                    .clicked()
                {
                    actions.toggle_theme = true;
                }
                if ui
                    .button(if nav_collapsed {
                        "Expand Sidebar"
                    } else {
                        "Collapse Sidebar"
                    })
                    .clicked()
                {
                    actions.toggle_nav = true;
                }
            });
            ui.add_space(SPACE_SM);
            color_swatch(ui, "Background", p.surface);
            color_swatch(ui, "Surface", p.surface_container);
            color_swatch(ui, "Elevated", p.surface_container_high);
            color_swatch(ui, "Border", p.outline_variant);
            color_swatch(ui, "Accent", p.primary);
            color_swatch(ui, "Text", p.on_surface);
        });

    ui.add_space(SPACE_SM);

    egui::Frame::new()
        .fill(p.surface_container)
        .stroke(egui::Stroke::new(1.0, p.outline_variant))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            section_header(ui, p, "Keyboard Shortcuts & Safety", "");
            ui.monospace(format!("Command Palette: {}", cmd_shortcut_label()));
            ui.monospace("Close Overlay:   Escape");
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Strict OS sandbox remains disabled until Bubblewrap/Podman isolation is integrated across all execution paths. Real credentials are not migrated.",
                )
                .size(11.5)
                .color(p.on_surface_variant),
            );
        });

    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_renders_in_both_themes_and_viewports() {
        let ctx = egui::Context::default();
        for theme in [ThemeMode::Dark, ThemeMode::Light] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1366.0, 768.0),
                )),
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let act = render_settings(ui, theme.palette(), theme, false);
                    assert!(!act.toggle_theme);
                    assert!(!act.toggle_nav);
                });
            });
            assert!(!out.shapes.is_empty());
        }
    }
}
