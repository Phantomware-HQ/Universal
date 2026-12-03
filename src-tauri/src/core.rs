use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use chrono::prelude::*;
use walkdir::WalkDir;
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;

pub(crate) struct AppInfo {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) icon: String,
    pub(crate) exec: String,
}

pub(crate) struct AppState {
    pub(crate) app_index: Mutex<HashMap<String, AppInfo>>,
    pub(crate) file_index: Mutex<HashMap<String, PathBuf>>,
    pub(crate) recent_items: Mutex<Vec<String>>,
}

#[derive(serde::Serialize, Clone)]
pub(crate) struct SearchResult {
    pub(crate) name: String,
    pub(crate) desc: String,
    pub(crate) icon: String,
    pub(crate) result_type: String,
    pub(crate) path: String,
}

pub(crate) fn parse_desktop_file(path: &PathBuf) -> Option<AppInfo> {
    let content = std::fs::read_to_string(path).ok()?;
    let mut name = String::new();
    let mut icon = String::new();
    let mut exec = String::new();

    for line in content.lines() {
        if line.starts_with("Name=") { name = line[5..].trim().to_string(); }
        else if line.starts_with("Icon=") { icon = line[5..].trim().to_string(); }
        else if line.starts_with("Exec=") { exec = line[5..].trim().to_string(); }
    }

    if name.is_empty() { return None; }

    exec = exec.replace("%u", "").replace("%U", "").replace("%f", "").replace("%F", "")
        .replace("%d", "").replace("%D", "").replace("%n", "").replace("%N", "")
        .replace("%i", "").replace("%c", "").replace("%k", "").replace("%v", "")
        .replace("%m", "").trim().to_string();

    if icon.is_empty() || icon == "unknown" { icon = name.to_lowercase(); }

    Some(AppInfo { name, path: path.clone(), icon, exec })
}

pub(crate) fn index_apps(apps: &mut HashMap<String, AppInfo>) {
    #[cfg(target_os = "windows")]
    {
        let program_dirs = vec![
            "C:\\Program Files",
            "C:\\Program Files (x86)",
            "C:\\Users\\{}\\AppData\\Local\\Programs",
        ];
        
        for dir_template in program_dirs {
            let home = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Users\\Default".to_string());
            let dir = dir_template.replace("{}", &home);
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        if let Ok(exe_entries) = std::fs::read_dir(&path) {
                            for exe in exe_entries.flatten() {
                                let exe_path = exe.path();
                                if exe_path.extension().map_or(false, |e| e == "exe") {
                                    if let Some(name) = exe_path.file_stem().map(|s| s.to_string_lossy().to_string()) {
                                        if !name.is_empty() && !name.contains("uninstall") && !name.contains("installer") {
                                            apps.insert(name.to_lowercase(), AppInfo {
                                                name: name.clone(),
                                                path: exe_path.clone(),
                                                icon: "📱".to_string(),
                                                exec: exe_path.to_string_lossy().to_string(),
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        let mut dirs = vec![
            "/usr/share/applications".to_string(),
            "/usr/local/share/applications".to_string(),
        ];
        if let Ok(home) = std::env::var("HOME") {
            dirs.push(format!("{}/.local/share/applications", home));
            dirs.push(format!("{}/.local/share/flatpak/exports/share/applications", home));
            dirs.push("/var/lib/flatpak/exports/share/applications".to_string());
        }
        for dir in &dirs {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().map_or(false, |e| e == "desktop") {
                        if let Some(app) = parse_desktop_file(&path) {
                            apps.insert(app.name.to_lowercase(), app);
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn index_files(files: &mut HashMap<String, PathBuf>) {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| {
            if cfg!(target_os = "linux") { "/home".to_string() }
            else { "C:\\Users".to_string() }
        });

    let dirs = if cfg!(target_os = "linux") {
        vec![
            format!("{}/Masaüstü", home),
            format!("{}/Belgeler", home),
            format!("{}/İndirilenler", home),
            format!("{}/Resimler", home),
            format!("{}/Müzik", home),
            format!("{}/Videolar", home),
            format!("{}/Desktop", home),
            format!("{}/Documents", home),
            format!("{}/Downloads", home),
            format!("{}/Pictures", home),
            format!("{}/Music", home),
            format!("{}/Videos", home),
            format!("{}/Schreibtisch", home),
            format!("{}/Dokumente", home),
            format!("{}/Bilder", home),
            format!("{}/Musik", home),
        ]
    } else {
        vec![
            format!("{}\\Desktop", home),
            format!("{}\\Documents", home),
            format!("{}\\Downloads", home),
            format!("{}\\Pictures", home),
            format!("{}\\Music", home),
            format!("{}\\Videos", home),
        ]
    };

    for dir in &dirs {
        if std::fs::read_dir(dir).is_ok() {
            for entry in WalkDir::new(dir).max_depth(10).into_iter().flatten() {
                if entry.file_type().is_file() && !entry.file_name().to_string_lossy().starts_with('.') {
                    if let Some(name) = entry.file_name().to_str() {
                        files.insert(name.to_lowercase(), entry.path().to_path_buf());
                    }
                }
            }
        }
    }
    
    println!("Indexed {} files", files.len());
}

#[tauri::command]
pub(crate) async fn refresh_index(state: tauri::State<'_, AppState>) -> Result<serde_json::Value, String> {
    let (apps, files) = tauri::async_runtime::spawn_blocking(|| {
        let mut apps = HashMap::new();
        let mut files = HashMap::new();
        index_apps(&mut apps);
        index_files(&mut files);
        (apps, files)
    })
    .await
    .map_err(|e| e.to_string())?;

    let app_count = apps.len();
    let file_count = files.len();
    let mut app_index = state.app_index.lock().map_err(|e| e.to_string())?;
    let mut file_index = state.file_index.lock().map_err(|e| e.to_string())?;
    *app_index = apps;
    *file_index = files;

    Ok(serde_json::json!({
        "apps": app_count,
        "files": file_count
    }))
}

fn calculate(input: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty() { return None; }
    
    let valid_chars: Vec<char> = input.chars().filter(|c| !c.is_whitespace()).collect();
    if valid_chars.is_empty() { return None; }
    if !valid_chars.iter().any(|c| c.is_digit(10)) { return None; }
    
    let expr: String = valid_chars.iter().collect();
    
    if let Ok(val) = evalexpr::eval(&expr) {
        return match val {
            evalexpr::Value::Int(n) => Some(format!("{}", n)),
            evalexpr::Value::Float(n) => Some(format!("{}", n)),
            _ => None,
        };
    }
    
    None
}

#[tauri::command]
pub(crate) fn search(state: tauri::State<AppState>, query: String) -> Vec<SearchResult> {
    let mut results = Vec::new();
    let matcher = SkimMatcherV2::default();
    let query_lower = query.to_lowercase();

    let calc_result = calculate(&query);
    if let Some(result) = calc_result {
        results.push(SearchResult {
            name: format!("{} = {}", query, result),
            desc: "Calculator".to_string(),
            icon: "🧮".to_string(),
            result_type: "calculator".to_string(),
            path: String::new(),
        });
    }

    if query.starts_with('>') {
        let cmd = query[1..].trim().to_string();
        if !cmd.is_empty() {
            results.push(SearchResult {
                name: format!("Run: {}", cmd),
                desc: "Execute command".to_string(),
                icon: "🖥️".to_string(),
                result_type: "command".to_string(),
                path: cmd,
            });
        }
    }

    if !query.is_empty() {
        results.push(SearchResult {
            name: format!("Search web for \"{}\"", query),
            desc: "Open in browser".to_string(),
            icon: "🌐".to_string(),
            result_type: "web_search".to_string(),
            path: query.clone(),
        });
    }

        if !query.is_empty() {
        results.push(SearchResult {
            name: format!("Search YouTube for \"{}\"", query),
            desc: "Open in YouTube".to_string(),
            icon: "▶️".to_string(),
            result_type: "youtube_search".to_string(),
            path: query.clone(),
        });

    }

        let sys_cmds = vec![
        ("lock", "Lock Screen", "🔒"),
        ("shutdown", "Shutdown Computer", "⏻"),
        ("reboot", "Restart Computer", "🔄"),
        ("sleep", "Suspend Computer", "😴"),
        ("logout", "Log Out", "🚪"),
        ("settings", "System Settings", "⚙️"),
        ("volumeup", "Volume Up", "🔊"),
        ("volumedown", "Volume Down", "🔉"),
        ("volumemute", "Mute/Unmute", "🔇"),
        ("brightnessup", "Brightness Up", "🔆"),
        ("brightnessdown", "Brightness Down", "🔅"),
        ("wifi", "Toggle Wi-Fi", "📶"),
        ("bluetooth", "Toggle Bluetooth", "🟦"),
        ("screenshot", "Take Screenshot", "📸"),
        ("taskmanager", "Task Manager", "📊"),
        ("calculator", "Open Calculator", "🔢"),
        ("filemanager", "Open File Manager", "📁"),
        ("terminal", "Open Terminal", "💻"),
    ];
    for (cmd, desc, icon) in &sys_cmds {
        if matcher.fuzzy_match(cmd, &query_lower).unwrap_or(0) > 30 {
            results.push(SearchResult {
                name: cmd.to_string(), desc: desc.to_string(),
                icon: icon.to_string(), result_type: "system".to_string(), path: cmd.to_string(),
            });
        }
    }

    let recents = state.recent_items.lock().unwrap();
    for item in recents.iter().rev().take(5) {
        if matcher.fuzzy_match(&item.to_lowercase(), &query_lower).unwrap_or(0) > 30 {
            results.push(SearchResult {
                name: item.clone(), desc: "Recently used".to_string(),
                icon: "🕐".to_string(), result_type: "recent".to_string(), path: item.clone(),
            });
        }
    }

    let app_index = state.app_index.lock().unwrap();
    for (key, app) in app_index.iter() {
        if matcher.fuzzy_match(key, &query_lower).unwrap_or(0) > 20
            || matcher.fuzzy_match(&app.name.to_lowercase(), &query_lower).unwrap_or(0) > 20 {
            results.push(SearchResult {
                name: app.name.clone(), desc: "Application".to_string(),
                icon: get_app_icon_name(&app.icon), result_type: "app".to_string(),
                path: app.path.to_string_lossy().to_string(),
            });
        }
    }

    let file_index = state.file_index.lock().unwrap();
    for (name, path) in file_index.iter() {
        if matcher.fuzzy_match(name, &query_lower).unwrap_or(0) > 40 {
            results.push(SearchResult {
                name: name.clone(),
                desc: get_file_info(path),
                icon: get_file_icon(path),
                result_type: "file".to_string(),
                path: path.to_string_lossy().to_string(),
            });
        }
    }

    results.truncate(20);
    results
}

pub(crate) fn get_app_icon_name(icon: &str) -> String {
    let lower = icon.to_lowercase();
    if lower.contains("firefox") || lower.contains("browser") { return "🦊".into(); }
    if lower.contains("chrome") || lower.contains("chromium") { return "🌐".into(); }
    if lower.contains("terminal") || lower.contains("konsole") || lower.contains("kitty") || lower.contains("alacritty") { return "💻".into(); }
    if lower.contains("code") || lower.contains("vscode") { return "📝".into(); }
    if lower.contains("files") || lower.contains("nautilus") || lower.contains("dolphin") || lower.contains("thunar") { return "📁".into(); }
    if lower.contains("settings") || lower.contains("preferences") { return "⚙️".into(); }
    if lower.contains("calculator") { return "🔢".into(); }
    if lower.contains("mail") || lower.contains("thunderbird") || lower.contains("evolution") || lower.contains("geary") { return "📧".into(); }
    if lower.contains("music") || lower.contains("spotify") || lower.contains("rhythmbox") { return "🎵".into(); }
    if lower.contains("video") || lower.contains("vlc") || lower.contains("mpv") { return "🎬".into(); }
    if lower.contains("image") || lower.contains("gimp") || lower.contains("eog") || lower.contains("gwenview") { return "🖼️".into(); }
    if lower.contains("discord") || lower.contains("telegram") || lower.contains("slack") || lower.contains("signal") { return "💬".into(); }
    if lower.contains("steam") { return "🎮".into(); }
    if lower.contains("torrent") || lower.contains("transmission") { return "📥".into(); }
    if lower.contains("calendar") { return "📅".into(); }
    if lower.contains("pdf") || lower.contains("document") || lower.contains("libreoffice") { return "📃".into(); }
    "📱".into()
}

fn get_file_icon(path: &PathBuf) -> String {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()) {
        Some(ref ext) if ext == "pdf" => "📕".into(),
        Some(ref ext) if matches!(ext.as_str(), "jpg"|"jpeg"|"png"|"gif"|"bmp"|"webp"|"svg") => "🖼️".into(),
        Some(ref ext) if matches!(ext.as_str(), "mp3"|"wav"|"flac"|"ogg"|"aac") => "🎵".into(),
        Some(ref ext) if matches!(ext.as_str(), "mp4"|"mkv"|"avi"|"mov"|"webm") => "🎬".into(),
        Some(ref ext) if matches!(ext.as_str(), "zip"|"tar"|"gz"|"rar"|"7z") => "📦".into(),
        Some(ref ext) if matches!(ext.as_str(), "txt"|"md"|"log"|"conf") => "📝".into(),
        Some(ref ext) if matches!(ext.as_str(), "doc"|"docx") => "📃".into(),
        Some(ref ext) if matches!(ext.as_str(), "xls"|"xlsx"|"csv") => "📊".into(),
        Some(ref ext) if matches!(ext.as_str(), "html"|"css"|"js"|"ts"|"json"|"xml") => "💻".into(),
        Some(ref ext) if matches!(ext.as_str(), "py"|"rs"|"cpp"|"c"|"java"|"go") => "⚡".into(),
        Some(ref ext) if matches!(ext.as_str(), "ttf"|"otf") => "🔤".into(),
        Some(ref ext) if matches!(ext.as_str(), "iso"|"img"|"dmg") => "💿".into(),
        Some(ref ext) if matches!(ext.as_str(), "deb"|"rpm"|"appimage") => "📥".into(),
        _ => "📁".into(),
    }
}

fn get_file_info(path: &PathBuf) -> String {
    let size = human_size(path);
    let date = modified_date(path);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("File").to_uppercase();
    format!("{} • {} • {}", ext, size, date)
}

fn human_size(path: &PathBuf) -> String {
    if let Ok(meta) = std::fs::metadata(path) {
        let size = meta.len();
        if size < 1024 { return format!("{} B", size); }
        if size < 1024*1024 { return format!("{:.1} KB", size as f64/1024.0); }
        if size < 1024*1024*1024 { return format!("{:.1} MB", size as f64/(1024.0*1024.0)); }
        format!("{:.1} GB", size as f64/(1024.0*1024.0*1024.0))
    } else { "?".into() }
}

fn modified_date(path: &PathBuf) -> String {
    if let Ok(meta) = std::fs::metadata(path) {
        if let Ok(modified) = meta.modified() {
            let dt: DateTime<Local> = modified.into();
            return dt.format("%d/%m/%y %H:%M").to_string();
        }
    }
    "?".into()
}
