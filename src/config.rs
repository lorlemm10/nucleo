use std::fs;
use std::path::{Path, PathBuf};

use crate::engines::EngineId;
use crate::i18n::Language;

/// Forced color theme for every web page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageTheme {
    Auto,
    Light,
    Dark,
}

impl PageTheme {
    pub fn id(self) -> &'static str {
        match self {
            PageTheme::Auto => "auto",
            PageTheme::Light => "light",
            PageTheme::Dark => "dark",
        }
    }

    pub fn from_id(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" | "automatic" | "automatico" | "automático" | "system" => Some(PageTheme::Auto),
            "light" | "claro" | "white" => Some(PageTheme::Light),
            "dark" | "oscuro" | "black" => Some(PageTheme::Dark),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub engine: EngineId,
    pub language: Language,
    pub hardware_acceleration: bool,
    pub adblock: bool,
    /// `""` for the default look, `color:#rrggbb` for a solid color or
    /// `image:<file>` for a photo in the `backgrounds` data folder.
    pub start_background: String,
    pub page_theme: PageTheme,
    /// Extension ids shown as quick buttons in the toolbar.
    pub pinned_extensions: Vec<String>,
    /// API key for the built-in Assistant (Google Gemini by default).
    pub ai_api_key: String,
    /// Model name for the Assistant. Empty uses the default Gemini model.
    pub ai_model: String,
    /// Optional OpenAI-compatible endpoint (for example Groq or a local
    /// server). Empty uses Google Gemini's OpenAI-compatible endpoint.
    pub ai_base_url: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            engine: EngineId::Tor,
            language: Language::En,
            hardware_acceleration: true,
            adblock: true,
            start_background: String::new(),
            page_theme: PageTheme::Auto,
            pinned_extensions: Vec::new(),
            ai_api_key: String::new(),
            ai_model: String::new(),
            ai_base_url: String::new(),
        }
    }
}

/// Extension ids are 32 letters in the a-p range.
pub fn valid_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|byte| (b'a'..=b'p').contains(&byte))
}

fn parse_pinned(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in value.split(',') {
        let id = item.trim().to_string();
        if valid_extension_id(&id) && !out.contains(&id) && out.len() < 4 {
            out.push(id);
        }
    }
    out
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "yes" | "enabled" | "si" | "sí" => Some(true),
        "0" | "false" | "off" | "no" | "disabled" => Some(false),
        _ => None,
    }
}

/// Accept only simple background values: `color:#rrggbb` or the name of a
/// file inside Núcleo's `backgrounds` folder.
pub fn normalize_background(value: &str) -> String {
    let value = value.trim();
    if let Some(color) = value.strip_prefix("color:") {
        let color = color.trim().trim_start_matches('#');
        if color.len() == 6 && color.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return format!("color:#{}", color.to_ascii_lowercase());
        }
        return String::new();
    }
    if let Some(name) = value.strip_prefix("image:") {
        let name = name.trim();
        let valid = !name.is_empty()
            && name.len() <= 120
            && !name.contains(['/', '\\', ':'])
            && name != "."
            && name != ".."
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'));
        if valid {
            return format!("image:{name}");
        }
    }
    String::new()
}

/// Folder that holds Núcleo's own data (config, history, downloads).
pub fn data_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("NUCLEO_CONFIG_DIR") {
        if !dir.trim().is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))?;
    Some(base.join("Nucleo"))
}

pub fn data_file(name: &str) -> Option<PathBuf> {
    data_dir().map(|dir| dir.join(name))
}

fn config_path() -> Option<PathBuf> {
    data_file("config.txt")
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

/// Parse `key=value` lines. Unknown keys are ignored so new versions can add
/// fields without breaking old configuration files.
pub fn parse(text: &str) -> Config {
    let mut config = Config::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim().to_ascii_lowercase().as_str() {
            "engine" => {
                if let Some(engine) = EngineId::from_id(value) {
                    config.engine = engine;
                }
            }
            "language" | "lang" | "idioma" => {
                if let Some(language) = Language::from_id(value) {
                    config.language = language;
                }
            }
            "hardware_acceleration" | "hardware-acceleration" | "gpu" | "acceleracion"
            | "aceleracion" | "aceleración" => {
                if let Some(enabled) = parse_bool(value) {
                    config.hardware_acceleration = enabled;
                }
            }
            "adblock" | "ad_blocker" | "adblocker" | "bloqueador" => {
                if let Some(enabled) = parse_bool(value) {
                    config.adblock = enabled;
                }
            }
            "start_background" | "background" | "fondo" => {
                config.start_background = normalize_background(value);
            }
            "page_theme" | "theme" | "tema" | "modo" => {
                if let Some(theme) = PageTheme::from_id(value) {
                    config.page_theme = theme;
                }
            }
            "pinned_extensions" | "extensions_pinned" => {
                config.pinned_extensions = parse_pinned(value);
            }
            "ai_api_key" | "ai_key" | "gemini_api_key" => {
                config.ai_api_key = value.trim().to_string();
            }
            "ai_model" | "ai_modelo" => {
                config.ai_model = value.trim().to_string();
            }
            "ai_base_url" | "ai_url" | "openai_base_url" => {
                config.ai_base_url = value.trim().trim_end_matches('/').to_string();
            }
            _ => {}
        }
    }
    config
}

pub fn serialize(config: &Config) -> String {
    format!(
        "engine={}\nlanguage={}\nhardware_acceleration={}\nadblock={}\nstart_background={}\npage_theme={}\npinned_extensions={}\nai_api_key={}\nai_model={}\nai_base_url={}\n",
        config.engine.id(),
        config.language.id(),
        if config.hardware_acceleration { "on" } else { "off" },
        if config.adblock { "on" } else { "off" },
        config.start_background,
        config.page_theme.id(),
        config.pinned_extensions.join(","),
        config.ai_api_key,
        config.ai_model,
        config.ai_base_url
    )
}

/// Load the saved configuration. Defaults: Tor (DuckDuckGo) and English.
pub fn load() -> Config {
    config_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .map(|text| parse(&text))
        .unwrap_or_default()
}

/// Save the configuration. Errors are ignored: a read-only profile folder must
/// never stop the browser from working.
pub fn save(config: &Config) {
    let Some(path) = config_path() else {
        return;
    };
    write_atomic(&path, &serialize(config));
}

/// Write a UTF-8 file through a temporary file and a rename, so a crash never
/// leaves a half-written data file behind.
pub fn write_atomic(path: &Path, contents: &str) {
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let mut temporary = path.as_os_str().to_os_string();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    if fs::write(&temporary, contents).is_err() {
        let _ = fs::remove_file(&temporary);
        return;
    }
    if fs::rename(&temporary, path).is_err() {
        // Windows can refuse the rename if another program holds the file open.
        // Fall back to a direct write rather than losing the update.
        let _ = fs::write(path, contents);
        let _ = fs::remove_file(&temporary);
    }
}

/// Escape a field for the tab-separated data files used for history/downloads.
pub fn escape_field(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

/// Inverse of [`escape_field`].
pub fn unescape_field(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_tor_english_and_adblock_on() {
        let config = parse("");
        assert_eq!(config, Config::default());
        assert_eq!(config.engine, EngineId::Tor);
        assert_eq!(config.language, Language::En);
        assert!(config.adblock);
        assert!(config.start_background.is_empty());
    }

    #[test]
    fn old_config_without_language_keeps_english() {
        let config = parse("engine=chrononium\n");
        assert_eq!(config.engine, EngineId::Chrononium);
        assert_eq!(config.language, Language::En);
        assert!(config.hardware_acceleration);
        assert!(config.adblock);
    }

    #[test]
    fn config_roundtrip() {
        let config = Config {
            engine: EngineId::Chrononium,
            language: Language::Es,
            hardware_acceleration: false,
            adblock: false,
            start_background: "color:#123abc".to_string(),
            page_theme: PageTheme::Dark,
            pinned_extensions: vec!["abcdefghijklmnopabcdefghijklmnop".to_string()],
            ai_api_key: "test-key".to_string(),
            ai_model: "gemini-3.8-flash".to_string(),
            ai_base_url: "https://example.com/v1".to_string(),
        };
        let text = serialize(&config);
        assert!(text.contains("engine=chrononium"));
        assert!(text.contains("language=es"));
        assert!(text.contains("hardware_acceleration=off"));
        assert!(text.contains("adblock=off"));
        assert!(text.contains("start_background=color:#123abc"));
        assert!(text.contains("page_theme=dark"));
        assert!(text.contains("pinned_extensions=abcdefghijklmnopabcdefghijklmnop"));
        assert_eq!(parse(&text), config);
        assert_eq!(parse("page_theme=claro\n").page_theme, PageTheme::Light);
        assert_eq!(parse("page_theme=oscuro\n").page_theme, PageTheme::Dark);
        assert_eq!(parse("page_theme=auto\n").page_theme, PageTheme::Auto);
        assert!(parse("pinned_extensions=bad,ABCDEFGHIJKLMNOPABCDEFGHIJKLMNOP\n").pinned_extensions.is_empty());
    }

    #[test]
    fn hardware_acceleration_accepts_common_values() {
        assert!(!parse("hardware_acceleration=off\n").hardware_acceleration);
        assert!(!parse("hardware_acceleration=false\n").hardware_acceleration);
        assert!(!parse("hardware_acceleration=0\n").hardware_acceleration);
        assert!(parse("hardware_acceleration=on\n").hardware_acceleration);
        assert!(parse("hardware_acceleration=1\n").hardware_acceleration);
        assert!(parse("hardware_acceleration=maybe\n").hardware_acceleration);
    }

    #[test]
    fn adblock_and_background_values_are_validated() {
        assert!(!parse("adblock=off\n").adblock);
        assert!(!parse("adblock=false\n").adblock);
        assert!(parse("adblock=on\n").adblock);
        assert!(parse("adblock=maybe\n").adblock);
        assert_eq!(parse("start_background=color:#AABBCC\n").start_background, "color:#aabbcc");
        assert_eq!(parse("start_background=color:red\n").start_background, "");
        assert_eq!(parse("start_background=image:photo.jpg\n").start_background, "image:photo.jpg");
        assert_eq!(parse("start_background=image:../secret.png\n").start_background, "");
        assert_eq!(parse("start_background=image:a/b.png\n").start_background, "");
    }

    #[test]
    fn unknown_keys_and_values_are_ignored() {
        let config = parse("engine=nope\nlanguage=fr\nfuture=1\n");
        assert_eq!(config, Config::default());
    }

    #[test]
    fn field_escaping_roundtrip() {
        let original = "Tab\there\nLine\\break\rTitle";
        assert_eq!(unescape_field(&escape_field(original)), original);
    }
}
