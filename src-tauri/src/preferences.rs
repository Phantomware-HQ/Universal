use std::path::PathBuf;
use crate::core::{get_app_icon_name, AppState, SearchResult};

#[tauri::command]
pub(crate) fn get_recent_files(state: tauri::State<AppState>) -> Vec<SearchResult> {
    let recents = state.recent_items.lock().unwrap();
    let app_index = state.app_index.lock().unwrap();
    let mut results = Vec::new();

    for item in recents.iter().rev().take(8) {
        let lower = item.to_lowercase();
        if let Some(app) = app_index.get(&lower) {
            results.push(SearchResult {
                name: app.name.clone(),
                desc: "Recently opened".to_string(),
                icon: get_app_icon_name(&app.icon),
                result_type: "recent".to_string(),
                path: app.path.to_string_lossy().to_string(),
            });
        }
    }

    results
}

#[tauri::command]
pub(crate) fn get_autostart() -> Result<bool, String> {
    let auto = auto_launch::AutoLaunchBuilder::new()
        .set_app_name("universal-launcher")
        .set_app_path(&std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy())
        .build()
        .map_err(|e| e.to_string())?;
    Ok(auto.is_enabled().unwrap_or(false))
}

#[tauri::command]
pub(crate) fn set_autostart(enable: bool) -> Result<(), String> {
    let auto = auto_launch::AutoLaunchBuilder::new()
        .set_app_name("universal-launcher")
        .set_app_path(&std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy())
        .build()
        .map_err(|e| e.to_string())?;
    
    if enable {
        auto.enable().map_err(|e| e.to_string())?;
    } else {
        auto.disable().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn get_shortcut() -> Result<String, String> {
    let config_path = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("universal-launcher")
        .join("shortcut.txt");
    
    if let Ok(content) = std::fs::read_to_string(&config_path) {
        Ok(content.trim().to_string())
    } else {
        Ok("ctrl+space".to_string())
    }
}

#[tauri::command]
pub(crate) fn set_shortcut(shortcut: String) -> Result<(), String> {
    let config_path = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("universal-launcher")
        .join("shortcut.txt");
    
    if let Some(parent) = config_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&config_path, &shortcut).map_err(|e| e.to_string())?;
    Ok(())
}
