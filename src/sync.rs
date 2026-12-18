//! Import of history, cookies (open sessions), saved passwords and personal
//! data (autofill values and addresses) from Google Chrome, Microsoft Edge,
//! Brave and Firefox.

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
use crate::vault::{NewLogin, NewPersonal};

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
    pub logins: Vec<NewLogin>,
    pub logins_skipped: usize,
    pub personal: Vec<NewPersonal>,
    pub errors: Vec<String>,
}

/// Result of syncing one browser, shown in the Settings page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncReport {
    pub kind: BrowserKind,
    pub history_added: usize,
    pub cookies_imported: usize,
    pub cookies_skipped: usize,
    pub logins_added: usize,
    pub logins_skipped: usize,
    pub personal_added: usize,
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

/// Turn Windows sharing-violation errors into a clear hint for the user.
fn locked_hint(error: &str) -> String {
    if error.contains("os error 32") || error.contains("being used by another process") || error.contains("EBUSY") {
        "the file is locked by the browser; close that browser and sync again".to_string()
    } else {
        error.to_string()
    }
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
                let formhistory = profile.join("formhistory.sqlite");
                if formhistory.is_file() {
                    match firefox_personal(&formhistory) {
                        Ok(entries) => collected.personal.extend(entries),
                        Err(error) => collected.errors.push(format!("formhistory.sqlite: {error}")),
                    }
                }
                if profile.join("logins.json").is_file() {
                    match firefox_logins(&profile) {
                        Ok((logins, skipped)) => {
                            collected.logins.extend(logins);
                            collected.logins_skipped += skipped;
                        }
                        Err(error) => collected.errors.push(format!("logins.json: {error}")),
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
                let local_state = profile
                    .parent()
                    .map(|parent| parent.join("Local State"))
                    .filter(|path| path.is_file());
                if let Some(cookies_path) = cookies {
                    match chromium_cookies(&cookies_path, local_state.as_deref()) {
                        Ok(import) => {
                            collected.cookies.extend(import.cookies);
                            collected.cookies_skipped += import.skipped;
                            collected.errors.extend(import.errors);
                        }
                        Err(error) => collected.errors.push(format!("Cookies: {}", locked_hint(&error))),
                    }
                }
                let login_db = profile.join("Login Data");
                if login_db.is_file() {
                    match chromium_logins(&login_db, local_state.as_deref()) {
                        Ok((logins, skipped)) => {
                            collected.logins.extend(logins);
                            collected.logins_skipped += skipped;
                        }
                        Err(error) => collected.errors.push(format!("Login Data: {}", locked_hint(&error))),
                    }
                }
                let web_data = profile.join("Web Data");
                if web_data.is_file() {
                    match chromium_personal(&web_data) {
                        Ok(entries) => collected.personal.extend(entries),
                        Err(error) => collected.errors.push(format!("Web Data: {}", locked_hint(&error))),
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

// ── Password readers ─────────────────────────────────────────────────────────

fn chromium_login_key(local_state: &Path) -> Option<Vec<u8>> {
    chromium_cookie_key(local_state)
}

fn secret_from_bytes(bytes: &[u8]) -> Option<String> {
    if let Ok(text) = String::from_utf8(bytes.to_vec()) {
        if !text.contains('\0') {
            return Some(text);
        }
    }
    None
}

fn decrypt_password(encrypted: &[u8], key: Option<&[u8]>) -> Option<String> {
    if encrypted.starts_with(b"v10") || encrypted.starts_with(b"v11") {
        if encrypted.len() >= 3 + 12 + 16 {
            if let Some(key) = key {
                let nonce = &encrypted[3..15];
                let rest = &encrypted[15..];
                let ciphertext = &rest[..rest.len() - 16];
                let tag = &rest[rest.len() - 16..];
                if let Ok(plain) = crypt::aes_gcm_decrypt(key, nonce, ciphertext, tag) {
                    if let Some(text) = secret_from_bytes(&plain) {
                        return Some(text);
                    }
                    // Some newer databases prefix a 32-byte hash.
                    if plain.len() > 32 {
                        if let Some(text) = secret_from_bytes(&plain[32..]) {
                            return Some(text);
                        }
                    }
                }
            }
        }
        return crypt::dpapi_unprotect(&encrypted[3..])
            .ok()
            .and_then(|plain| secret_from_bytes(&plain));
    }
    if encrypted.starts_with(b"v20") {
        // App-bound encryption (newer Chrome, Edge and Brave): only the
        // browser itself can unlock these entries.
        return None;
    }
    if !encrypted.is_empty() {
        return crypt::dpapi_unprotect(encrypted)
            .ok()
            .and_then(|plain| secret_from_bytes(&plain));
    }
    None
}

/// Read saved logins from a Chromium "Login Data" database. Returns the
/// readable logins and the number of entries that could not be decrypted.
pub fn chromium_logins(path: &Path, local_state: Option<&Path>) -> Result<(Vec<NewLogin>, usize), String> {
    let key = local_state.and_then(chromium_login_key);
    let db = Db::open_copy(path)?;
    let rows = match db.query("SELECT origin_url, username_value, password_value FROM logins") {
        Ok(rows) => rows,
        Err(_) => return Ok((Vec::new(), 0)),
    };
    let mut logins = Vec::new();
    let mut skipped = 0usize;
    for row in rows {
        if row.len() < 3 {
            continue;
        }
        let url = row[0].as_str().unwrap_or_default().trim().to_string();
        let username = row[1].as_str().unwrap_or_default().to_string();
        let encrypted = row[2].as_bytes();
        if url.is_empty() || !(url.starts_with("https://") || url.starts_with("http://")) {
            continue;
        }
        if encrypted.is_empty() {
            continue;
        }
        match decrypt_password(&encrypted, key.as_deref()) {
            Some(password) if !password.is_empty() => logins.push(NewLogin {
                url,
                username,
                password,
            }),
            _ => skipped += 1,
        }
    }
    Ok((logins, skipped))
}

// ── Personal data (autofill and addresses) ───────────────────────────────────

fn autofill_label(name: impl AsRef<str>) -> String {
    let name = name.as_ref();
    let lower = name.to_ascii_lowercase();
    if lower.contains("email") || lower == "identifier" || lower.contains("phone") {
        if lower.contains("phone") {
            "phone".to_string()
        } else {
            "email".to_string()
        }
    } else if lower.contains("name") || lower.contains("first") || lower.contains("last") || lower.contains("given") || lower.contains("family") {
        "name".to_string()
    } else if lower.contains("tel") {
        "phone".to_string()
    } else if lower.contains("addr") || lower.contains("city") || lower.contains("zip") || lower.contains("postal") || lower.contains("country") || lower.contains("state") || lower.contains("street") {
        "address".to_string()
    } else {
        name.trim().to_string()
    }
}

fn address_token_label(token_type: i64) -> &'static str {
    match token_type {
        3 | 4 | 5 | 7 | 109 => "name",
        9 => "email",
        13 | 14 => "phone",
        _ => "address",
    }
}

/// Read autofill values and saved addresses from a Chromium "Web Data" DB.
pub fn chromium_personal(path: &Path) -> Result<Vec<NewPersonal>, String> {
    let db = Db::open_copy(path)?;
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    if let Ok(rows) = db.query("SELECT name, value FROM autofill WHERE value != '' LIMIT 2000") {
        for row in rows {
            if row.len() < 2 {
                continue;
            }
            let name = row[0].as_str().unwrap_or_default().to_string();
            let value = row[1].as_str().unwrap_or_default().trim().to_string();
            if value.is_empty() {
                continue;
            }
            let label = autofill_label(&name);
            if seen.insert((label.clone(), value.clone())) {
                entries.push(NewPersonal { label, value });
            }
        }
    }
    if let Ok(rows) = db.query(
        "SELECT token.type, token.value FROM address_type_tokens token JOIN addresses address ON address.guid = token.guid WHERE token.value != '' LIMIT 2000",
    ) {
        for row in rows {
            if row.len() < 2 {
                continue;
            }
            let token_type = row[0].as_i64().unwrap_or(0);
            let value = row[1].as_str().unwrap_or_default().trim().to_string();
            if value.is_empty() {
                continue;
            }
            let label = address_token_label(token_type).to_string();
            if seen.insert((label.clone(), value.clone())) {
                entries.push(NewPersonal { label, value });
            }
        }
    }
    Ok(entries)
}

/// Read form history from Firefox's formhistory.sqlite.
pub fn firefox_personal(path: &Path) -> Result<Vec<NewPersonal>, String> {
    let db = Db::open_copy(path)?;
    let rows = match db.query("SELECT fieldname, value FROM moz_formhistory WHERE value != '' LIMIT 2000") {
        Ok(rows) => rows,
        Err(_) => return Ok(Vec::new()),
    };
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for row in rows {
        if row.len() < 2 {
            continue;
        }
        let field = row[0].as_str().unwrap_or_default();
        let value = row[1].as_str().unwrap_or_default().trim().to_string();
        if value.is_empty() {
            continue;
        }
        let label = autofill_label(&field);
        if seen.insert((label.clone(), value.clone())) {
            entries.push(NewPersonal { label, value });
        }
    }
    Ok(entries)
}

// ── Firefox NSS password decryption (key4.db + logins.json) ─────────────────

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut message = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in message.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, word) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5a827999),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Minimal DER reader: returns `(tag, full_tlv, body)` and advances `pos`.
fn der_next<'a>(data: &'a [u8], pos: &mut usize) -> Option<(u8, &'a [u8], &'a [u8])> {
    if *pos + 2 > data.len() {
        return None;
    }
    let start = *pos;
    let tag = data[*pos];
    *pos += 1;
    let mut len = data[*pos] as usize;
    *pos += 1;
    if len & 0x80 != 0 {
        let count = len & 0x7f;
        if count == 0 || count > 4 || *pos + count > data.len() {
            return None;
        }
        len = 0;
        for _ in 0..count {
            len = (len << 8) | data[*pos] as usize;
            *pos += 1;
        }
    }
    if *pos + len > data.len() {
        return None;
    }
    let body_start = *pos;
    *pos += len;
    Some((tag, &data[start..*pos], &data[body_start..*pos]))
}

fn der_children(body: &[u8]) -> Vec<(u8, &[u8], &[u8])> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < body.len() {
        match der_next(body, &mut pos) {
            Some(item) => out.push(item),
            None => break,
        }
    }
    out
}

fn der_oid(body: &[u8]) -> String {
    if body.is_empty() {
        return String::new();
    }
    let mut out = format!("{}", body[0] / 40);
    out.push_str(&format!(".{}", body[0] % 40));
    let mut value: u64 = 0;
    for byte in &body[1..] {
        value = (value << 7) | (byte & 0x7f) as u64;
        if byte & 0x80 == 0 {
            out.push_str(&format!(".{value}"));
            value = 0;
        }
    }
    out
}

const OID_PBES2: &str = "1.2.840.113549.1.5.13";
const OID_AES256_CBC: &str = "2.16.840.1.101.3.4.1.42";

/// Decrypt a NSS PBE blob (key4.db item2 or nssPrivate.a11) using an empty
/// primary password. Supports the modern PBES2 (PBKDF2-HMAC-SHA256 +
/// AES-256-CBC) scheme; legacy 3DES profiles are skipped.
fn nss_decrypt_pbe(blob: &[u8], global_salt: &[u8], password: &[u8]) -> Option<Vec<u8>> {
    let mut pos = 0usize;
    let (tag, _full, top) = der_next(blob, &mut pos)?;
    if tag != 0x30 {
        return None;
    }
    let items = der_children(top);
    if items.len() < 2 {
        return None;
    }
    let alg = items[0];
    let ciphertext = items[1];
    if alg.0 != 0x30 || ciphertext.0 != 0x04 {
        return None;
    }
    let alg_items = der_children(alg.2);
    if alg_items.len() < 2 || alg_items[0].0 != 0x06 {
        return None;
    }
    if der_oid(alg_items[0].2) != OID_PBES2 {
        return None;
    }
    let pbes2 = der_children(alg_items[1].2);
    if pbes2.len() < 2 {
        return None;
    }
    // First child: key derivation function
    // `SEQUENCE { OID id-PBKDF2, SEQUENCE { salt, iterations, keyLength, prf } }`.
    let kdf = pbes2[0];
    let kdf_items = der_children(kdf.2);
    if kdf_items.len() < 2 {
        return None;
    }
    let (salt, iter_bytes): (&[u8], &[u8]) = if kdf_items[1].0 == 0x30 {
        let params = der_children(kdf_items[1].2);
        if params.len() < 2 {
            return None;
        }
        (params[0].2, params[1].2)
    } else {
        let salt_node = kdf_items.iter().skip(1).find(|item| item.0 == 0x04)?;
        let iter_node = kdf_items.iter().skip(1).find(|item| item.0 == 0x02)?;
        (salt_node.2, iter_node.2)
    };
    let mut iterations: u32 = 0;
    for byte in iter_bytes {
        iterations = iterations.saturating_mul(256).saturating_add(*byte as u32);
    }
    if salt.is_empty() || iterations == 0 {
        return None;
    }
    // Second child: encryption algorithm { OID, IV }. NSS stores a 14-byte IV
    // body and feeds the full DER encoding of that element (0x04 0x0e + 14
    // bytes) to AES as the 16-byte IV.
    let enc = pbes2[1];
    let enc_items = der_children(enc.2);
    if enc_items.len() < 2 || enc_items[0].0 != 0x06 {
        return None;
    }
    if der_oid(enc_items[0].2) != OID_AES256_CBC {
        return None;
    }
    let iv_full = enc_items[1].1;
    let iv: [u8; 16] = if iv_full.len() == 16 {
        let mut out = [0u8; 16];
        out.copy_from_slice(iv_full);
        out
    } else if enc_items[1].0 == 0x04 && enc_items[1].2.len() == 16 {
        let mut out = [0u8; 16];
        out.copy_from_slice(enc_items[1].2);
        out
    } else {
        return None;
    };
    let mut seed_input = Vec::with_capacity(global_salt.len() + password.len());
    seed_input.extend_from_slice(global_salt);
    seed_input.extend_from_slice(password);
    let seed = sha1(&seed_input);
    let key = crypt::pbkdf2_sha256(&seed, salt, iterations, 32).ok()?;
    crypt::aes_cbc_decrypt(&key, &iv, ciphertext.2).ok()
}

fn decrypt_login_field(base64_text: &str, master: &[u8]) -> Option<String> {
    let blob = base64::decode(base64_text)?;
    let mut pos = 0usize;
    let (tag, _full, top) = der_next(&blob, &mut pos)?;
    if tag != 0x30 {
        return None;
    }
    let items = der_children(top);
    if items.len() < 3 {
        return None;
    }
    let alg = items[1];
    let ciphertext = items[2];
    if alg.0 != 0x30 || ciphertext.0 != 0x04 {
        return None;
    }
    let alg_items = der_children(alg.2);
    if alg_items.len() < 2 || alg_items[0].0 != 0x06 {
        return None;
    }
    let oid = der_oid(alg_items[0].2);
    let iv = alg_items[1].2;
    if oid != OID_AES256_CBC || master.len() < 32 || iv.len() != 16 {
        return None;
    }
    let plain = crypt::aes_cbc_decrypt(&master[..32], iv, ciphertext.2).ok()?;
    secret_from_bytes(&plain)
}

fn firefox_master_key(profile: &Path) -> Option<Vec<u8>> {
    let db_path = profile.join("key4.db");
    if !db_path.is_file() {
        return None;
    }
    let db = Db::open_copy(&db_path).ok()?;
    let rows = db
        .query("SELECT item1, item2 FROM metaData WHERE id = 'password'")
        .ok()?;
    let row = rows.first()?;
    if row.len() < 2 {
        return None;
    }
    let salt = row[0].as_bytes();
    let check = row[1].as_bytes();
    let plain = nss_decrypt_pbe(&check, &salt, b"")?;
    if !plain.starts_with(b"password-check") {
        // The user set a primary password: cannot unlock without asking.
        return None;
    }
    let keys = db
        .query("SELECT a11, a102 FROM nssPrivate WHERE a11 IS NOT NULL")
        .ok()?;
    let cka_id: [u8; 16] = [0xf8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
    let mut fallback: Option<Vec<u8>> = None;
    for key_row in keys {
        if key_row.len() < 2 {
            continue;
        }
        let a11 = key_row[0].as_bytes();
        let a102 = key_row[1].as_bytes();
        let Some(master) = nss_decrypt_pbe(&a11, &salt, b"") else {
            continue;
        };
        if master.len() < 24 {
            continue;
        }
        if a102 == cka_id {
            return Some(master);
        }
        if fallback.is_none() {
            fallback = Some(master);
        }
    }
    fallback
}

/// Read Firefox logins.json. Returns `(logins, skipped)`; logins protected by
/// a primary password or legacy 3DES keys are counted as skipped.
pub fn firefox_logins(profile: &Path) -> Result<(Vec<NewLogin>, usize), String> {
    let text = std::fs::read_to_string(profile.join("logins.json"))
        .map_err(|error| error.to_string())?;
    let objects = json::array_objects(&text, "logins");
    let master = firefox_master_key(profile);
    let mut logins = Vec::new();
    let mut skipped = 0usize;
    for object in objects {
        let host = json::string_field(&object, "hostname").unwrap_or_default();
        let host = host.trim();
        if host.is_empty() || !(host.starts_with("https://") || host.starts_with("http://")) {
            continue;
        }
        let username = if let Some(plain) = json::string_field(&object, "username") {
            Some(plain)
        } else {
            let encrypted = json::string_field(&object, "encryptedUsername").unwrap_or_default();
            master
                .as_deref()
                .and_then(|key| decrypt_login_field(&encrypted, key))
        };
        let password = if let Some(plain) = json::string_field(&object, "password") {
            Some(plain)
        } else {
            let encrypted = json::string_field(&object, "encryptedPassword").unwrap_or_default();
            master
                .as_deref()
                .and_then(|key| decrypt_login_field(&encrypted, key))
        };
        match (username, password) {
            (Some(username), Some(password)) if !password.is_empty() => logins.push(NewLogin {
                url: host.to_string(),
                username,
                password,
            }),
            _ => skipped += 1,
        }
    }
    Ok((logins, skipped))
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
        protected_key.extend(crate::crypt::dpapi_protect(&key).unwrap());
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

    fn der_tlv(tag: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        if body.len() < 128 {
            out.push(body.len() as u8);
        } else {
            out.push(0x81);
            out.push(body.len() as u8);
        }
        out.extend_from_slice(body);
        out
    }

    fn der_oid(bytes: &[u8]) -> Vec<u8> {
        der_tlv(0x06, bytes)
    }

    /// Build a PBES2 blob with the real NSS layout (14-byte IV body whose full
    /// DER encoding is the 16-byte AES IV) and return it.
    fn nss_fixture(global_salt: &[u8], entry_salt: &[u8], iterations: u32, iv14: &[u8], plain: &[u8]) -> Vec<u8> {
        let seed = sha1(&[global_salt, b""].concat());
        let key = crypt::pbkdf2_sha256(&seed, entry_salt, iterations, 32).unwrap();
        let mut iv16 = vec![0x04, 0x0e];
        iv16.extend_from_slice(iv14);
        let cipher = crypt::aes_cbc_encrypt(&key, &iv16, plain);
        let prf = der_tlv(0x30, &der_oid(&[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x09]));
        let iter = if iterations < 128 {
            vec![iterations as u8]
        } else {
            vec![(iterations >> 8) as u8, iterations as u8]
        };
        let kdf_params = der_tlv(
            0x30,
            &[
                der_tlv(0x04, entry_salt),
                der_tlv(0x02, &iter),
                der_tlv(0x02, &[32]),
                prf,
            ]
            .concat(),
        );
        let kdf = der_tlv(
            0x30,
            &[
                der_oid(&[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0c]),
                kdf_params,
            ]
            .concat(),
        );
        let enc = der_tlv(
            0x30,
            &[
                der_oid(&[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x2a]),
                der_tlv(0x04, iv14),
            ]
            .concat(),
        );
        let pbes2 = der_tlv(0x30, &[kdf, enc].concat());
        let alg = der_tlv(
            0x30,
            &[
                der_oid(&[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0d]),
                pbes2,
            ]
            .concat(),
        );
        der_tlv(0x30, &[alg, der_tlv(0x04, &cipher)].concat())
    }

    #[test]
    fn decrypts_nss_pbes2_and_login_fields() {
        let global_salt = [7u8; 20];
        let entry_salt = [3u8; 16];
        let iv14 = [9u8; 14];
        let check = nss_fixture(&global_salt, &entry_salt, 1000, &iv14, b"password-check");
        assert_eq!(
            nss_decrypt_pbe(&check, &global_salt, b"").unwrap(),
            b"password-check"
        );
        let master = [5u8; 32];
        let key_blob = nss_fixture(&global_salt, &entry_salt, 1000, &iv14, &master);
        let wrapped = nss_decrypt_pbe(&key_blob, &global_salt, b"").unwrap();
        assert_eq!(wrapped, master);
        // logins.json field: SEQUENCE { OCTET keyId, SEQUENCE { OID, OCTET iv }, OCTET cipher }
        let field_iv = [1u8; 16];
        let cipher = crypt::aes_cbc_encrypt(&master, &field_iv, b"hunter2");
        let field_alg = der_tlv(
            0x30,
            &[
                der_oid(&[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x2a]),
                der_tlv(0x04, &field_iv),
            ]
            .concat(),
        );
        let field = der_tlv(
            0x30,
            &[der_tlv(0x04, &[0u8; 16]), field_alg, der_tlv(0x04, &cipher)].concat(),
        );
        let encoded = base64::encode(&field);
        assert_eq!(decrypt_login_field(&encoded, &master).unwrap(), "hunter2");
    }
}
