use crate::config::AppConfig;
use crate::keyboard_hook::{KeyboardHook, IS_PAUSED};
use crate::touchpad_monitor::{ShellCallbacks, TouchpadMonitor};
use crate::{audit_log, read_unpoison, sync_monitor, write_unpoison};
use glib::translate::{from_glib_full, ToGlibPtr};
use gtk::gdk_pixbuf::Pixbuf;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

pub struct Settings {
    pub config: Arc<RwLock<AppConfig>>,
    monitor: Arc<TouchpadMonitor>,
}

impl Settings {
    pub fn update(&self, change: impl FnOnce(&mut AppConfig)) {
        let config = {
            let mut config = write_unpoison(&self.config);
            change(&mut config);
            sync_monitor(&self.monitor, &config);
            config.clone()
        };
        audit_log(&format!(
            "[SYSTEM] Saving config: Sens={}, Speed={}, Invert={}, Mappings={}",
            config.scroll_sensitivity,
            config.scroll_speed,
            config.scroll_invert,
            config.mappings.len()
        ));
        if let Err(error) = config.save() {
            let message = format!("Failed to save config: {error}");
            audit_log(&message);
            eprintln!("{message}");
        }
    }
}

enum UiEvent {
    HideSettings,
    ScrollActivity(f64, f64),
    UpdateAvailable(String, String),
}

pub fn run(config: Arc<RwLock<AppConfig>>, show_settings: bool) -> std::io::Result<()> {
    #[allow(deprecated)]
    let (sender, receiver) = glib::MainContext::channel(glib::Priority::DEFAULT);
    let hide_sender = sender.clone();
    let update_sender = sender.clone();
    let shell = Arc::new(Mutex::new(Some(ShellCallbacks {
        emit: Arc::new(move |name, payload| {
            if name == "scroll-activity" {
                if let (Some(input), Some(output)) =
                    (payload["input"].as_f64(), payload["output"].as_f64())
                {
                    let _ = sender.send(UiEvent::ScrollActivity(input, output));
                }
            }
        }),
        hide_settings: Arc::new(move || {
            let _ = hide_sender.send(UiEvent::HideSettings);
        }),
    })));
    let monitor = Arc::new(TouchpadMonitor::new(shell.clone()));
    let settings = Rc::new(Settings {
        config: config.clone(),
        monitor: monitor.clone(),
    });

    let app_icon = Pixbuf::from_read(&include_bytes!("../icons/icon-128.png")[..]).ok();
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    if let Some(icon) = &app_icon {
        window.set_icon(Some(icon));
    }
    window.set_title("YATS Settings");
    window.set_default_size(650, 460);
    window.connect_delete_event(|window, _| {
        window.hide();
        glib::Propagation::Stop
    });
    window.realize();
    crate::curve::initialize(&settings, &window);
    sync_monitor(&monitor, &read_unpoison(&config));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_border_width(10);
    window.add(&content);

    let status = gtk::Label::new(Some("IDLE"));
    let paused = gtk::CheckButton::with_label("Pause");
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header.pack_start(&gtk::Label::new(Some("General Settings")), false, false, 0);
    header.pack_end(&paused, false, false, 0);
    header.pack_end(&status, false, false, 0);
    content.pack_start(&header, false, false, 0);

    let general = gtk::Grid::builder()
        .column_spacing(10)
        .row_spacing(4)
        .build();
    content.pack_start(&general, false, false, 0);
    let startup = gtk::CheckButton::with_label("Run on Startup");
    startup.set_active(startup_path().is_some_and(|path| path.exists()));
    let restoring_startup = Cell::new(false);
    startup.connect_toggled(move |button| {
        if restoring_startup.get() {
            return;
        }
        if let Err(error) = set_startup(button.is_active()) {
            eprintln!("Failed to change Run on Startup: {error}");
            restoring_startup.set(true);
            button.set_active(startup_path().is_some_and(|path| path.exists()));
            restoring_startup.set(false);
        }
    });
    general.attach(&startup, 0, 0, 1, 1);
    let updates = gtk::CheckButton::with_label("Check for updates automatically");
    updates.set_active(read_unpoison(&config).check_for_updates);
    let state = settings.clone();
    updates.connect_toggled(move |button| {
        state.update(|config| config.check_for_updates = button.is_active());
    });
    general.attach(&updates, 1, 0, 1, 1);

    let initial = read_unpoison(&config).clone();
    let release = delay_slider(10.0, 1000.0, 10.0, initial.release_delay_ms);
    let release_label = gtk::Label::new(Some("Release Delay"));
    release_label.set_mnemonic_widget(Some(&release));
    general.attach(&release_label, 0, 1, 1, 1);
    general.attach(&release, 1, 1, 1, 1);
    let state = settings.clone();
    release.connect_value_changed(move |scale| {
        state.update(|c| c.release_delay_ms = scale.value() as u64)
    });

    let trigger = gtk::ComboBoxText::new();
    for (id, label) in [
        ("contact", "Contact (Touchpad, Experimental)"),
        ("movement", "Movement (Any Device)"),
        ("auto", "Auto (Both)"),
    ] {
        trigger.append(Some(id), label);
    }
    trigger.set_active(Some(
        crate::trigger_mode_value(&initial.trigger_detection).into(),
    ));
    general.attach(&gtk::Label::new(Some("Trigger Detection")), 0, 2, 1, 1);
    general.attach(&trigger, 1, 2, 1, 1);
    let state = settings.clone();
    trigger.connect_changed(move |combo| {
        if let Some(id) = combo.active_id() {
            state.update(|c| c.trigger_detection = id.to_string());
        }
    });

    let route = gtk::ComboBoxText::new();
    for (id, label) in [("auto", "Auto"), ("smooth", "Smooth"), ("clicks", "Clicks")] {
        route.append(Some(id), label);
    }
    if !route.set_active_id(Some(&initial.browser_scroll_route)) {
        route.set_active_id(Some("auto"));
    }
    general.attach(&gtk::Label::new(Some("Browser Scrolling")), 0, 3, 1, 1);
    general.attach(&route, 1, 3, 1, 1);
    let hint = gtk::Label::new(Some(
        "Auto uses smooth scrolling except in Zen/Chrome. Choose Clicks if browser scrolling does not work.",
    ));
    hint.set_line_wrap(true);
    hint.set_max_width_chars(65);
    general.attach(&hint, 0, 4, 2, 1);
    let state = settings.clone();
    route.connect_changed(move |combo| {
        if let Some(id) = combo.active_id() {
            state.update(|c| c.browser_scroll_route = id.to_string());
        }
    });

    let palm = gtk::CheckButton::with_label("Palm Rejection");
    palm.set_active(initial.palm_rejection);
    general.attach(&palm, 0, 5, 1, 1);
    let palm_delay = delay_slider(100.0, 2000.0, 50.0, initial.palm_rejection_delay_ms);
    let palm_label = gtk::Label::new(Some("Palm Delay"));
    general.attach(&palm_label, 0, 6, 1, 1);
    general.attach(&palm_delay, 1, 6, 1, 1);
    for widget in [
        palm_label.upcast_ref::<gtk::Widget>(),
        palm_delay.upcast_ref(),
    ] {
        widget.set_no_show_all(true);
        widget.set_visible(initial.palm_rejection);
    }
    let state = settings.clone();
    palm.connect_toggled({
        let palm_delay = palm_delay.clone();
        move |button| {
            let enabled = button.is_active();
            palm_label.set_visible(enabled);
            palm_delay.set_visible(enabled);
            state.update(|c| c.palm_rejection = enabled);
        }
    });
    let state = settings.clone();
    palm_delay.connect_value_changed(move |scale| {
        state.update(|c| c.palm_rejection_delay_ms = scale.value() as u64)
    });

    let tuning = crate::curve::Tuning::new(&window, settings.clone());
    crate::mappings::build(&content, &window, settings, tuning.clone());

    paused.connect_toggled(|button| {
        let paused = button.is_active();
        IS_PAUSED.store(paused, Ordering::SeqCst);
        audit_log(&format!("[SYSTEM] Pause state changed to: {paused}"));
    });
    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let version = gtk::Label::new(Some(concat!("yats-light v", env!("CARGO_PKG_VERSION"))));
    footer.pack_start(&version, false, false, 0);
    let update_button = gtk::Button::new();
    update_button.set_no_show_all(true);
    footer.pack_end(&update_button, false, false, 0);
    content.pack_end(&footer, false, false, 0);

    let update_item = gtk::MenuItem::new();
    update_item.set_no_show_all(true);
    let _tray = tray(&window, &paused, app_icon.as_ref(), &update_item);

    let release_url = Rc::new(RefCell::new(None::<String>));
    update_button.connect_clicked({
        let release_url = release_url.clone();
        move |_| open_release_page(&release_url)
    });
    update_item.connect_activate({
        let release_url = release_url.clone();
        move |_| open_release_page(&release_url)
    });
    let shell_window = window.clone();
    receiver.attach(None, move |event| {
        match event {
            UiEvent::HideSettings => {
                shell_window.hide();
                audit_log("[HOOK] Close Window の対象が YATS 自身のため、外部クローズではなくウィンドウを隠した");
            }
            UiEvent::ScrollActivity(input, output) => tuning.activity(input, output),
            UiEvent::UpdateAvailable(version, url) => {
                *release_url.borrow_mut() = Some(url);
                update_button.set_label(&format!("A new version v{version} is available"));
                update_item.set_label(&format!("Update available: v{version}"));
                update_button.show();
                update_item.show();
            }
        }
        glib::ControlFlow::Continue
    });
    let update_config = config.clone();
    crate::update_check::spawn_checker(
        move || read_unpoison(&update_config).check_for_updates,
        move |version, url, notification_body| {
            let _ = update_sender.send(UiEvent::UpdateAvailable(version, url));
            if let Some(body) = notification_body {
                let _ = notify_rust::Notification::new()
                    .summary("YATS Light")
                    .body(&body)
                    .show();
            }
        },
    );

    let poll_monitor = monitor.clone();
    glib::timeout_add_local(Duration::from_millis(500), move || {
        let text = if poll_monitor.is_touched() {
            "TOUCHED"
        } else {
            "IDLE"
        };
        if status.text() != text {
            status.set_text(text);
        }
        glib::ControlFlow::Continue
    });

    monitor.scan_and_register();
    std::thread::Builder::new()
        .name("keyboard-hook".into())
        .spawn(move || {
            KeyboardHook::new(monitor, config, shell).start();
        })?;
    content.show_all();
    if show_settings {
        window.present();
    }
    gtk::main();
    Ok(())
}

fn delay_slider(min: f64, max: f64, step: f64, value: u64) -> gtk::Scale {
    let slider = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, max, step);
    slider.set_hexpand(true);
    slider.set_value(value as f64);
    slider.connect_change_value(move |slider, _, value| {
        slider.set_value(min + ((value - min) / step).round() * step);
        glib::Propagation::Stop
    });
    slider.connect_format_value(|_, value| format!("{value:.0} ms"));
    slider
}

fn startup_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("autostart/yats-light.desktop"))
}

fn set_startup(enabled: bool) -> std::io::Result<()> {
    let path =
        startup_path().ok_or_else(|| std::io::Error::other("Config directory unavailable"))?;
    if !enabled {
        return match std::fs::remove_file(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result,
        };
    }
    let executable = std::env::current_exe()?;
    let executable = executable
        .to_str()
        .ok_or_else(|| std::io::Error::other("Executable path is not UTF-8"))?;
    // Escape the Exec argument first, then escape the desktop entry string itself.
    let arg = executable
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`")
        .replace('%', "%%");
    let arg = arg
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(
        path,
        format!("[Desktop Entry]\nType=Application\nName=YATS Light\nExec=\"{arg}\"\n"),
    )
}

fn open_release_page(release_url: &RefCell<Option<String>>) {
    if let Some(url) = release_url.borrow().clone() {
        std::thread::spawn(move || {
            let _ = Command::new("xdg-open").arg(url).status();
        });
    }
}

fn tray(
    window: &gtk::Window,
    paused: &gtk::CheckButton,
    app_icon: Option<&Pixbuf>,
    update_item: &gtk::MenuItem,
) -> glib::Object {
    let menu = gtk::Menu::new();
    let open = gtk::MenuItem::with_label("Open Settings");
    let pause = gtk::CheckMenuItem::with_label("Pause");
    let quit = gtk::MenuItem::with_label("Quit");
    menu.append(&open);
    menu.append(&pause);
    menu.append(update_item);
    menu.append(&quit);
    menu.show_all();
    open.connect_activate({
        let window = window.clone();
        move |_| window.present()
    });
    quit.connect_activate(|_| std::process::exit(0));
    let _pause_binding = paused
        .bind_property("active", &pause, "active")
        .bidirectional()
        .sync_create()
        .build();

    // gtk-rs omits the deprecated GtkStatusIcon wrapper, but GTK 3 still exports it.
    let icon: glib::Object = unsafe {
        let icon = match app_icon {
            Some(pixbuf) => gtk::ffi::gtk_status_icon_new_from_pixbuf(pixbuf.to_glib_none().0),
            None => gtk::ffi::gtk_status_icon_new_from_icon_name(c"input-touchpad".as_ptr()),
        };
        gtk::ffi::gtk_status_icon_set_tooltip_text(icon, c"YATS Settings".as_ptr());
        from_glib_full(icon.cast::<glib::gobject_ffi::GObject>())
    };
    icon.connect_local("activate", false, {
        let window = window.clone();
        move |_| {
            window.present();
            None
        }
    });
    icon.connect_local("popup-menu", false, move |args| {
        let icon = args[0].get::<glib::Object>().unwrap();
        let button = args[1].get::<u32>().unwrap();
        let time = args[2].get::<u32>().unwrap();
        let icon_ptr: *mut glib::gobject_ffi::GObject = icon.to_glib_none().0;
        unsafe {
            gtk::ffi::gtk_menu_popup(
                menu.to_glib_none().0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                Some(position_tray_menu),
                icon_ptr.cast(),
                button,
                time,
            );
        }
        None
    });
    icon
}

unsafe extern "C" fn position_tray_menu(
    menu: *mut gtk::ffi::GtkMenu,
    x: *mut i32,
    y: *mut i32,
    push_in: *mut glib::ffi::gboolean,
    icon: *mut std::ffi::c_void,
) {
    gtk::ffi::gtk_status_icon_position_menu(menu, x, y, push_in, icon.cast());
}
