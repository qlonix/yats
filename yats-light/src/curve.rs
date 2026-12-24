use crate::config::AppConfig;
use crate::keyboard_hook::{CURVE_MONITORING, CURVE_MONITORING_LOCK};
use crate::ui::Settings;
use crate::{lock_unpoison, read_unpoison};
use gtk::{gdk, prelude::*};
use rdev::Key;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

const WIDTH: i32 = 480;
const HEIGHT: i32 = 300;
const MARGIN: f64 = 40.0;

pub fn initialize(settings: &Settings, window: &gtk::Window) {
    let config = read_unpoison(&settings.config);
    if config.linux_max_input_speed > 0 {
        return;
    }
    drop(config);
    settings.update(|config| {
        let max = automatic_speed(window);
        config.linux_scroll_curve = display_points(config, max);
        config.linux_max_input_speed = max;
        config.linux_scroll_curve_is_default = false;
    });
}

fn automatic_speed(window: &gtk::Window) -> i32 {
    window
        .window()
        .and_then(|window| window.display().monitor_at_window(&window))
        .map(|monitor| monitor.geometry().width() * monitor.scale_factor())
        .filter(|width| *width > 0)
        .map_or(2000, |width| {
            ((width * 3 + 50) / 100 * 100).clamp(1000, 20000)
        })
}

pub struct Tuning {
    dialog: gtk::Dialog,
    area: gtk::DrawingArea,
    marker: Rc<Cell<Option<(f64, f64)>>>,
    expiry: Rc<Cell<Option<glib::SourceId>>>,
}

impl Tuning {
    pub fn new(window: &gtk::Window, settings: Rc<Settings>) -> Rc<Self> {
        let dialog = gtk::Dialog::builder()
            .transient_for(window)
            .modal(true)
            .title("Scroll Tuning")
            .build();
        dialog.add_button("Done", gtk::ResponseType::Close);
        dialog.connect_response(|dialog, _| dialog.hide());
        dialog.connect_delete_event(|dialog, _| {
            dialog.hide();
            glib::Propagation::Stop
        });
        window.connect_hide({
            let dialog = dialog.clone();
            move |_| dialog.hide()
        });
        let content = dialog.content_area();
        content.set_border_width(10);
        content.set_spacing(6);
        let (natural, min, max, input) = {
            let config = read_unpoison(&settings.config);
            let (min, max) = output_range(&config);
            (
                !config.scroll_invert,
                min as f64,
                max as f64,
                config.linux_max_input_speed as f64,
            )
        };
        let direction = gtk::CheckButton::with_label("Natural Scroll Direction");
        direction.set_active(natural);
        direction.connect_toggled({
            let settings = settings.clone();
            move |button| settings.update(|c| c.scroll_invert = !button.is_active())
        });
        content.pack_start(&direction, false, false, 0);
        let grid = gtk::Grid::builder()
            .row_spacing(5)
            .column_spacing(10)
            .build();
        content.pack_start(&grid, false, false, 0);
        let minimum = spin(&grid, 0, "Min Scroll Output Speed", 0.0, max - 1.0, min);
        let maximum = spin(&grid, 1, "Max Scroll Output Speed", min + 1.0, 10000.0, max);
        let input_speed = spin(&grid, 2, "Max Input Speed (0 = auto)", 0.0, 20000.0, input);
        let input_scale =
            gtk::Scale::with_range(gtk::Orientation::Horizontal, 1000.0, 20000.0, 100.0);
        input_scale.set_value(input);
        input_scale.set_round_digits(0);
        add_scale(&grid, 2, &input_scale);
        for (row, spin) in [(0, &minimum), (1, &maximum)] {
            let scale = gtk::Scale::new(gtk::Orientation::Horizontal, Some(&spin.adjustment()));
            scale.set_round_digits(0);
            add_scale(&grid, row, &scale);
        }
        let input_slider_handler = input_scale.connect_value_changed({
            let input_speed = input_speed.downgrade();
            move |scale| {
                if let Some(spin) = input_speed.upgrade() {
                    spin.set_value((scale.value() / 100.0).round() * 100.0);
                }
            }
        });

        content.pack_start(
            &gtk::Label::new(Some("Acceleration Curve")),
            false,
            false,
            0,
        );
        let area = gtk::DrawingArea::new();
        area.set_size_request(WIDTH, HEIGHT);
        area.set_halign(gtk::Align::Center);
        content.pack_start(&area, false, false, 0);
        content.pack_start(
            &gtk::Label::new(Some(
                "Drag points to adjust. Click to add. Right-click to remove.",
            )),
            false,
            false,
            0,
        );

        let marker = Rc::new(Cell::new(None));
        let expiry = Rc::new(Cell::new(None::<glib::SourceId>));
        setup_editor(&area, settings.clone(), marker.clone());
        dialog.connect_show(|_| set_monitoring(true));
        dialog.connect_hide({
            let marker = marker.clone();
            let expiry = expiry.clone();
            move |_| {
                set_monitoring(false);
                if let Some(source) = expiry.take() {
                    source.remove();
                }
                marker.set(None);
            }
        });

        for (widget, other, editing_minimum) in
            [(&minimum, &maximum, true), (&maximum, &minimum, false)]
        {
            widget.connect_value_changed({
                let other = other.downgrade();
                let area = area.clone();
                let settings = settings.clone();
                move |spin| {
                    let value = spin.value() as f32;
                    let (min, max) = {
                        let config = read_unpoison(&settings.config);
                        output_range(&config)
                    };
                    let (new_min, new_max) = if editing_minimum {
                        (value, max)
                    } else {
                        (min, value)
                    };
                    if (new_min, new_max) == (min, max) {
                        return;
                    }
                    settings.update(|config| {
                        let mut points = display_points(config, config.linux_max_input_speed);
                        for (_, y) in &mut points {
                            *y = (new_min + (*y - min) * (new_max - new_min) / (max - min))
                                .round()
                                .clamp(new_min, new_max);
                        }
                        config.linux_scroll_curve = points;
                        config.linux_scroll_curve_is_default = false;
                        config.linux_min_scroll_speed = new_min;
                        config.linux_max_scroll_speed = new_max;
                        config.linux_use_scroll_curve = true;
                    });
                    if let Some(other) = other.upgrade() {
                        if editing_minimum {
                            other.set_range(new_min as f64 + 1.0, 10000.0);
                        } else {
                            other.set_range(0.0, new_max as f64 - 1.0);
                        }
                    }
                    area.queue_draw();
                }
            });
        }
        input_speed.connect_value_changed({
            let window = window.downgrade();
            let area = area.clone();
            let slider = input_scale.clone();
            move |spin| {
                let requested = spin.value_as_int();
                let max = if requested == 0 {
                    window.upgrade().as_ref().map_or(2000, automatic_speed)
                } else {
                    requested.clamp(1000, 20000)
                };
                let (old_max, mut points) = {
                    let config = read_unpoison(&settings.config);
                    (
                        config.linux_max_input_speed,
                        display_points(&config, config.linux_max_input_speed),
                    )
                };
                let intervals = points.len().saturating_sub(1);
                if intervals * 10 > max as usize {
                    spin.set_value(old_max as f64);
                    return;
                }
                if max == old_max {
                    spin.set_value(max as f64);
                    slider.block_signal(&input_slider_handler);
                    slider.set_value(max as f64);
                    slider.unblock_signal(&input_slider_handler);
                    return;
                }
                points.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut lower = 0.0;
                for (index, (x, _)) in points.iter_mut().enumerate() {
                    let upper = (max as usize - (intervals - index) * 10) as f32;
                    *x = (*x * max as f32 / old_max as f32)
                        .round()
                        .clamp(lower, upper);
                    lower = *x + 10.0;
                }
                settings.update(|config| {
                    config.linux_max_input_speed = max;
                    config.linux_scroll_curve = points;
                    config.linux_scroll_curve_is_default = false;
                    config.linux_use_scroll_curve = true;
                });
                spin.set_value(max as f64);
                slider.block_signal(&input_slider_handler);
                slider.set_value(max as f64);
                slider.unblock_signal(&input_slider_handler);
                area.queue_draw();
            }
        });
        Rc::new(Self {
            dialog,
            area,
            marker,
            expiry,
        })
    }

    pub fn open(&self, key: Key) {
        self.dialog.set_title(&format!("Scroll Tuning — {key:?}"));
        self.dialog.show_all();
        self.dialog.present();
    }

    pub fn activity(&self, input: f64, output: f64) {
        if !self.dialog.is_visible() {
            return;
        }
        self.marker.set(Some((input, output)));
        self.area.queue_draw();
        if let Some(source) = self.expiry.take() {
            source.remove();
        }
        let marker = self.marker.clone();
        let area = self.area.clone();
        let expiry = self.expiry.clone();
        self.expiry.set(Some(glib::timeout_add_local_once(
            Duration::from_millis(500),
            move || {
                expiry.take();
                marker.set(None);
                area.queue_draw();
            },
        )));
    }
}

fn set_monitoring(enabled: bool) {
    let _guard = lock_unpoison(&CURVE_MONITORING_LOCK);
    CURVE_MONITORING.store(enabled, Ordering::SeqCst);
}

fn spin(grid: &gtk::Grid, row: i32, text: &str, min: f64, max: f64, value: f64) -> gtk::SpinButton {
    let label = gtk::Label::new(Some(text));
    label.set_halign(gtk::Align::Start);
    let spin = gtk::SpinButton::with_range(min, max, 1.0);
    spin.set_value(value);
    spin.set_numeric(true);
    label.set_mnemonic_widget(Some(&spin));
    grid.attach(&label, 0, row * 2, 2, 1);
    grid.attach(&spin, 1, row * 2 + 1, 1, 1);
    spin
}

fn add_scale(grid: &gtk::Grid, row: i32, scale: &gtk::Scale) {
    scale.set_draw_value(false);
    scale.set_hexpand(true);
    grid.attach(scale, 0, row * 2 + 1, 1, 1);
}

fn output_range(config: &AppConfig) -> (f32, f32) {
    let min = config.linux_min_scroll_speed.round().clamp(0.0, 9999.0);
    let max = config
        .linux_max_scroll_speed
        .round()
        .clamp(min + 1.0, 10000.0);
    (min, max)
}

struct Plot {
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

impl Plot {
    fn new(config: &AppConfig) -> Self {
        let (min, max) = output_range(config);
        Self {
            max_x: config.linux_max_input_speed as f64,
            min_y: min as f64,
            max_y: max as f64,
        }
    }

    fn screen(&self, x: f64, y: f64) -> (f64, f64) {
        (
            MARGIN + x / self.max_x * (WIDTH as f64 - 2.0 * MARGIN),
            HEIGHT as f64
                - MARGIN
                - (y - self.min_y) / (self.max_y - self.min_y) * (HEIGHT as f64 - 2.0 * MARGIN),
        )
    }

    fn point(&self, x: f64, y: f64) -> (f32, f32) {
        (
            ((x - MARGIN) / (WIDTH as f64 - 2.0 * MARGIN) * self.max_x) as f32,
            (self.min_y
                + (HEIGHT as f64 - MARGIN - y) / (HEIGHT as f64 - 2.0 * MARGIN)
                    * (self.max_y - self.min_y)) as f32,
        )
    }
}

fn display_points(config: &AppConfig, input_max: i32) -> Vec<(f32, f32)> {
    let (min, max) = output_range(config);
    let input_max = input_max as f32;
    let use_default = config.linux_scroll_curve_is_default || config.linux_scroll_curve.is_empty();
    let mut points = if use_default {
        AppConfig::default().linux_scroll_curve
    } else {
        config.linux_scroll_curve.clone()
    };
    for (x, y) in &mut points {
        *x = if use_default {
            *x * input_max / 2000.0
        } else {
            x.clamp(0.0, input_max)
        }
        .round();
        *y = y.round().clamp(min, max);
    }
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    points
}

fn save_points(settings: &Settings, points: Vec<(f32, f32)>) {
    settings.update(|config| {
        config.linux_scroll_curve = points;
        config.linux_use_scroll_curve = true;
        config.linux_scroll_curve_is_default = false;
    });
}

fn setup_editor(
    area: &gtk::DrawingArea,
    settings: Rc<Settings>,
    marker: Rc<Cell<Option<(f64, f64)>>>,
) {
    let drag = Rc::new(Cell::new(None));
    area.add_events(
        gdk::EventMask::BUTTON_PRESS_MASK
            | gdk::EventMask::BUTTON_RELEASE_MASK
            | gdk::EventMask::POINTER_MOTION_MASK
            | gdk::EventMask::LEAVE_NOTIFY_MASK,
    );
    area.connect_draw({
        let settings = settings.clone();
        let drag = drag.clone();
        move |_, context| {
            let config = read_unpoison(&settings.config);
            draw(
                context,
                &Plot::new(&config),
                &display_points(&config, config.linux_max_input_speed),
                drag.get(),
                marker.get(),
            );
            glib::Propagation::Stop
        }
    });
    area.connect_button_press_event({
        let settings = settings.clone();
        let drag = drag.clone();
        move |area, event| {
            let config = read_unpoison(&settings.config);
            let plot = Plot::new(&config);
            let mut points = display_points(&config, config.linux_max_input_speed);
            drop(config);
            let (x, y) = event.position();
            let hit = points.iter().position(|&(px, py)| {
                let (px, py) = plot.screen(px as f64, py as f64);
                (px - x).hypot(py - y) <= 8.0
            });
            match (event.button(), hit) {
                (1, Some(index)) => drag.set(Some(index)),
                (3, Some(index)) if points.len() > 2 => {
                    drag.set(None);
                    points.remove(index);
                    save_points(&settings, points);
                }
                (1, None)
                    if (MARGIN..=WIDTH as f64 - MARGIN).contains(&x)
                        && (MARGIN..=HEIGHT as f64 - MARGIN).contains(&y)
                        && points.iter().all(|&(px, py)| {
                            (plot.screen(px as f64, py as f64).0 - x).abs() >= 15.0
                        }) =>
                {
                    let (px, py) = plot.point(x, y);
                    points.push((px.round(), py.round()));
                    points.sort_by(|a, b| a.0.total_cmp(&b.0));
                    save_points(&settings, points);
                }
                _ => (),
            }
            area.queue_draw();
            glib::Propagation::Stop
        }
    });
    area.connect_motion_notify_event({
        let drag = drag.clone();
        move |area, event| {
            if let Some(index) = drag.get() {
                let config = read_unpoison(&settings.config);
                let plot = Plot::new(&config);
                let mut points = display_points(&config, config.linux_max_input_speed);
                drop(config);
                let (sx, sy) = event.position();
                let (mut x, y) = plot.point(sx, sy);
                if index > 0 {
                    x = x.max(points[index - 1].0 + 5.0);
                }
                if index + 1 < points.len() {
                    x = x.min(points[index + 1].0 - 5.0);
                }
                let point = (
                    x.clamp(0.0, plot.max_x as f32).round(),
                    y.clamp(plot.min_y as f32, plot.max_y as f32).round(),
                );
                if point != points[index] {
                    points[index] = point;
                    save_points(&settings, points);
                    area.queue_draw();
                }
            }
            glib::Propagation::Stop
        }
    });
    area.connect_button_release_event({
        let drag = drag.clone();
        move |area, _| {
            drag.set(None);
            area.queue_draw();
            glib::Propagation::Stop
        }
    });
    area.connect_leave_notify_event(move |area, _| {
        drag.set(None);
        area.queue_draw();
        glib::Propagation::Proceed
    });
}

// The web preview uses a monotone cubic Hermite spline with 60 samples per segment.
fn spline(points: &[(f32, f32)]) -> Vec<(f64, f64)> {
    if points.len() < 2 {
        return Vec::new();
    }
    let points: Vec<_> = points.iter().map(|&(x, y)| (x as f64, y as f64)).collect();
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
            let t = step as f64 / 60.0;
            let y = p[0].1 * (1.0 + 2.0 * t) * (1.0 - t).powi(2)
                + h * tangents[i] * t * (1.0 - t).powi(2)
                + p[1].1 * t.powi(2) * (3.0 - 2.0 * t)
                + h * tangents[i + 1] * t.powi(2) * (t - 1.0);
            samples.push((p[0].0 + h * t, y));
        }
    }
    samples
}

fn draw(
    cr: &cairo::Context,
    plot: &Plot,
    points: &[(f32, f32)],
    drag: Option<usize>,
    marker: Option<(f64, f64)>,
) {
    let (width, height) = (WIDTH as f64, HEIGHT as f64);
    cr.set_source_rgb(0.12, 0.12, 0.12);
    let _ = cr.paint();
    cr.set_font_size(10.0);
    for fraction in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let output = plot.min_y + fraction * (plot.max_y - plot.min_y);
        let input = fraction * plot.max_x;
        let (x, y) = plot.screen(input, output);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.1);
        cr.set_line_width(1.0);
        cr.move_to(MARGIN, y);
        cr.line_to(width - MARGIN, y);
        cr.move_to(x, MARGIN);
        cr.line_to(x, height - MARGIN);
        let _ = cr.stroke();
        cr.set_source_rgb(0.65, 0.65, 0.65);
        label(cr, MARGIN - 8.0, y + 3.0, &format!("{output:.0}"), 1.0);
        label(cr, x, height - MARGIN + 18.0, &format!("{input:.0}"), 0.5);
    }
    cr.set_font_size(11.0);
    label(
        cr,
        width / 2.0,
        height - 8.0,
        "Input Mouse Speed (px/s)",
        0.5,
    );
    let _ = cr.save();
    cr.translate(12.0, height / 2.0);
    cr.rotate(-std::f64::consts::FRAC_PI_2);
    label(cr, 0.0, 0.0, "Scroll Output", 0.5);
    let _ = cr.restore();

    let gradient = cairo::LinearGradient::new(MARGIN, 0.0, width - MARGIN, 0.0);
    gradient.add_color_stop_rgb(0.0, 0.0, 0.824, 1.0);
    gradient.add_color_stop_rgb(1.0, 0.227, 0.482, 0.835);
    let _ = cr.set_source(&gradient);
    cr.set_line_width(3.0);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.new_path();
    for (x, y) in spline(points) {
        let (x, y) = plot.screen(x, y);
        cr.line_to(x, y);
    }
    let _ = cr.stroke();
    for (index, &(x, y)) in points.iter().enumerate() {
        let (x, y) = plot.screen(x as f64, y as f64);
        let active = drag == Some(index);
        cr.new_path();
        cr.arc(
            x,
            y,
            if active { 8.0 } else { 6.0 },
            0.0,
            std::f64::consts::TAU,
        );
        if active {
            cr.set_source_rgb(1.0, 1.0, 1.0);
        } else {
            cr.set_source_rgb(0.0, 0.824, 1.0);
        }
        let _ = cr.fill_preserve();
        cr.set_line_width(2.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.2);
        let _ = cr.stroke();
    }
    if let Some((input, output)) = marker {
        let (x, y) = plot.screen(
            input.clamp(0.0, plot.max_x),
            output.clamp(plot.min_y, plot.max_y),
        );
        cr.set_source_rgba(1.0, 0.812, 0.353, 0.6);
        cr.set_line_width(1.0);
        cr.move_to(x, y);
        cr.line_to(x, height - MARGIN);
        let _ = cr.stroke();
        cr.arc(x, y, 12.0, 0.0, std::f64::consts::TAU);
        cr.set_source_rgba(1.0, 0.812, 0.353, 0.25);
        let _ = cr.fill();
        cr.arc(x, y, 6.0, 0.0, std::f64::consts::TAU);
        cr.set_source_rgb(1.0, 0.812, 0.353);
        let _ = cr.fill_preserve();
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.set_line_width(2.0);
        let _ = cr.stroke();
    }
}

fn label(cr: &cairo::Context, x: f64, y: f64, text: &str, align: f64) {
    if let Ok(extents) = cr.text_extents(text) {
        cr.move_to(x - extents.width() * align, y);
        let _ = cr.show_text(text);
    }
}
