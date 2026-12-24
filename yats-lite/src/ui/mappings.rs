use crate::config::{Action, AppConfig, MouseButton, ScrollConfig, WindowAction};
use eframe::egui::{self, Ui};
use rdev::Key;
use std::collections::hash_map::Entry;

const LABELS: [&str; 8] = [
    "Single Click",
    "Double Click",
    "Scroll",
    "Key Macro",
    "Window Control",
    "Window Drag",
    "Browser Back",
    "Browser Forward",
];

fn index(action: &Action) -> usize {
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

fn new_action(i: usize, previous: &Action) -> Action {
    match i {
        0 | 1 => {
            let button = match previous {
                Action::MouseClick(b) | Action::MouseDoubleClick(b) => b.clone(),
                _ => MouseButton::Left,
            };
            if i == 0 {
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
        3 => Action::KeyMacro(vec![]),
        4 => Action::Window(WindowAction::Close),
        5 => Action::WindowDrag,
        6 => Action::BrowserBack,
        7 => Action::BrowserForward,
        _ => unreachable!(),
    }
}

fn label(key: &Key) -> String {
    use Key::*;
    match key {
        ShiftLeft | ShiftRight => "Shift",
        ControlLeft | ControlRight => "Ctrl",
        Alt | AltGr => "Alt",
        MetaLeft | MetaRight => "Win",
        LeftArrow => "Left",
        RightArrow => "Right",
        UpArrow => "Up",
        DownArrow => "Down",
        Return => "Enter",
        Escape => "Esc",
        CapsLock => "Caps",
        KpMultiply => "Num*",
        KpDivide => "Num/",
        KpPlus => "Num+",
        KpMinus => "Num-",
        KpDelete => "Num.", // rdev 0.5 calls the keypad decimal key KpDelete.
        KpReturn => "NumEnter",
        _ => {
            let name = format!("{key:?}");
            if let Some(digit) = name.strip_prefix("Kp").filter(|s| s.len() == 1) {
                return format!("Num{digit}");
            }
            return name
                .strip_prefix("Key")
                .or_else(|| name.strip_prefix("Num").filter(|s| s.len() == 1))
                .unwrap_or(&name)
                .into();
        }
    }
    .into()
}

enum StepEdit {
    Up,
    Down,
    Delete,
}

fn edit_step(steps: &mut Vec<Vec<Key>>, index: usize, edit: StepEdit) {
    if index >= steps.len() {
        return;
    }
    match edit {
        StepEdit::Up if index > 0 => steps.swap(index, index - 1),
        StepEdit::Down if index + 1 < steps.len() => steps.swap(index, index + 1),
        StepEdit::Delete => {
            steps.remove(index);
        }
        _ => {}
    }
}

fn chord_label(keys: &[Key]) -> String {
    keys.iter().map(label).collect::<Vec<_>>().join(" + ")
}

fn sequence(steps: &[Vec<Key>]) -> String {
    steps
        .iter()
        .map(|keys| chord_label(keys))
        .collect::<Vec<_>>()
        .join(" , ")
}

fn engine_key(key: egui::Key) -> Option<Key> {
    use egui::Key as E;
    Some(match key {
        E::A => Key::KeyA,
        E::B => Key::KeyB,
        E::C => Key::KeyC,
        E::D => Key::KeyD,
        E::E => Key::KeyE,
        E::F => Key::KeyF,
        E::G => Key::KeyG,
        E::H => Key::KeyH,
        E::I => Key::KeyI,
        E::J => Key::KeyJ,
        E::K => Key::KeyK,
        E::L => Key::KeyL,
        E::M => Key::KeyM,
        E::N => Key::KeyN,
        E::O => Key::KeyO,
        E::P => Key::KeyP,
        E::Q => Key::KeyQ,
        E::R => Key::KeyR,
        E::S => Key::KeyS,
        E::T => Key::KeyT,
        E::U => Key::KeyU,
        E::V => Key::KeyV,
        E::W => Key::KeyW,
        E::X => Key::KeyX,
        E::Y => Key::KeyY,
        E::Z => Key::KeyZ,
        E::Num0 => Key::Num0,
        E::Num1 => Key::Num1,
        E::Num2 => Key::Num2,
        E::Num3 => Key::Num3,
        E::Num4 => Key::Num4,
        E::Num5 => Key::Num5,
        E::Num6 => Key::Num6,
        E::Num7 => Key::Num7,
        E::Num8 => Key::Num8,
        E::Num9 => Key::Num9,
        E::F1 => Key::F1,
        E::F2 => Key::F2,
        E::F3 => Key::F3,
        E::F4 => Key::F4,
        E::F5 => Key::F5,
        E::F6 => Key::F6,
        E::F7 => Key::F7,
        E::F8 => Key::F8,
        E::F9 => Key::F9,
        E::F10 => Key::F10,
        E::F11 => Key::F11,
        E::F12 => Key::F12,
        E::Escape => Key::Escape,
        E::Tab => Key::Tab,
        E::Space => Key::Space,
        E::Backspace => Key::Backspace,
        E::Insert => Key::Insert,
        E::Delete => Key::Delete,
        E::Home => Key::Home,
        E::End => Key::End,
        E::PageUp => Key::PageUp,
        E::PageDown => Key::PageDown,
        E::Comma => Key::Comma,
        E::Minus => Key::Minus,
        E::Quote => Key::Quote,
        E::ArrowLeft => Key::LeftArrow,
        E::ArrowRight => Key::RightArrow,
        E::ArrowUp => Key::UpArrow,
        E::ArrowDown => Key::DownArrow,
        E::Enter => Key::Return,
        E::Backtick => Key::BackQuote,
        E::Period => Key::Dot,
        E::OpenBracket | E::OpenCurlyBracket => Key::LeftBracket,
        E::CloseBracket | E::CloseCurlyBracket => Key::RightBracket,
        E::Colon | E::Semicolon => Key::SemiColon,
        E::Backslash | E::Pipe => Key::BackSlash,
        E::Slash | E::Questionmark => Key::Slash,
        E::Plus | E::Equals => Key::Equal,
        E::Exclamationmark => Key::Num1,
        _ => return None,
    })
}

#[derive(Default)]
pub(super) struct Editor {
    adding: bool,
    held: std::collections::HashSet<Key>,
    modifiers: Vec<Key>,
    modifier_used: bool,
    pending: Option<Key>,
    message: Option<String>,
    recording: Option<(Key, Vec<Vec<Key>>)>,
}

impl Editor {
    pub fn cancel(&mut self) {
        *self = Self::default();
    }

    // Preserve observable press order. Modifiers arriving in the same frame
    // have no individual timestamps or left/right information in egui.
    fn update_modifiers(&mut self, m: egui::Modifiers) {
        for (down, key) in [
            (m.ctrl, Key::ControlLeft),
            (m.alt, Key::Alt),
            (m.shift, Key::ShiftLeft),
            (m.mac_cmd, Key::MetaLeft),
        ] {
            if down && !self.modifiers.contains(&key) {
                self.modifiers.push(key);
            }
            if !down {
                self.modifiers.retain(|k| *k != key);
            }
        }
    }

    fn capture(&mut self, k: Key) {
        if self.adding {
            self.adding = false;
            self.pending = (k != Key::Escape).then_some(k);
        } else if let Some((_, steps)) = &mut self.recording {
            let mut chord = self.modifiers.clone();
            chord.push(k);
            steps.push(chord);
        }
    }

    // Consume capture keystrokes before Tab, Space, etc. can activate widgets.
    pub fn input(&mut self, input: &mut egui::RawInput) {
        if !input.focused || (!self.adding && self.recording.is_none()) {
            self.held.clear();
            self.modifiers.clear();
            self.modifier_used = false;
            return;
        }
        input.events.retain(|event| {
            use egui::Event;
            let (key, m) = match event {
                Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => (physical_key.unwrap_or(*key), *modifiers),
                Event::Key {
                    key,
                    physical_key,
                    pressed: false,
                    ..
                } => {
                    if let Some(k) = engine_key(physical_key.unwrap_or(*key)) {
                        self.held.remove(&k);
                    }
                    return true;
                }
                Event::ModifiersChanged(m) => {
                    let previous = self.modifiers.first().copied();
                    self.update_modifiers(*m);
                    if self.modifiers.is_empty() {
                        if !self.modifier_used {
                            if let Some(key) = previous {
                                self.capture(key);
                            }
                        }
                        self.modifier_used = false;
                    } else if self.modifiers.len() > 1 {
                        self.modifier_used = true;
                    }
                    return true;
                }
                Event::Copy => (egui::Key::C, egui::Modifiers::CTRL),
                Event::Cut => (egui::Key::X, egui::Modifiers::CTRL),
                Event::Paste(_) => (egui::Key::V, egui::Modifiers::CTRL),
                Event::Text(_) | Event::Key { pressed: true, .. } => return false,
                _ => return true,
            };
            if let Some(k) = engine_key(key) {
                // egui-winit leaves repeat detection to egui, after this hook.
                if self.held.insert(k) {
                    self.update_modifiers(m);
                    self.modifier_used |= !self.modifiers.is_empty();
                    self.capture(k);
                }
            }
            false
        });
    }

    pub fn show(&mut self, ui: &mut Ui, c: &mut AppConfig, open: &mut bool) -> bool {
        let mut changed = false;
        if let Some(key) = self.pending.take() {
            match c.mappings.entry(key) {
                Entry::Occupied(_) => {
                    self.message = Some(format!("{} is already mapped.", label(&key)))
                }
                Entry::Vacant(row) => {
                    row.insert(Action::MouseClick(MouseButton::Left));
                    changed = true;
                }
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.heading("Mappings");
            if self.adding {
                ui.label("Press a key... Esc to cancel");
                if ui.button("Cancel").clicked() {
                    self.cancel();
                }
            } else if ui.button("Add Mapping").clicked() {
                self.message = None;
                self.adding = true;
            }
            if let Some(msg) = &self.message {
                ui.label(msg);
            }
        });
        let mut keys: Vec<_> = c.mappings.keys().copied().collect();
        keys.sort_by_cached_key(label);
        let mut remove = None;
        egui::Grid::new("mappings")
            .striped(true)
            .spacing([12., 8.])
            .show(ui, |ui| {
                for title in ["Trigger Key", "Action", "Parameters", ""] {
                    ui.strong(title);
                }
                ui.end_row();
                for key in keys {
                    ui.label(label(&key));
                    let action = c.mappings.get_mut(&key).unwrap();
                    let mut i = index(action);
                    egui::ComboBox::from_id_salt(("action", key))
                        .width(145.)
                        .show_index(ui, &mut i, LABELS.len(), |i| LABELS[i]);
                    if i != index(action) {
                        *action = new_action(i, action);
                        changed = true;
                    }
                    ui.push_id(key, |ui| {
                        ui.set_min_width(320.);
                        match action {
                            Action::MouseClick(b) | Action::MouseDoubleClick(b) => {
                                changed |= choice(
                                    ui,
                                    b,
                                    [MouseButton::Left, MouseButton::Right, MouseButton::Middle],
                                )
                            }
                            Action::Window(w) => {
                                changed |= choice(
                                    ui,
                                    w,
                                    [
                                        WindowAction::Close,
                                        WindowAction::Minimize,
                                        WindowAction::Maximize,
                                    ],
                                )
                            }
                            Action::MouseScroll(s) => {
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label("Sensitivity");
                                        changed |= ui
                                            .add(
                                                egui::DragValue::new(&mut s.sensitivity)
                                                    .range(1..=1000)
                                                    .suffix("%"),
                                            )
                                            .changed();
                                        changed |= ui.checkbox(&mut s.invert, "Invert").changed();
                                    });
                                    ui.horizontal(|ui| {
                                        let response =
                                            ui.checkbox(&mut s.acceleration, "Acceleration");
                                        changed |= response
                                            .on_hover_text("Acceleration follows the curve.")
                                            .changed();
                                        *open |= ui.button("Scroll Tuning...").clicked();
                                    });
                                });
                            }
                            Action::KeyMacro(steps) => {
                                ui.horizontal(|ui| {
                                    if ui.button("Capture").clicked() {
                                        self.adding = false;
                                        self.recording = Some((key, steps.clone()));
                                    }
                                    let text = sequence(steps);
                                    ui.add_sized([225., 20.], egui::Label::new(&text).truncate())
                                        .on_hover_text(text);
                                });
                            }
                            _ => (),
                        }
                    });
                    if ui.button("Delete").clicked() {
                        remove = Some(key);
                    }
                    ui.end_row();
                }
            });
        if let Some(key) = remove {
            c.mappings.remove(&key);
            changed = true;
        }
        if let Some((key, steps)) = &mut self.recording {
            let mut close = false;
            egui::Modal::new(egui::Id::unique("macro")).show(ui.ctx(), |ui| {
                ui.set_width(400.);
                ui.heading(format!("Capture macro for {}", label(key)));
                ui.label("Press keys with optional modifiers. Each press adds a chord.");
                egui::ScrollArea::vertical()
                    .id_salt("steps")
                    .max_height(200.)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if steps.is_empty() {
                            ui.label("(no steps yet)");
                        }
                        let mut edit = None;
                        for (i, chord) in steps.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!("{}.", i + 1));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Delete").clicked() {
                                            edit = Some((i, StepEdit::Delete));
                                        }
                                        if ui
                                            .add_enabled(
                                                i + 1 < steps.len(),
                                                egui::Button::new("Down").small(),
                                            )
                                            .clicked()
                                        {
                                            edit = Some((i, StepEdit::Down));
                                        }
                                        if ui
                                            .add_enabled(i > 0, egui::Button::new("Up").small())
                                            .clicked()
                                        {
                                            edit = Some((i, StepEdit::Up));
                                        }
                                        ui.add(egui::Label::new(chord_label(chord)).wrap());
                                    },
                                );
                            });
                        }
                        if let Some((i, action)) = edit {
                            edit_step(steps, i, action);
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.button("Undo").clicked() {
                        steps.pop();
                    }
                    if ui.button("Clear All").clicked() {
                        steps.clear();
                    }
                    if ui.button("Done").clicked() {
                        c.mappings
                            .insert(*key, Action::KeyMacro(std::mem::take(steps)));
                        changed = true;
                        close = true;
                    }
                    close |= ui.button("Cancel").clicked();
                });
            });
            if close {
                self.recording = None;
            }
        }
        changed
    }
}

fn choice<T: PartialEq + std::fmt::Debug>(ui: &mut Ui, value: &mut T, choices: [T; 3]) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt("parameter")
        .selected_text(format!("{value:?}"))
        .show_ui(ui, |ui| {
            for item in choices {
                let text = format!("{item:?}");
                changed |= ui.selectable_value(value, item, text).changed();
            }
        });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moves_steps_within_bounds() {
        let mut steps = vec![vec![Key::KeyA, Key::KeyB], vec![Key::KeyC]];
        let original = steps.clone();
        edit_step(&mut steps, 0, StepEdit::Up);
        edit_step(&mut steps, 1, StepEdit::Down);
        edit_step(&mut steps, 2, StepEdit::Up);
        assert_eq!(steps, original);
        edit_step(&mut steps, 0, StepEdit::Down);
        assert_eq!(steps, vec![vec![Key::KeyC], vec![Key::KeyA, Key::KeyB]]);
        edit_step(&mut steps, 1, StepEdit::Up);
        assert_eq!(steps, original);
    }

    #[test]
    fn deletes_only_the_selected_step() {
        let mut steps = vec![vec![Key::KeyA], vec![Key::KeyB], vec![Key::KeyC]];
        edit_step(&mut steps, 1, StepEdit::Delete);
        edit_step(&mut steps, 2, StepEdit::Delete);
        assert_eq!(steps, vec![vec![Key::KeyA], vec![Key::KeyC]]);
    }

    #[test]
    fn records_ordered_chords_without_auto_repeat() {
        let mut editor = Editor {
            recording: Some((Key::KeyJ, vec![])),
            ..Default::default()
        };
        let mut input = egui::RawInput {
            focused: true,
            events: vec![egui::Event::ModifiersChanged(egui::Modifiers::SHIFT)],
            ..Default::default()
        };
        editor.input(&mut input);
        let modifiers = egui::Modifiers::SHIFT | egui::Modifiers::CTRL;
        let key = |key, pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        use egui::Key::{A, B};
        input.events = vec![key(A, true), key(A, true), key(A, false), key(B, true)];
        editor.input(&mut input);
        assert_eq!(
            editor.recording.unwrap().1,
            vec![
                vec![Key::ShiftLeft, Key::ControlLeft, Key::KeyA],
                vec![Key::ShiftLeft, Key::ControlLeft, Key::KeyB]
            ]
        );
    }
    #[test]
    fn action_order_matches_defaults() {
        for i in 0..LABELS.len() {
            assert_eq!(index(&new_action(i, &Action::WindowDrag)), i);
        }
    }

    #[test]
    fn key_labels() {
        use Key::*;
        for (key, expected) in [
            (ShiftLeft, "Shift"),
            (ShiftRight, "Shift"),
            (ControlLeft, "Ctrl"),
            (ControlRight, "Ctrl"),
            (Alt, "Alt"),
            (AltGr, "Alt"),
            (MetaLeft, "Win"),
            (MetaRight, "Win"),
            (LeftArrow, "Left"),
            (RightArrow, "Right"),
            (UpArrow, "Up"),
            (DownArrow, "Down"),
            (Return, "Enter"),
            (Escape, "Esc"),
            (CapsLock, "Caps"),
            (Kp0, "Num0"),
            (Kp9, "Num9"),
            (KpMultiply, "Num*"),
            (KpDivide, "Num/"),
            (KpPlus, "Num+"),
            (KpMinus, "Num-"),
            (KpDelete, "Num."),
            (KpReturn, "NumEnter"),
            (KeyJ, "J"),
            (PageDown, "PageDown"),
        ] {
            assert_eq!(label(&key), expected, "{key:?}");
        }
        assert_eq!(label(&Key::Num2), "2");
    }

    #[test]
    fn sequence_distinguishes_chords_from_simultaneous_keys() {
        use Key::*;
        assert_eq!(
            sequence(&[
                vec![ShiftLeft],
                vec![KeyA],
                vec![KeyS],
                vec![KeyD],
                vec![ControlLeft, KeyA]
            ]),
            "Shift , A , S , D , Ctrl + A"
        );
    }
}
