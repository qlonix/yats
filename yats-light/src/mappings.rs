use crate::config::{Action, MouseButton, ScrollConfig, WindowAction};
use crate::curve::Tuning;
use crate::keyboard_hook::evdev_to_rdev_key;
use crate::read_unpoison;
use crate::ui::Settings;
use gtk::{gdk, prelude::*};
use rdev::Key;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

const ACTION_LABELS: [&str; 8] = [
    "Single Click",
    "Double Click",
    "Scroll",
    "Key Macro",
    "Window Control",
    "Window Drag",
    "Browser Back",
    "Browser Forward",
];

pub fn build(content: &gtk::Box, window: &gtk::Window, settings: Rc<Settings>, tuning: Rc<Tuning>) {
    let grid = gtk::Grid::builder()
        .column_spacing(8)
        .row_spacing(4)
        .build();
    let scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    scroll.add(&grid);
    content.pack_start(&scroll, true, true, 0);

    let editor = Rc::new(Editor {
        grid: grid.downgrade(),
        window: window.downgrade(),
        settings,
        tuning,
    });
    editor.render();
    let add = gtk::Button::with_label("Add New Shortcut Mapping");
    add.set_halign(gtk::Align::Start);
    content.pack_start(&add, false, false, 0);
    add.connect_clicked(move |_| editor.add());
}

struct Editor {
    grid: glib::WeakRef<gtk::Grid>,
    window: glib::WeakRef<gtk::Window>,
    settings: Rc<Settings>,
    tuning: Rc<Tuning>,
}

impl Editor {
    fn render(self: &Rc<Self>) {
        let Some(grid) = self.grid.upgrade() else {
            return;
        };
        for child in grid.children() {
            grid.remove(&child);
        }
        for (col, label) in ["Trigger Key", "Action Type", "Configuration"]
            .into_iter()
            .enumerate()
        {
            let heading = gtk::Label::new(Some(label));
            heading.set_halign(gtk::Align::Start);
            grid.attach(&heading, col as i32, 0, 1, 1);
        }

        let mut mappings: Vec<_> = read_unpoison(&self.settings.config)
            .mappings
            .iter()
            .map(|(&key, action)| (key, action.clone()))
            .collect();
        mappings.sort_by_key(|(key, _)| format!("{key:?}"));
        for (index, (key, action)) in mappings.into_iter().enumerate() {
            let row = index as i32 + 1;
            let label = gtk::Label::new(Some(&format!("{key:?}")));
            label.set_halign(gtk::Align::Start);
            grid.attach(&label, 0, row, 1, 1);

            let kind = combo(&ACTION_LABELS, action_index(&action));
            grid.attach(&kind, 1, row, 1, 1);
            let parameter = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            parameter.set_hexpand(true);
            self.parameter(&parameter, key, action);
            grid.attach(&parameter, 2, row, 1, 1);
            kind.connect_changed({
                let editor = self.clone();
                let parameter = parameter.downgrade();
                move |combo| {
                    let (Some(index), Some(parameter)) = (combo.active(), parameter.upgrade())
                    else {
                        return;
                    };
                    let previous = read_unpoison(&editor.settings.config).mappings[&key].clone();
                    let action = match index {
                        0 | 1 => {
                            let button = match previous {
                                Action::MouseClick(button) | Action::MouseDoubleClick(button) => {
                                    button
                                }
                                _ => MouseButton::Left,
                            };
                            if index == 0 {
                                Action::MouseClick(button)
                            } else {
                                Action::MouseDoubleClick(button)
                            }
                        }
                        2 => Action::MouseScroll(ScrollConfig {
                            sensitivity: 100,
                            invert: false,
                            acceleration: false,
                        }),
                        3 => Action::KeyMacro(Vec::new()),
                        4 => Action::Window(WindowAction::Close),
                        5 => Action::WindowDrag,
                        6 => Action::BrowserBack,
                        _ => Action::BrowserForward,
                    };
                    editor.set_action(key, action.clone());
                    editor.parameter(&parameter, key, action);
                    parameter.show_all();
                }
            });
            let remove = gtk::Button::with_label("Remove");
            grid.attach(&remove, 3, row, 1, 1);
            remove.connect_clicked({
                let editor = self.clone();
                move |_| {
                    editor.settings.update(|c| {
                        c.mappings.remove(&key);
                    });
                    editor.render();
                }
            });
        }
        grid.show_all();
    }

    fn set_action(&self, key: Key, action: Action) {
        self.settings.update(|c| {
            c.mappings.insert(key, action);
        });
    }

    fn parameter(self: &Rc<Self>, container: &gtk::Box, key: Key, action: Action) {
        for child in container.children() {
            container.remove(&child);
        }
        match action {
            Action::MouseClick(ref button) | Action::MouseDoubleClick(ref button) => {
                let choices = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];
                let current = choices.iter().position(|choice| choice == button).unwrap();
                let select = combo(
                    &["Left Button", "Right Button", "Middle Button"],
                    current as u32,
                );
                let double = matches!(action, Action::MouseDoubleClick(_));
                select.connect_changed({
                    let editor = self.clone();
                    move |select| {
                        if let Some(index) = select.active() {
                            let button = choices[index as usize].clone();
                            editor.set_action(
                                key,
                                if double {
                                    Action::MouseDoubleClick(button)
                                } else {
                                    Action::MouseClick(button)
                                },
                            );
                        }
                    }
                });
                container.pack_start(&select, false, false, 0);
            }
            Action::Window(action) => {
                let choices = [
                    WindowAction::Close,
                    WindowAction::Minimize,
                    WindowAction::Maximize,
                ];
                let current = choices.iter().position(|choice| choice == &action).unwrap();
                let select = combo(
                    &["Close Window", "Minimize", "Maximize/Restore"],
                    current as u32,
                );
                select.connect_changed({
                    let editor = self.clone();
                    move |select| {
                        if let Some(index) = select.active() {
                            editor.set_action(key, Action::Window(choices[index as usize].clone()));
                        }
                    }
                });
                container.pack_start(&select, false, false, 0);
            }
            Action::MouseScroll(_) => {
                let button = gtk::Button::with_label("Scroll Tuning...");
                button.connect_clicked({
                    let tuning = self.tuning.clone();
                    move |_| tuning.open(key)
                });
                container.pack_start(&button, false, false, 0);
            }
            Action::KeyMacro(steps) => {
                let label = gtk::Label::new(None);
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                label.set_max_width_chars(25);
                label.set_xalign(0.0);
                show_macro(&label, &steps);
                let button = gtk::Button::with_label("Record");
                button.connect_clicked({
                    let editor = self.clone();
                    let label = label.downgrade();
                    move |_| {
                        let Some(window) = editor.window.upgrade() else {
                            return;
                        };
                        let Some(Action::KeyMacro(steps)) = read_unpoison(&editor.settings.config)
                            .mappings
                            .get(&key)
                            .cloned()
                        else {
                            return;
                        };
                        if let Some(steps) = record(&window, key, steps) {
                            if let Some(label) = label.upgrade() {
                                show_macro(&label, &steps);
                            }
                            editor.set_action(key, Action::KeyMacro(steps));
                        }
                    }
                });
                container.pack_start(&label, true, true, 0);
                container.pack_end(&button, false, false, 0);
            }
            Action::WindowDrag | Action::BrowserBack | Action::BrowserForward => (),
        }
    }

    fn add(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let dialog = gtk::Dialog::with_buttons(
            Some("Add Mapping"),
            Some(&window),
            gtk::DialogFlags::MODAL,
            &[("Cancel", gtk::ResponseType::Cancel)],
        );
        let label = gtk::Label::new(Some("Press a trigger key"));
        label.set_margin_top(12);
        label.set_margin_bottom(12);
        label.set_margin_start(12);
        label.set_margin_end(12);
        dialog.content_area().add(&label);
        let selected = Rc::new(RefCell::new(None));
        dialog.connect_key_press_event({
            let config = self.settings.config.clone();
            let selected = selected.clone();
            move |dialog, event| {
                if let Some(key) = engine_key(event) {
                    if read_unpoison(&config).mappings.contains_key(&key) {
                        label.set_text(&format!(
                            "{key:?} already has a mapping. Press another key."
                        ));
                    } else {
                        *selected.borrow_mut() = Some(key);
                        dialog.response(gtk::ResponseType::Ok);
                    }
                } else {
                    label.set_text("This key is unavailable as a trigger. Press another key.");
                }
                glib::Propagation::Stop
            }
        });
        if run_capture(&window, &dialog) == gtk::ResponseType::Ok {
            if let Some(key) = selected.take() {
                self.set_action(key, Action::MouseClick(MouseButton::Left));
                self.render();
            }
        }
    }
}

fn run_capture(window: &gtk::Window, dialog: &gtk::Dialog) -> gtk::ResponseType {
    let hide_handler = window.connect_hide({
        let dialog = dialog.clone();
        move |_| dialog.response(gtk::ResponseType::Cancel)
    });
    dialog.show_all();
    let response = dialog.run();
    window.disconnect(hide_handler);
    dialog.close();
    response
}

fn combo(labels: &[&str], index: u32) -> gtk::ComboBoxText {
    let select = gtk::ComboBoxText::new();
    for label in labels {
        select.append_text(label);
    }
    select.set_active(Some(index));
    select
}

fn action_index(action: &Action) -> u32 {
    match action {
        Action::MouseClick(_) => 0,
        Action::MouseDoubleClick(_) => 1,
        Action::MouseScroll(_) => 2,
        Action::KeyMacro(_) => 3,
        Action::Window(_) => 4,
        Action::WindowDrag => 5,
        Action::BrowserBack => 6,
        Action::BrowserForward => 7,
    }
}

fn engine_key(event: &gdk::EventKey) -> Option<Key> {
    // The X11 evdev driver offsets hardware keycodes by eight.
    evdev_to_rdev_key(event.hardware_keycode().checked_sub(8)?)
}

fn macro_key(event: &gdk::EventKey) -> Option<Key> {
    // Macro playback uses rdev's X11 simulator, which supports extra physical keys.
    use Key::*;
    engine_key(event).or_else(|| {
        Some(match event.hardware_keycode() {
            63 => KpMultiply,
            77 => NumLock,
            78 => ScrollLock,
            79 => Kp7,
            80 => Kp8,
            81 => Kp9,
            82 => KpMinus,
            83 => Kp4,
            84 => Kp5,
            85 => Kp6,
            86 => KpPlus,
            87 => Kp1,
            88 => Kp2,
            89 => Kp3,
            90 => Kp0,
            91 => KpDelete,
            94 => IntlBackslash,
            95 => F11,
            96 => F12,
            104 => KpReturn,
            105 => ControlRight,
            106 => KpDivide,
            107 => PrintScreen,
            108 => AltGr,
            110 => Home,
            112 => PageUp,
            115 => End,
            117 => PageDown,
            118 => Insert,
            119 => Delete,
            127 => Pause,
            code if code >= 8 => Unknown(code.into()),
            _ => return None,
        })
    })
}

fn chord_text(chord: &[Key]) -> String {
    chord
        .iter()
        .map(|key| format!("{key:?}"))
        .collect::<Vec<_>>()
        .join(" + ")
}

fn show_macro(label: &gtk::Label, steps: &[Vec<Key>]) {
    let text = steps
        .iter()
        .map(|step| chord_text(step))
        .collect::<Vec<_>>()
        .join(" → ");
    label.set_text(&text);
    label.set_tooltip_text((!text.is_empty()).then_some(text.as_str()));
}

#[derive(Default)]
struct Recording {
    steps: Vec<Vec<Key>>,
    chord: Vec<Key>,
    held: HashSet<u16>,
}

fn record(window: &gtk::Window, key: Key, steps: Vec<Vec<Key>>) -> Option<Vec<Vec<Key>>> {
    let dialog = gtk::Dialog::with_buttons(
        Some(&format!("Recording Macro for {key:?}")),
        Some(window),
        gtk::DialogFlags::MODAL,
        &[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Save Macro", gtk::ResponseType::Ok),
        ],
    );
    dialog.set_default_size(430, 260);
    let content = dialog.content_area();
    content.set_border_width(10);
    content.set_spacing(6);
    let scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    let list = gtk::ListBox::new();
    scroll.add(&list);
    content.pack_start(&scroll, true, true, 0);
    let current = gtk::Label::new(Some("Press keys to record a chord"));
    content.pack_start(&current, false, false, 0);
    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    content.pack_start(&controls, false, false, 0);
    let recording = Rc::new(RefCell::new(Recording {
        steps,
        ..Recording::default()
    }));
    refresh_steps(&list, &recording.borrow().steps, None);
    for (text, offset) in [("Move Up", -1), ("Move Down", 1), ("Remove Step", 0)] {
        let button = gtk::Button::with_label(text);
        controls.pack_start(&button, false, false, 0);
        button.connect_clicked({
            let recording = recording.clone();
            let list = list.clone();
            move |_| {
                let Some(row) = list.selected_row() else {
                    return;
                };
                let index = row.index();
                let target = index + offset;
                let mut recording = recording.borrow_mut();
                if !(0..recording.steps.len() as i32).contains(&target) {
                    return;
                }
                if offset == 0 {
                    recording.steps.remove(index as usize);
                } else {
                    recording.steps.swap(index as usize, target as usize);
                }
                refresh_steps(&list, &recording.steps, Some(target));
            }
        });
    }
    let clear = gtk::Button::with_label("Clear All");
    controls.pack_end(&clear, false, false, 0);
    clear.connect_clicked({
        let recording = recording.clone();
        let list = list.clone();
        move |_| {
            recording.borrow_mut().steps.clear();
            refresh_steps(&list, &[], None);
        }
    });
    dialog.connect_key_press_event({
        let recording = recording.clone();
        let current = current.clone();
        move |_, event| {
            let mut recording = recording.borrow_mut();
            if let Some(key) = macro_key(event) {
                if recording.held.insert(event.hardware_keycode())
                    && !recording.chord.contains(&key)
                {
                    recording.chord.push(key);
                    current.set_text(&chord_text(&recording.chord));
                }
            }
            glib::Propagation::Stop
        }
    });
    dialog.connect_key_release_event({
        let recording = recording.clone();
        move |_, event| {
            let mut recording = recording.borrow_mut();
            if recording.held.remove(&event.hardware_keycode()) && !recording.chord.is_empty() {
                let chord = std::mem::take(&mut recording.chord);
                recording.steps.push(chord);
                refresh_steps(
                    &list,
                    &recording.steps,
                    Some(recording.steps.len() as i32 - 1),
                );
                current.set_text("Press keys to record a chord");
            }
            glib::Propagation::Stop
        }
    });
    if run_capture(window, &dialog) != gtk::ResponseType::Ok {
        return None;
    }
    let mut recording = recording.borrow_mut();
    let chord = std::mem::take(&mut recording.chord);
    if !chord.is_empty() {
        recording.steps.push(chord);
    }
    recording.steps.retain(|step| !step.is_empty());
    Some(std::mem::take(&mut recording.steps))
}

fn refresh_steps(list: &gtk::ListBox, steps: &[Vec<Key>], selected: Option<i32>) {
    for child in list.children() {
        list.remove(&child);
    }
    for step in steps {
        let label = gtk::Label::new(Some(&chord_text(step)));
        label.set_xalign(0.0);
        list.add(&label);
    }
    list.show_all();
    if let Some(row) = selected.and_then(|index| list.row_at_index(index)) {
        list.select_row(Some(&row));
    }
}
