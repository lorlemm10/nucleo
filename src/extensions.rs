//! Chrome / Edge extension management on top of WebView2's browser extension
//! API (`ICoreWebView2Profile7`). Unpacked folders and `.crx` files are
//! supported; the extension engine handles content scripts and background
//! pages.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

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
use crate::json;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub enabled: bool,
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
            enabled: enabled.as_bool(),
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

pub fn list(raw: &ICoreWebView2) -> Result<Vec<ExtensionInfo>, String> {
    let mut out = Vec::new();
    for extension in extension_objects(raw)? {
        let info = read_extension(&extension)?;
        if !BUILTIN_EXTENSIONS.contains(&info.id.as_str()) {
            out.push(info);
        }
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

pub fn remove(raw: &ICoreWebView2, id: &str) -> Result<(), String> {
    let extension = find_extension(raw, id)?;
    BrowserExtensionRemoveCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe { extension.Remove(&handler).map_err(Into::into) }),
        Box::new(|status| status),
    )
    .map_err(|error| error.to_string())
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

pub fn install_folder(raw: &ICoreWebView2, folder: &Path) -> Result<ExtensionInfo, String> {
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
    if info.name.trim().is_empty() || info.name == info.id {
        info.name = manifest_name;
    }
    Ok(info)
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

/// Install a `.crx` (downloaded from the Chrome Web Store or another source)
/// by stripping its header and unpacking the ZIP payload into Núcleo's data
/// folder, then adding it as an unpacked extension.
pub fn install_crx(raw: &ICoreWebView2, crx: &Path) -> Result<ExtensionInfo, String> {
    const MAX_CRX_SIZE: u64 = 50 * 1024 * 1024;
    let metadata = std::fs::metadata(crx).map_err(|error| error.to_string())?;
    if metadata.len() > MAX_CRX_SIZE {
        return Err("The extension file is too large (maximum 50 MB).".to_string());
    }
    let bytes = std::fs::read(crx).map_err(|error| error.to_string())?;
    let offset = crx_payload_offset(&bytes)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let stem = crx
        .file_stem()
        .map(|name| slug(&name.to_string_lossy()))
        .unwrap_or_else(|| "extension".to_string());
    let root = config::data_file("Extensions")
        .ok_or_else(|| "No data folder available.".to_string())?;
    let destination = root.join(format!("{stem}-{stamp}"));
    std::fs::create_dir_all(&destination).map_err(|error| error.to_string())?;
    let temporary_zip = std::env::temp_dir().join(format!(
        "nucleo-crx-{}-{stamp}.zip",
        std::process::id()
    ));
    std::fs::write(&temporary_zip, &bytes[offset..]).map_err(|error| error.to_string())?;
    let status = Command::new(system_tar())
        .arg("-xf")
        .arg(&temporary_zip)
        .arg("-C")
        .arg(&destination)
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
    // Extensions usually pack manifest.json at the archive root; some pack
    // everything inside one top-level folder.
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
    match install_folder(raw, &manifest_folder) {
        Ok(info) => Ok(info),
        Err(error) => {
            let _ = std::fs::remove_dir_all(&destination);
            Err(error)
        }
    }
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
}
