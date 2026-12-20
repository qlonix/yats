use rdev::Key;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ScrollConfig {
    pub sensitivity: u32,
    #[serde(default)]
    pub invert: bool,
    #[serde(default)]
    pub acceleration: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum WindowAction {
    Close,
    Minimize,
    Maximize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", content = "value")]
pub enum Action {
    MouseClick(MouseButton),
    MouseDoubleClick(MouseButton),
    MouseScroll(ScrollConfig),
    KeyMacro(Vec<Vec<Key>>),
    Window(WindowAction),
    WindowDrag,
    BrowserBack,
    BrowserForward,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AppConfig {
    pub mappings: HashMap<Key, Action>,
    pub release_delay_ms: u64,
    #[serde(default = "default_sensitivity")]
    pub scroll_sensitivity: u32,
    #[serde(default = "default_scroll_speed")]
    pub scroll_speed: u32,
    #[serde(default)]
    pub scroll_invert: bool,
    #[serde(default = "default_linux_min_scroll_speed")]
    pub linux_min_scroll_speed: f32,
    #[serde(default = "default_linux_max_scroll_speed")]
    pub linux_max_scroll_speed: f32,
    #[serde(default)]
    pub linux_max_input_speed: i32,
    #[serde(default)]
    pub linux_use_scroll_curve: bool,
    #[serde(default = "default_linux_scroll_curve")]
    pub linux_scroll_curve: Vec<(f32, f32)>,
    // Expose whether the frontend should scale the fallback curve.
    #[serde(skip_deserializing)]
    pub linux_scroll_curve_is_default: bool,
    #[serde(default = "default_palm_rejection")]
    pub palm_rejection: bool,
    #[serde(default = "default_palm_rejection_delay")]
    pub palm_rejection_delay_ms: u64,
    /// トリガー検出方式: "contact"（接触検出）/ "movement"（移動検出）/
    /// "auto"（両方）。"" は未設定で、既定はプラットフォーム依存
    /// （Linux は接触検出、Windows は移動検出 = どちらも従来の挙動）。
    #[serde(default = "default_trigger_detection")]
    pub trigger_detection: String,
    #[serde(default = "default_browser_scroll_route")]
    pub browser_scroll_route: String,
    #[serde(default = "default_check_for_updates")]
    pub check_for_updates: bool,
}

fn default_browser_scroll_route() -> String {
    "auto".into()
}

fn default_check_for_updates() -> bool {
    true
}

fn default_trigger_detection() -> String {
    String::new()
}

fn default_sensitivity() -> u32 {
    1
}

fn default_scroll_speed() -> u32 {
    // Scroll Speed スライダー（5..50）の中央値。カーブ使用時は 25 を等倍として扱う
    25
}

fn default_linux_min_scroll_speed() -> f32 {
    1.0
}

fn default_linux_max_scroll_speed() -> f32 {
    #[cfg(target_os = "linux")]
    return 100.0;
    #[cfg(target_os = "windows")]
    return 1000.0;
}

fn default_linux_scroll_curve() -> Vec<(f32, f32)> {
    vec![
        (0.0, 1.6335227),
        (1305.0, 3.90625),
        (1730.0, 21.448864),
        (2000.0, 79.360794),
    ]
}

fn default_palm_rejection() -> bool {
    true
}

fn default_palm_rejection_delay() -> u64 {
    500
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut mappings = HashMap::new();
        // デフォルトマッピング (v2.4.0)
        mappings.insert(Key::KeyD, Action::MouseClick(MouseButton::Right));
        mappings.insert(Key::KeyF, Action::MouseClick(MouseButton::Left));
        mappings.insert(
            Key::KeyG,
            Action::KeyMacro(vec![vec![Key::Alt, Key::LeftArrow]]),
        );
        mappings.insert(
            Key::KeyH,
            Action::KeyMacro(vec![vec![Key::Alt, Key::RightArrow]]),
        );
        mappings.insert(Key::KeyJ, Action::MouseClick(MouseButton::Left));
        mappings.insert(Key::KeyK, Action::MouseClick(MouseButton::Right));
        mappings.insert(
            Key::KeyL,
            Action::MouseScroll(ScrollConfig {
                sensitivity: 100,
                invert: false,
                acceleration: false,
            }),
        );
        mappings.insert(Key::KeyQ, Action::Window(WindowAction::Close));
        mappings.insert(Key::KeyR, Action::Window(WindowAction::Maximize));
        mappings.insert(
            Key::KeyS,
            Action::MouseScroll(ScrollConfig {
                sensitivity: 100,
                invert: false,
                acceleration: false,
            }),
        );
        mappings.insert(Key::KeyV, Action::MouseDoubleClick(MouseButton::Left));
        mappings.insert(Key::KeyW, Action::Window(WindowAction::Minimize));

        Self {
            mappings,
            release_delay_ms: 200,
            scroll_sensitivity: 1,
            scroll_speed: 25,
            scroll_invert: true,
            linux_min_scroll_speed: 1.0,
            linux_max_scroll_speed: 100.0,
            linux_max_input_speed: 0,
            linux_use_scroll_curve: true,
            linux_scroll_curve: default_linux_scroll_curve(),
            linux_scroll_curve_is_default: true,
            palm_rejection: true,
            palm_rejection_delay_ms: 500,
            trigger_detection: String::new(),
            browser_scroll_route: default_browser_scroll_route(),
            check_for_updates: default_check_for_updates(),
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let path = config_path();
        if path.exists() {
            if let Ok(content) = fs::read_to_string(path) {
                if let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&content) {
                    let curve_is_default = value.get("linux_scroll_curve").is_none();
                    // 最初に直接デシリアライズを試みる
                    if let Ok(mut config) = serde_json::from_str::<AppConfig>(&content) {
                        config.linux_scroll_curve_is_default = curve_is_default;
                        return config;
                    }

                    // 失敗した場合、KeyMacro 型の手動移行を試みる
                    if let Some(mappings) =
                        value.get_mut("mappings").and_then(|m| m.as_object_mut())
                    {
                        for (_, action) in mappings {
                            if action.get("type")
                                == Some(&serde_json::Value::String("KeyMacro".to_string()))
                            {
                                if let Some(val) = action.get_mut("value") {
                                    if val.is_array() {
                                        let arr = val.as_array().unwrap();
                                        // 文字列のフラット配列の場合、ネストする
                                        if !arr.is_empty() && arr[0].is_string() {
                                            let migrated = serde_json::json!([arr]);
                                            *val = migrated;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    // 移行したオブジェクトのデシリアライズを試みる
                    if let Ok(mut config) = serde_json::from_value::<AppConfig>(value) {
                        config.linux_scroll_curve_is_default = curve_is_default;
                        return config;
                    }
                }
            }
        }
        AppConfig::default()
    }

    pub fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let path = config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self)?;
        fs::write(path, content)?;
        Ok(())
    }
}

const APP_ID: &str = "com.yats.app";

fn config_path() -> PathBuf {
    dirs::config_dir()
        .expect("Failed to get config dir")
        .join(APP_ID)
        .join("config.json")
}

pub fn log_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    return dirs::home_dir()
        .expect("Failed to get log dir")
        .join("Library/Logs")
        .join(APP_ID);

    #[cfg(not(target_os = "macos"))]
    dirs::data_local_dir()
        .expect("Failed to get log dir")
        .join(APP_ID)
        .join("logs")
}
