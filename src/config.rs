use std::fs;
use std::path::PathBuf;

use crate::engines::EngineId;

fn config_path() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("NUCLEO_CONFIG_DIR") {
        if !dir.trim().is_empty() {
            return Some(PathBuf::from(dir).join("config.txt"));
        }
    }
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))?;
    Some(base.join("Nucleo").join("config.txt"))
}

/// Folder for WebView2's profile (cookies, cache, storage).
///
/// It lives in `%LOCALAPPDATA%\Nucleo\WebView2` so the folder that contains
/// the executable can be read-only (for example `Program Files`).
pub fn webview_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("NUCLEO_CONFIG_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir).join("WebView2");
        }
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Nucleo").join("WebView2")
}

/// Load the saved search engine. Tor (DuckDuckGo) is the default.
pub fn load_engine() -> EngineId {
    config_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| {
            text.lines().find_map(|line| {
                let (key, value) = line.split_once('=')?;
                if key.trim().eq_ignore_ascii_case("engine") {
                    EngineId::from_id(value)
                } else {
                    None
                }
            })
        })
        .unwrap_or(EngineId::Tor)
}

/// Save the selected search engine. Errors are ignored: a read-only profile
/// folder must never stop the browser from working.
pub fn save_engine(engine: EngineId) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&path, format!("engine={}\n", engine.id()));
}
