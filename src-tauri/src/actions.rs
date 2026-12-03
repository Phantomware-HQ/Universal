use std::path::PathBuf;
use crate::core::{parse_desktop_file, AppState};

#[tauri::command]
pub(crate) fn open_file(path: String) -> Result<(), String> {
    open::that(&path).map_err(|e| e.to_string())
}

fn recent_items_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("universal-launcher")
        .join("recent.txt")
}

pub(crate) fn load_recent_items() -> Vec<String> {
    std::fs::read_to_string(recent_items_path())
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

fn persist_recent_items(items: &[String]) -> Result<(), String> {
    let path = recent_items_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let content = items.iter().rev().take(25).rev().cloned().collect::<Vec<_>>().join("\n");
    std::fs::write(path, content).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn open_app(state: tauri::State<AppState>, path: String) -> Result<(), String> {
    let path_buf = PathBuf::from(&path);
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new(&path_buf)
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut recents = state.recent_items.lock().map_err(|e| e.to_string())?;
        recents.push(path_buf.file_stem().map(|v| v.to_string_lossy().to_string()).unwrap_or_else(|| path.clone()));
        persist_recent_items(&recents)?;
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
    let app = parse_desktop_file(&path_buf);
    if let Some(app) = app.as_ref() {
        if !app.exec.is_empty() {
            let parts: Vec<&str> = app.exec.split_whitespace().collect();
            if !parts.is_empty() {
                let mut cmd = std::process::Command::new(parts[0]);
                for arg in &parts[1..] { cmd.arg(arg); }
                cmd.spawn().map_err(|e| e.to_string())?;
                let mut recents = state.recent_items.lock().map_err(|e| e.to_string())?;
                recents.push(app.name.clone());
                persist_recent_items(&recents)?;
                return Ok(());
            }
        }
    }
    if let Some(filename) = path_buf.file_name() {
        std::process::Command::new("gtk-launch")
            .arg(filename.to_string_lossy().to_string())
            .spawn().map_err(|e| e.to_string())?;
        if let Some(app) = app {
            let mut recents = state.recent_items.lock().map_err(|e| e.to_string())?;
            recents.push(app.name);
            persist_recent_items(&recents)?;
        }
    }
    Ok(())
    }
}

#[tauri::command]
pub(crate) fn copy_to_clipboard(text: String) -> Result<(), String> {
    use arboard::Clipboard;
    let mut clipboard = Clipboard::new().map_err(|e| e.to_string())?;
    clipboard.set_text(&text).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub(crate) fn web_search(query: String) -> Result<(), String> {
    let url = format!("https://www.google.com/search?q={}", query.replace(' ', "+"));
    open::that(&url).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn youtube_search(query: String) -> Result<(), String> {
    let url = format!("https://www.youtube.com/results?search_query={}", query.replace(' ', "+"));
    open::that(&url).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn system_command(cmd: String) -> Result<String, String> {
    match cmd.as_str() {
        "lock" => {
            #[cfg(target_os = "linux")]
            {
                let result = std::process::Command::new("cinnamon-screensaver-command").arg("--lock").spawn();
                if result.is_err() {
                    std::process::Command::new("xdg-screensaver").arg("lock").spawn().map_err(|e| e.to_string())?;
                }
            }

            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("rundll32.exe")
                    .args(["user32.dll", "LockWorkStation"])
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Ok("Screen locked".to_string())
        }
        "shutdown" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("shutdown").arg("-h").arg("now").spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("shutdown").args(["/s", "/t", "0"]).spawn().map_err(|e| e.to_string())?;
            }
            Ok("Shutting down...".to_string())
        }
        "reboot" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("shutdown").arg("-r").arg("now").spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("shutdown").args(["/r", "/t", "0"]).spawn().map_err(|e| e.to_string())?;
            }
            Ok("Rebooting...".to_string())
        }
        "sleep" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("systemctl").arg("suspend").spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("rundll32.exe")
                    .args(["powrprof.dll", "SetSuspendState", "0", "1", "0"])
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Ok("Sleeping...".to_string())
        }
        "logout" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("cinnamon-session-quit").arg("--logout").spawn()
                    .or_else(|_| std::process::Command::new("gnome-session-quit").arg("--logout").spawn())
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("shutdown").args(["/l"]).spawn().map_err(|e| e.to_string())?;
            }
            Ok("Logging out...".to_string())
        }
        "settings" => {
            #[cfg(target_os = "linux")]
            {
                let result = std::process::Command::new("cinnamon-settings").spawn();
                if result.is_err() {
                    std::process::Command::new("gnome-control-center").spawn().map_err(|e| e.to_string())?;
                }
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("ms-settings:").spawn()
                    .or_else(|_| std::process::Command::new("start").arg("ms-settings:").spawn())
                    .map_err(|e| e.to_string())?;
            }
            Ok("Settings opened".to_string())
        }
        "volumeup" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("pactl").args(["set-sink-volume", "@DEFAULT_SINK@", "+5%"]).spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("powershell")
                    .args(["-Command", "(New-Object -ComObject WScript.Shell).SendKeys([char]175)"])
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Ok("Volume up".to_string())
        }
        "volumedown" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("pactl").args(["set-sink-volume", "@DEFAULT_SINK@", "-5%"]).spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("powershell")
                    .args(["-Command", "(New-Object -ComObject WScript.Shell).SendKeys([char]174)"])
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Ok("Volume down".to_string())
        }
        "volumemute" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("pactl").args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"]).spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("powershell")
                    .args(["-Command", "(New-Object -ComObject WScript.Shell).SendKeys([char]173)"])
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Ok("Mute toggled".to_string())
        }
        "brightnessup" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("brightnessctl").args(["set", "+10%"]).spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("powershell")
                    .args(["-Command", "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1, [Math]::Min((Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightness).CurrentBrightness + 10, 100))"])
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Ok("Brightness up".to_string())
        }
        "brightnessdown" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("brightnessctl").args(["set", "10%-"]).spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("powershell")
                    .args(["-Command", "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1, [Math]::Max((Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightness).CurrentBrightness - 10, 0))"])
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Ok("Brightness down".to_string())
        }
        "wifi" => {
            #[cfg(target_os = "linux")]
            {
                let status = std::process::Command::new("nmcli").args(["radio", "wifi"]).output().map_err(|e| e.to_string())?;
                let status_str = String::from_utf8_lossy(&status.stdout);
                if status_str.contains("enabled") {
                    std::process::Command::new("nmcli").args(["radio", "wifi", "off"]).spawn().map_err(|e| e.to_string())?;
                    Ok("Wi-Fi disabled".to_string())
                } else {
                    std::process::Command::new("nmcli").args(["radio", "wifi", "on"]).spawn().map_err(|e| e.to_string())?;
                    Ok("Wi-Fi enabled".to_string())
                }
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("explorer")
                    .arg("ms-settings:network-wifi")
                    .spawn()
                    .map_err(|e| e.to_string())?;
                Ok("Wi-Fi settings opened".to_string())
            }
        }
        "bluetooth" => {
            #[cfg(target_os = "linux")]
            {
                let status = std::process::Command::new("rfkill").args(["list", "bluetooth"]).output().map_err(|e| e.to_string())?;
                let status_str = String::from_utf8_lossy(&status.stdout);
                if status_str.contains("Soft blocked: yes") {
                    std::process::Command::new("rfkill").args(["unblock", "bluetooth"]).spawn().map_err(|e| e.to_string())?;
                    Ok("Bluetooth enabled".to_string())
                } else {
                    std::process::Command::new("rfkill").args(["block", "bluetooth"]).spawn().map_err(|e| e.to_string())?;
                    Ok("Bluetooth disabled".to_string())
                }
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("explorer")
                    .arg("ms-settings:bluetooth")
                    .spawn()
                    .map_err(|e| e.to_string())?;
                Ok("Bluetooth settings opened".to_string())
            }
        }
        "screenshot" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("gnome-screenshot").arg("--interactive").spawn()
                    .or_else(|_| std::process::Command::new("xfce4-screenshooter").spawn())
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("snippingtool").spawn()
                    .or_else(|_| std::process::Command::new("explorer").arg("ms-screenclip:").spawn())
                    .map_err(|e| e.to_string())?;
            }
            Ok("Screenshot taken".to_string())
        }
        "taskmanager" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("gnome-system-monitor").spawn()
                    .or_else(|_| std::process::Command::new("xfce4-taskmanager").spawn())
                    .or_else(|_| std::process::Command::new("htop").arg("-t").spawn())
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("taskmgr").spawn().map_err(|e| e.to_string())?;
            }
            Ok("Task manager opened".to_string())
        }
        "calculator" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("gnome-calculator").spawn()
                    .or_else(|_| std::process::Command::new("galculator").spawn())
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("calc").spawn().map_err(|e| e.to_string())?;
            }
            Ok("Calculator opened".to_string())
        }
        "filemanager" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("nemo").spawn()
                    .or_else(|_| std::process::Command::new("nautilus").spawn())
                    .or_else(|_| std::process::Command::new("thunar").spawn())
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("explorer").spawn().map_err(|e| e.to_string())?;
            }
            Ok("File manager opened".to_string())
        }
        "terminal" => {
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("gnome-terminal").spawn()
                    .or_else(|_| std::process::Command::new("xfce4-terminal").spawn())
                    .or_else(|_| std::process::Command::new("x-terminal-emulator").spawn())
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("cmd").arg("/c").arg("start").arg("cmd").spawn()
                    .or_else(|_| std::process::Command::new("powershell").spawn())
                    .map_err(|e| e.to_string())?;
            }
            Ok("Terminal opened".to_string())
        }
        _ => Err("Unknown command".to_string())
    }
}

#[tauri::command]
pub(crate) fn get_index_stats(state: tauri::State<AppState>) -> Result<serde_json::Value, String> {
    let app_count = state.app_index.lock().unwrap().len();
    let file_count = state.file_index.lock().unwrap().len();
    Ok(serde_json::json!({
        "apps": app_count,
        "files": file_count
    }))
}

#[tauri::command]
pub(crate) fn execute_command(cmd: String) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    let output = std::process::Command::new("sh")
        .arg("-c")
        .arg(&cmd)
        .output()
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    let output = std::process::Command::new("cmd")
        .args(["/C", &cmd])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if !error.is_empty() {
            return Err(error);
        }
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}
