mod mappings;
mod tuning;
use crate::keyboard_hook::{KeyboardHook, IS_PAUSED};
#[cfg(target_os = "linux")]
use crate::platform::LinuxPlatform as Platform;
use crate::platform::SystemInfo;
#[cfg(windows)]
use crate::platform::WindowsPlatform as Platform;
use crate::touchpad_monitor::{ShellCallbacks, TouchpadMonitor};
use crate::{
    audit_log, read_unpoison, sync_monitor, trigger_mode_value, write_unpoison, AppConfig,
};
use eframe::egui::{self, ViewportCommand};
use std::sync::{atomic::Ordering, mpsc, Arc, Mutex, RwLock};

const TRIGGERS: [(&str, &str); 3] = [
    ("contact", "Contact (Touchpad, Experimental)"),
    ("movement", "Movement (Any Device)"),
    ("auto", "Auto (Both)"),
];

pub enum Event {
    #[cfg(windows)]
    Show,
    #[cfg(windows)]
    TogglePause,
    #[cfg(windows)]
    Quit,
    #[cfg(windows)]
    OpenRelease,
    Hide,
    Activity(f32, f32),
    Update(String, String),
}

#[derive(Clone)]
pub struct Events {
    tx: mpsc::Sender<Event>,
    ctx: egui::Context,
}

impl Events {
    pub fn send(&self, event: Event) {
        let _ = self.tx.send(event);
        // Wake App::logic even while the settings viewport is hidden.
        self.ctx.request_repaint();
    }
}

struct Settings {
    #[cfg(windows)]
    tray: crate::tray::Tray,
    rx: mpsc::Receiver<Event>,
    config: Arc<RwLock<AppConfig>>,
    monitor: Arc<TouchpadMonitor>,
    startup: bool,
    release: Option<(String, String)>,
    error: Option<String>,
    quitting: bool,
    editor: mappings::Editor,
    tuning: tuning::Tuning,
}

pub fn run(
    config: Arc<RwLock<AppConfig>>,
    show_settings: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let image = image::load_from_memory(include_bytes!("../../yats-light/icons/icon-128.png"))?
        .into_rgba8();
    let icon = egui::IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon.clone())
            .with_inner_size([760.0, 680.0])
            .with_visible(show_settings || !cfg!(windows)),
        ..Default::default()
    };
    eframe::run_native(
        "YATS Light",
        options,
        Box::new(move |cc| {
            let (tx, rx) = mpsc::channel();
            let events = Events {
                tx,
                ctx: cc.egui_ctx.clone(),
            };
            // Reassert the initial state when eframe shows its first painted frame.
            if cfg!(windows) && !show_settings {
                events.send(Event::Hide);
            }
            #[cfg(windows)]
            let tray = crate::tray::Tray::new(icon, events.clone())?;
            let hide = events.clone();
            let activity = events.clone();
            let ctx = cc.egui_ctx.clone();
            let shell = Arc::new(Mutex::new(Some(ShellCallbacks {
                emit: Arc::new(move |name, payload| {
                    if name == "scroll-activity" {
                        if let (Some(x), Some(y)) =
                            (payload["input"].as_f64(), payload["output"].as_f64())
                        {
                            activity.send(Event::Activity(x as f32, y as f32));
                        }
                    }
                    if name == "touchpad-status" {
                        ctx.request_repaint();
                    }
                }),
                hide_settings: Arc::new(move || hide.send(Event::Hide)),
            })));
            let monitor = Arc::new(TouchpadMonitor::new(shell.clone()));
            sync_monitor(&monitor, &read_unpoison(&config));
            monitor.scan_and_register();
            let hook_monitor = monitor.clone();
            let hook_config = config.clone();
            std::thread::Builder::new()
                .name("keyboard-hook".into())
                .spawn(move || {
                    KeyboardHook::new(hook_monitor, hook_config, shell).start();
                })?;
            let update_config = config.clone();
            crate::update_check::spawn_checker(
                move || read_unpoison(&update_config).check_for_updates,
                move |version, url, _| events.send(Event::Update(version, url)),
            );
            Ok(Box::new(Settings {
                #[cfg(windows)]
                tray,
                rx,
                config,
                monitor,
                startup: Platform::get_startup_status(),
                release: None,
                error: None,
                quitting: false,
                editor: Default::default(),
                tuning: Default::default(),
            }))
        }),
    )?;
    Ok(())
}

impl Settings {
    fn set_paused(&self, paused: bool) {
        IS_PAUSED.store(paused, Ordering::SeqCst);
        #[cfg(windows)]
        self.tray.set_paused(paused);
        audit_log(&format!("[SYSTEM] Pause state changed to: {paused}"));
    }

    fn open_release(&mut self) {
        if let Some((_, url)) = &self.release {
            self.error = open::that(url).err().map(|err| err.to_string());
        }
    }
}

impl eframe::App for Settings {
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        self.editor.input(input);
    }

    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if cfg!(windows) && !self.quitting && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.editor.cancel();
            self.tuning.close();
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Activity(x, y) => self.tuning.activity(x, y),
                #[cfg(windows)]
                Event::Show => {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                Event::Hide => {
                    if cfg!(windows) {
                        self.editor.cancel();
                        self.tuning.close();
                        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                    }
                }
                #[cfg(windows)]
                Event::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    break;
                }
                #[cfg(windows)]
                Event::TogglePause => self.set_paused(!IS_PAUSED.load(Ordering::SeqCst)),
                #[cfg(windows)]
                Event::OpenRelease => self.open_release(),
                Event::Update(version, url) => {
                    #[cfg(windows)]
                    self.tray.show_update(&version);
                    self.release = Some((version, url));
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::both().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 9.0;
                ui.horizontal(|ui| {
                    ui.heading("YATS Light");
                    let mut paused = IS_PAUSED.load(Ordering::SeqCst);
                    if ui.checkbox(&mut paused, "Pause").changed() {
                        self.set_paused(paused);
                    }
                    ui.label(if paused {
                        "Paused"
                    } else if self.monitor.is_touched() {
                        "Touchpad active"
                    } else {
                        "Touchpad idle"
                    });
                });
                ui.separator();
                if let Some((version, _)) = &self.release {
                    ui.strong(format!("A new version of YATS (v{version}) is available."));
                    if ui.button("View release").clicked() {
                        self.open_release();
                    }
                }
                if ui.checkbox(&mut self.startup, "Run on Startup").changed() {
                    self.error = Platform::set_startup(self.startup).err();
                    self.startup = Platform::get_startup_status();
                }

                let mut config = read_unpoison(&self.config).clone();
                let mut changed = ui
                    .checkbox(
                        &mut config.check_for_updates,
                        "Check for updates automatically",
                    )
                    .changed();
                ui.horizontal(|ui| {
                    ui.label("Trigger Detection");
                    let index = trigger_mode_value(&config.trigger_detection) as usize;
                    egui::ComboBox::from_id_salt("trigger")
                        .width(250.0)
                        .selected_text(TRIGGERS[index].1)
                        .show_ui(ui, |ui| {
                            for (value, label) in TRIGGERS {
                                if ui
                                    .selectable_label(value == TRIGGERS[index].0, label)
                                    .clicked()
                                {
                                    config.trigger_detection = value.into();
                                    changed = true;
                                }
                            }
                        });
                });
                changed |= ui
                    .checkbox(&mut config.palm_rejection, "Palm Rejection")
                    .changed();
                if config.palm_rejection {
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut config.palm_rejection_delay_ms, 100..=2000)
                                .step_by(50.0)
                                .suffix(" ms")
                                .text("Palm Delay"),
                        )
                        .changed();
                }
                changed |= ui
                    .add(
                        egui::Slider::new(&mut config.release_delay_ms, 10..=1000)
                            .step_by(10.0)
                            .suffix(" ms")
                            .text("Release Delay"),
                    )
                    .changed();
                changed |= self.editor.show(ui, &mut config, &mut self.tuning.open);
                changed |= self.tuning.show(ui.ctx(), &mut config);
                if changed {
                    *write_unpoison(&self.config) = config.clone();
                    sync_monitor(&self.monitor, &config);
                    self.error = config
                        .save()
                        .err()
                        .map(|e| format!("Failed to save config: {e}"));
                }
                if let Some(message) = &self.error {
                    ui.colored_label(ui.visuals().error_fg_color, message);
                }
                ui.separator();
                ui.weak(concat!("yats-light v", env!("CARGO_PKG_VERSION")));
            });
        });
    }
}
