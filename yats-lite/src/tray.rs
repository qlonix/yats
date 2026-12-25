use crate::ui::{Event, Events};
use eframe::egui::IconData;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

pub struct Tray {
    _icon: TrayIcon,
    menu: Menu,
    pause: MenuItem,
    update: Option<MenuItem>,
}

impl Tray {
    pub fn new(
        icon: IconData,
        events: Events,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let open = MenuItem::with_id("open", "Open Settings", true, None);
        let pause = MenuItem::with_id("pause", "Pause", true, None);
        let quit = MenuItem::with_id("quit", "Quit", true, None);
        let menu = Menu::with_items(&[&open, &pause, &quit])?;
        let tray = TrayIconBuilder::new()
            .with_icon(Icon::from_rgba(icon.rgba, icon.width, icon.height)?)
            .with_menu(Box::new(menu.clone()))
            .with_menu_on_left_click(false)
            .with_tooltip(concat!("YATS Light Ver. ", env!("CARGO_PKG_VERSION")))
            .build()?;

        let clicks = events.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                clicks.send(Event::Show);
            }
        }));
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            events.send(match event.id.0.as_str() {
                "open" => Event::Show,
                "pause" => Event::TogglePause,
                "update" => Event::OpenRelease,
                "quit" => Event::Quit,
                _ => return,
            });
        }));
        Ok(Self {
            _icon: tray,
            menu,
            pause,
            update: None,
        })
    }

    pub fn set_paused(&self, paused: bool) {
        self.pause.set_text(if paused { "Resume" } else { "Pause" });
    }

    pub fn show_update(&mut self, version: &str) {
        let label = format!("Update available: v{version}");
        if let Some(item) = &self.update {
            item.set_text(label);
        } else {
            let item = MenuItem::with_id("update", label, true, None);
            match self.menu.insert(&item, 2) {
                Ok(()) => self.update = Some(item),
                Err(err) => crate::audit_log(&format!("Tray update failed: {err}")),
            }
        }
    }
}
