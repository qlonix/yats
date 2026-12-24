#![cfg_attr(windows, windows_subsystem = "windows")]
#[path = "../../src-tauri/src/config.rs"]
mod config;
#[path = "../../src-tauri/src/keyboard_hook.rs"]
mod keyboard_hook;
#[path = "../../src-tauri/src/platform/mod.rs"]
mod platform;
#[path = "../../src-tauri/src/touchpad_monitor.rs"]
mod touchpad_monitor;
#[path = "../../src-tauri/src/update_check.rs"]
mod update_check;

#[cfg(windows)]
mod tray;
mod ui;

use config::AppConfig;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};
use touchpad_monitor::TouchpadMonitor;

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
static LOG_TX: OnceLock<Sender<String>> = OnceLock::new();

pub(crate) fn lock_unpoison<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn read_unpoison<T>(l: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    l.read().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn write_unpoison<T>(l: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    l.write().unwrap_or_else(|e| e.into_inner())
}

pub fn audit_log(msg: &str) {
    if let Some(tx) = LOG_TX.get() {
        let _ = tx.send(msg.to_string()).ok();
    }
}

fn start_audit_worker() {
    let (tx, rx) = channel::<String>();
    let _ = LOG_TX.set(tx);

    std::thread::spawn(move || {
        let pid = std::process::id();
        while let Ok(msg) = rx.recv() {
            if let Some(path) = LOG_PATH.get() {
                if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
                    let _ = writeln!(
                        file,
                        "[{}] [PID:{}] {}",
                        chrono::Local::now().format("%H:%M:%S"),
                        pid,
                        msg
                    );
                }
            }
        }
    });
}

/// 設定の検出方式文字列をモニタ側の数値表現に変換する
/// （0=接触検出, 1=移動検出, 2=自動）。未設定（""）の場合は移動検出。
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn trigger_mode_value(s: &str) -> u8 {
    match s {
        "contact" => 0,
        "" | "movement" => 1,
        "auto" => 2,
        _ => u8::from(cfg!(target_os = "windows")),
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn trigger_mode_value(_s: &str) -> u8 {
    0
}

fn sync_monitor(monitor: &TouchpadMonitor, config: &AppConfig) {
    monitor
        .state
        .release_delay_ms
        .store(config.release_delay_ms as u32, Ordering::SeqCst);
    monitor.state.trigger_mode.store(
        trigger_mode_value(&config.trigger_detection),
        Ordering::SeqCst,
    );
    #[cfg(target_os = "linux")]
    platform::set_browser_scroll_route(&config.browser_scroll_route);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    let _instance = {
        use windows::core::{w, Owned};
        use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        use windows::Win32::System::Threading::CreateMutexW;
        // Keep the handle alive until the event loop exits.
        unsafe {
            let handle = CreateMutexW(None, false, w!("Local\\YATS-Lite"))?;
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            let guard = Owned::new(handle);
            if exists {
                return Ok(());
            }
            guard
        }
    };
    let show_settings = std::env::args_os().skip(1).any(|arg| arg == "--settings");
    let log_dir = config::log_dir();
    let _ = std::fs::create_dir_all(&log_dir);
    let _ = LOG_PATH.set(log_dir.join("hardware_audit.txt"));
    start_audit_worker();
    audit_log(&format!(
        "[SYSTEM] !!!!!!!! APPLICATION STARTING (PID: {}) !!!!!!!!",
        std::process::id()
    ));

    let config = Arc::new(RwLock::new(AppConfig::load()));
    ui::run(config, show_settings)?;
    Ok(())
}
