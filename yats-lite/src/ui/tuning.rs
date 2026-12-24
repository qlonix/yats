use crate::{
    keyboard_hook::{CURVE_MONITORING, CURVE_MONITORING_LOCK},
    lock_unpoison, AppConfig,
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Slider, Ui};
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Tuning {
    pub open: bool,
    initialized: bool,
    monitoring: bool,
    marker: Option<(f32, f32, Instant)>,
    drag: Option<usize>,
}

fn monitor(enabled: bool) {
    let _guard = lock_unpoison(&CURVE_MONITORING_LOCK);
    CURVE_MONITORING.store(enabled, Ordering::SeqCst);
}

impl Drop for Tuning {
    fn drop(&mut self) {
        self.close();
    }
}

impl Tuning {
    pub fn close(&mut self) {
        if self.monitoring {
            monitor(false);
        }
        self.open = false;
        self.monitoring = false;
        self.marker = None;
        self.drag = None;
    }
    pub fn activity(&mut self, x: f32, y: f32) {
        if self.monitoring {
            self.marker = Some((x, y, Instant::now()));
        }
    }
    pub fn show(&mut self, ctx: &egui::Context, c: &mut AppConfig) -> bool {
        let mut changed = false;
        if !self.initialized {
            let previous = c.clone();
            initialize(c, ctx);
            self.initialized = true;
            changed = !previous.linux_use_scroll_curve
                || previous.linux_max_input_speed != c.linux_max_input_speed
                || previous.linux_min_scroll_speed != c.linux_min_scroll_speed
                || previous.linux_max_scroll_speed != c.linux_max_scroll_speed
                || previous.linux_scroll_curve_is_default
                || previous.linux_scroll_curve != c.linux_scroll_curve;
        }
        if !self.open {
            return changed;
        }
        if !self.monitoring {
            monitor(true);
            self.monitoring = true;
        }
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("tuning"),
            egui::ViewportBuilder::default()
                .with_title("Scroll Tuning")
                .with_inner_size([610., 550.]),
            |ui, _| {
                if ui.input(|i| i.viewport().close_requested()) {
                    self.close();
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                    return;
                }
                egui::CentralPanel::default().show(ui, |ui| {
                    egui::ScrollArea::both().show(ui, |ui| {
                        ui.spacing_mut().slider_width = 220.;
                        ui.heading("Scroll Tuning");
                        changed |= controls(ui, c);
                        ui.separator();
                        ui.strong("Acceleration Curve");
                        ui.label("Drag points to adjust. Click to add. Right-click to remove.");
                        changed |= self.plot(ui, c);
                        if ui.button("Done").clicked() {
                            self.close();
                            ctx.request_repaint_of(egui::ViewportId::ROOT);
                        }
                    });
                });
            },
        );
        changed
    }

    fn plot(&mut self, ui: &mut Ui, c: &mut AppConfig) -> bool {
        let (response, painter) = ui.allocate_painter(
            vec2(ui.available_width().max(380.), 285.),
            egui::Sense::click_and_drag(),
        );
        let r = egui::Rect::from_min_max(
            response.rect.min + vec2(43., 12.),
            response.rect.max - vec2(25., 38.),
        );
        let max_x = c.linux_max_input_speed as f32;
        let low = c.linux_min_scroll_speed;
        let high = c.linux_max_scroll_speed;
        let screen = |(x, y): (f32, f32)| {
            pos2(
                r.left() + r.width() * (x / max_x).clamp(0., 1.),
                r.bottom() - r.height() * ((y - low) / (high - low)).clamp(0., 1.),
            )
        };
        let points = &mut c.linux_scroll_curve;
        let mut changed = false;
        let hit = |p: egui::Pos2| {
            points
                .iter()
                .position(|&point| screen(point).distance(p) <= 9.)
        };
        if response.drag_started_by(egui::PointerButton::Primary) {
            self.drag = ui.input(|i| i.pointer.press_origin()).and_then(hit);
        }
        if let Some(p) = response.interact_pointer_pos() {
            let x = ((p.x - r.left()) / r.width() * max_x)
                .round()
                .clamp(0., max_x);
            let y = (low + (r.bottom() - p.y) / r.height() * (high - low))
                .round()
                .clamp(low, high);
            if response.secondary_clicked() && points.len() > 2 {
                if let Some(i) = hit(p) {
                    points.remove(i);
                    changed = true;
                    self.drag = None;
                }
            } else if response.clicked()
                && r.contains(p)
                && points.iter().all(|&pt| (screen(pt).x - p.x).abs() >= 15.)
            {
                points.push((x, y));
                points.sort_by(|a, b| a.0.total_cmp(&b.0));
                changed = true;
            } else if let Some(i) = self.drag {
                let left = if i == 0 { 0. } else { points[i - 1].0 + 5. };
                let right = points.get(i + 1).map_or(max_x, |pt| pt.0 - 5.);
                let x = if left <= right {
                    x.clamp(left, right)
                } else {
                    points[i].0
                };
                changed = points[i] != (x, y);
                points[i] = (x, y);
            }
        }
        if !response.dragged() {
            self.drag = None;
        }
        let color = ui.visuals().text_color();
        let grid = ui.visuals().widgets.noninteractive.bg_stroke;
        let accent = ui.visuals().selection.stroke.color;
        let label = |p, a, s: String| {
            painter.text(p, a, s, FontId::proportional(11.), color);
        };
        for i in 0..=5 {
            let t = i as f32 / 5.;
            let x = t * max_x;
            let y = low + t * (high - low);
            let p = screen((x, y));
            painter.vline(p.x, r.y_range(), grid);
            painter.hline(r.x_range(), p.y, grid);
            label(
                pos2(p.x, r.bottom() + 4.),
                Align2::CENTER_TOP,
                format!("{x:.0}"),
            );
            label(
                pos2(r.left() - 6., p.y),
                Align2::RIGHT_CENTER,
                format!("{y:.0}"),
            );
        }
        label(
            r.center_bottom() + vec2(0., 20.),
            Align2::CENTER_TOP,
            "Input speed".into(),
        );
        label(
            r.left_top() + vec2(6., 3.),
            Align2::LEFT_TOP,
            "Output speed".into(),
        );
        let line = spline(points).into_iter().map(screen).collect();
        painter.add(egui::Shape::line(line, egui::Stroke::new(2., accent)));
        for &point in points.iter() {
            painter.circle_filled(screen(point), 5., accent);
        }
        if let Some((x, y, time)) = self.marker {
            if let Some(delay) = Duration::from_millis(500).checked_sub(time.elapsed()) {
                painter.circle_filled(screen((x, y)), 6., Color32::ORANGE);
                ui.ctx().request_repaint_after(delay);
            } else {
                self.marker = None;
            }
        }
        changed
    }
}

fn initialize(c: &mut AppConfig, ctx: &egui::Context) {
    c.linux_use_scroll_curve = true;
    if c.linux_max_input_speed <= 0 {
        let width = ctx.input(|i| i.viewport().monitor_size.map(|s| s.x * i.pixels_per_point));
        c.linux_max_input_speed = width.map_or(2000, |w| (w * 3. / 100.).round() as i32 * 100);
    }
    c.linux_max_input_speed = c.linux_max_input_speed.clamp(1000, 20000);
    let max = c.linux_max_input_speed as f32;
    c.linux_min_scroll_speed = c.linux_min_scroll_speed.round().clamp(0., 9999.);
    c.linux_max_scroll_speed = c
        .linux_max_scroll_speed
        .round()
        .clamp(c.linux_min_scroll_speed + 1., 10000.);
    let default = c.linux_scroll_curve_is_default || c.linux_scroll_curve.len() < 2;
    if default {
        c.linux_scroll_curve = AppConfig::default().linux_scroll_curve;
    }
    for (x, y) in &mut c.linux_scroll_curve {
        if default {
            *x *= max / 2000.;
        }
        *x = x.round().clamp(0., max);
        *y = y
            .round()
            .clamp(c.linux_min_scroll_speed, c.linux_max_scroll_speed);
    }
    c.linux_scroll_curve.sort_by(|a, b| a.0.total_cmp(&b.0));
    c.linux_scroll_curve_is_default = false;
}

fn controls(ui: &mut Ui, c: &mut AppConfig) -> bool {
    let mut natural = !c.scroll_invert;
    let mut changed = ui
        .checkbox(&mut natural, "Natural Scroll Direction")
        .changed();
    c.scroll_invert = !natural;
    changed |= ui
        .add(
            Slider::new(&mut c.scroll_speed, 5..=50)
                .custom_formatter(|v, _| format!("{:.0}%", v * 2.))
                .custom_parser(|s| Some(s.trim_end_matches('%').parse::<f64>().ok()? / 2.))
                .text("Scroll Speed"),
        )
        .changed();
    changed |= ui
        .add(
            Slider::new(&mut c.scroll_sensitivity, 1..=100)
                .logarithmic(true)
                .suffix("%")
                .text("Sensitivity"),
        )
        .on_hover_text(
            "Legacy linear scrolling only. Curve scrolling uses the mapping's sensitivity.",
        )
        .changed();
    let (a, b) = (c.linux_min_scroll_speed, c.linux_max_scroll_speed);
    let (mut low, mut high) = (a, b);
    ui.add(
        Slider::new(&mut low, 0.0..=b - 1.)
            .integer()
            .text("Min Scroll Output Speed"),
    );
    ui.add(
        Slider::new(&mut high, low + 1.0..=10000.)
            .integer()
            .text("Max Scroll Output Speed"),
    );
    if (low, high) != (a, b) {
        for (_, y) in &mut c.linux_scroll_curve {
            *y = (low + (*y - a) * (high - low) / (b - a))
                .round()
                .clamp(low, high);
        }
        c.linux_min_scroll_speed = low;
        c.linux_max_scroll_speed = high;
        changed = true;
    }
    let mut max = c.linux_max_input_speed;
    ui.horizontal(|ui| {
        ui.add(
            Slider::new(&mut max, 1000..=20000)
                .step_by(100.)
                .show_value(false),
        );
        ui.add(egui::DragValue::new(&mut max).range(1000..=20000));
        ui.label("Max Input Speed");
    });
    if max != c.linux_max_input_speed && rescale_input(c, max) {
        changed = true;
    }
    changed
}

fn rescale_input(c: &mut AppConfig, max: i32) -> bool {
    let n = c.linux_scroll_curve.len();
    if (n - 1) * 10 > max as usize {
        return false;
    }
    let mut lower = 0.;
    for (i, (x, _)) in c.linux_scroll_curve.iter_mut().enumerate() {
        let upper = max as f32 - 10. * (n - 1 - i) as f32;
        *x = (*x * max as f32 / c.linux_max_input_speed as f32)
            .round()
            .clamp(lower, upper);
        lower = *x + 10.;
    }
    c.linux_max_input_speed = max;
    true
}

// Sample the same monotone cubic as the hook for the preview.
fn spline(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    if points.len() < 2 {
        return Vec::new();
    }
    let slopes: Vec<_> = points
        .windows(2)
        .map(|p| {
            let distance = p[1].0 - p[0].0;
            if distance > 0.0 {
                (p[1].1 - p[0].1) / distance
            } else {
                0.0
            }
        })
        .collect();
    let mut tangents = vec![slopes[0]];
    tangents.extend(slopes.windows(2).map(|d| (d[0] + d[1]) / 2.0));
    tangents.push(slopes[slopes.len() - 1]);
    for (i, &slope) in slopes.iter().enumerate() {
        if slope == 0.0 {
            tangents[i] = 0.0;
            tangents[i + 1] = 0.0;
        } else {
            let norm = (tangents[i] / slope).hypot(tangents[i + 1] / slope);
            if norm > 3.0 {
                tangents[i] *= 3.0 / norm;
                tangents[i + 1] *= 3.0 / norm;
            }
        }
    }
    let mut samples = Vec::new();
    for (i, p) in points.windows(2).enumerate() {
        let h = p[1].0 - p[0].0;
        if h <= 0.0 {
            continue;
        }
        for step in 0..=60 {
            let t = step as f32 / 60.0;
            let y = p[0].1 * (1.0 + 2.0 * t) * (1.0 - t).powi(2)
                + h * tangents[i] * t * (1.0 - t).powi(2)
                + p[1].1 * t.powi(2) * (3.0 - 2.0 * t)
                + h * tangents[i + 1] * t.powi(2) * (t - 1.0);
            samples.push((p[0].0 + h * t, y));
        }
    }
    samples
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rescaling_reserves_room_for_neighbors() {
        let mut c = AppConfig {
            linux_max_input_speed: 20000,
            linux_scroll_curve: vec![(0., 1.), (19999., 2.), (20000., 3.)],
            ..Default::default()
        };
        assert!(rescale_input(&mut c, 1000));
        assert_eq!(
            c.linux_scroll_curve,
            vec![(0., 1.), (990., 2.), (1000., 3.)]
        );
    }
}
