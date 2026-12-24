// SPDX-License-Identifier: Apache-2.0
//! Interactive time-series chart widget for real measured telemetry samples.
//!
//! Features:
//! - Horizontal gridlines (0%, 50%, 100%).
//! - Filled area + crisp polyline stroke.
//! - Hover crosshair with exact sample index & percentage tooltip.
//! - Honest min/avg/latest summary; displays an empty state when no samples exist.

use crate::state::M3Palette;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesStats {
    pub min: f32,
    pub max: f32,
    pub avg: f32,
    pub latest: f32,
    pub count: usize,
}

pub fn compute_series_stats(samples: &[f32]) -> Option<SeriesStats> {
    if samples.is_empty() {
        return None;
    }
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    let mut sum = 0.0_f64;
    let mut count = 0usize;
    for &s in samples {
        if !s.is_finite() {
            continue;
        }
        let v = s.clamp(0.0, 1.0);
        min = min.min(v);
        max = max.max(v);
        sum += v as f64;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    let latest = samples.last().copied().unwrap_or(0.0).clamp(0.0, 1.0);
    Some(SeriesStats {
        min,
        max,
        avg: (sum / count as f64) as f32,
        latest,
        count,
    })
}

pub fn render_timeseries_chart(
    ui: &mut egui::Ui,
    p: M3Palette,
    title: &str,
    samples: &[f32],
    accent: Color32,
    height: f32,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(12.5).strong().color(p.on_surface));
        if let Some(st) = compute_series_stats(samples) {
            ui.label(
                RichText::new(format!(
                    "now {:.1}% · avg {:.1}% · min {:.1}% · max {:.1}% ({} pts)",
                    st.latest * 100.0,
                    st.avg * 100.0,
                    st.min * 100.0,
                    st.max * 100.0,
                    st.count
                ))
                .size(11.0)
                .color(p.on_surface_variant),
            );
        } else {
            ui.label(
                RichText::new("No measured samples yet")
                    .size(11.0)
                    .color(p.on_surface_variant),
            );
        }
    });

    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, p.code_bg);
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0, p.outline_variant),
        egui::StrokeKind::Inside,
    );

    // Gridlines at 25%, 50%, 75%
    for frac in [0.25_f32, 0.5, 0.75] {
        let y = rect.bottom() - rect.height() * frac;
        painter.line_segment(
            [
                Pos2::new(rect.left() + 2.0, y),
                Pos2::new(rect.right() - 2.0, y),
            ],
            Stroke::new(0.75, p.outline_variant),
        );
    }

    if samples.len() < 2 {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Waiting for telemetry samples…",
            egui::FontId::proportional(11.5),
            p.on_surface_variant,
        );
        return;
    }

    let pad = 6.0_f32;
    let plot = Rect::from_min_max(
        rect.min + egui::vec2(pad, pad),
        rect.max - egui::vec2(pad, pad),
    );
    let n = samples.len();
    let pts: Vec<Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, &val)| {
            let x = plot.left() + (i as f32 / (n - 1) as f32) * plot.width();
            let y = plot.bottom() - val.clamp(0.0, 1.0) * plot.height();
            Pos2::new(x, y)
        })
        .collect();
    painter.add(egui::Shape::line(pts.clone(), Stroke::new(2.0, accent)));

    // Interactive hover crosshair + tooltip
    if let Some(pos) = resp.hover_pos() {
        if plot.contains(pos) {
            let frac = ((pos.x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0);
            let idx = ((frac * (n - 1) as f32).round() as usize).min(n - 1);
            let pt = pts[idx];
            painter.line_segment(
                [Pos2::new(pt.x, plot.top()), Pos2::new(pt.x, plot.bottom())],
                Stroke::new(1.0, p.on_surface_variant),
            );
            painter.circle_filled(pt, 4.0, accent);
            let pct = samples[idx].clamp(0.0, 1.0) * 100.0;
            painter.text(
                Pos2::new((pt.x + 8.0).min(rect.right() - 88.0), plot.top() + 2.0),
                egui::Align2::LEFT_TOP,
                format!("#{idx}: {pct:.1}%"),
                egui::FontId::monospace(10.5),
                p.on_surface,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn series_stats_handles_empty_nan_and_bounds() {
        assert!(compute_series_stats(&[]).is_none());
        let st = compute_series_stats(&[0.2, 0.5, f32::NAN, 0.8]).unwrap();
        assert_eq!(st.count, 3);
        assert!((st.min - 0.2).abs() < 1e-5);
        assert!((st.max - 0.8).abs() < 1e-5);
        assert!((st.avg - 0.5).abs() < 1e-5);
    }

    #[test]
    fn chart_renders_headlessly_via_egui_context_run() {
        let ctx = egui::Context::default();
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_timeseries_chart(
                    ui,
                    crate::state::M3_DARK,
                    "RAM %",
                    &[0.3, 0.45, 0.52, 0.48],
                    crate::state::M3_DARK.primary,
                    96.0,
                );
            });
        });
        assert!(!out.shapes.is_empty());
    }

    #[test]
    fn chart_hover_pointer_emits_extra_crosshair_shapes() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(1366.0, 768.0));
        let base = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_timeseries_chart(
                        ui,
                        crate::state::M3_DARK,
                        "RAM %",
                        &[0.2, 0.4, 0.6, 0.8],
                        crate::state::M3_DARK.primary,
                        96.0,
                    );
                });
            },
        );
        let hovered = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                events: vec![egui::Event::PointerMoved(Pos2::new(200.0, 60.0))],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_timeseries_chart(
                        ui,
                        crate::state::M3_DARK,
                        "RAM %",
                        &[0.2, 0.4, 0.6, 0.8],
                        crate::state::M3_DARK.primary,
                        96.0,
                    );
                });
            },
        );
        assert!(hovered.shapes.len() > base.shapes.len());
    }
}
