// SPDX-License-Identifier: Apache-2.0
//! Reusable interactive egui graph renderer for Orchestra Atlas, Workflow
//! dependencies, Observatory execution timelines, Agents, Shield, and AIE.
//!
//! Features:
//! - Force-directed layout (repulsion + spring attraction + damping + auto-settle).
//! - Hierarchical layout.
//! - Draggable nodes, pan, zoom, fit-to-view, search highlight, type filter,
//!   pause/resume physics, and node inspector.
//! - Zero fabricated relationships; renders an honest empty state when empty.
#![allow(dead_code)]

use crate::state::M3Palette;
use eframe::egui::{self, Color32, Rect, RichText, Stroke, Vec2};

#[derive(Clone, Debug)]
pub struct GraphNodeItem {
    pub id: String,
    pub label: String,
    pub category: String,
    pub provenance: String, // "actual" | "simulated" | "hypothesis"
    pub detail: String,
    pub pos: Vec2,
    pub vel: Vec2,
}

#[derive(Clone, Debug)]
pub struct GraphEdgeItem {
    pub from: usize,
    pub to: usize,
    pub label: String,
}

pub struct InteractiveGraphState {
    pub nodes: Vec<GraphNodeItem>,
    pub edges: Vec<GraphEdgeItem>,
    pub pan: Vec2,
    pub zoom: f32,
    pub selected: Option<usize>,
    pub search: String,
    pub filter_category: String,
    pub physics_paused: bool,
    pub repulsion: f32,
    pub attraction: f32,
    pub settled: bool,
}

impl Default for InteractiveGraphState {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            pan: Vec2::ZERO,
            zoom: 1.0,
            selected: None,
            search: String::new(),
            filter_category: String::new(),
            physics_paused: false,
            repulsion: 4200.0,
            attraction: 0.04,
            settled: false,
        }
    }
}

impl InteractiveGraphState {
    /// One bounded force-directed physics step. Stops automatically when settled.
    pub fn step_force_layout(&mut self) {
        if self.physics_paused || self.settled || self.nodes.len() <= 1 || self.nodes.len() > 256 {
            return;
        }
        let n = self.nodes.len();
        let mut forces = vec![Vec2::ZERO; n];

        for i in 0..n {
            for j in (i + 1)..n {
                let d = self.nodes[j].pos - self.nodes[i].pos;
                let dist_sq = d.length_sq().max(25.0);
                let dist = dist_sq.sqrt();
                let dir = d / dist;
                let rep = self.repulsion / dist_sq;
                forces[i] -= dir * rep;
                forces[j] += dir * rep;
            }
        }
        for e in &self.edges {
            if e.from >= n || e.to >= n {
                continue;
            }
            let d = self.nodes[e.to].pos - self.nodes[e.from].pos;
            let dist = d.length().max(1.0);
            let target = 150.0_f32;
            let f = (dist - target) * self.attraction;
            let dir = d / dist;
            forces[e.from] += dir * f;
            forces[e.to] -= dir * f;
        }

        let mut max_speed = 0.0_f32;
        for (i, node) in self.nodes.iter_mut().enumerate() {
            node.vel = (node.vel + forces[i]) * 0.78;
            let spd = node.vel.length();
            if spd > 12.0 {
                node.vel = node.vel / spd * 12.0;
            }
            node.pos += node.vel;
            node.pos.x = node.pos.x.clamp(20.0, 960.0);
            node.pos.y = node.pos.y.clamp(20.0, 320.0);
            max_speed = max_speed.max(node.vel.length());
        }
        if max_speed < 0.08 {
            self.settled = true;
        }
    }

    pub fn apply_hierarchical_layout(&mut self) {
        self.settled = true;
        self.pan = Vec2::ZERO;
        self.zoom = 1.0;
        for (i, node) in self.nodes.iter_mut().enumerate() {
            let col = i % 5;
            let row = i / 5;
            node.pos = egui::vec2(40.0 + (col as f32) * 165.0, 36.0 + (row as f32) * 76.0);
            node.vel = Vec2::ZERO;
        }
    }

    pub fn fit_to_view(&mut self) {
        self.pan = Vec2::ZERO;
        self.zoom = 1.0;
    }

    pub fn matches_filter(&self, node: &GraphNodeItem) -> bool {
        let cat_ok = self.filter_category.is_empty()
            || node
                .category
                .eq_ignore_ascii_case(self.filter_category.trim());
        let q = self.search.trim().to_ascii_lowercase();
        let search_ok = q.is_empty()
            || node.label.to_ascii_lowercase().contains(&q)
            || node.id.to_ascii_lowercase().contains(&q)
            || node.detail.to_ascii_lowercase().contains(&q);
        cat_ok && search_ok
    }

    pub fn render(&mut self, ui: &mut egui::Ui, p: M3Palette, empty_msg: &str) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Search:");
            ui.add(egui::TextEdit::singleline(&mut self.search).desired_width(140.0));
            ui.label("Category:");
            ui.add(egui::TextEdit::singleline(&mut self.filter_category).desired_width(100.0));
            if ui
                .button(if self.physics_paused {
                    "Resume Physics"
                } else {
                    "Pause Physics"
                })
                .clicked()
            {
                self.physics_paused = !self.physics_paused;
                if !self.physics_paused {
                    self.settled = false;
                }
            }
            if ui.button("Hierarchical").clicked() {
                self.apply_hierarchical_layout();
            }
            if ui.button("Fit View").clicked() {
                self.fit_to_view();
            }
            if ui.button("-").clicked() {
                self.zoom = (self.zoom - 0.15).max(0.5);
            }
            ui.label(format!("{:.0}%", self.zoom * 100.0));
            if ui.button("+").clicked() {
                self.zoom = (self.zoom + 0.15).min(1.8);
            }
        });

        if self.nodes.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new(empty_msg).color(p.on_surface_variant));
            return;
        }

        if !self.physics_paused && !self.settled {
            self.step_force_layout();
            ui.ctx().request_repaint();
        }

        let canvas_h = (ui.available_height() - 90.0).clamp(240.0, 620.0);
        let (rect, bg_resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), canvas_h),
            egui::Sense::drag(),
        );
        if bg_resp.dragged() {
            self.pan += bg_resp.drag_delta();
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, p.code_bg);
        painter.rect_stroke(
            rect,
            8.0,
            Stroke::new(1.0, p.outline_variant),
            egui::StrokeKind::Inside,
        );

        let z = self.zoom;
        let visible: Vec<bool> = self.nodes.iter().map(|n| self.matches_filter(n)).collect();

        for e in &self.edges {
            let (Some(src), Some(dst)) = (self.nodes.get(e.from), self.nodes.get(e.to)) else {
                continue;
            };
            if !visible[e.from] && !visible[e.to] {
                continue;
            }
            let a = rect.min + self.pan + src.pos * z + egui::vec2(62.0 * z, 22.0 * z);
            let b = rect.min + self.pan + dst.pos * z + egui::vec2(62.0 * z, 22.0 * z);
            painter.line_segment([a, b], Stroke::new(1.5, p.outline_variant));
        }

        let ns = egui::vec2(124.0 * z, 44.0 * z);
        for (i, &is_vis) in visible.iter().enumerate().take(self.nodes.len()) {
            if !is_vis {
                continue;
            }
            let npos = rect.min + self.pan + self.nodes[i].pos * z;
            let nr = Rect::from_min_size(npos, ns);
            let resp = ui.interact(
                nr,
                ui.make_persistent_id(("atlas_node", i)),
                egui::Sense::click_and_drag(),
            );
            if resp.clicked() {
                self.selected = Some(i);
            }
            if resp.dragged() {
                self.nodes[i].pos += resp.drag_delta() / z;
                self.nodes[i].vel = Vec2::ZERO;
                self.settled = true;
            }
            let selected = self.selected == Some(i);
            let border = if selected {
                p.primary
            } else if self.nodes[i].provenance == "simulated" {
                p.warning
            } else {
                p.outline_variant
            };
            painter.rect_filled(nr, 6.0 * z, p.surface_container_high);
            painter.rect_stroke(
                nr,
                6.0 * z,
                Stroke::new(if selected { 2.0 } else { 1.0 }, border),
                egui::StrokeKind::Inside,
            );
            let lbl: String = self.nodes[i].label.chars().take(16).collect();
            painter.text(
                nr.min + egui::vec2(8.0 * z, 8.0 * z),
                egui::Align2::LEFT_TOP,
                lbl,
                egui::FontId::proportional((11.5 * z).max(8.5)),
                p.on_surface,
            );
            let sub = format!("{} · {}", self.nodes[i].category, self.nodes[i].provenance);
            painter.text(
                nr.min + egui::vec2(8.0 * z, 26.0 * z),
                egui::Align2::LEFT_TOP,
                sub,
                egui::FontId::monospace((9.0 * z).max(7.0)),
                if self.nodes[i].provenance == "simulated" {
                    p.warning
                } else {
                    Color32::from_rgb(146, 151, 163)
                },
            );
        }

        if let Some(sel) = self.selected.and_then(|i| self.nodes.get(i)) {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Selected:").strong().color(p.secondary));
                ui.monospace(format!(
                    "{} [{} | {}] — {}",
                    sel.label, sel.category, sel.provenance, sel.detail
                ));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn force_and_hierarchical_layouts_stay_bounded_and_filter() {
        use eframe::egui::Pos2;
        let mut g = InteractiveGraphState::default();
        g.nodes.push(GraphNodeItem {
            id: "a".into(),
            label: "Trigger".into(),
            category: "trigger".into(),
            provenance: "actual".into(),
            detail: "start".into(),
            pos: Pos2::new(50.0, 50.0).to_vec2(),
            vel: Vec2::ZERO,
        });
        g.nodes.push(GraphNodeItem {
            id: "b".into(),
            label: "Transform".into(),
            category: "logic".into(),
            provenance: "actual".into(),
            detail: "upper".into(),
            pos: Pos2::new(55.0, 55.0).to_vec2(),
            vel: Vec2::ZERO,
        });
        g.edges.push(GraphEdgeItem {
            from: 0,
            to: 1,
            label: "text".into(),
        });
        for _ in 0..20 {
            g.step_force_layout();
        }
        assert!(g.nodes[0].pos.x >= 20.0 && g.nodes[0].pos.x <= 960.0);
        assert!(g.nodes[1].pos.x >= 20.0 && g.nodes[1].pos.x <= 960.0);

        g.apply_hierarchical_layout();
        assert!(g.settled);
        g.filter_category = "logic".into();
        assert!(!g.matches_filter(&g.nodes[0]));
        assert!(g.matches_filter(&g.nodes[1]));
    }

    #[test]
    fn graph_renders_headlessly_and_handles_empty_state() {
        let ctx = egui::Context::default();
        let mut empty = InteractiveGraphState::default();
        let out_empty = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                empty.render(ui, crate::state::M3_DARK, "No records yet");
            });
        });
        assert!(!out_empty.shapes.is_empty());

        let mut g = InteractiveGraphState::default();
        g.nodes.push(GraphNodeItem {
            id: "n1".into(),
            label: "Alpha".into(),
            category: "vex".into(),
            provenance: "actual".into(),
            detail: "verified".into(),
            pos: egui::vec2(60.0, 40.0),
            vel: Vec2::ZERO,
        });
        g.settled = true;
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                g.render(ui, crate::state::M3_DARK, "Empty");
            });
        });
        assert!(!out.shapes.is_empty());

        // First frame with explicit viewport so egui lays out toolbar + canvas.
        let vp = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0));
        let click_pos = egui::pos2(120.0, 96.0);
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    g.render(ui, crate::state::M3_DARK, "Empty");
                });
            },
        );
        // Hover + press + release inside node n1's rendered bounding box.
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                events: vec![
                    egui::Event::PointerMoved(click_pos),
                    egui::Event::PointerButton {
                        pos: click_pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    g.render(ui, crate::state::M3_DARK, "Empty");
                });
            },
        );
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                events: vec![egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    g.render(ui, crate::state::M3_DARK, "Empty");
                });
            },
        );
        assert_eq!(g.selected, Some(0));
        let _ = click_pos;
    }
}
