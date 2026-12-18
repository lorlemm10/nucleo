//! Import of history and cookies (open sessions) from Google Chrome, Microsoft
//! Edge, Brave and Firefox.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_COOKIE_SAME_SITE_KIND_LAX, COREWEBVIEW2_COOKIE_SAME_SITE_KIND_NONE,
    COREWEBVIEW2_COOKIE_SAME_SITE_KIND_STRICT, ICoreWebView2, ICoreWebView2_2,
};
use windows::core::{HSTRING, Interface};

use crate::base64;
use crate::crypt;
use crate::history::{HistoryEntry, is_web_url, now_unix};
use crate::json;
use crate::sqlite::{Db, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserKind {
    Chrome,
    Edge,
    Brave,
    Firefox,
}

impl BrowserKind {
    pub const ALL: [BrowserKind; 4] = [
        BrowserKind::Chrome,
        BrowserKind::Edge,
        BrowserKind::Brave,
        BrowserKind::Firefox,
    ];

    pub fn id(self) -> &'static str {
        match self {
            BrowserKind::Chrome => "chrome",
            BrowserKind::Edge => "edge",
            BrowserKind::Brave => "brave",
            BrowserKind::Firefox => "firefox",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            BrowserKind::Chrome => "Google Chrome",
            BrowserKind::Edge => "Microsoft Edge",
            BrowserKind::Brave => "Brave",
            BrowserKind::Firefox => "Mozilla Firefox",
        }
    }

    pub fn from_id(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "chrome" | "google" => Some(BrowserKind::Chrome),
            "edge" => Some(BrowserKind::Edge),
            "brave" => Some(BrowserKind::Brave),
            "firefox" => Some(BrowserKind::Firefox),
            _ => None,
        }
    }
}

/// A browser with at least one readable profile on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceInfo {
    pub kind: BrowserKind,
    pub profile_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedCookie {
    pub host: String,
    pub name: String,
    pub value: String,
    pub path: String,
    /// Seconds since the Unix epoch, or 0 for a session cookie.
    pub expires: i64,
    pub secure: bool,
    pub http_only: bool,
    /// 0 = None, 1 = Lax, 2 = Strict, -1 = not set.
    pub same_site: i8,
}

#[derive(Clone, Debug, Default)]
pub struct CookieImport {
    pub cookies: Vec<ImportedCookie>,
    pub skipped: usize,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Collected {
    pub history: Vec<HistoryEntry>,
    pub cookies: Vec<ImportedCookie>,
    pub cookies_skipped: usize,
    pub errors: Vec<String>,
}

/// Result of syncing one browser, shown in the Settings page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncReport {
    pub kind: BrowserKind,
    pub history_added: usize,
    pub cookies_imported: usize,
    pub cookies_skipped: usize,
    pub errors: Vec<String>,
}

// ── Detection ────────────────────────────────────────────────────────────────

fn chromium_user_data(kind: BrowserKind) -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    match kind {
        BrowserKind::Chrome => Some(base.join("Google").join("Chrome").join("User Data")),
        BrowserKind::Edge => Some(base.join("Microsoft").join("Edge").join("User Data")),
        BrowserKind::Brave => Some(base.join("BraveSoftware").join("Brave-Browser").join("User Data")),
        BrowserKind::Firefox => None,
    }
}

fn firefox_profiles_root() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("APPDATA")?);
    Some(base.join("Mozilla").join("Firefox").join("Profiles"))
}

/// Profiles inside a Chromium "User Data" folder that have a history or cookie
/// database. Works for Chrome, Edge and Brave.
pub fn chromium_profiles(user_data: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(user_data) else {
        return Vec::new();
    };
    let mut profiles: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && (path.join("History").is_file()
                    || path.join("Network").join("Cookies").is_file()
                    || path.join("Cookies").is_file())
        })
        .collect();
    profiles.sort();
    profiles
}

/// Firefox profile folders that contain a places or cookies database.
pub fn firefox_profiles(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut profiles: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && (path.join("places.sqlite").is_file() || path.join("cookies.sqlite").is_file())
        })
        .collect();
    profiles.sort();
    profiles
}

fn profiles_for(kind: BrowserKind) -> Vec<PathBuf> {
    match kind {
        BrowserKind::Firefox => firefox_profiles_root()
            .map(|root| firefox_profiles(&root))
            .unwrap_or_default(),
        other => chromium_user_data(other)
            .map(|root| chromium_profiles(&root))
            .unwrap_or_default(),
    }
}

/// Browsers found on this computer, with the number of usable profiles.
pub fn sources() -> Vec<SourceInfo> {
    BrowserKind::ALL
        .iter()
        .map(|kind| SourceInfo {
            kind: *kind,
            profile_count: profiles_for(*kind).len(),
        })
        .collect()
}

/// Read all available history entries and cookies from one browser.
pub fn collect(kind: BrowserKind) -> Collected {
    let mut collected = Collected::default();
    let profile_paths = profiles_for(kind);
    match kind {
        BrowserKind::Firefox => {
            for profile in profile_paths {
                let places = profile.join("places.sqlite");
                if places.is_file() {
                    match firefox_history(&places) {
                        Ok(entries) => collected.history.extend(entries),
                        Err(error) => collected.errors.push(format!("places.sqlite: {error}")),
                    }
                }
                let cookies = profile.join("cookies.sqlite");
                if cookies.is_file() {
                    match firefox_cookies(&cookies) {
                        Ok(import) => {
                            collected.cookies.extend(import.cookies);
                            collected.cookies_skipped += import.skipped;
                            collected.errors.extend(import.errors);
                        }
                        Err(error) => collected.errors.push(format!("cookies.sqlite: {error}")),
                    }
                }
            }
        }
        _other => {
            for profile in profile_paths {
                let history = profile.join("History");
                if history.is_file() {
                    match chromium_history(&history) {
                        Ok(entries) => collected.history.extend(entries),
                        Err(error) => collected.errors.push(format!("History: {error}")),
                    }
                }
                let cookies = profile.join("Network").join("Cookies");
                let cookies = if cookies.is_file() {
                    Some(cookies)
                } else {
                    let legacy = profile.join("Cookies");
                    legacy.is_file().then_some(legacy)
                };
                if let Some(cookies_path) = cookies {
                    let local_state = profile
                        .parent()
                        .map(|parent| parent.join("Local State"))
                        .filter(|path| path.is_file());
                    match chromium_cookies(&cookies_path, local_state.as_deref()) {
                        Ok(import) => {
                            collected.cookies.extend(import.cookies);
                            collected.cookies_skipped += import.skipped;
                            collected.errors.extend(import.errors);
                        }
                        Err(error) => collected.errors.push(format!("Cookies: {error}")),
                    }
                }
            }
        }
    }
    collected
}

// ── History readers ──────────────────────────────────────────────────────────

/// Chromium timestamps count microseconds since 1601-01-01 (UTC).
fn chromium_time(micros: i64) -> u64 {
    if micros <= 0 {
        return 0;
    }
    let seconds = micros / 1_000_000 - 11_644_473_600;
    if seconds > 0 { seconds as u64 } else { 0 }
}

pub fn chromium_history(path: &Path) -> Result<Vec<HistoryEntry>, String> {
    let db = Db::open_copy(path)?;
    let rows = db.query(
        "SELECT url, title, last_visit_time FROM urls ORDER BY last_visit_time DESC LIMIT 3000",
    )?;
    Ok(history_rows(rows, chromium_time))
}

pub fn firefox_history(path: &Path) -> Result<Vec<HistoryEntry>, String> {
    let db = Db::open_copy(path)?;
    let rows = db.query(
        "SELECT url, title, last_visit_date FROM moz_places WHERE last_visit_date IS NOT NULL ORDER BY last_visit_date DESC LIMIT 3000",
    )?;
    Ok(history_rows(rows, |micros| {
        if micros > 0 { (micros / 1_000_000) as u64 } else { 0 }
    }))
}

fn history_rows(rows: Vec<Vec<Value>>, convert_time: fn(i64) -> u64) -> Vec<HistoryEntry> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for row in rows {
        if row.len() < 3 {
            continue;
        }
        let Some(url) = row[0].as_str() else {
            continue;
        };
        let url = url.trim().to_string();
        if !is_web_url(&url) || !seen.insert(url.clone()) {
            continue;
        }
        let visited_at = convert_time(row[2].as_i64().unwrap_or(0));
        if visited_at == 0 {
            continue;
        }
        let title = row[1].as_str().unwrap_or_default().trim().to_string();
        entries.push(HistoryEntry {
            url,
            title,
            visited_at,
        });
    }
    entries
}

// ── Cookie readers ───────────────────────────────────────────────────────────

fn chromium_cookie_key(local_state: &Path) -> Option<Vec<u8>> {
    let text = std::fs::read_to_string(local_state).ok()?;
    let encoded = json::string_field(&text, "encrypted_key")?;
    let mut bytes = base64::decode(&encoded)?;
    if bytes.starts_with(b"DPAPI") {
        bytes.drain(..5);
    }
    let key = crypt::dpapi_unprotect(&bytes).ok()?;
    (key.len() == 32).then_some(key)
}

fn decrypt_cookie(encrypted: &[u8], key: Option<&[u8]>, db_version: i64) -> Option<String> {
    if encrypted.starts_with(b"v10") || encrypted.starts_with(b"v11") {
        if encrypted.len() >= 3 + 12 + 16 {
            if let Some(key) = key {
                let nonce = &encrypted[3..15];
                let rest = &encrypted[15..];
                let ciphertext = &rest[..rest.len() - 16];
                let tag = &rest[rest.len() - 16..];
                if let Ok(mut plain) = crypt::aes_gcm_decrypt(key, nonce, ciphertext, tag) {
                    // Chrome 130+ (database version 24) prefixes a SHA-256 hash
                    // of the cookie's host key to the plaintext.
                    if db_version >= 24 && plain.len() >= 32 {
                        plain.drain(..32);
                    }
                    return Some(String::from_utf8_lossy(&plain).into_owned());
                }
            }
        }
        // Very old Chrome versions wrapped the value with DPAPI after "v10".
        return crypt::dpapi_unprotect(&encrypted[3..])
            .ok()
            .map(|plain| String::from_utf8_lossy(&plain).into_owned());
    }
    if encrypted.starts_with(b"v20") {
        // App-bound encryption (Chrome 127+): tied to the browser's own
        // executable and not readable by other programs.
        return None;
    }
    if !encrypted.is_empty() {
        return crypt::dpapi_unprotect(encrypted)
            .ok()
            .map(|plain| String::from_utf8_lossy(&plain).into_owned());
    }
    None
}

pub fn chromium_cookies(db_path: &Path, local_state: Option<&Path>) -> Result<CookieImport, String> {
    let key = local_state.and_then(chromium_cookie_key);
    let db = Db::open_copy(db_path)?;
    let db_version = db
        .query("SELECT value FROM meta WHERE key='version'")
        .ok()
        .and_then(|rows| rows.first().and_then(|row| row.first().and_then(Value::as_i64)))
        .unwrap_or(24);
    let rows = match db.query(
        "SELECT host_key, name, value, encrypted_value, path, expires_utc, is_secure, is_httponly, samesite FROM cookies",
    ) {
        Ok(rows) => rows,
        Err(_) => db.query(
            "SELECT host_key, name, value, encrypted_value, path, expires_utc, is_secure, is_httponly FROM cookies",
        )?,
    };
    let mut import = CookieImport::default();
    for row in rows {
        if row.len() < 8 {
            continue;
        }
        let host = row[0].as_str().unwrap_or_default();
        let name = row[1].as_str().unwrap_or_default();
        let value = row[2].as_str().unwrap_or_default();
        let encrypted = row[3].as_bytes();
        let path = row[4].as_str().unwrap_or_else(|| "/".to_string());
        let expires_utc = row[5].as_i64().unwrap_or(0);
        let secure = row[6].as_i64().unwrap_or(0) != 0;
        let http_only = row[7].as_i64().unwrap_or(0) != 0;
        let same_site = row.get(8).and_then(Value::as_i64).unwrap_or(-1);
        if name.is_empty() || host.is_empty() {
            continue;
        }
        let cookie_value = if !value.is_empty() {
            value
        } else if !encrypted.is_empty() {
            match decrypt_cookie(&encrypted, key.as_deref(), db_version) {
                Some(decoded) => decoded,
                None => {
                    import.skipped += 1;
                    continue;
                }
            }
        } else {
            continue;
        };
        let expires = if expires_utc > 0 {
            chromium_time(expires_utc) as i64
        } else {
            0
        };
        import.cookies.push(ImportedCookie {
            host: host.to_string(),
            name: name.to_string(),
            value: cookie_value,
            path: if path.is_empty() { "/".to_string() } else { path },
            expires,
            secure,
            http_only,
            same_site: match same_site {
                0..=2 => same_site as i8,
                _ => -1,
            },
        });
    }
    Ok(import)
}

pub fn firefox_cookies(path: &Path) -> Result<CookieImport, String> {
    let db = Db::open_copy(path)?;
    let rows = db.query(
        "SELECT host, name, value, path, expiry, isSecure, isHttpOnly, sameSite FROM moz_cookies",
    )?;
    let mut import = CookieImport::default();
    for row in rows {
        if row.len() < 8 {
            continue;
        }
        let host = row[0].as_str().unwrap_or_default();
        let name = row[1].as_str().unwrap_or_default();
        let value = row[2].as_str().unwrap_or_default();
        let path = row[3].as_str().unwrap_or_else(|| "/".to_string());
        let expiry = row[4].as_i64().unwrap_or(0);
        let secure = row[5].as_i64().unwrap_or(0) != 0;
        let http_only = row[6].as_i64().unwrap_or(0) != 0;
        let same_site = row[7].as_i64().unwrap_or(-1);
        if name.is_empty() || host.is_empty() {
            continue;
        }
        import.cookies.push(ImportedCookie {
            host: host.to_string(),
            name: name.to_string(),
            value: value.to_string(),
            path: if path.is_empty() { "/".to_string() } else { path },
            expires: expiry.max(0),
            secure,
            http_only,
            same_site: match same_site {
                0..=2 => same_site as i8,
                _ => -1,
            },
        });
    }
    Ok(import)
}

// ── Inject cookies into WebView2 ─────────────────────────────────────────────

/// Add cookies to the WebView2 profile's cookie store. Returns
/// `(imported, failed)`.
pub fn inject_cookies(raw: &ICoreWebView2, cookies: &[ImportedCookie]) -> (usize, usize) {
    let manager = unsafe {
        raw.cast::<ICoreWebView2_2>()
            .and_then(|webview| webview.CookieManager())
    };
    let Ok(manager) = manager else {
        return (0, cookies.len());
    };
    let now = now_unix() as i64;
    let mut imported = 0usize;
    let mut failed = 0usize;
    let mut seen = HashSet::new();
    for cookie in cookies {
        if cookie.name.is_empty()
            || cookie.value.bytes().any(|byte| byte < 0x20 || byte == 0x7f)
            || cookie.host.is_empty()
        {
            failed += 1;
            continue;
        }
        if cookie.expires > 0 && cookie.expires <= now {
            // Already expired: nothing useful to import.
            continue;
        }
        let key = (cookie.host.clone(), cookie.name.clone(), cookie.path.clone());
        if !seen.insert(key) {
            continue;
        }
        let result = (|| -> windows::core::Result<()> {
            let item = unsafe {
                manager.CreateCookie(
                    &HSTRING::from(cookie.name.as_str()),
                    &HSTRING::from(cookie.value.as_str()),
                    &HSTRING::from(cookie.host.as_str()),
                    &HSTRING::from(cookie.path.as_str()),
                )?
            };
            unsafe {
                item.SetIsHttpOnly(cookie.http_only)?;
                item.SetIsSecure(cookie.secure)?;
                if cookie.expires > 0 {
                    item.SetExpires(cookie.expires as f64)?;
                } else {
                    item.SetExpires(-1.0)?;
                }
                let same_site = match cookie.same_site {
                    2 => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_STRICT,
                    1 => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_LAX,
                    0 if cookie.secure => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_NONE,
                    _ => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_LAX,
                };
                item.SetSameSite(same_site)?;
                manager.AddOrUpdateCookie(&item)?;
            }
            Ok(())
        })();
        match result {
            Ok(()) => imported += 1,
            Err(_) => failed += 1,
        }
    }
    (imported, failed)
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("nucleo-sync-test-{name}-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_chromium_history_and_filters_internal_urls() {
        let dir = temp_dir("chromium-history");
        let path = dir.join("History");
        crate::sqlite::execute(
            &path,
            "CREATE TABLE urls (url TEXT, title TEXT, last_visit_time INTEGER);
             INSERT INTO urls VALUES ('https://example.com/', 'Example', 13362473600000000);
             INSERT INTO urls VALUES ('chrome://settings/', 'Settings', 13362473601000000);
             INSERT INTO urls VALUES ('https://rust-lang.org/', 'Rust', 13362473601000000);",
        )
        .unwrap();
        let entries = chromium_history(&path).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].url, "https://rust-lang.org/");
        assert_eq!(entries[0].title, "Rust");
        assert_eq!(entries[0].visited_at, 1_718_000_001);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_firefox_history_and_cookies() {
        let dir = temp_dir("firefox");
        let places = dir.join("places.sqlite");
        crate::sqlite::execute(
            &places,
            "CREATE TABLE moz_places (url TEXT, title TEXT, last_visit_date INTEGER);
             INSERT INTO moz_places VALUES ('https://example.org/page', 'Page', 1718000000000000);",
        )
        .unwrap();
        let entries = firefox_history(&places).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].visited_at, 1_718_000_000);
        assert_eq!(entries[0].title, "Page");

        let cookies = dir.join("cookies.sqlite");
        crate::sqlite::execute(
            &cookies,
            "CREATE TABLE moz_cookies (host TEXT, name TEXT, value TEXT, path TEXT, expiry INTEGER, isSecure INTEGER, isHttpOnly INTEGER, sameSite INTEGER);
             INSERT INTO moz_cookies VALUES ('.example.org', 'session', 'abc123', '/', 0, 1, 1, 1);
             INSERT INTO moz_cookies VALUES ('.example.org', 'theme', 'dark', '/', 1900000000, 0, 0, 2);",
        )
        .unwrap();
        let import = firefox_cookies(&cookies).unwrap();
        assert_eq!(import.cookies.len(), 2);
        assert_eq!(import.cookies[0].name, "session");
        assert!(import.cookies[0].secure && import.cookies[0].http_only);
        assert_eq!(import.cookies[0].expires, 0);
        assert_eq!(import.cookies[1].same_site, 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn decrypts_chromium_v10_cookies() {
        let dir = temp_dir("chromium-cookies");
        let key = [9u8; 32];
        let mut protected_key = b"DPAPI".to_vec();
        protected_key.extend(crate::crypt::dpapi_protect(&key));
        let local_state = dir.join("Local State");
        std::fs::write(
            &local_state,
            format!(
                "{{\"os_crypt\":{{\"encrypted_key\":\"{}\"}}}}",
                base64::encode(&protected_key)
            ),
        )
        .unwrap();

        let nonce = [1u8; 12];
        let host = "example.com";
        let hash = [0u8; 32];
        let mut plaintext = hash.to_vec();
        plaintext.extend_from_slice(b"s3cret-token");
        let (ciphertext, tag) = crate::crypt::aes_gcm_encrypt(&key, &nonce, &plaintext);
        let mut encrypted = b"v10".to_vec();
        encrypted.extend_from_slice(&nonce);
        encrypted.extend_from_slice(&ciphertext);
        encrypted.extend_from_slice(&tag);

        let db_path = dir.join("Cookies");
        crate::sqlite::execute(
            &db_path,
            "CREATE TABLE meta (key TEXT, value TEXT);
             INSERT INTO meta VALUES ('version', '24');
             CREATE TABLE cookies (host_key TEXT, name TEXT, value TEXT, encrypted_value BLOB, path TEXT, expires_utc INTEGER, is_secure INTEGER, is_httponly INTEGER, samesite INTEGER);",
        )
        .unwrap();
        // Insert the blob with a parameter-less statement using hex().
        let hex: String = encrypted.iter().map(|byte| format!("{byte:02X}")).collect();
        crate::sqlite::execute(
            &db_path,
            &format!(
                "INSERT INTO cookies VALUES ('{host}', 'sid', '', X'{hex}', '/', 0, 1, 1, 1);
                 INSERT INTO cookies VALUES ('{host}', 'plain', 'value', X'', '/', 1900000000, 0, 0, 0);"
            ),
        )
        .unwrap();
        let import = chromium_cookies(&db_path, Some(&local_state)).unwrap();
        assert_eq!(import.cookies.len(), 2);
        let sid = import.cookies.iter().find(|cookie| cookie.name == "sid").unwrap();
        assert_eq!(sid.value, "s3cret-token");
        assert!(sid.secure && sid.http_only);
        assert_eq!(sid.same_site, 1);
        assert_eq!(import.skipped, 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn skips_app_bound_cookies_and_counts_them() {
        let dir = temp_dir("chromium-v20");
        let db_path = dir.join("Cookies");
        crate::sqlite::execute(
            &db_path,
            "CREATE TABLE meta (key TEXT, value TEXT);
             INSERT INTO meta VALUES ('version', '24');
             CREATE TABLE cookies (host_key TEXT, name TEXT, value TEXT, encrypted_value BLOB, path TEXT, expires_utc INTEGER, is_secure INTEGER, is_httponly INTEGER, samesite INTEGER);
             INSERT INTO cookies VALUES ('example.com', 'sid', '', X'763230000000', '/', 0, 0, 0, -1);",
        )
        .unwrap();
        let import = chromium_cookies(&db_path, None).unwrap();
        assert!(import.cookies.is_empty());
        assert_eq!(import.skipped, 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
