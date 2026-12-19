//! Chrome / Edge extension management on top of WebView2's browser extension
//! API (`ICoreWebView2Profile7`). Unpacked folders, `.crx` files and direct
//! installs from the Chrome Web Store and Microsoft Edge Add-ons are supported.

use std::cell::RefCell;
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use url::Url;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2_13, ICoreWebView2BrowserExtension, ICoreWebView2Profile7,
};
use webview2_com::{
    BrowserExtensionEnableCompletedHandler, BrowserExtensionRemoveCompletedHandler,
    ProfileAddBrowserExtensionCompletedHandler, ProfileGetBrowserExtensionsCompletedHandler,
    take_pwstr,
};
use windows::core::{BOOL, HSTRING, Interface, PWSTR};

use crate::config;
use crate::crypt;
use crate::http;
use crate::i18n::Language;
use crate::json;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub pinned: bool,
    /// Relative page inside the extension, e.g. `options.html`.
    pub options_page: Option<String>,
    /// Relative action popup page, e.g. `popup.html`.
    pub popup: Option<String>,
}

impl ExtensionInfo {
    /// Page opened by "Configure": options page first, then the action popup.
    pub fn configure_path(&self) -> Option<&str> {
        self.options_page.as_deref().or(self.popup.as_deref())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    Chrome,
    Edge,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreExtension {
    pub store: Store,
    pub id: String,
    /// The store page the user is looking at.
    pub page_url: String,
    pub name: Option<String>,
}

const UNSUPPORTED: &str =
    "This WebView2 version does not support extensions. Update Microsoft Edge WebView2 Runtime.";
const INVALID_MANIFEST: &str = "The folder does not contain a valid manifest.json.";

fn profile7(raw: &ICoreWebView2) -> Result<ICoreWebView2Profile7, String> {
    let webview13 = raw
        .cast::<ICoreWebView2_13>()
        .map_err(|_| UNSUPPORTED.to_string())?;
    let profile = unsafe { webview13.Profile() }.map_err(|error| error.message())?;
    profile
        .cast::<ICoreWebView2Profile7>()
        .map_err(|_| UNSUPPORTED.to_string())
}

fn read_extension(extension: &ICoreWebView2BrowserExtension) -> Result<ExtensionInfo, String> {
    unsafe {
        let mut id_ptr = PWSTR::null();
        extension.Id(&mut id_ptr).map_err(|error| error.message())?;
        let id = take_pwstr(id_ptr);
        let mut name_ptr = PWSTR::null();
        extension.Name(&mut name_ptr).map_err(|error| error.message())?;
        let name = take_pwstr(name_ptr);
        let mut enabled = BOOL(0);
        extension.IsEnabled(&mut enabled).map_err(|error| error.message())?;
        Ok(ExtensionInfo {
            id: id.clone(),
            name: if name.trim().is_empty() { id } else { name },
            version: String::new(),
            enabled: enabled.as_bool(),
            pinned: false,
            options_page: None,
            popup: None,
        })
    }
}

fn extension_objects(raw: &ICoreWebView2) -> Result<Vec<ICoreWebView2BrowserExtension>, String> {
    let profile = profile7(raw)?;
    let objects: Rc<RefCell<Vec<ICoreWebView2BrowserExtension>>> = Rc::new(RefCell::new(Vec::new()));
    let objects_in_callback = objects.clone();
    ProfileGetBrowserExtensionsCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe { profile.GetBrowserExtensions(&handler).map_err(Into::into) }),
        Box::new(move |status, list| {
            status?;
            if let Some(list) = list {
                let mut count = 0u32;
                unsafe { list.Count(&mut count)? };
                for index in 0..count {
                    objects_in_callback
                        .borrow_mut()
                        .push(unsafe { list.GetValueAtIndex(index)? });
                }
            }
            Ok(())
        }),
    )
    .map_err(|error| error.to_string())?;
    let result = objects.borrow().clone();
    Ok(result)
}

/// Built-in WebView2 components: the PDF viewer and the Microsoft clipboard
/// extension. They are not installed by the user, so they are hidden from the
/// extensions list and cannot be disabled or removed by accident.
const BUILTIN_EXTENSIONS: [&str; 2] = [
    "mhjfbmdgcfjbbpaeojofohoefgiehjai",
    "dgiklkfkllikcanfonkcabmbdfmgleag",
];

// ── Folder registry ──────────────────────────────────────────────────────────

fn extensions_root() -> Option<PathBuf> {
    config::data_file("Extensions")
}

fn registry_path() -> Option<PathBuf> {
    config::data_file("extension_folders.txt")
}

fn load_registry() -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(path) = registry_path() else {
        return map;
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return map;
    };
    for line in text.lines() {
        if let Some((id, folder)) = line.split_once('\t') {
            if config::valid_extension_id(id) && !folder.trim().is_empty() {
                map.insert(id.to_string(), folder.trim().to_string());
            }
        }
    }
    map
}

fn save_registry(map: &HashMap<String, String>) {
    let Some(path) = registry_path() else {
        return;
    };
    if map.is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    let mut text = String::new();
    let mut entries: Vec<(&String, &String)> = map.iter().collect();
    entries.sort();
    for (id, folder) in entries {
        text.push_str(&format!("{id}\t{folder}\n"));
    }
    let _ = std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
    let _ = std::fs::write(path, text);
}

fn set_registered_folder(id: &str, folder: &Path) {
    let mut map = load_registry();
    map.insert(id.to_string(), folder.to_string_lossy().into_owned());
    save_registry(&map);
}

fn remove_registered_folder(id: &str) -> Option<PathBuf> {
    let mut map = load_registry();
    let folder = map.remove(id).map(PathBuf::from);
    save_registry(&map);
    folder
}

// ── Manifest metadata ────────────────────────────────────────────────────────

fn manifest_metadata(_folder: &Path, manifest: &str) -> (String, Option<String>, Option<String>) {
    let version = json::string_field(manifest, "version").unwrap_or_default();
    let mut options = json::string_field(manifest, "options_page");
    if options.is_none() {
        if let Some(index) = manifest.find("\"options_ui\"") {
            options = json::string_field(&manifest[index..], "page");
        }
    }
    let popup = json::string_field(manifest, "default_popup");
    let clean = |value: Option<String>| -> Option<String> {
        value.and_then(|page| {
            let page = page.trim().trim_start_matches('/').to_string();
            if page.is_empty() || page.contains("..") || page.starts_with("http:") || page.starts_with("https:") {
                None
            } else {
                Some(page)
            }
        })
    };
    (version, clean(options), clean(popup))
}

pub fn list(raw: &ICoreWebView2, pinned: &[String]) -> Result<Vec<ExtensionInfo>, String> {
    let registry = load_registry();
    let mut out = Vec::new();
    for extension in extension_objects(raw)? {
        let mut info = read_extension(&extension)?;
        if BUILTIN_EXTENSIONS.contains(&info.id.as_str()) {
            continue;
        }
        info.pinned = pinned.contains(&info.id);
        if let Some(folder) = registry.get(&info.id).map(PathBuf::from) {
            if let Ok(manifest) = std::fs::read_to_string(folder.join("manifest.json")) {
                let (version, options, popup) = manifest_metadata(&folder, &manifest);
                if !version.is_empty() {
                    info.version = version;
                }
                info.options_page = options;
                info.popup = popup;
                let localized = manifest_display_name(&folder, &manifest);
                if !localized.trim().is_empty() {
                    info.name = localized;
                }
            }
        }
        out.push(info);
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

fn find_extension(raw: &ICoreWebView2, id: &str) -> Result<ICoreWebView2BrowserExtension, String> {
    for extension in extension_objects(raw)? {
        let mut id_ptr = PWSTR::null();
        unsafe { extension.Id(&mut id_ptr) }.map_err(|error| error.message())?;
        if take_pwstr(id_ptr) == id {
            return Ok(extension);
        }
    }
    Err("Extension not found.".to_string())
}

pub fn set_enabled(raw: &ICoreWebView2, id: &str, enabled: bool) -> Result<(), String> {
    let extension = find_extension(raw, id)?;
    BrowserExtensionEnableCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe { extension.Enable(enabled, &handler).map_err(Into::into) }),
        Box::new(|status| status),
    )
    .map_err(|error| error.to_string())
}

/// Remove an extension and every file Núcleo created for it: the unpacked
/// folder in `%APPDATA%\Nucleo\Extensions`, its registry entry and its
/// WebView2 extension storage.
pub fn remove(raw: &ICoreWebView2, id: &str) -> Result<(), String> {
    let extension = find_extension(raw, id)?;
    BrowserExtensionRemoveCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe { extension.Remove(&handler).map_err(Into::into) }),
        Box::new(|status| status),
    )
    .map_err(|error| error.to_string())?;
    if let Some(folder) = remove_registered_folder(id) {
        let root = extensions_root().and_then(|root| std::fs::canonicalize(root).ok());
        let inside_ours = match (&root, std::fs::canonicalize(&folder)) {
            (Some(root), Ok(canonical)) => canonical.starts_with(root),
            _ => false,
        };
        if inside_ours {
            let _ = std::fs::remove_dir_all(&folder);
        }
    }
    if let Some(root) = extensions_root() {
        // Only removes the folder when it is empty (no other extensions).
        let _ = std::fs::remove_dir(root);
    }
    let profile_default = config::webview_data_dir().join("EBWebView").join("Default");
    let _ = std::fs::remove_dir_all(profile_default.join("Local Extension Settings").join(id));
    let _ = std::fs::remove_dir_all(profile_default.join("Sync Extension Settings").join(id));
    let _ = std::fs::remove_dir_all(profile_default.join("Managed Extension Settings").join(id));
    let _ = std::fs::remove_dir_all(
        profile_default
            .join("IndexedDB")
            .join(format!("chrome-extension_{id}_0.indexeddb.leveldb")),
    );
    let _ = std::fs::remove_dir_all(
        profile_default
            .join("IndexedDB")
            .join(format!("chrome-extension_{id}_0.indexeddb.blob")),
    );
    Ok(())
}

pub fn validate_folder(folder: &Path) -> Result<String, String> {
    let manifest_path = folder.join("manifest.json");
    let text = std::fs::read_to_string(&manifest_path).map_err(|_| INVALID_MANIFEST.to_string())?;
    if !json::has_field(&text, "manifest_version") {
        return Err(INVALID_MANIFEST.to_string());
    }
    Ok(manifest_display_name(folder, &text))
}

fn manifest_display_name(folder: &Path, manifest: &str) -> String {
    let raw = json::string_field(manifest, "name").unwrap_or_default();
    if let Some(rest) = raw.strip_prefix("__MSG_").and_then(|value| value.strip_suffix("__")) {
        for language in ["es", "en", "es_ES", "en_US"] {
            let messages = folder.join("_locales").join(language).join("messages.json");
            if let Ok(text) = std::fs::read_to_string(messages) {
                if let Some(position) = text.find(&format!("\"{rest}\"")) {
                    if let Some(message) = json::string_field(&text[position..], "message") {
                        if !message.trim().is_empty() {
                            return message;
                        }
                    }
                }
            }
        }
    }
    if raw.trim().is_empty() {
        folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Extension".to_string())
    } else {
        raw
    }
}

fn copy_dir_all(source: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = destination.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_all(&entry.path(), &target)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn timestamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

/// Add an unpacked extension folder that already lives inside Núcleo's
/// Extensions folder.
fn add_unpacked(raw: &ICoreWebView2, folder: &Path) -> Result<ExtensionInfo, String> {
    let manifest_name = validate_folder(folder)?;
    let profile = profile7(raw)?;
    let folder = std::fs::canonicalize(folder).map_err(|error| error.to_string())?;
    // WebView2 rejects the extended-length prefix that canonicalize adds.
    let path_text = folder.to_string_lossy();
    let path_text = match path_text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => path_text
            .strip_prefix(r"\\?\")
            .map(str::to_string)
            .unwrap_or_else(|| path_text.into_owned()),
    };
    let path_wide = HSTRING::from(path_text.as_str());
    let added: Rc<RefCell<Option<ICoreWebView2BrowserExtension>>> = Rc::new(RefCell::new(None));
    let added_in_callback = added.clone();
    ProfileAddBrowserExtensionCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe { profile.AddBrowserExtension(&path_wide, &handler).map_err(Into::into) }),
        Box::new(move |status, extension| {
            *added_in_callback.borrow_mut() = extension;
            status
        }),
    )
    .map_err(|error| error.to_string())?;
    let extension = added
        .borrow()
        .clone()
        .ok_or_else(|| "The extension could not be installed.".to_string())?;
    let mut info = read_extension(&extension)?;
    let manifest_text = std::fs::read_to_string(folder.join("manifest.json")).unwrap_or_default();
    let (version, options, popup) = manifest_metadata(&folder, &manifest_text);
    info.version = version;
    info.options_page = options;
    info.popup = popup;
    if info.name.trim().is_empty() || info.name == info.id {
        info.name = manifest_name;
    }
    Ok(info)
}

/// A downloaded and unpacked extension ready to be registered with WebView2.
/// Preparing it (download + extract) can run off the UI thread; registering
/// it with WebView2 happens on the UI thread in [`add_prepared`].
#[derive(Clone, Debug)]
pub struct PreparedExtension {
    pub folder: PathBuf,
    pub name: String,
    pub version: String,
    pub options_page: Option<String>,
    pub popup: Option<String>,
}

/// Register a prepared extension folder with WebView2 and remember where it
/// lives so it can be cleaned up on removal.
pub fn add_prepared(raw: &ICoreWebView2, prepared: &PreparedExtension) -> Result<ExtensionInfo, String> {
    match add_unpacked(raw, &prepared.folder) {
        Ok(mut info) => {
            set_registered_folder(&info.id, &prepared.folder);
            if info.name.trim().is_empty() || info.name == info.id {
                if !prepared.name.trim().is_empty() {
                    info.name = prepared.name.clone();
                }
            }
            if info.version.trim().is_empty() {
                info.version = prepared.version.clone();
            }
            if info.options_page.is_none() {
                info.options_page = prepared.options_page.clone();
            }
            if info.popup.is_none() {
                info.popup = prepared.popup.clone();
            }
            Ok(info)
        }
        Err(error) => {
            let _ = std::fs::remove_dir_all(&prepared.folder);
            Err(error)
        }
    }
}

/// Copy a user-picked extension folder into Núcleo's data folder, install it
/// and remember where it lives so it can be cleaned up on removal.
pub fn install_folder(raw: &ICoreWebView2, source: &Path) -> Result<ExtensionInfo, String> {
    let manifest_name = validate_folder(source)?;
    let root = extensions_root().ok_or_else(|| "No data folder available.".to_string())?;
    let destination = root.join(format!("{}-{}", slug(&manifest_name), timestamp()));
    copy_dir_all(source, &destination).map_err(|error| format!("Could not copy the extension: {error}"))?;
    match add_unpacked(raw, &destination) {
        Ok(mut info) => {
            set_registered_folder(&info.id, &destination);
            if info.name.trim().is_empty() || info.name == info.id {
                info.name = manifest_name;
            }
            Ok(info)
        }
        Err(error) => {
            let _ = std::fs::remove_dir_all(&destination);
            Err(error)
        }
    }
}

fn read_varint(bytes: &[u8], pos: &mut usize) -> Option<u64> {
    let mut value = 0u64;
    let mut shift = 0u32;
    loop {
        let byte = *bytes.get(*pos)?;
        *pos += 1;
        value |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
        shift += 7;
        if shift > 63 {
            return None;
        }
    }
}

/// Read the length-delimited fields of a protobuf message as `(field, bytes)`.
fn protobuf_fields(bytes: &[u8]) -> Vec<(u64, &[u8])> {
    let mut fields = Vec::new();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let Some(tag) = read_varint(bytes, &mut pos) else {
            break;
        };
        let field = tag >> 3;
        match tag & 7 {
            0 => {
                if read_varint(bytes, &mut pos).is_none() {
                    break;
                }
            }
            1 => pos = pos.saturating_add(8),
            2 => {
                let Some(length) = read_varint(bytes, &mut pos) else {
                    break;
                };
                let length = length as usize;
                if pos + length > bytes.len() {
                    break;
                }
                fields.push((field, &bytes[pos..pos + length]));
                pos += length;
            }
            5 => pos = pos.saturating_add(4),
            _ => break,
        }
    }
    fields
}

/// Extension id derived from a 16-byte id (CRX3 `crx_id`).
fn extension_id_from_bytes(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 16 {
        return None;
    }
    let mut id = String::with_capacity(32);
    for byte in &bytes[..16] {
        id.push((b'a' + (byte >> 4)) as char);
        id.push((b'a' + (byte & 0x0f)) as char);
    }
    Some(id)
}

/// Official extension id for a CRX public key: the first 16 bytes of its
/// SHA-256 digest, written as letters a-p.
pub fn extension_id_from_key(key: &[u8]) -> String {
    let digest = crypt::sha256(key);
    extension_id_from_bytes(&digest).unwrap_or_default()
}

/// Public key embedded in a CRX2 or CRX3 header. For CRX3 the key that
/// matches the signed `crx_id` is preferred, so the installed extension keeps
/// its official store id.
fn crx_public_key(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 16 || !bytes.starts_with(b"Cr24") {
        return None;
    }
    let read_u32 = |offset: usize| -> u32 {
        u32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
    };
    let version = read_u32(4);
    if version == 2 {
        let key_len = read_u32(8) as usize;
        let sig_len = read_u32(12) as usize;
        let start = 16usize;
        let end = start.checked_add(key_len)?;
        if end > bytes.len() || sig_len > bytes.len() {
            return None;
        }
        return Some(bytes[start..end].to_vec());
    }
    if version != 3 {
        return None;
    }
    let header_len = read_u32(8) as usize;
    let header_end = 12usize.checked_add(header_len)?;
    if header_end > bytes.len() {
        return None;
    }
    let header = &bytes[12..header_end];
    let fields = protobuf_fields(header);
    let mut keys: Vec<Vec<u8>> = Vec::new();
    let mut target_id: Option<String> = None;
    for (field, data) in &fields {
        if *field == 2 || *field == 3 {
            for (sub_field, sub_data) in protobuf_fields(data) {
                if sub_field == 1 && !sub_data.is_empty() {
                    keys.push(sub_data.to_vec());
                }
            }
        } else if *field == 10000 {
            for (sub_field, sub_data) in protobuf_fields(data) {
                if sub_field == 1 {
                    target_id = extension_id_from_bytes(sub_data);
                }
            }
        }
    }
    if let Some(target) = target_id {
        if let Some(key) = keys
            .iter()
            .find(|key| extension_id_from_key(key) == target)
        {
            return Some(key.clone());
        }
    }
    keys.into_iter().next()
}

/// Add the CRX public key to `manifest.json` as `"key"` so Chromium gives the
/// unpacked extension its official store id (storage, OAuth and
/// `externally_connectable` keep working).
fn inject_manifest_key(folder: &Path, crx: &[u8]) {
    let Some(key) = crx_public_key(crx) else {
        return;
    };
    let path = folder.join("manifest.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    if json::has_field(&text, "key") {
        return;
    }
    let Some(start) = text.find('{') else {
        return;
    };
    let rest = &text[start + 1..];
    let trimmed = rest.trim_start();
    let encoded = crate::base64::encode(&key);
    let mut updated = String::with_capacity(text.len() + encoded.len() + 16);
    updated.push_str(&text[..start]);
    updated.push_str("{\"key\":\"");
    updated.push_str(&encoded);
    updated.push('"');
    if !trimmed.starts_with('}') {
        updated.push(',');
    }
    updated.push_str(rest);
    let _ = std::fs::write(&path, updated);
}

fn crx_payload_offset(bytes: &[u8]) -> Result<usize, String> {
    if bytes.starts_with(b"PK\x03\x04") {
        return Ok(0);
    }
    if bytes.len() < 16 || !bytes.starts_with(b"Cr24") {
        return Err("The file is not a Chrome extension (.crx) or a ZIP file.".to_string());
    }
    let read_u32 = |offset: usize| -> u32 {
        u32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
    };
    let version = read_u32(4);
    let offset = match version {
        3 => 12usize.checked_add(read_u32(8) as usize),
        2 => {
            let public_key = read_u32(8) as usize;
            let signature = read_u32(12) as usize;
            16usize.checked_add(public_key).and_then(|value| value.checked_add(signature))
        }
        _ => None,
    }
    .ok_or_else(|| "The CRX file header is invalid.".to_string())?;
    if offset >= bytes.len() {
        return Err("The CRX file is incomplete.".to_string());
    }
    Ok(offset)
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 40 {
            break;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() { "extension".to_string() } else { out }
}

fn system_tar() -> PathBuf {
    std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32")
        .join("tar.exe")
}

/// Strip the CRX header, unpack the ZIP payload into Núcleo's Extensions
/// folder and return the folder that holds manifest.json.
fn unpack_crx(bytes: &[u8], stem: &str) -> Result<PathBuf, String> {
    let offset = crx_payload_offset(bytes)?;
    let root = extensions_root().ok_or_else(|| "No data folder available.".to_string())?;
    let stamp = timestamp();
    let destination = root.join(format!("{}-{stamp}", slug(stem)));
    std::fs::create_dir_all(&destination).map_err(|error| error.to_string())?;
    let temporary_zip = std::env::temp_dir().join(format!(
        "nucleo-crx-{}-{stamp}.zip",
        std::process::id()
    ));
    if let Err(error) = std::fs::write(&temporary_zip, &bytes[offset..]) {
        let _ = std::fs::remove_dir_all(&destination);
        return Err(error.to_string());
    }
    // CREATE_NO_WINDOW keeps the console extractor (`tar.exe`) from opening a
    // black console window while the extension unpacks in the background.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let status = Command::new(system_tar())
        .arg("-xf")
        .arg(&temporary_zip)
        .arg("-C")
        .arg(&destination)
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    let _ = std::fs::remove_file(&temporary_zip);
    match status {
        Ok(status) if status.success() => {}
        Ok(_) => {
            let _ = std::fs::remove_dir_all(&destination);
            return Err("The extension archive could not be extracted.".to_string());
        }
        Err(error) => {
            let _ = std::fs::remove_dir_all(&destination);
            return Err(format!("Could not start the extractor: {error}"));
        }
    }
    // Some packages wrap everything in one top-level folder. Move its files
    // up so the registered folder is the one that holds manifest.json.
    let mut manifest_folder = destination.clone();
    if !manifest_folder.join("manifest.json").is_file() {
        if let Ok(entries) = std::fs::read_dir(&destination) {
            let dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_dir() && path.join("manifest.json").is_file())
                .collect();
            if dirs.len() == 1 {
                manifest_folder = dirs[0].clone();
            }
        }
    }
    if !manifest_folder.join("manifest.json").is_file() {
        let _ = std::fs::remove_dir_all(&destination);
        return Err(INVALID_MANIFEST.to_string());
    }
    if manifest_folder != destination {
        if let Ok(entries) = std::fs::read_dir(&manifest_folder) {
            for entry in entries.flatten() {
                let target = destination.join(entry.file_name());
                if !target.exists() {
                    let _ = std::fs::rename(entry.path(), target);
                }
            }
        }
        let _ = std::fs::remove_dir_all(&manifest_folder);
    }
    inject_manifest_key(&destination, bytes);
    Ok(destination)
}

/// Install a CRX/ZIP file from disk.
pub fn install_crx(raw: &ICoreWebView2, crx: &Path) -> Result<ExtensionInfo, String> {
    const MAX_CRX_SIZE: u64 = 50 * 1024 * 1024;
    let metadata = std::fs::metadata(crx).map_err(|error| error.to_string())?;
    if metadata.len() > MAX_CRX_SIZE {
        return Err("The extension file is too large (maximum 50 MB).".to_string());
    }
    let bytes = std::fs::read(crx).map_err(|error| error.to_string())?;
    let stem = crx
        .file_stem()
        .map(|name| slug(&name.to_string_lossy()))
        .unwrap_or_else(|| "extension".to_string());
    install_crx_bytes(raw, &bytes, &stem)
}

/// Download, strip the CRX header and unpack a package without touching
/// WebView2. Safe to run on a background thread.
pub fn prepare_crx_bytes(bytes: &[u8], stem: &str) -> Result<PreparedExtension, String> {
    if bytes.len() > 50 * 1024 * 1024 {
        return Err("The extension is too large (maximum 50 MB).".to_string());
    }
    let folder = unpack_crx(bytes, stem)?;
    let manifest = std::fs::read_to_string(folder.join("manifest.json")).unwrap_or_default();
    let (version, options_page, popup) = manifest_metadata(&folder, &manifest);
    let name = manifest_display_name(&folder, &manifest);
    Ok(PreparedExtension {
        folder,
        name,
        version,
        options_page,
        popup,
    })
}

/// Install a CRX/ZIP package from memory (test files and local installs).
pub fn install_crx_bytes(raw: &ICoreWebView2, bytes: &[u8], stem: &str) -> Result<ExtensionInfo, String> {
    let prepared = prepare_crx_bytes(bytes, stem)?;
    add_prepared(raw, &prepared)
}

// ── Chrome Web Store and Edge Add-ons ───────────────────────────────────────

/// Extract the extension id from a Chrome Web Store or Edge Add-ons detail
/// page URL. Returns `None` for any other page.
pub fn store_extension_from_url(url: &str) -> Option<StoreExtension> {
    let parsed = Url::parse(url).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    let segments: Vec<&str> = parsed
        .path_segments()
        .map(|parts| parts.filter(|part| !part.is_empty()).collect())
        .unwrap_or_default();
    let (store, name, is_store_page) = if host == "chromewebstore.google.com" {
        (Store::Chrome, "Google Chrome Web Store", segments.first() == Some(&"detail"))
    } else if host == "chrome.google.com" && segments.first() == Some(&"webstore") {
        (Store::Chrome, "Google Chrome Web Store", segments.get(1) == Some(&"detail"))
    } else if host == "microsoftedge.microsoft.com"
        && segments.first() == Some(&"addons")
        && segments.get(1) == Some(&"detail")
    {
        (Store::Edge, "Microsoft Edge Add-ons", true)
    } else {
        return None;
    };
    if !is_store_page {
        return None;
    }
    let id = segments
        .iter()
        .rev()
        .find(|segment| config::valid_extension_id(&segment.to_ascii_lowercase()))?
        .to_ascii_lowercase();
    Some(StoreExtension {
        store,
        id,
        page_url: url.to_string(),
        name: Some(name.to_string()),
    })
}

/// Official update-service URL that returns the CRX package for an extension.
pub fn store_crx_url(store: Store, id: &str) -> String {
    match store {
        Store::Chrome => format!(
            "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=140.0.0.0&acceptformat=crx2,crx3&x=id%3D{id}%26installsource%3Dondemand%26uc"
        ),
        Store::Edge => format!(
            "https://edge.microsoft.com/extensionwebstorebase/v1/crx?response=redirect&x=id%3D{id}%26installsource%3Dondemand%26uc"
        ),
    }
}

/// Download and unpack an extension straight from its store: no folder and no
/// `.crx` file from the user are needed. This is pure network + disk work and
/// runs on a background thread so the window stays responsive.
pub fn prepare_store_crx(store: Store, id: &str) -> Result<PreparedExtension, String> {
    if !config::valid_extension_id(id) {
        return Err("The extension id is not valid.".to_string());
    }
    if BUILTIN_EXTENSIONS.contains(&id) {
        return Err("This extension is built into the browser.".to_string());
    }
    let url = store_crx_url(store, id);
    let bytes = http::get(&url, 50 * 1024 * 1024)?;
    if bytes.is_empty() {
        return Err("The store returned an empty file.".to_string());
    }
    prepare_crx_bytes(&bytes, id)
}

/// Script injected into every web page. On Chrome Web Store and Edge Add-ons
/// detail pages it hides the "Switch to Chrome" banner and the Chrome promo,
/// and sends the store's own "Add to Chrome" / "Get" button to Núcleo's
/// installer instead of the store download that fails inside WebView2.
pub fn store_dom_script(language: Language) -> String {
    STORE_DOM_SCRIPT
        .replace("%%INSTALLING%%", &crate::pages::json_string(language.store_installing()))
        .replace("%%INSTALL%%", &crate::pages::json_string(language.store_install_button()))
        .replace("%%INSTALLED%%", &crate::pages::json_string(language.extensions_installed()))
}

/// JavaScript that shows a toast on a store page (used after installing).
pub fn store_toast_script(message: &str, is_error: bool) -> String {
    format!(
        "(function(){{try{{if(window.__nucleoStoreToast)window.__nucleoStoreToast({}, {});}}catch(_){{}}}})();",
        crate::pages::json_string(message),
        is_error
    )
}

const STORE_DOM_SCRIPT: &str = r#"(function () {
  try {
    var host = location.hostname;
    var isStore = host === 'chromewebstore.google.com'
      || (host === 'chrome.google.com' && location.pathname.indexOf('/webstore') === 0)
      || (host === 'microsoftedge.microsoft.com' && location.pathname.indexOf('/addons') === 0);
    if (!isStore) return;
    var INSTALLING = %%INSTALLING%%;
    var INSTALL_LABEL = %%INSTALL%%;
    var INSTALLED_LABEL = %%INSTALLED%%;
    function storeId() {
      var parts = location.pathname.split('/').filter(Boolean);
      for (var i = parts.length - 1; i >= 0; i--) {
        var part = parts[i].toLowerCase();
        if (/^[a-p]{32}$/.test(part)) return part;
      }
      return null;
    }
    function toast(text, isError) {
      var el = document.getElementById('nucleo-store-toast');
      if (!el) {
        el = document.createElement('div');
        el.id = 'nucleo-store-toast';
        el.style.cssText = 'position:fixed;left:16px;bottom:16px;z-index:2147483647;max-width:440px;background:#292A2D;color:#E8EAED;border:1px solid #3C4043;border-radius:10px;padding:10px 14px;font:13px system-ui,sans-serif;box-shadow:0 8px 24px rgba(0,0,0,.45);transition:opacity .25s;';
        document.documentElement.appendChild(el);
      }
      el.textContent = text;
      el.style.borderColor = isError ? '#F28B82' : '#3C4043';
      el.style.opacity = '1';
      var installBtn = document.getElementById('nucleo-store-install');
      if (installBtn && installBtn.disabled) {
        installBtn.disabled = false;
        installBtn.style.opacity = '1';
        installBtn.style.cursor = 'pointer';
        installBtn.textContent = INSTALL_LABEL;
      }
      clearTimeout(window.__nucleoStoreToastTimer);
      window.__nucleoStoreToastTimer = setTimeout(function () { el.style.opacity = '0'; }, isError ? 6000 : 3500);
    }
    window.__nucleoStoreToast = toast;
    function textOf(el) {
      return ((el.innerText || el.textContent || '') + '').replace(/\s+/g, ' ').trim();
    }
    // The store builds some popups inside open shadow roots, so a plain
    // document.querySelectorAll does not see their buttons.
    function deepAll(selector, root, out) {
      root = root || document;
      out = out || [];
      try {
        var found = root.querySelectorAll(selector);
        for (var i = 0; i < found.length; i++) out.push(found[i]);
        var all = root.querySelectorAll('*');
        for (var j = 0; j < all.length; j++) {
          if (all[j].shadowRoot) deepAll(selector, all[j].shadowRoot, out);
        }
      } catch (_) {}
      return out;
    }
    function hidePromoCard(node) {
      var el = node;
      for (var depth = 0; depth < 12 && el; depth++) {
        var text = textOf(el);
        if (text.length > 30 && text.length < 320 && /(choose chrome|elige chrome|get chrome|obtener chrome)/i.test(text)) {
          el.style.display = 'none';
          if (el.dataset) el.dataset.nucleoHidden = '1';
          return;
        }
        el = (el.parentNode && el.parentNode.host) ? el.parentNode.host : el.parentNode;
      }
    }
    function hidePromoFrames() {
      // The store shows a "Choose Chrome" promo inside an iframe that sits on
      // top of the "Add to Chrome" button. The frame has no readable text from
      // this page, so hide every sizable frame that overlaps an install button
      // or floats at the top right of the page.
      var buttons = deepAll('button, a, [role="button"]');
      var targets = [];
      for (var i = 0; i < buttons.length; i++) {
        if (installRe.test(cleanLabel(buttons[i]))) {
          var br = buttons[i].getBoundingClientRect();
          if (br.width > 0 && br.height > 0) targets.push(br);
        }
      }
      var frames = deepAll('iframe');
      for (var j = 0; j < frames.length; j++) {
        var frame = frames[j];
        var r = frame.getBoundingClientRect();
        if (r.width < 120 || r.height < 40) continue;
        var overlaps = false;
        for (var k = 0; k < targets.length; k++) {
          var t = targets[k];
          if (r.left < t.right + 28 && r.right > t.left - 28 && r.top < t.bottom + 28 && r.bottom > t.top - 28) {
            overlaps = true;
            break;
          }
        }
        var nearTop = r.top < 160 && r.right > window.innerWidth * 0.45 && r.width <= 760 && r.height <= 460;
        var blankFrame = !frame.src || frame.src === 'about:blank';
        if (overlaps || (nearTop && (frame.getAttribute('role') === 'presentation' || blankFrame))) {
          frame.style.display = 'none';
          frame.style.pointerEvents = 'none';
          if (frame.dataset) frame.dataset.nucleoHidden = '1';
        }
      }
    }
    function cleanLabel(el) {
      return textOf(el).replace(/[\u200b-\u200f\u2060\ufeff]/g, '').trim();
    }
    function hidePromo() {
      var buttons = deepAll('button, a, [role="button"]');
      for (var i = 0; i < buttons.length; i++) {
        var el = buttons[i];
        var label = cleanLabel(el);
        if (/(don['\u2019]?t use chrome|no usar chrome|no, gracias|no gracias)/i.test(label)) {
          if (!el.dataset || !el.dataset.nucleoDismissed) {
            if (el.dataset) el.dataset.nucleoDismissed = '1';
            hidePromoCard(el);
            try { el.click(); } catch (_) {}
          }
        }
      }
      var all = deepAll('div, section, aside, [role="banner"]');
      for (var j = 0; j < all.length; j++) {
        var el = all[j];
        if (el.dataset && el.dataset.nucleoHidden) continue;
        var text = textOf(el);
        if (/^(switch to chrome to install extensions and themes|cambia a chrome para instalar extensiones y temas)\s*(install chrome|instalar chrome)?$/i.test(text)) {
          el.style.display = 'none';
          if (el.dataset) el.dataset.nucleoHidden = '1';
          var parent = el.parentElement;
          if (parent) {
            var pt = textOf(parent);
            if (pt.length < 120 && /install chrome/i.test(pt)) {
              parent.style.display = 'none';
              if (parent.dataset) parent.dataset.nucleoHidden = '1';
            }
          }
        }
      }
      // Fallback: hide the "Choose Chrome" promo card if the dismiss button
      // was not found.
      var promos = deepAll('div, section, aside');
      for (var k = 0; k < promos.length; k++) {
        var p = promos[k];
        if (p.dataset && p.dataset.nucleoHidden) continue;
        var t = textOf(p);
        if (t.length > 30 && t.length < 240 && /(choose chrome|elige chrome)/i.test(t) && !/add to (chrome|edge)|a\u00f1adir a|extensiones|extensions/i.test(t)) {
          p.style.display = 'none';
          if (p.dataset) p.dataset.nucleoHidden = '1';
        }
      }
    }
    function markButtons() {
      var buttons = deepAll('button, a, [role="button"]');
      for (var i = 0; i < buttons.length; i++) {
        var el = buttons[i];
        if (installRe.test(cleanLabel(el))) {
          if (el.dataset && !el.dataset.nucleoInstall) {
            el.dataset.nucleoInstall = '1';
            el.title = 'Install in N\u00facleo';
          }
        }
      }
    }
    var installRe = /^(add to chrome|add to edge|a\u00f1adir a chrome|agregar a chrome|a\u00f1adir a edge|agregar a edge|install in n\u00facleo|instalar en n\u00facleo|get|obtener|install|instalar)$/i;
    var removeRe = /^(remove from chrome|remove from edge|quitar de chrome|quitar de edge|eliminar de chrome|eliminar de edge|uninstall|desinstalar)$/i;
    // A dedicated "Install in Núcleo" pill lives outside the store's own DOM.
    // It works on the very first click even while the store is still loading
    // or a promo frame covers the native button.
    function ensureButton() {
      var id = storeId();
      var existing = document.getElementById('nucleo-store-install');
      if (!id) {
        if (existing) existing.remove();
        return;
      }
      var installed = false;
      var buttons = deepAll('button, a, [role="button"], cr-button');
      for (var i = 0; i < buttons.length; i++) {
        if (removeRe.test(cleanLabel(buttons[i]))) { installed = true; break; }
      }
      if (installed) {
        if (existing) existing.remove();
        return;
      }
      if (!existing) {
        existing = document.createElement('button');
        existing.id = 'nucleo-store-install';
        existing.type = 'button';
        existing.style.cssText = 'position:fixed;right:20px;bottom:20px;z-index:2147483646;display:inline-flex;align-items:center;gap:8px;height:42px;padding:0 18px;border:0;border-radius:999px;background:#8AB4F8;color:#202124;font:600 13.5px "Segoe UI",system-ui,sans-serif;box-shadow:0 10px 28px rgba(0,0,0,.45);cursor:pointer;';
        existing.addEventListener('click', function (event) {
          blockEvent(event);
          var current = storeId();
          if (!current) return;
          existing.disabled = true;
          existing.style.opacity = '.78';
          existing.style.cursor = 'default';
          existing.textContent = INSTALLING;
          toast(INSTALLING, false);
          setTimeout(function () {
            if (existing.disabled && existing.isConnected) {
              existing.disabled = false;
              existing.style.opacity = '1';
              existing.style.cursor = 'pointer';
              existing.textContent = INSTALL_LABEL;
            }
          }, 45000);
          try { window.ipc.postMessage('store-install:' + current); } catch (_) {}
        });
        var parent = document.body || document.documentElement;
        if (parent) parent.appendChild(existing);
      }
      if (!existing.disabled) existing.textContent = INSTALL_LABEL;
      existing.setAttribute('aria-label', existing.textContent);
    }
    function refresh() {
      try { hidePromo(); hidePromoFrames(); markButtons(); ensureButton(); } catch (_) {}
    }
    // Find the store button under an event. The store opens its own tabs or
    // dialogs from window-level listeners, so interception happens in the
    // window capture phase before the page sees the event.
    function storeAction(event) {
      var path = event.composedPath ? event.composedPath() : [event.target];
      for (var i = 0; i < path.length && i < 12; i++) {
        var el = path[i];
        if (!el || !el.tagName) continue;
        if (el.id === 'nucleo-store-install') continue;
        var label = cleanLabel(el);
        if (label.length > 60) continue;
        if (installRe.test(label)) return 'install';
        if (removeRe.test(label)) return 'remove';
      }
      return '';
    }
    function blockEvent(event) {
      event.preventDefault();
      event.stopImmediatePropagation();
      event.stopPropagation();
    }
    function onPointerDown(event) {
      if (!storeId() || !storeAction(event)) return;
      // Do not preventDefault here: it would cancel the click that triggers
      // the install. Only stop the page's own pointer handlers.
      event.stopImmediatePropagation();
      event.stopPropagation();
    }
    function onMouseDown(event) {
      if (storeId() && storeAction(event)) blockEvent(event);
    }
    function onClick(event) {
      var id = storeId();
      if (!id) return;
      var action = storeAction(event);
      if (!action) return;
      blockEvent(event);
      if (action === 'install') {
        toast(INSTALLING, false);
        try { window.ipc.postMessage('store-install:' + id); } catch (_) {}
      } else {
        try { window.ipc.postMessage('store-remove:' + id); } catch (_) {}
      }
    }
    window.addEventListener('pointerdown', onPointerDown, true);
    window.addEventListener('mousedown', onMouseDown, true);
    window.addEventListener('click', onClick, true);
    var scheduled = false;
    function schedule() {
      if (scheduled) return;
      scheduled = true;
      setTimeout(function () { scheduled = false; refresh(); }, 250);
    }
    function start() {
      var observer = new MutationObserver(schedule);
      window.__nucleoStoreObserver = observer;
      if (document.documentElement) {
        observer.observe(document.documentElement, { childList: true, subtree: true });
      }
      refresh();
      setTimeout(refresh, 300);
      setTimeout(refresh, 800);
      setTimeout(refresh, 2000);
      window.addEventListener('popstate', schedule);
      window.addEventListener('hashchange', schedule);
      try {
        var pushState = history.pushState;
        var replaceState = history.replaceState;
        if (typeof pushState === 'function') history.pushState = function () { var r = pushState.apply(this, arguments); schedule(); return r; };
        if (typeof replaceState === 'function') history.replaceState = function () { var r = replaceState.apply(this, arguments); schedule(); return r; };
      } catch (_) {}
    }
    if (document.documentElement) start();
    else document.addEventListener('DOMContentLoaded', start, { once: true });
  } catch (_) {}
})();"#;

/// Sets the active tab URL and title a popup sees through `chrome.tabs.query`.
pub fn popup_tab_bridge_script(active_url: &str, active_title: &str) -> String {
    format!(
        "(function(){{try{{window.__NUCLEO_ACTIVE_TAB__={{url:{},title:{}}};}}catch(_){{}}}})();",
        crate::pages::json_string(active_url),
        crate::pages::json_string(active_title)
    )
}

/// Script injected into the extension action panel. It reports the page size
/// so the panel wraps the extension content, forwards Escape and reports when
/// the panel loses focus (which closes it, like in Chrome or Brave).
pub const EXT_POPUP_SCRIPT: &str = r#"(function () {
  try {
    function send(message) { try { window.ipc.postMessage(message); } catch (_) {} }
    window.addEventListener('keydown', function (event) {
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        send('extpopup:close');
      }
    }, true);
    // A popup page may close itself (for example after opening a tab). Tell
    // N\u00facleo so the panel closes and can be opened again later. Without
    // this the page destroys its WebView2 container and the next open fails.
    try {
      window.close = function () { send('extpopup:close'); };
    } catch (_) {}
    // WebView2 treats every WebView as its own window, so a popup asking
    // chrome.tabs.query({active:true,currentWindow:true}) only sees itself.
    // Answer with the real active browser tab (matched against the URL and
    // title N\u00facleo passes in) so extensions like Monica can reach their
    // content script in the page.
    try {
      if (typeof chrome !== 'undefined' && chrome.tabs && chrome.tabs.query) {
        var originalQuery = chrome.tabs.query.bind(chrome.tabs);
        var pageTabs = function (all) {
          return (all || []).filter(function (tab) {
            if (!tab || !tab.url) return false;
            var url = String(tab.url);
            if (url.indexOf('chrome-extension://') === 0) return false;
            if (url.indexOf('chrome://') === 0 || url.indexOf('edge://') === 0 || url.indexOf('about:') === 0) return false;
            return true;
          });
        };
        var pickActive = function (tabs) {
          var info = window.__NUCLEO_ACTIVE_TAB__ || {};
          var want = String(info.url || '').replace(/#.*$/, '');
          if (want) {
            for (var i = 0; i < tabs.length; i++) {
              if (String(tabs[i].url || '').replace(/#.*$/, '') === want) return tabs[i];
            }
          }
          if (info.title) {
            for (var j = 0; j < tabs.length; j++) {
              if (tabs[j].title === info.title) return tabs[j];
            }
          }
          for (var k = 0; k < tabs.length; k++) {
            if (/^https?:/i.test(String(tabs[k].url || ''))) return tabs[k];
          }
          return tabs[0] || null;
        };
        chrome.tabs.query = function (queryInfo, callback) {
          queryInfo = queryInfo || {};
          var currentWindow = queryInfo.currentWindow === true || queryInfo.lastFocusedWindow === true;
          if (!currentWindow || (queryInfo.active !== undefined && queryInfo.active !== true)) {
            return originalQuery(queryInfo, callback);
          }
          var promise = new Promise(function (resolve) {
            try {
              originalQuery({}, function (all) {
                try {
                  var tabs = pageTabs(all);
                  var result = tabs;
                  if (queryInfo.active === true) {
                    var tab = pickActive(tabs);
                    result = tab ? [tab] : [];
                  }
                  resolve(result);
                } catch (_) { resolve([]); }
              });
            } catch (_) { resolve([]); }
          });
          if (typeof callback === 'function') {
            promise.then(function (result) { try { callback(result); } catch (_) {} });
            return;
          }
          return promise;
        };
      }
    } catch (_) {}
    window.addEventListener('blur', function () { send('extpopup:blur'); });
    var lastSize = '';
    function report() {
      try {
        var de = document.documentElement;
        var body = document.body;
        if (!de || !body) return;
        var rect = body.getBoundingClientRect();
        var w = Math.ceil(Math.max(rect.width, body.scrollWidth));
        var h = Math.ceil(Math.max(rect.height, body.scrollHeight));
        if (w < 1 || h < 1) return;
        w = Math.min(800, w);
        h = Math.min(640, h);
        var key = w + 'x' + h;
        if (key !== lastSize) {
          lastSize = key;
          send('extpopup:size:' + w + ':' + h);
        }
      } catch (_) {}
    }
    window.addEventListener('load', function () {
      report();
      setTimeout(report, 120);
      setTimeout(report, 400);
      setTimeout(report, 1000);
    });
    try { new ResizeObserver(report).observe(document.documentElement); } catch (_) {}
    setTimeout(report, 200);
    setTimeout(report, 700);
    send('extpopup:ready');
  } catch (_) {}
})();"#;

/// URL of a page inside an installed extension.
pub fn extension_page_url(id: &str, relative: &str) -> Option<String> {
    if !config::valid_extension_id(id) {
        return None;
    }
    let page = relative.trim().trim_start_matches('/');
    if page.is_empty() || page.contains("..") {
        return None;
    }
    Some(format!("chrome-extension://{id}/{page}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_crx_offsets_for_all_versions() {
        let mut v3 = b"Cr24".to_vec();
        v3.extend_from_slice(&3u32.to_le_bytes());
        v3.extend_from_slice(&5u32.to_le_bytes());
        v3.extend_from_slice(&[0u8; 5]);
        v3.extend_from_slice(b"PK\x03\x04payload");
        assert_eq!(crx_payload_offset(&v3).unwrap(), 17);

        let mut v2 = b"Cr24".to_vec();
        v2.extend_from_slice(&2u32.to_le_bytes());
        v2.extend_from_slice(&4u32.to_le_bytes());
        v2.extend_from_slice(&6u32.to_le_bytes());
        v2.extend_from_slice(&[0u8; 10]);
        v2.extend_from_slice(b"PK\x03\x04payload");
        assert_eq!(crx_payload_offset(&v2).unwrap(), 26);

        assert_eq!(crx_payload_offset(b"PK\x03\x04payload").unwrap(), 0);
        assert!(crx_payload_offset(b"not an extension").is_err());
    }

    #[test]
    fn validates_manifest_and_reads_localized_names() {
        let dir = std::env::temp_dir().join(format!("nucleo-ext-test-{}", std::process::id()));
        let locales = dir.join("_locales").join("es");
        std::fs::create_dir_all(&locales).unwrap();
        std::fs::write(
            dir.join("manifest.json"),
            r#"{"manifest_version": 3, "name": "__MSG_extName__", "version": "1.0"}"#,
        )
        .unwrap();
        std::fs::write(
            locales.join("messages.json"),
            r#"{"extName": {"message": "Bloqueador de prueba"}}"#,
        )
        .unwrap();
        assert_eq!(validate_folder(&dir).unwrap(), "Bloqueador de prueba");
        let empty = std::env::temp_dir().join(format!("nucleo-ext-empty-{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        assert!(validate_folder(&empty).is_err());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&empty);
    }

    #[test]
    fn reads_manifest_metadata() {
        let manifest = r#"{"manifest_version":3,"name":"Test","version":"2.5.1","action":{"default_popup":"popup.html","default_icon":"icon.png"},"options_ui":{"page":"options.html","open_in_tab":true}}"#;
        let (version, options, popup) = manifest_metadata(Path::new("C:/x"), manifest);
        assert_eq!(version, "2.5.1");
        assert_eq!(options.as_deref(), Some("options.html"));
        assert_eq!(popup.as_deref(), Some("popup.html"));
        let (_, options, popup) = manifest_metadata(Path::new("C:/x"), r#"{"version":"1","options_page":"/prefs.html"}"#);
        assert_eq!(options.as_deref(), Some("prefs.html"));
        assert_eq!(popup, None);
    }

    #[test]
    fn parses_store_pages_and_builds_crx_urls() {
        let chrome = store_extension_from_url(
            "https://chromewebstore.google.com/detail/dark-reader/eimadpbcbfnmbkopoojfekhnkhdbieeh?hl=es",
        )
        .unwrap();
        assert_eq!(chrome.store, Store::Chrome);
        assert_eq!(chrome.id, "eimadpbcbfnmbkopoojfekhnkhdbieeh");
        let edge = store_extension_from_url(
            "https://microsoftedge.microsoft.com/addons/detail/ublock-origin/odfafepnkmbhccpbejgmiehpchacaeak",
        )
        .unwrap();
        assert_eq!(edge.store, Store::Edge);
        assert_eq!(edge.id, "odfafepnkmbhccpbejgmiehpchacaeak");
        assert!(store_extension_from_url("https://chromewebstore.google.com/").is_none());
        assert!(store_extension_from_url("https://example.com/detail/eimadpbcbfnmbkopoojfekhnkhdbieeh").is_none());
        assert!(store_crx_url(Store::Chrome, &chrome.id).contains("clients2.google.com/service/update2/crx"));
        assert!(store_crx_url(Store::Edge, &edge.id).contains("edge.microsoft.com/extensionwebstorebase/v1/crx"));
        assert_eq!(
            extension_page_url(&chrome.id, "options.html").as_deref(),
            Some("chrome-extension://eimadpbcbfnmbkopoojfekhnkhdbieeh/options.html")
        );
    }

    #[test]
    fn derives_extension_id_and_picks_matching_crx_key() {
        assert_eq!(extension_id_from_key(b"test-key"), "gckpihaehgepkpiokicpmgbmojmemdja");
        let key_a = b"test-key";
        let key_b = b"other-key";
        let id_b = extension_id_from_key(key_b);
        let id_bytes: Vec<u8> = (0..16)
            .map(|index| {
                let high = id_b.as_bytes()[index * 2] - b'a';
                let low = id_b.as_bytes()[index * 2 + 1] - b'a';
                (high << 4) | low
            })
            .collect();
        // CRX3 header: two RSA proofs and signed_header_data with crx_id.
        let mut header = Vec::new();
        for key in [&key_a[..], &key_b[..]] {
            let mut proof = vec![0x0a, key.len() as u8];
            proof.extend_from_slice(key);
            header.push(0x12);
            header.push(proof.len() as u8);
            header.extend_from_slice(&proof);
        }
        let mut signed = vec![0x0a, 16];
        signed.extend_from_slice(&id_bytes);
        // Field 10000, wire type 2: tag = (10000 << 3) | 2 = 80002.
        header.extend_from_slice(&[0x82, 0xf1, 0x04]);
        header.push(signed.len() as u8);
        header.extend_from_slice(&signed);
        let mut crx = b"Cr24".to_vec();
        crx.extend_from_slice(&3u32.to_le_bytes());
        crx.extend_from_slice(&(header.len() as u32).to_le_bytes());
        crx.extend_from_slice(&header);
        crx.extend_from_slice(b"PK\x03\x04payload");
        assert_eq!(crx_public_key(&crx).as_deref(), Some(&key_b[..]));
        assert_eq!(crx_payload_offset(&crx).unwrap(), 12 + header.len());
    }
}
