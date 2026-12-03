mod actions;
mod core;
mod preferences;
mod system_info;

use crate::actions::{copy_to_clipboard, execute_command, get_index_stats, load_recent_items, open_app, open_file, system_command, web_search, youtube_search};
use crate::core::{index_apps, index_files, refresh_index, search, AppState};
use crate::preferences::{get_autostart, get_recent_files, get_shortcut, set_autostart, set_shortcut};
use crate::system_info::get_system_info;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "windows")]
use std::sync::atomic::AtomicU64;
use std::sync::Mutex;
use std::thread;
use tauri::Manager;
use rdev::{listen, Event, EventType, Key};
#[cfg(target_os = "windows")]
use std::sync::Arc;
#[cfg(target_os = "windows")]
use std::time::Duration;

#[cfg(target_os = "windows")]
fn register_windows_hotkey(shortcut: &str) -> Option<(u32, u32)> {
    use winapi::um::winuser::{MOD_ALT, MOD_CONTROL, VK_SPACE};

    let normalized = shortcut.trim().to_lowercase();
    let (modifier, key) = normalized.split_once('+')?;
    let modifier = match modifier {
        "ctrl" => MOD_CONTROL as u32,
        "alt" => MOD_ALT as u32,
        _ => return None,
    };
    let key = match key {
        "space" => VK_SPACE as u32,
        "l" => 'L' as u32,
        "p" => 'P' as u32,
        "u" => 'U' as u32,
        "k" => 'K' as u32,
        _ => return None,
    };
    Some((modifier, key))
}

#[cfg(target_os = "windows")]
fn start_windows_hotkey_listener(app_handle: tauri::AppHandle, registered: Arc<AtomicBool>) {
    thread::spawn(move || {
        use std::ptr::null_mut;
        use winapi::um::errhandlingapi::GetLastError;
        use winapi::um::winuser::{
            PeekMessageW, RegisterHotKey, UnregisterHotKey, MSG, MOD_NOREPEAT, PM_REMOVE,
            WM_HOTKEY,
        };

        let config_path = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("universal-launcher")
            .join("shortcut.txt");
        let mut current_shortcut = String::new();

        loop {
            let shortcut = std::fs::read_to_string(&config_path)
                .unwrap_or_else(|_| "ctrl+space".to_string())
                .trim()
                .to_lowercase();

            if shortcut != current_shortcut {
                if !current_shortcut.is_empty() {
                    unsafe {
                        UnregisterHotKey(null_mut(), 1);
                    }
                }
                registered.store(false, Ordering::SeqCst);
                current_shortcut.clone_from(&shortcut);

                if let Some((modifiers, key)) = register_windows_hotkey(&shortcut) {
                    let success = unsafe {
                        RegisterHotKey(
                            null_mut(),
                            1,
                            modifiers | MOD_NOREPEAT as u32,
                            key,
                        ) != 0
                    };
                    if success {
                        registered.store(true, Ordering::SeqCst);
                    } else {
                        eprintln!(
                            "Windows global hotkey registration failed (error {}); using keyboard-hook fallback",
                            unsafe { GetLastError() }
                        );
                    }
                } else {
                    eprintln!("Unsupported Windows shortcut '{shortcut}'; using keyboard-hook fallback");
                }
            }

            let mut message: MSG = unsafe { std::mem::zeroed() };
            while unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
                if message.message == WM_HOTKEY && message.wParam == 1 {
                    if let Err(error) = schedule_launcher_toggle(app_handle.clone()) {
                        eprintln!("Failed to toggle launcher from Windows hotkey: {error}");
                    }
                }
            }

            thread::sleep(Duration::from_millis(40));
        }
    });
}

#[cfg(target_os = "windows")]
fn schedule_launcher_toggle(app_handle: tauri::AppHandle) -> Result<(), String> {
    static LAST_TOGGLE_MS: AtomicU64 = AtomicU64::new(0);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_millis() as u64;
    let mut previous = LAST_TOGGLE_MS.load(Ordering::SeqCst);
    loop {
        if now.saturating_sub(previous) < 250 {
            return Ok(());
        }
        match LAST_TOGGLE_MS.compare_exchange(previous, now, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => break,
            Err(actual) => previous = actual,
        }
    }

    let handle = app_handle.clone();
    app_handle
        .run_on_main_thread(move || {
            if let Some(window) = handle.get_webview_window("main") {
                match window.is_visible() {
                    Ok(true) => {
                        if let Err(error) = window.hide() {
                            eprintln!("Failed to hide launcher window: {error}");
                        }
                    }
                    Ok(false) => match window.show() {
                        Ok(()) => {
                            if let Err(error) = window.center() {
                                eprintln!("Failed to center launcher window: {error}");
                            }
                            if let Err(error) = window.set_focus() {
                                eprintln!("Failed to focus launcher window: {error}");
                            }
                        }
                        Err(error) => eprintln!("Failed to show launcher window: {error}"),
                    },
                    Err(error) => eprintln!("Failed to check launcher visibility: {error}"),
                }
            }
        })
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn toggle_launcher(app_handle: tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        return schedule_launcher_toggle(app_handle);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let window = app_handle
            .get_webview_window("main")
            .ok_or_else(|| "Launcher window not found".to_string())?;
        if window.is_visible().map_err(|error| error.to_string())? {
            window.hide().map_err(|error| error.to_string())?;
        } else {
            window.show().map_err(|error| error.to_string())?;
            window.center().map_err(|error| error.to_string())?;
            window.set_focus().map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut apps = HashMap::new();
    let mut files = HashMap::new();
    index_apps(&mut apps);
    index_files(&mut files);
    let recent_items = load_recent_items();
    println!("Indexed {} apps and {} files", apps.len(), files.len());

    tauri::Builder::default()
        .manage(AppState {
    app_index: Mutex::new(apps),
    file_index: Mutex::new(files),
    recent_items: Mutex::new(recent_items),
})
       .invoke_handler(tauri::generate_handler![search, open_file, open_app, web_search, system_command, get_recent_files, get_autostart, set_autostart, set_shortcut, youtube_search, copy_to_clipboard, get_system_info, get_shortcut, get_index_stats, refresh_index, execute_command, toggle_launcher])
        .setup(|app| {
            use tauri::tray::{TrayIconBuilder, MouseButton, MouseButtonState, TrayIconEvent};
            use tauri::menu::{MenuBuilder, MenuItemBuilder};

            let window = app.get_webview_window("main").unwrap();
            window.center().unwrap();
            window.hide().unwrap();

            let toggle_item = MenuItemBuilder::with_id("toggle", "Show/Hide").build(app).unwrap();
            let quit_item = MenuItemBuilder::with_id("quit", "Quit").build(app).unwrap();
            let menu = MenuBuilder::new(app)
                .item(&toggle_item)
                .item(&quit_item)
                .build()
                .unwrap();

            let _tray = TrayIconBuilder::new()
            .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .tooltip("Universal Launcher")
                .on_menu_event(|app, event| {
                    match event.id().as_ref() {
                        "toggle" => {
                            if let Some(window) = app.get_webview_window("main") {
                                if window.is_visible().unwrap_or(false) {
                                    let _ = window.hide();
                                } else {
                                    let _ = window.show();
                                    let _ = window.set_focus();
                                }
                            }
                        }
                        "quit" => {
                            app.exit(0);
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            if window.is_visible().unwrap_or(false) {
                                let _ = window.hide();
                            } else {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                })
                .build(app)
                .unwrap();

            let app_handle = app.handle().clone();
            #[cfg(target_os = "windows")]
            let hotkey_registered = Arc::new(AtomicBool::new(false));
            #[cfg(target_os = "windows")]
            start_windows_hotkey_listener(app_handle.clone(), Arc::clone(&hotkey_registered));
            thread::spawn(move || {
                #[cfg(not(target_os = "windows"))]
                let ctrl_down = AtomicBool::new(false);
                #[cfg(not(target_os = "windows"))]
                let alt_down = AtomicBool::new(false);
                
                listen(move |event: Event| {
                    #[cfg(target_os = "windows")]
                    if hotkey_registered.load(Ordering::SeqCst) {
                        return;
                    }

                    let shortcut_str = std::fs::read_to_string(
                        dirs::config_dir()
                            .unwrap_or_else(|| PathBuf::from("."))
                            .join("universal-launcher")
                            .join("shortcut.txt")
                    )
                    .unwrap_or_else(|_| "ctrl+space".to_string())
                    .trim()
                    .to_string();
                    let parts: Vec<&str> = shortcut_str.split('+').collect();
                    let use_ctrl = parts[0] == "ctrl";
                    let key_char = parts.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| "space".to_string());
                    let target_key = match key_char.as_str() {
                        "space" => Key::Space,
                        "l" => Key::KeyL,
                        "p" => Key::KeyP,
                        "u" => Key::KeyU,
                        "k" => Key::KeyK,
                        _ => Key::Space,
                    };
                    match event.event_type {
                        #[cfg(not(target_os = "windows"))]
                        EventType::KeyPress(Key::Alt) => { alt_down.store(true, Ordering::SeqCst); }
                        #[cfg(not(target_os = "windows"))]
                        EventType::KeyRelease(Key::Alt) => { alt_down.store(false, Ordering::SeqCst); }
                        #[cfg(not(target_os = "windows"))]
                        EventType::KeyPress(Key::ControlLeft) | EventType::KeyPress(Key::ControlRight) => { 
                            ctrl_down.store(true, Ordering::SeqCst); 
                        }
                        #[cfg(not(target_os = "windows"))]
                        EventType::KeyRelease(Key::ControlLeft) | EventType::KeyRelease(Key::ControlRight) => { 
                            ctrl_down.store(false, Ordering::SeqCst); 
                        }
                        EventType::KeyPress(key) if key == target_key => {
                            #[cfg(target_os = "windows")]
                            let modifier_active = unsafe {
                                let modifier = if use_ctrl {
                                    winapi::um::winuser::VK_CONTROL
                                } else {
                                    winapi::um::winuser::VK_MENU
                                };
                                winapi::um::winuser::GetAsyncKeyState(modifier) < 0
                            };
                            #[cfg(not(target_os = "windows"))]
                            let modifier_active = if use_ctrl { 
                                ctrl_down.load(Ordering::SeqCst) 
                            } else { 
                                alt_down.load(Ordering::SeqCst) 
                            };
                            
                            if modifier_active {
                                #[cfg(target_os = "windows")]
                                if let Err(error) = schedule_launcher_toggle(app_handle.clone()) {
                                    eprintln!("Failed to toggle launcher from keyboard-hook fallback: {error}");
                                }
                                #[cfg(not(target_os = "windows"))]
                                if let Some(window) = app_handle.get_webview_window("main") {
                                    if window.is_visible().unwrap_or(false) {
                                        let _ = window.hide();
                                    } else {
                                        let _ = window.show();
                                        let _ = window.center();
                                        let _ = window.set_focus();
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }).ok();
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}